use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::Arc;

use piney_audio::Audio;
use piney_data::archive::Archive;
use piney_data::volume::Volume;
use piney_input::{Buttons, Raw};

use super::*;
use crate::mode::Event;

/// Infection's check image and its archive, or None (the test skips).
fn disc() -> Option<(PathBuf, Arc<Archive>)> {
    let iso = crate::check_image("infection");
    if !iso.exists() || !piney_data::store::has_tables(Volume::Inf) {
        eprintln!("infection.iso or its tables not present; skipped");
        return None;
    }
    let data = crate::open_disc(&iso).ok()?.read_path("DATA/DATA.BIN").ok()?;
    Some((iso, Arc::new(Archive::new(data).ok()?)))
}

/// A mode as `--mode NAME` makes it, the event scripts running or not.
fn mode(iso: &std::path::Path, archive: &Arc<Archive>, name: &str, scripts: bool) -> Box<dyn Mode> {
    let o = crate::Options {
        iso: iso.to_path_buf(),
        mail: Vec::new(),
        news: Vec::new(),
        scripts,
        card: None,
        name_entry: false,
        logos_played: 0,
        settings: None,
    };
    crate::make_mode(name, &mut piney_gs::Assets::new(archive.clone()), &o).unwrap()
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
fn print(mode: &mut dyn Mode, frame: &Frame, events: &[Event]) -> u64 {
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
    mode: Box<dyn Mode>,
    pad: Pad,
    actuator: Actuator,
    frame_no: u64,
    offset: (i32, i32),
    audio: Option<Audio>,
    picture: Option<Frame>,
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
    fn frame(&mut self, raw: &Raw) -> (u64, u64, bool) {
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

    fn live(&mut self) -> Live<'_> {
        Live {
            mode: self.mode.as_mut(),
            pad: &mut self.pad,
            actuator: &mut self.actuator,
            frame_no: &mut self.frame_no,
            display_offset: &mut self.offset,
            audio: self.audio.as_ref(),
        }
    }

    fn snapshot(&mut self) -> Snapshot {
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

    fn restore(&mut self, s: Snapshot) {
        self.picture = self.live().restore(s).unwrap();
    }

    /// `n` frames on from frame `from`, the pads `player`'s: each frame's
    /// print and sound.
    fn play(&mut self, from: u64, n: u64, player: &dyn Fn(u64) -> Raw) -> Vec<(u64, u64, bool)> {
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
fn menus(f: u64) -> Raw {
    let mut raw = Raw::default();
    if f % 23 == 3 {
        raw.buttons |= Buttons::DOWN;
    }
    if f % 41 == 7 {
        raw.buttons |= Buttons::CROSS;
    }
    raw
}

/// The moment's check: `n` frames from the start, a snapshot, `m` frames
/// on; the snapshot restored and the same `m` frames again, which must be
/// the same frames, the same events, the same save and the same sound.
/// Then the snapshot restored with `perturb` changing one part of it: the
/// frames must part, so the comparison sees what it compares.
pub(crate) fn round_trip(
    name: &str,
    run: &mut Run,
    player: &dyn Fn(u64) -> Raw,
    n: u64,
    m: u64,
    perturb: fn(&mut Snapshot),
) {
    let _ = run.play(0, n, player);
    let snap = run.snapshot();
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
    let mut changed = snap;
    perturb(&mut changed);
    run.restore(changed);
    let other = run.play(n, m, player);
    assert_ne!(
        first.iter().map(|p| p.0).collect::<Vec<_>>(),
        other.iter().map(|p| p.0).collect::<Vec<_>>(),
        "{name}: a changed state played the same frames"
    );
    eprintln!("{name}: {m} frames on the same after a restore ({distinct} distinct)");
}

/// The game's `rand()` one draw on.
pub(crate) fn rand(s: &mut Snapshot) {
    s.session.perturb_rand();
}

/// Kite a step east.
fn kite(s: &mut Snapshot) {
    s.session.perturb_kite();
}

/// A byte of the save changed.
fn save(s: &mut Snapshot) {
    s.session.perturb_save();
}

/// `ccSys.count` a frame on.
fn count(s: &mut Snapshot) {
    s.session.perturb_count();
}

/// A story start's session ([`crate::start::session`]): event `n`'s.
fn story(iso: PathBuf, archive: Arc<Archive>, n: i32) -> Box<dyn Mode> {
    Box::new(crate::start::session(iso, archive, None, n).unwrap())
}

#[test]
fn a_town_restores() {
    let Some((iso, archive)) = disc() else { return };
    let mut run = Run::new(mode(&iso, &archive, "world", false), None);
    round_trip("town", &mut run, &walker, 200, 300, rand);
}

#[test]
fn a_field_restores() {
    let Some((iso, archive)) = disc() else { return };
    let mut run = Run::new(mode(&iso, &archive, "field:14", false), None);
    round_trip("field", &mut run, &walker, 300, 300, kite);
}

#[test]
fn a_dungeon_restores() {
    let Some((iso, archive)) = disc() else { return };
    let mut run = Run::new(story(iso, archive, 4), None);
    round_trip("dungeon", &mut run, &walker, 300, 300, kite);
}

/// Event 3's script playing in the field (its lessons).
#[test]
fn an_event_restores() {
    let Some((iso, archive)) = disc() else { return };
    let mut run = Run::new(story(iso, archive, 3), None);
    round_trip("event", &mut run, &walker, 300, 300, kite);
}

/// The desktop with event 10's mail.
#[test]
fn a_desktop_restores() {
    let Some((iso, archive)) = disc() else { return };
    let mut run = Run::new(story(iso, archive, 10), None);
    round_trip("desktop", &mut run, &menus, 900, 300, count);
}

/// The title and its menu, after the logos.
#[test]
fn a_title_restores() {
    let Some((iso, archive)) = disc() else { return };
    let mut run = Run::new(mode(&iso, &archive, "game", false), None);
    round_trip("title", &mut run, &menus, 200, 300, save);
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
    let mut run = Run::new(story(iso, archive, 3), Some(audio));
    let still = walker;
    let _ = run.play(0, 600, &still);
    let snap = run.snapshot();
    let at = run.mode.title();
    let first = run.play(600, 300, &still);
    let heard = first.iter().filter(|p| p.2).count();
    assert!(heard > 200, "only {heard} frames heard after {at}");
    run.restore(snap.clone());
    let again = run.play(600, 300, &still);
    let parted = first.iter().zip(&again).position(|(a, b)| a != b);
    assert_eq!(parted, None, "the sound parted at frame {:?}", parted.map(|p| 600 + p));
    let mut changed = snap;
    let spu = &mut changed.audio.as_mut().unwrap().engine_mut().spu;
    spu.master.0 = spu.master.0.wrapping_sub(0x400);
    run.restore(changed);
    let other = run.play(600, 300, &still);
    assert_ne!(first.iter().map(|p| p.1).collect::<Vec<_>>(), other.iter().map(|p| p.1).collect::<Vec<_>>());
    eprintln!("sound: 300 frames from {at}, {heard} heard, the same samples after a restore");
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
        run.restore(snap.clone());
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

/// The controls as the window reads them: the button held makes R1 a
/// save, L1 a load, Left and Right the slot, on the press only, and the
/// game's pad let go meanwhile; without it R1 is the game's. The keys act
/// alone, and nothing fires for what was held when the run began.
#[test]
fn the_controls_are_the_ports() {
    let mut c = Controls::new(Config { save: None, load: None, previous: None, next: None, button: Buttons::L3 });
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
