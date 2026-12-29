use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use piney_controls::PadButton;
use piney_controls::keyboard::Named::{F5, F6, F7, F8};
use piney_data::archive::Archive;
use piney_data::volume::Volume;
use piney_input::{Buttons, Raw};

use super::*;
use crate::mode::Event;
use crate::settings::Value;
use crate::sound::{Audio, AudioState};

/// Infection's check image and its archive, or None (the test skips).
pub(crate) fn disc() -> Option<(PathBuf, Arc<Archive>)> {
    let iso = crate::check_image("infection");
    if !iso.exists() || !piney_data::store::has_tables(Volume::Inf) {
        eprintln!("infection.iso or its tables not present; skipped");
        return None;
    }
    let data = crate::open_disc(&iso).ok()?.read_path("DATA/DATA.BIN").ok()?;
    Some((iso, Arc::new(Archive::new(data).ok()?)))
}

/// A mode as `--mode NAME` makes it, the event scripts running or not.
pub(crate) fn mode(iso: &std::path::Path, archive: &Arc<Archive>, name: &str, scripts: bool) -> Box<dyn Mode> {
    let o = crate::Options {
        iso: iso.to_path_buf(),
        mail: Vec::new(),
        news: Vec::new(),
        scripts,
        card: None,
        name_entry: false,
        logos_played: 0,
        settings: None,
        session: Default::default(),
    };
    crate::make_mode(name, &mut piney_render::Assets::new(archive.clone()), &o).unwrap()
}

/// A hasher a `Debug` writes into.
struct Hashed<'a>(&'a mut DefaultHasher);

impl std::fmt::Write for Hashed<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.write(s.as_bytes());
        Ok(())
    }
}

/// A frame told apart: the mode's title, its draw list, its events and
/// the save it plays on.
pub(crate) fn print(mode: &mut dyn Mode, frame: &Frame, events: &[Event]) -> u64 {
    use std::fmt::Write as _;
    let mut h = DefaultHasher::new();
    let _ = write!(Hashed(&mut h), "{} {frame:?} {events:?}", mode.title());
    if let Some(s) = mode.save_copy() {
        s.record().hash(&mut h);
    }
    h.finish()
}

/// A run as the window makes it: each frame its pad into `ccPad`, the
/// motors' time, the mode's step, its events to the motors and to the sound
/// ([`crate::handle`], every frame from the first), the sound's frame and
/// its samples.
pub(crate) struct Run {
    pub(crate) mode: Box<dyn Mode>,
    pub(crate) pad: Pad,
    actuator: Actuator,
    pub(crate) frame_no: u64,
    offset: (i32, i32),
    pub(crate) audio: Option<Audio>,
    pub(crate) picture: Option<Frame>,
}

impl Run {
    pub(crate) fn new(mode: Box<dyn Mode>, audio: Option<Audio>) -> Run {
        Run {
            mode,
            pad: Pad::default(),
            actuator: Actuator::default(),
            frame_no: 0,
            offset: (0, 0),
            audio,
            picture: None,
        }
    }

    /// One frame on `raw`: its print, and the hash of the samples the
    /// sound made for it (0 without sound) and whether any was heard.
    pub(crate) fn frame(&mut self, raw: &Raw) -> Told {
        let rate = self.mode.frame_rate().max(1);
        self.pad.read(raw);
        self.frame_no += 1;
        self.actuator.tick(rate as u16);
        let _ = self.actuator.ctrl();
        let frame = self.mode.step(&self.pad);
        if let Some(on) = self.mode.vibration() {
            self.actuator.sw = on;
        }
        let events = self.mode.take_events();
        for e in &events {
            match *e {
                Event::Actuate { small, power, ms } => self.actuator.set(small, power, ms),
                Event::DisplayOffset { x, y } => self.offset = (x, y),
                _ => {}
            }
        }
        let p = print(self.mode.as_mut(), &frame, &events);
        crate::handle(events, self.audio.as_ref());
        let (mut sound, mut heard) = (0, false);
        if let Some(a) = &self.audio {
            a.frame();
            let mut buf = vec![0i16; 2 * 800 * rate as usize];
            a.render(&mut buf);
            heard = buf.iter().any(|&x| x != 0);
            let mut h = DefaultHasher::new();
            buf.hash(&mut h);
            sound = h.finish();
        }
        self.picture = Some(frame);
        (p, sound, heard)
    }

    pub(crate) fn live(&mut self) -> Live<'_> {
        Live {
            mode: self.mode.as_mut(),
            pad: &mut self.pad,
            actuator: &mut self.actuator,
            frame_no: &mut self.frame_no,
            display_offset: &mut self.offset,
            audio: self.audio.as_ref(),
        }
    }

    pub(crate) fn snapshot(&mut self) -> Snapshot {
        let picture = self.picture.clone();
        self.live().snapshot(picture.as_ref()).expect("the game")
    }

    /// One frame as [`Run::frame`] steps it, nothing hashed: what a replay
    /// costs.
    fn bare(&mut self, raw: &Raw) {
        let rate = self.mode.frame_rate().max(1);
        self.pad.read(raw);
        self.frame_no += 1;
        let frame = self.mode.step(&self.pad);
        crate::handle(self.mode.take_events(), self.audio.as_ref());
        if let Some(a) = &self.audio {
            a.frame();
            let mut buf = vec![0i16; 2 * 800 * rate as usize];
            a.render(&mut buf);
        }
        self.picture = Some(frame);
    }

    pub(crate) fn restore(&mut self, s: Snapshot) {
        self.picture = self.live().restore(s).unwrap();
    }

    /// `n` frames on from frame `from`, the pads `player`'s: each frame's
    /// print and sound.
    pub(crate) fn play(&mut self, from: u64, n: u64, player: &dyn Fn(u64) -> Raw) -> Vec<Told> {
        (from..from + n).map(|f| self.frame(&player(f))).collect()
    }
}

/// Walking about: the left stick round the compass, the camera turned now
/// and then, Cross pressed every 37 frames.
pub(crate) fn walker(f: u64) -> Raw {
    let mut raw = Raw { lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    (raw.lx, raw.ly) = match (f / 90) % 4 {
        0 => (128, 0),
        1 => (255, 128),
        2 => (128, 255),
        _ => (40, 60),
    };
    raw.rx = if (f / 50).is_multiple_of(3) { 230 } else { 128 };
    if f % 37 == 5 {
        raw.buttons |= Buttons::CROSS;
    }
    raw
}

/// A menu's player: the D-pad down every 23 frames, Cross every 41.
pub(crate) fn menus(f: u64) -> Raw {
    let mut raw = Raw::default();
    if f % 23 == 3 {
        raw.buttons |= Buttons::DOWN;
    }
    if f % 41 == 7 {
        raw.buttons |= Buttons::CROSS;
    }
    raw
}

/// Infection's check image's archive, read again: none of a run's.
pub(crate) fn archive_of(iso: &std::path::Path) -> Arc<Archive> {
    let data = crate::open_disc(iso).unwrap().read_path("DATA/DATA.BIN").unwrap();
    Arc::new(Archive::new(data).unwrap())
}

/// A run of `iso` with `archive` and no memory card, to load a state into.
pub(crate) fn into(archive: Arc<Archive>, iso: &Path) -> file::Loading<'_> {
    file::Loading { archive, disc: iso, card: None }
}

/// Where the tests' state files go: the target folder, beside the tests.
pub(crate) fn state_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    exe.parent().unwrap().join("piney-states-tests")
}

/// What a moment's state is loaded into from disk: a new run of `iso`'s
/// game at power-on, nothing of the first one's kept.
pub(crate) struct Fresh<'a> {
    pub iso: &'a std::path::Path,
    pub make: &'a dyn Fn() -> Run,
}

/// Where a changed state must show: in the frames (their pictures, events
/// and save) or in the sound.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Seen {
    Frames,
    Sound,
}

/// A frame as [`Run::frame`] tells it apart: its print, its samples' hash,
/// whether any was heard.
pub(crate) type Told = (u64, u64, bool);

impl Seen {
    pub(crate) fn of(self, v: &[Told]) -> Vec<u64> {
        v.iter().map(|p| if let Seen::Frames = self { p.0 } else { p.1 }).collect()
    }
}

/// The moment's check: `n` frames from the start, a snapshot, written to a
/// file, `m` frames on; the snapshot restored and the same `m` frames
/// again, which must be the same frames, the same events, the same save
/// and the same sound. Then the snapshot restored with `perturb` changing
/// one part of it: what it is [`Seen`] in must part, so the comparison
/// sees what it compares. Then the run dropped, the file loaded into a
/// [`Fresh`] one against an archive read again, and the same `m` frames
/// once more; and the file with `perturb`, which must part. The snapshot
/// and the first `m` frames are returned.
pub(crate) fn round_trip(
    name: &str,
    run: &mut Run,
    player: &dyn Fn(u64) -> Raw,
    (n, m): (u64, u64),
    (perturb, seen): (fn(&mut Snapshot), Seen),
    fresh: &Fresh,
) -> (Snapshot, Vec<Told>) {
    let _ = run.play(0, n, player);
    let snap = run.snapshot();
    let here = file::Here::of(fresh.iso).unwrap();
    let path = state_dir().join(format!("{name}.state"));
    let t = std::time::Instant::now();
    file::save(&path, &snap, &here).unwrap();
    let saved = t.elapsed();
    let count = snap.session.sys_frames();
    let at = run.mode.title();
    eprintln!("{name}: the snapshot at frame {n}, ccSys.count {count}: {at}");
    let first = run.play(n, m, player);
    let distinct = first.iter().map(|p| p.0).collect::<std::collections::HashSet<_>>().len();
    assert!(distinct > (m as usize) / 4, "{name}: only {distinct} distinct frames in {m}: {}", run.mode.title());
    run.restore(snap.clone());
    let again = run.play(n, m, player);
    let parted = first.iter().zip(&again).position(|(a, b)| a != b);
    assert_eq!(parted, None, "{name}: the restored game parted at frame {:?}", parted.map(|p| n + p as u64));
    let mut changed = snap.clone();
    perturb(&mut changed);
    run.restore(changed);
    let other = run.play(n, m, player);
    assert_ne!(seen.of(&first), seen.of(&other), "{name}: a changed state played the same {seen:?}");
    eprintln!("{name}: {m} frames on the same after a restore ({distinct} distinct)");
    *run = (fresh.make)();
    let archive = archive_of(fresh.iso);
    let t = std::time::Instant::now();
    let loaded = file::load(&path, &here, into(archive.clone(), fresh.iso)).unwrap();
    let load = t.elapsed();
    run.restore(loaded);
    let disk = run.play(n, m, player);
    let parted = first.iter().zip(&disk).position(|(a, b)| a != b);
    assert_eq!(parted, None, "{name}: the game loaded from disk parted at frame {:?}", parted.map(|p| n + p as u64));
    let mut changed = file::load(&path, &here, into(archive, fresh.iso)).unwrap();
    perturb(&mut changed);
    run.restore(changed);
    let other = run.play(n, m, player);
    assert_ne!(seen.of(&first), seen.of(&other), "{name}: a changed state from disk played the same {seen:?}");
    let size = std::fs::metadata(&path).map_or(0, |m| m.len());
    eprintln!(
        "{name}: from disk the same {m} frames; {} KiB, written in {:.1} ms, read and built again in {:.1} ms",
        size / 1024,
        saved.as_secs_f64() * 1e3,
        load.as_secs_f64() * 1e3
    );
    (snap, first)
}

/// What a check changes in a state, and where that must show.
pub(crate) type Change = (fn(&mut Snapshot), Seen);

/// The game's `rand()` one draw on.
pub(crate) const RAND: Change = (|s| s.session.perturb_rand(), Seen::Frames);

/// Kite a step east.
pub(crate) const KITE: Change = (|s| s.session.perturb_kite(), Seen::Frames);

/// A byte of the save changed.
pub(crate) const SAVE: Change = (|s| s.session.perturb_save(), Seen::Frames);

/// `ccSys.count` a frame on.
pub(crate) const COUNT: Change = (|s| s.session.perturb_count(), Seen::Frames);

/// The title's movie a frame nearer or further from its next picture.
pub(crate) const MOVIE: Change = (|s| s.session.perturb_movie(), Seen::Frames);

/// The sound-data input a stereo sample further into what it streams.
pub(crate) const STREAMED: Change = (
    |s| {
        let pos = s.audio.as_mut().and_then(AudioState::stream_pos_mut);
        *pos.expect("a stream playing") += 2;
    },
    Seen::Sound,
);

/// A story start's session ([`crate::mode::start::session`]): event `n`'s.
/// What makes a moment's run, from the disc and its archive.
pub(crate) type Make<'a> = &'a dyn Fn(&Path, &Arc<Archive>) -> Box<dyn Mode>;

pub(crate) fn story(iso: PathBuf, archive: Arc<Archive>, n: i32) -> Box<dyn Mode> {
    Box::new(crate::mode::start::session(iso, archive, None, n).unwrap())
}

/// A moment: the run `make` makes, `n` frames into it, then `m` more,
/// loaded from disk into the title's power-on.
fn moment(name: &str, make: Make, player: &dyn Fn(u64) -> Raw, frames: (u64, u64), change: Change) {
    heard(name, make, player, frames, change, false);
}

/// [`moment`], with the sound when `sound` (each run its own engine, every
/// frame's events through [`crate::handle`] from the first): the
/// snapshot and the first `m` frames after it.
fn heard(
    name: &str,
    make: Make,
    player: &dyn Fn(u64) -> Raw,
    frames: (u64, u64),
    change: Change,
    sound: bool,
) -> Option<(Snapshot, Vec<Told>)> {
    let (iso, archive) = disc()?;
    let audio = || sound.then(|| Audio::headless(&iso).unwrap());
    let mut run = Run::new(make(&iso, &archive), audio());
    let fresh = || Run::new(mode(&iso, &archive_of(&iso), "game", false), audio());
    let (snap, first) = round_trip(name, &mut run, player, frames, change, &Fresh { iso: &iso, make: &fresh });
    Some((snap, first))
}

#[test]
fn a_town_restores() {
    moment("town", &|iso, a| mode(iso, a, "world", false), &walker, (200, 300), RAND);
}

#[test]
fn a_field_restores() {
    moment("field", &|iso, a| mode(iso, a, "field:14", false), &walker, (300, 300), KITE);
}

#[test]
fn a_dungeon_restores() {
    moment("dungeon", &|iso, a| story(iso.to_path_buf(), a.clone(), 4), &walker, (300, 300), KITE);
}

/// Event 3's script playing in the field (its lessons).
#[test]
fn an_event_restores() {
    moment("event", &|iso, a| story(iso.to_path_buf(), a.clone(), 3), &walker, (300, 300), KITE);
}

/// The desktop with event 10's mail.
#[test]
fn a_desktop_restores() {
    moment("desktop", &|iso, a| story(iso.to_path_buf(), a.clone(), 10), &menus, (900, 300), COUNT);
}

/// The title and its menu, after the logos.
#[test]
fn a_title_restores() {
    moment("title", &|iso, a| mode(iso, a, "game", false), &menus, (200, 300), SAVE);
}

/// The title as it boots after a launcher played the three logos, an
/// empty card in (so the boot's card check asks nothing): OPENING first,
/// with its sound.
pub(crate) fn at_opening(iso: &Path, archive: &Arc<Archive>) -> Box<dyn Mode> {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let card = state_dir().join(format!("card-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&card);
    std::fs::create_dir_all(&card).unwrap();
    let o = crate::Options {
        iso: iso.to_path_buf(),
        mail: Vec::new(),
        news: Vec::new(),
        scripts: false,
        card: Some(card),
        name_entry: false,
        logos_played: 3,
        settings: None,
        session: Default::default(),
    };
    crate::make_mode("game", &mut piney_render::Assets::new(archive.clone()), &o).unwrap()
}

/// A state's body holds none of `blob`'s 32-byte runs (decoded disc data:
/// samples, pixels); `what` names it.
fn holds_none_of(body: &[u8], blob: &[u8], what: &str) {
    let found = found_in(body, &windows(body), blob);
    assert!(found.is_empty(), "{} windows of {what} in the state, the first at +0x{:x}", found.len(), found[0].0);
}

/// OPENING playing with its sound, 400 frames in: the movie on disk is its
/// path and how far it is (the pictures decoded, the frames the last is
/// up), the picture last drawn the movie's own, and the samples queued the
/// movie's by its path. A load opens it again and decodes on to the
/// picture: the same pictures and samples follow. A frame more or less on
/// the picture shown parts them.
#[test]
fn a_movie_restores() {
    let player = |_| Raw::default();
    let Some((snap, first)) = heard("movie", &at_opening, &player, (400, 300), MOVIE, true) else { return };
    let frame = snap.session.movie_frame().expect("OPENING playing");
    assert_eq!(snap.picture.as_ref(), Some(frame), "the picture last drawn is not the movie's");
    let (pcm, pos) = snap.audio.as_ref().and_then(AudioState::queued).expect("OPENING's sound");
    assert_eq!(pcm.pieces(), [piney_data::pcm::Piece::Movie("PSS/OPENING.PSS".into())]);
    assert!(pos > 0 && pos < pcm.samples().len(), "{pos} of {}", pcm.samples().len());
    let heard = first.iter().filter(|p| p.2).count();
    assert!(heard > 200, "OPENING heard in {heard} of 300 frames");
    let body = piney_data::keyed::write(&snap, Volume::Inf).unwrap();
    let samples: Vec<u8> = pcm.samples().iter().flat_map(|s| s.to_le_bytes()).collect();
    holds_none_of(&body, &samples, "OPENING's samples");
    for u in &frame.uploads {
        holds_none_of(&body, &u.pixels, "the movie's picture");
    }
    eprintln!("movie: a body of {} KiB, {} MiB of samples queued", body.len() / 1024, samples.len() >> 20);
}

/// Event 11's start, its stream in Mac Anu playing, the Pcm blocks of its
/// scenes queued for the sound-data input: on disk they are the stream
/// files' block runs, decoded again on a load; the same samples follow,
/// and a stereo sample further into them parts the sound.
#[test]
fn a_cutscene_sound_restores() {
    let make: Make = &|iso, a| story(iso.to_path_buf(), a.clone(), 11);
    let player = |_| Raw::default();
    let Some((snap, first)) = heard("cutscene", make, &player, (300, 300), STREAMED, true) else { return };
    let (pcm, pos) = snap.audio.as_ref().and_then(AudioState::queued).expect("the stream's sound");
    let stream = |p: &piney_data::pcm::Piece| matches!(p, piney_data::pcm::Piece::Stream { .. });
    assert!(!pcm.pieces().is_empty() && pcm.pieces().iter().all(stream), "{:?}", pcm.pieces());
    assert!(pos > 0, "the stream's sound not begun");
    let heard = first.iter().filter(|p| p.2).count();
    assert!(heard > 200, "the stream heard in {heard} of 300 frames");
    let body = piney_data::keyed::write(&snap, Volume::Inf).unwrap();
    let samples: Vec<u8> = pcm.samples().iter().flat_map(|s| s.to_le_bytes()).collect();
    holds_none_of(&body, &samples, "the stream's samples");
    eprintln!(
        "cutscene: a body of {} KiB, {} KiB of samples queued in {} pieces, at {pos}",
        body.len() / 1024,
        samples.len() >> 10,
        pcm.pieces().len()
    );
}

/// The sound from the session's first frame, every frame's events through
/// [`crate::handle`] as the window sends them: in the field, event 3's
/// lessons playing over its music, a snapshot; restored, the samples that
/// follow are the same ones, and with the SPU's master volume a step down
/// they are not.
#[test]
fn the_sound_restores() {
    let Some((iso, archive)) = disc() else { return };
    let audio = Audio::headless(&iso).unwrap();
    let mut run = Run::new(story(iso.clone(), archive, 3), Some(audio));
    let still = walker;
    let _ = run.play(0, 600, &still);
    let snap = run.snapshot();
    let here = file::Here::of(&iso).unwrap();
    let path = state_dir().join("sound.state");
    file::save(&path, &snap, &here).unwrap();
    let at = run.mode.title();
    let first = run.play(600, 300, &still);
    let heard = first.iter().filter(|p| p.2).count();
    assert!(heard > 200, "only {heard} frames heard after {at}");
    run.restore(snap.clone());
    let again = run.play(600, 300, &still);
    let parted = first.iter().zip(&again).position(|(a, b)| a != b);
    assert_eq!(parted, None, "the sound parted at frame {:?}", parted.map(|p| 600 + p));
    let mut changed = snap;
    let spu = &mut changed.audio.as_mut().unwrap().engine_mut().spu.spu;
    spu.master.0 = spu.master.0.wrapping_sub(0x400);
    run.restore(changed);
    let other = run.play(600, 300, &still);
    let samples = |v: &[Told]| v.iter().map(|p| p.1).collect::<Vec<_>>();
    assert_ne!(samples(&first), samples(&other));
    eprintln!("sound: 300 frames from {at}, {heard} heard, the same samples after a restore");
    // From disk, into the title's power-on with a sound engine of its own.
    let archive = archive_of(&iso);
    run = Run::new(mode(&iso, &archive, "game", false), Some(Audio::headless(&iso).unwrap()));
    run.restore(file::load(&path, &here, into(archive.clone(), &iso)).unwrap());
    let disk = run.play(600, 300, &still);
    let parted = first.iter().zip(&disk).position(|(a, b)| a != b);
    assert_eq!(parted, None, "the sound from disk parted at frame {:?}", parted.map(|p| 600 + p));
    let mut changed = file::load(&path, &here, into(archive, &iso)).unwrap();
    let spu = &mut changed.audio.as_mut().unwrap().engine_mut().spu.spu;
    spu.master.0 = spu.master.0.wrapping_sub(0x400);
    run.restore(changed);
    let other = run.play(600, 300, &still);
    assert_ne!(samples(&first), samples(&other));
    eprintln!("sound: the same samples from disk");
}

/// Pages resident, in bytes (Linux; None elsewhere).
fn resident() -> Option<u64> {
    let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
    Some(statm.split_whitespace().nth(1)?.parse::<u64>().ok()? * 4096)
}

/// What a state costs, at the moments the round trips take one: the time
/// to take one and to load one (a copy of the slot's, as the window loads
/// it), and its size, from what ten more of them keep resident. Printed,
/// not asserted; the size is only right for a run's first moment (freed
/// memory is used again), so `PINEY_STATE_MOMENT=N` runs moment N alone:
/// `cargo test -p piney-game a_state_costs -- --ignored --nocapture`.
#[test]
#[ignore]
fn a_state_costs() {
    let Some((iso, archive)) = disc() else { return };
    let moments: [(&str, Box<dyn Mode>, u64, bool); 4] = [
        ("town", mode(&iso, &archive, "world", false), 200, false),
        ("event in the field", story(iso.clone(), archive.clone(), 3), 300, true),
        ("dungeon", story(iso.clone(), archive.clone(), 4), 300, true),
        ("desktop", story(iso.clone(), archive.clone(), 10), 900, true),
    ];
    let only = std::env::var("PINEY_STATE_MOMENT").ok().and_then(|n| n.parse::<usize>().ok());
    for (k, (name, m, n, sound)) in moments.into_iter().enumerate() {
        if only.is_some_and(|o| o != k) {
            continue;
        }
        let audio = sound.then(|| Audio::headless(&iso).unwrap());
        let mut run = Run::new(m, audio);
        let _ = run.play(0, n, &walker);
        let t = std::time::Instant::now();
        let snap = run.snapshot();
        let took = t.elapsed();
        let t = std::time::Instant::now();
        run.restore(snap);
        let load = t.elapsed();
        let before = resident();
        let kept: Vec<Snapshot> = (0..10).map(|_| run.snapshot()).collect();
        let size = resident().zip(before).map(|(a, b)| a.saturating_sub(b) / 10);
        drop(kept);
        eprintln!(
            "{name}: a state taken in {:.2} ms, loaded in {:.2} ms, about {} KiB each{}",
            took.as_secs_f64() * 1e3,
            load.as_secs_f64() * 1e3,
            size.map_or("?".into(), |b| (b / 1024).to_string()),
            if sound { " (with the sound engine)" } else { "" }
        );
    }
}

/// The controls as the window reads them: the hold button held makes R1
/// a save, L1 a load, Left and Right the slot, on the press only, and the
/// game's pad let go meanwhile; without it R1 is the game's. The keys act
/// alone, and nothing fires for what was held when the run began.
#[test]
fn the_controls_are_the_ports() {
    let mut c = Controls::new(Config::of(&Settings::default()));
    assert_eq!(c.config.keys(), [F5, F8, F6, F7].map(|n| Some(Keycap::Named(n))));
    let pad = |b: Buttons| Raw { buttons: b, lx: 0, ly: 255, ..Raw::default() };
    let mut see = |keys: Keys, b: Buttons| {
        let mut raw = pad(b);
        let a = c.see(keys, &mut raw);
        (a, raw)
    };
    let none = [false; 4];
    assert_eq!(see(none, Buttons::L3 | Buttons::R1).0, None, "held from the start");
    assert_eq!(see(none, Buttons::NONE), (None, pad(Buttons::NONE)));
    let (a, raw) = see(none, Buttons::L3 | Buttons::R1 | Buttons::CROSS);
    assert_eq!(a, Some(Action::Save));
    assert_eq!(raw, Raw::default(), "the pad let go");
    assert_eq!(see(none, Buttons::L3 | Buttons::R1).0, None, "still held");
    assert_eq!(see(none, Buttons::L3 | Buttons::LEFT).0, Some(Action::Slot(false)));
    assert_eq!(see(none, Buttons::L3 | Buttons::RIGHT).0, Some(Action::Slot(true)));
    assert_eq!(see(none, Buttons::L3 | Buttons::L1).0, Some(Action::Load));
    assert_eq!(see(none, Buttons::L3 | Buttons::L1).0, None, "still held");
    let (a, raw) = see(none, Buttons::R1);
    assert_eq!((a, raw), (None, pad(Buttons::R1)), "R1 alone is the game's");
    assert_eq!(see([false, true, false, false], Buttons::NONE).0, Some(Action::Load));
    assert_eq!(see([true, true, false, false], Buttons::NONE).0, Some(Action::Save), "the load key still held");
    let (_, raw) = see(none, Buttons::L3);
    assert_eq!(raw.buttons, Buttons::NONE, "the button itself is never the game's");
}

/// Rebound from the settings, every pad part: Select held makes Triangle
/// a save, Square a load, Up and Down the slot; the old buttons are the
/// game's, and the pad is let go while Select is held, as L3 let it go.
#[test]
fn rebound_buttons_act() {
    let s = Settings::read(
        "state_button = \"select\"\nsave_state_button = \"triangle\"\nload_state_button = \"square\"\n\
         state_slot_previous_button = \"up\"\nstate_slot_next_button = \"down\"\n",
    );
    let mut c = Controls::new(Config::of(&s));
    let pad = |b: Buttons| Raw { buttons: b, lx: 0, ly: 255, ..Raw::default() };
    let mut see = |b: Buttons| {
        let mut raw = pad(b);
        (c.see([false; 4], &mut raw), raw)
    };
    assert_eq!(see(Buttons::NONE).0, None);
    let sel = Buttons::SELECT;
    for (b, want) in [
        (Buttons::TRIANGLE, Action::Save),
        (Buttons::SQUARE, Action::Load),
        (Buttons::UP, Action::Slot(false)),
        (Buttons::DOWN, Action::Slot(true)),
    ] {
        assert_eq!(see(sel | b), (Some(want), Raw::default()), "{b:?} with Select: the pad let go");
        assert_eq!(see(sel).0, None);
    }
    for b in [Buttons::R1, Buttons::L1, Buttons::LEFT, Buttons::RIGHT] {
        assert_eq!(see(sel | b).0, None, "{b:?}: not the states' now");
        assert_eq!(see(b), (None, pad(b)), "{b:?} alone: the game's");
    }
    assert_eq!(see(Buttons::L3), (None, pad(Buttons::L3)), "L3 is the game's again (it never reads it)");
    assert_eq!(see(sel | Buttons::CROSS).1, Raw::default(), "Select never reaches the game");
}

/// No hold button: each state button the player set acts alone and is
/// taken out of the game's pad, the rest of the pad going through; one
/// left at its default is not used (R1, L1, Left, Right and L2 stay the
/// game's), so a player who only clears the hold button loses nothing.
#[test]
fn no_hold_button_acts_alone() {
    let cleared = Settings::read("state_button = \"none\"\n");
    let c = Config::of(&cleared);
    assert_eq!((c.hold, c.buttons, c.taken()), (None, [None; 4], Buttons::NONE));
    assert_eq!(crate::extra::rewind::Config::of(&cleared).button, None, "the rewind's L2 is the game's too");
    for k in crate::settings::ALONE {
        assert_eq!(k.setting().show(cleared.get(k)), "Not set", "{k:?}");
        assert!(cleared.takes_from_game(k) == cleared.get(k).as_bool());
    }
    let mut c = Controls::new(c);
    let mut raw = Raw { buttons: Buttons::R1 | Buttons::L1 | Buttons::LEFT, ..Raw::default() };
    assert_eq!(c.see([false; 4], &mut raw), None);
    assert_eq!(raw.buttons, Buttons::R1 | Buttons::L1 | Buttons::LEFT, "the game's pad untouched");
    // Set by the player: R3 saves and L3 loads, alone; the console's
    // numbers read too.
    let mut s = cleared;
    s.set(Key::SaveStateButton, Value::Button(Some(PadButton::R3)));
    s.set(Key::LoadStateButton, crate::settings::console_value(Key::LoadStateButton.setting(), "l3").unwrap());
    s.set(Key::RewindButton, crate::settings::console_value(Key::RewindButton.setting(), "2").unwrap());
    let mut c = Controls::new(Config::of(&s));
    assert_eq!(c.config.taken(), Buttons::R3 | Buttons::L3);
    let rewind = crate::extra::rewind::Config::of(&s);
    assert_eq!((rewind.button, rewind.taken(None)), (Some(PadButton::R2), Buttons::R2));
    let pad = |b: Buttons| Raw { buttons: b, lx: 30, ..Raw::default() };
    let mut see = |b: Buttons| {
        let mut raw = pad(b);
        (c.see([false; 4], &mut raw), raw)
    };
    assert_eq!(see(Buttons::NONE).0, None);
    assert_eq!(see(Buttons::R3 | Buttons::CROSS), (Some(Action::Save), pad(Buttons::CROSS)), "the pad goes on");
    assert_eq!(see(Buttons::R3).0, None, "still held");
    assert_eq!(see(Buttons::L3).0, Some(Action::Load));
    assert_eq!(see(Buttons::R1 | Buttons::LEFT), (None, pad(Buttons::R1 | Buttons::LEFT)));
    assert!(rewind.held(false, &pad(Buttons::R2), None));
    assert!(s.takes_from_game(Key::SaveStateButton) && !s.takes_from_game(Key::StateSlotNextButton));
}

/// A settings.toml written before the pad's buttons were rows loads to
/// what it did: no lines, the defaults (L3 held with R1, L1, Left, Right,
/// L2); the old numbers for L3 or R3 and L2 or R2; and the old "none" (0),
/// which turned the pad's states and rewind off, still has the game keep
/// every button, a rewind button written as a number included.
#[test]
fn old_settings_load_the_same() {
    let defaults = Config::of(&Settings::default());
    let b = Some;
    assert_eq!(defaults.hold, b(PadButton::L3));
    assert_eq!(defaults.buttons, [b(PadButton::R1), b(PadButton::L1), b(PadButton::Left), b(PadButton::Right)]);
    assert_eq!(crate::extra::rewind::Config::of(&Settings::default()).button, b(PadButton::L2));
    let old = Settings::read("state_button = 512\nrewind_button = 1\nfast_forward_button = 1024\n");
    assert_eq!(Config::of(&old), defaults);
    assert_eq!(crate::extra::rewind::Config::of(&old), crate::extra::rewind::Config::of(&Settings::default()));
    assert_eq!(crate::extra::fast::Config::of(&old), crate::extra::fast::Config::of(&Settings::default()));
    let r3 = Settings::read("state_button = 1024\nrewind_button = 2\n");
    assert_eq!(
        (Config::of(&r3).hold, crate::extra::rewind::Config::of(&r3).button),
        (b(PadButton::R3), b(PadButton::R2))
    );
    for text in ["state_button = 0\n", "state_button = 0\nrewind_button = 2\n", "rewind_button = 1\nstate_button = 0\n"]
    {
        let s = Settings::read(text);
        let (c, rewind) = (Config::of(&s), crate::extra::rewind::Config::of(&s));
        assert_eq!((c.hold, c.buttons, c.taken()), (None, [None; 4], Buttons::NONE), "{text}");
        assert_eq!((rewind.button, rewind.taken(None)), (None, Buttons::NONE), "{text}");
    }
    // The new way of writing it: by name, as the page and the file do.
    let mut s = Settings::default();
    s.set(Key::StateButton, Value::Button(None));
    s.set(Key::RewindButton, Value::Button(b(PadButton::L2)));
    let line = |k: Key| format!("{} = {}\n", k.setting().name, k.setting().write(s.get(k)));
    let text = [line(Key::StateButton), line(Key::RewindButton)].concat();
    assert!(text.contains("state_button = \"none\"") && text.contains("rewind_button = \"l2\""), "{text}");
    assert_eq!(
        crate::extra::rewind::Config::of(&Settings::read(&text)).button,
        b(PadButton::L2),
        "given by name: alone"
    );
}

/// Rebound pad controls as the window reads them record a pad log that
/// replays as the same run: each action a `state_save` or `state_load`
/// line between the frames it fell between, and the pad the game got,
/// none of the states' buttons in it. Held (Select, Triangle saves, Square
/// loads; the pad let go meanwhile) and alone (R3 saves, L3 loads). The
/// load at frame 400 with the pads from 150 on plays frames 150 on again.
#[test]
fn rebound_controls_replay() {
    use crate::extra::padlog::{self, Record, Step};
    let Some((iso, archive)) = disc() else { return };
    let dir = state_dir().join(format!("rebound-{}", std::process::id()));
    let held = "state_button = \"select\"\nsave_state_button = \"triangle\"\nload_state_button = \"square\"\n";
    let alone = "state_button = \"none\"\nsave_state_button = \"r3\"\nload_state_button = \"l3\"\n";
    let schemes = [
        ("held", held, Buttons::SELECT, Buttons::TRIANGLE, Buttons::SQUARE),
        ("alone", alone, Buttons::NONE, Buttons::R3, Buttons::L3),
    ];
    for (name, text, hold, save, load) in schemes {
        let mut controls = Controls::new(Config::of(&Settings::read(text)));
        let player = |f: u64| {
            let mut raw = walker(if f >= 400 { f - 250 } else { f });
            match f {
                150..=152 => raw.buttons |= hold | save,
                400..=402 => raw.buttons |= hold | load,
                _ => {}
            }
            raw
        };
        let mut run = Run::new(mode(&iso, &archive, "world", false), None);
        let mut record = Record::new(None);
        let log = dir.join(format!("{name}.log"));
        record.start(&log, "rebound controls test").unwrap();
        let (mut slot, mut prints) = (None, Vec::new());
        for f in 0..600 {
            let mut raw = player(f);
            match controls.see([false; 4], &mut raw) {
                Some(Action::Save) => {
                    slot = Some(run.snapshot());
                    record.console("state_save 0");
                }
                Some(Action::Load) => {
                    run.restore(slot.clone().unwrap());
                    record.console("state_load 0");
                }
                other => assert_eq!(other, None, "{name}: frame {f}"),
            }
            assert!(!raw.buttons.intersects(hold | save | load), "{name}: frame {f}: a state button reached the game");
            if !hold.is_empty() && (150..=152).contains(&f) {
                assert_eq!(raw, Raw { analog: raw.analog, ..Raw::default() }, "{name}: the pad let go");
            }
            record.pad(&raw, || format!("{f} | {} |", crate::pad_bytes(&raw)));
            prints.push(run.frame(&raw).0);
        }
        record.stop();
        assert_eq!(prints[400..], prints[150..350], "{name}: the load put the game back as saved");
        let steps = padlog::read(log.to_str().unwrap()).unwrap();
        let lines: Vec<&str> = steps
            .iter()
            .filter_map(|s| match s {
                Step::Console(l) => Some(l.as_str()),
                Step::Pad(_) => None,
            })
            .collect();
        assert_eq!(lines, ["state_save 0", "state_load 0"], "{name}");
        let mut replay = Run::new(mode(&iso, &archive, "world", false), None);
        let (mut slot, mut again) = (None, Vec::new());
        for step in steps {
            match step {
                Step::Console(l) if l == "state_save 0" => slot = Some(replay.snapshot()),
                Step::Console(_) => replay.restore(slot.clone().unwrap()),
                Step::Pad(raw) => again.push(replay.frame(&raw).0),
            }
        }
        assert_eq!(again, prints, "{name}: the replay is the run");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// What a replay of play costs, the route a state on disk could take
/// instead of keys (the set-up and the frames since, played headless):
/// each moment's frames at full speed, the game and its sound as the
/// window steps them, nothing hashed. Printed, not asserted:
/// `cargo test -p piney-game a_replay_costs -- --ignored --nocapture`.
#[test]
#[ignore]
fn a_replay_costs() {
    let Some((iso, archive)) = disc() else { return };
    let make = |k: usize| -> Box<dyn Mode> {
        match k {
            0 => mode(&iso, &archive, "world", false),
            1 => mode(&iso, &archive, "field:14", false),
            2 => story(iso.clone(), archive.clone(), 3),
            3 => story(iso.clone(), archive.clone(), 4),
            _ => story(iso.clone(), archive.clone(), 10),
        }
    };
    let moments =
        [("town", false), ("field", false), ("event in the field", true), ("dungeon", true), ("desktop", true)];
    for (k, (name, sound)) in moments.into_iter().enumerate() {
        for with_sound in [false, true].into_iter().filter(|&s| s <= sound) {
            let audio = with_sound.then(|| Audio::headless(&iso).unwrap());
            let mut run = Run::new(make(k), audio);
            let _ = run.play(0, 120, &walker);
            let n = 1800u64;
            let t = std::time::Instant::now();
            for f in 120..120 + n {
                run.bare(&walker(f));
            }
            let per = t.elapsed().as_secs_f64() * 1e3 / n as f64;
            eprintln!(
                "{name}{}: {per:.3} ms a frame, {:.0} frames a second, a minute of play in {:.1} s",
                if with_sound { " with the sound" } else { "" },
                1e3 / per,
                per * 3600.0 / 1e3
            );
        }
    }
}

/// A state file that is not this game's, or not whole, is refused, saying
/// why, and never panics: another volume, another build of the data,
/// another port, another format, a file cut short anywhere, a byte changed
/// anywhere in the header or the body, and (its hash made right again) a
/// body read with a byte changed. A slot holding such a file loads nothing.
#[test]
fn a_wrong_state_is_refused() {
    let Some((iso, archive)) = disc() else { return };
    let mut run = Run::new(mode(&iso, &archive, "world", false), None);
    let _ = run.play(0, 200, &walker);
    let here = file::Here::of(&iso).unwrap();
    let bytes = file::encode(&run.snapshot(), &here, 0).unwrap();
    let load = |b: &[u8], h: &file::Here| file::decode(b, h, into(archive.clone(), &iso));
    assert!(load(&bytes, &here).is_ok());
    use file::Refusal;
    let other = |f: &dyn Fn(&mut file::Here)| {
        let mut h = here.clone();
        f(&mut h);
        load(&bytes, &h).err()
    };
    assert_eq!(other(&|h| h.volume = Volume::Mut), Some(Refusal::Volume(Volume::Inf)));
    assert_eq!(other(&|h| h.build[0] ^= 1), Some(Refusal::Build));
    assert_eq!(other(&|h| h.port.push('x')), Some(Refusal::Port(here.port.clone())));
    let mut next = bytes.clone();
    next[8..12].copy_from_slice(&(file::FORMAT + 1).to_le_bytes());
    assert_eq!(load(&next, &here).err(), Some(Refusal::Format(file::FORMAT + 1)));
    assert_eq!(load(b"PK\x03\x04 not a state", &here).err(), Some(Refusal::NotAState));
    let (_, body) = file::header(&bytes).unwrap();
    let head = bytes.len() - body.len();
    // Cut short at every byte of the header and every 997th of the body.
    let cuts = (0..head + 8).chain((head..bytes.len()).step_by(997));
    for cut in cuts.filter(|&c| c < bytes.len()) {
        assert!(load(&bytes[..cut], &here).is_err(), "cut at {cut} of {}", bytes.len());
    }
    // A byte changed anywhere: refused, the hash saying so if nothing
    // before it did.
    for at in (0..head).chain((head..bytes.len()).step_by(4099)) {
        let mut b = bytes.clone();
        b[at] ^= 0x5a;
        assert!(load(&b, &here).is_err(), "byte {at} changed was loaded");
    }
    // The body changed and its hash made right: read as far as it reads,
    // an error or a state, never a panic.
    let mut read = 0;
    for at in (head..bytes.len()).step_by(bytes.len().div_ceil(64)) {
        let mut b = bytes.clone();
        b[at] ^= 0xff;
        let fixed = rehash(&b);
        let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| load(&fixed, &here).is_ok()));
        assert!(got.is_ok(), "the body changed at {at} panicked");
        read += usize::from(got.unwrap_or(false));
    }
    eprintln!("refusals: {} bytes; of 64 bodies changed, {read} still read", bytes.len());
    // A slot of a damaged file: an error naming what, nothing loaded.
    let dir = state_dir().join("refused");
    let slots = Slots::new(Some(dir.clone()));
    let mut damaged = bytes.clone();
    let last = damaged.len() - 1;
    damaged[last] ^= 1;
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(slots.file(1).unwrap(), &damaged).unwrap();
    std::fs::write(slots.file(2).unwrap(), &next).unwrap();
    let e = slots.get(1, into(archive.clone(), &iso)).err().unwrap();
    assert!(e.contains("damaged"), "{e}");
    let e = slots.get(2, into(archive.clone(), &iso)).err().unwrap();
    assert!(e.contains("state format 2"), "{e}");
    assert!(slots.get(3, into(archive.clone(), &iso)).is_err());
    assert!(!slots.is_empty(1) && slots.is_empty(3));
}

/// A state file with its header's hash made the body's again.
fn rehash(bytes: &[u8]) -> Vec<u8> {
    let (mut h, body) = file::header(bytes).unwrap();
    h.check = file::seal(&h, body);
    let head = postcard::to_allocvec(&h).unwrap();
    let mut out = bytes[..8].to_vec();
    out.extend_from_slice(&file::FORMAT.to_le_bytes());
    out.extend_from_slice(&(head.len() as u32).to_le_bytes());
    out.extend_from_slice(&head);
    out.extend_from_slice(body);
    out
}

/// 32-byte windows of `data` worth looking for: those with at least 12
/// different bytes (runs of zeros, unit matrices and the like are any
/// file's), by a polynomial hash, with where each starts.
fn windows(data: &[u8]) -> std::collections::HashMap<u64, usize> {
    const W: usize = 32;
    let mut out = std::collections::HashMap::new();
    for (at, w) in data.windows(W).enumerate() {
        let mut seen = [false; 256];
        w.iter().for_each(|&b| seen[b as usize] = true);
        if seen.iter().filter(|&&x| x).count() >= 12 {
            out.entry(hash32(w)).or_insert(at);
        }
    }
    out
}

fn hash32(w: &[u8]) -> u64 {
    w.iter().fold(0u64, |h, &b| h.wrapping_mul(0x100_0000_01b3).wrapping_add(u64::from(b) + 1))
}

/// Where `blob` holds one of `state`'s windows: (offset in the state,
/// offset in the blob), each window once. A rolling hash over the blob.
fn found_in(state: &[u8], wanted: &std::collections::HashMap<u64, usize>, blob: &[u8]) -> Vec<(usize, usize)> {
    const W: usize = 32;
    const B: u64 = 0x100_0000_01b3;
    if blob.len() < W {
        return Vec::new();
    }
    let top = (0..W - 1).fold(1u64, |p, _| p.wrapping_mul(B));
    let mut h = hash32(&blob[..W]);
    let mut out = Vec::new();
    for at in 0..=blob.len() - W {
        if at > 0 {
            let gone = u64::from(blob[at - 1]) + 1;
            h = h.wrapping_sub(gone.wrapping_mul(top)).wrapping_mul(B).wrapping_add(u64::from(blob[at + W - 1]) + 1);
        }
        if let Some(&s) = wanted.get(&h)
            && state[s..s + W] == blob[at..at + W]
        {
            out.push((s, at));
        }
    }
    out
}

/// No disc data is written into a state: the bodies of six moments (the
/// town, a dungeon with its sound, the desktop, the title, OPENING playing
/// and event 11's stream playing, both with their sound) hold no 32-byte
/// run (of 12 or more different bytes) of any disc file under 300 MiB, of
/// any DATA.BIN member inflated, or of the port's data (the image's data
/// folder, the tables). Runs found in what the game keeps by value
/// ([`Mode::by_value`]: the save, begun as copies of `charTbl`'s rows, and
/// the message window's lines) are its own state.
#[test]
fn a_state_holds_no_disc_bytes() {
    let Some((iso, archive)) = disc() else { return };
    let still = |_| Raw::default();
    let moments: [(&str, Make, u64, bool); 6] = [
        ("town", &|iso, archive| mode(iso, archive, "world", false), 200, false),
        ("dungeon", &|iso, archive| story(iso.to_path_buf(), archive.clone(), 4), 300, true),
        ("desktop", &|iso, archive| story(iso.to_path_buf(), archive.clone(), 10), 900, false),
        ("title", &|iso, archive| mode(iso, archive, "game", false), 200, false),
        ("movie", &at_opening, 400, true),
        ("cutscene", &|iso, archive| story(iso.to_path_buf(), archive.clone(), 11), 300, true),
    ];
    let mut states = Vec::new();
    for (name, make, n, sound) in moments {
        let audio = sound.then(|| Audio::headless(&iso).unwrap());
        let mut run = Run::new(make(&iso, &archive), audio);
        let player: &dyn Fn(u64) -> Raw = if matches!(name, "movie" | "cutscene") { &still } else { &walker };
        let _ = run.play(0, n, player);
        let body = piney_data::keyed::write(&run.snapshot(), Volume::Inf).unwrap();
        // Where in the body the kept values are written: a window half or
        // more inside one is theirs.
        let kept: Vec<std::ops::Range<usize>> = run
            .mode
            .by_value()
            .iter()
            .filter(|k| k.len() >= 16)
            .flat_map(|k| {
                body.windows(k.len())
                    .enumerate()
                    .filter(|(_, w)| w == k)
                    .map(|(at, _)| at..at + k.len())
                    .collect::<Vec<_>>()
            })
            .collect();
        let wanted = windows(&body);
        states.push((name, body, wanted, kept, Vec::new()));
    }
    let mut disc = crate::open_disc(&iso).unwrap();
    let mut files = 0;
    let mut scanned = 0usize;
    let mut scan = |file: &str, data: &[u8]| {
        files += 1;
        scanned += data.len();
        for (_, body, wanted, kept, hits) in &mut states {
            let own = |s: usize| kept.iter().any(|k| k.end.min(s + 32).saturating_sub(k.start.max(s)) >= 16);
            let found = found_in(body, wanted, data).into_iter().filter(|&(s, _)| !own(s));
            hits.extend(found.map(|(s, at)| (file.to_string(), s, at)));
        }
    };
    let entries = disc.list().unwrap();
    for e in entries.iter().filter(|e| !e.dir && e.size < 300 << 20 && !e.path.ends_with("DATA.BIN")) {
        scan(&e.path, &disc.read(e).unwrap());
    }
    for m in archive.members() {
        scan(&m.name, &archive.inflate(m).unwrap());
    }
    let mut port = vec![piney_data::store::work_tables(Volume::Inf)];
    port.extend(disc.data_dir().map(std::path::Path::to_path_buf));
    while let Some(dir) = port.pop() {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            match e.file_type().map(|t| t.is_dir()) {
                Ok(true) => port.push(e.path()),
                _ => scan(&e.path().display().to_string(), &std::fs::read(e.path()).unwrap()),
            }
        }
    }
    eprintln!("{files} files scanned ({} MiB)", scanned >> 20);
    for (name, body, _, _, hits) in &mut states {
        hits.sort_by_key(|h| h.1);
        hits.dedup_by_key(|h| h.1);
        for (file, s, at) in hits.iter().take(20) {
            eprintln!("{name}: body +0x{s:x} is {file} +0x{at:x}: {:02x?}", &body[*s..*s + 32]);
        }
        eprintln!("{name}: a body of {} KiB: {} windows of disc bytes", body.len() / 1024, hits.len());
    }
    for (name, _, _, _, hits) in &states {
        assert!(hits.is_empty(), "{name}: {} windows of disc bytes in the state", hits.len());
    }
}

/// A boss effect's `ForceGenerator` held its eight fields itself before
/// worklog 697 put them in a struct; the states saved then must still read.
#[test]
fn a_force_generator_reads_from_an_older_state() {
    use piney_effect::boss::{ForceGen, Make};
    let g = ForceGen { p: [1, 2, 3, 4], rot: [5, 6, 7, 8], speed: 9, r0: 10, r1: 11, num: -12, life: 300, clt: 13 };
    let fields = (g.p, g.rot, g.speed, g.r0, g.r1, g.num, g.life, g.clt);
    let old = postcard::to_allocvec(&(2u32, fields)).unwrap();
    assert_eq!(postcard::to_allocvec(&Make::ForceGenerator(g)).unwrap(), old);
    assert_eq!(postcard::from_bytes::<Make>(&old).unwrap(), Make::ForceGenerator(g));
}

/// A state has its values and not their names, so a field left out where it
/// says nothing would shift all that comes after it (worklog 866).
#[test]
fn a_state_leaves_no_field_out() {
    use piney_fieldui::spr::{Obj, Spr};
    let mut sprite = Spr::new(Volume::Inf, Obj::MenuWindow, 1);
    sprite.make_packet(1);
    let kept = (sprite.queue, piney_rules::Point::on(3, 4), true);
    let bytes = postcard::to_allocvec(&kept).unwrap();
    assert_eq!(postcard::from_bytes::<(Vec<_>, _, _)>(&bytes), Ok(kept));
}
