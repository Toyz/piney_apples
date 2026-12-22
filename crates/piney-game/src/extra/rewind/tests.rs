use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use piney_controls::PadButton;
use piney_data::archive::Archive;
use piney_data::volume::Volume;
use zstd::zstd_safe::{CCtx, CParameter, DCtx, DParameter};

use super::*;
use crate::extra::states::tests::{self as st, Change, Run, Told};
use crate::sound::Audio;

/// The rewind as the window has it by default: on, 256 MiB, a minute.
pub(crate) fn defaults() -> Config {
    Config::of(&Settings::default())
}

/// What a state of the ring is read against: the check image's game.
fn against(iso: &Path, archive: &Arc<Archive>) -> Against {
    Against { archive: archive.clone(), volume: Volume::Inf, disc: Some(iso.to_path_buf()), card: None }
}

/// A frame as the window plays it with the rewind on: the frame
/// ([`Run::frame`]: its events through `handle()` to the sound), then a
/// state kept after every [`EVERY`]th.
pub(crate) fn frame(run: &mut Run, ring: &mut Ring, config: &Config, raw: &Raw) -> Told {
    let told = run.frame(raw);
    if config.on && run.frame_no.is_multiple_of(EVERY) {
        let rate = run.mode.frame_rate().max(1);
        let picture = run.picture.take();
        let mut live = run.live();
        let view = live.view(picture.as_ref()).expect("the game");
        ring.take(&view, Volume::Inf, rate, config).unwrap();
        run.picture = picture;
    }
    told
}

/// `n` frames from frame `from` by [`frame`], the pads `player`'s.
fn play(
    run: &mut Run,
    ring: &mut Ring,
    config: &Config,
    (from, n): (u64, u64),
    player: &dyn Fn(u64) -> Raw,
) -> Vec<Told> {
    (from..from + n).map(|f| frame(run, ring, config, &player(f))).collect()
}

/// The rewind held as the window holds it, the game's sound held still and
/// silent, from the frame played last until it shows the state kept after
/// frame `to`, each picture it shows read: the state, the sound's hold to
/// let go once it is put back, and the frames held.
fn hold_to(
    run: &mut Run,
    ring: &mut Ring,
    to: u64,
    against: &dyn Fn() -> Against,
) -> (Back, Option<crate::sound::Hold>, u32) {
    let rate = run.mode.frame_rate().max(1);
    let mut h = Holding::new(run.audio.as_ref().map(Audio::hold));
    let mut held = 0;
    while h.back.as_ref().is_none_or(|b| b.frame > to) {
        held += 1;
        assert!(held < 100_000, "the rewind never reached frame {to}");
        if h.step(ring, run.frame_no, rate).unwrap() {
            ring.picture(h.back.as_ref().unwrap(), against()).unwrap();
        }
        if let Some(a) = &run.audio {
            let mut buf = vec![0i16; 1600 * rate as usize];
            a.render(&mut buf);
            assert!(buf.iter().all(|&x| x == 0), "sound heard while the rewind is held");
        }
    }
    let (back, sound) = h.finish();
    let back = back.unwrap();
    assert_eq!(back.frame, to, "the rewind went past frame {to}");
    (back, sound, held)
}

/// A moment to rewind: its pads frame by frame, the frames on to the state
/// and past it, and the change that must show.
#[derive(Clone, Copy)]
pub(crate) struct Moment<'a> {
    pub name: &'a str,
    pub player: Player<'a>,
    pub frames: (u64, u64),
    pub change: Change,
}

/// A moment's rewind, from a run played to it with the rewind on: about
/// `n` frames on (to a frame a state is kept after, F), the state there
/// kept aside as a save state keeps it, and `m` frames on. Then the rewind
/// held back to F and let go, and the same `m` frames again: they must be
/// the frames, events, save and sound that followed F the first time, and
/// those of the kept state loaded. The state let go on, with `change` made
/// to it, must part from them where `change` shows. Returns F.
pub(crate) fn rewound(
    run: &mut Run,
    ring: &mut Ring,
    config: &Config,
    (iso, archive): (&Path, &Arc<Archive>),
    moment: Moment,
) -> u64 {
    let Moment { name, player, frames: (n, m), change: (perturb, seen) } = moment;
    let against = || against(iso, archive);
    let to = (run.frame_no + n).next_multiple_of(EVERY);
    let _ = play(run, ring, config, (run.frame_no, to - run.frame_no), player);
    let kept = run.snapshot();
    let first = play(run, ring, config, (to, m), player);
    let distinct = first.iter().map(|p| p.0).collect::<std::collections::HashSet<_>>().len();
    assert!(distinct > (m as usize) / 4, "{name}: only {distinct} distinct frames in {m}: {}", run.mode.title());
    let heard = first.iter().filter(|p| p.2).count();
    let (states, bytes, pooled, a_minute) = (ring.len(), ring.bytes(), ring.pooled(), a_minute(ring));
    let t = Instant::now();
    let (back, sound, held) = hold_to(run, ring, to, &against);
    let holding = t.elapsed();
    assert_eq!(ring.picture(&back, against()).unwrap(), kept.picture, "{name}: the picture shown is not frame {to}'s");
    let t = Instant::now();
    let s = ring.land(back, against()).unwrap();
    let landing = t.elapsed();
    assert_eq!(s.frame_no, to);
    run.restore(s);
    drop(sound);
    let after = play(run, ring, config, (to, m), player);
    let parted = first.iter().zip(&after).position(|(a, b)| a != b);
    assert_eq!(parted, None, "{name}: after the rewind the game parted at frame {:?}", parted.map(|p| to + p as u64));
    // The state kept aside, loaded: what the rewind must equal.
    let off = Config { on: false, ..*config };
    let mut none = Ring::default();
    run.restore(kept);
    let loaded = play(run, &mut none, &off, (to, m), player);
    let parted = after.iter().zip(&loaded).position(|(a, b)| a != b);
    assert_eq!(
        parted,
        None,
        "{name}: the rewound game and the loaded one parted at frame {:?}",
        parted.map(|p| to + p as u64)
    );
    let mut changed = ring.land_at(to, against()).unwrap();
    perturb(&mut changed);
    run.restore(changed);
    let other = play(run, &mut none, &off, (to, m), player);
    assert_ne!(seen.of(&loaded), seen.of(&other), "{name}: a changed state played the same {seen:?}");
    eprintln!(
        "{name}: rewound from frame {} to {to} ({held} frames held, {:.1} ms; let go in {:.1} ms): {m} frames the same, {distinct} distinct, {heard} heard; {states} states, {:.1} MiB, {pooled} disc values; {a_minute:.1} MiB a minute",
        to + m,
        holding.as_secs_f64() * 1e3,
        landing.as_secs_f64() * 1e3,
        bytes as f64 / f64::from(1 << 20)
    );
    to
}

/// What a minute of play costs the ring as it keeps going: the older
/// states' differences over the time they span, the newest (whole) left out.
pub(crate) fn a_minute(ring: &Ring) -> f64 {
    let (Some(first), Some(last)) = (ring.kept.front(), ring.kept.back()) else { return 0.0 };
    let differences = (ring.held - ring.head.len()) as f64;
    differences / (last.vblanks - first.vblanks).max(1) as f64 * VBLANK_HZ * 60.0 / f64::from(1 << 20)
}

/// A moment's pads, frame by frame.
type Player<'a> = &'a dyn Fn(u64) -> Raw;

/// A moment: the run `make` makes, with its sound, the rewind on from its
/// first frame, [`rewound`] about `n` frames in.
fn moment(name: &str, make: st::Make, player: &dyn Fn(u64) -> Raw, frames: (u64, u64), change: Change) {
    let Some((iso, archive)) = st::disc() else { return };
    let audio = Audio::headless(&iso).unwrap();
    let mut run = Run::new(make(&iso, &archive), Some(audio));
    let mut ring = Ring::default();
    rewound(&mut run, &mut ring, &defaults(), (&iso, &archive), Moment { name, player, frames, change });
}

#[test]
fn a_town_rewinds() {
    moment("town", &|iso, a| st::mode(iso, a, "world", false), &st::walker, (200, 300), st::RAND);
}

#[test]
fn a_field_rewinds() {
    moment("field", &|iso, a| st::mode(iso, a, "field:14", false), &st::walker, (300, 300), st::KITE);
}

#[test]
fn a_dungeon_rewinds() {
    moment("dungeon", &|iso, a| st::story(iso.to_path_buf(), a.clone(), 4), &st::walker, (300, 300), st::KITE);
}

/// Event 3's script playing in the field (its lessons).
#[test]
fn an_event_rewinds() {
    moment("event", &|iso, a| st::story(iso.to_path_buf(), a.clone(), 3), &st::walker, (300, 300), st::KITE);
}

/// The desktop with event 10's mail.
#[test]
fn a_desktop_rewinds() {
    moment("desktop", &|iso, a| st::story(iso.to_path_buf(), a.clone(), 10), &st::menus, (900, 300), st::COUNT);
}

/// Event 11's stream in Mac Anu, its Pcm blocks queued for the sound: the
/// sound a stereo sample on parts it.
#[test]
fn a_cutscene_rewinds() {
    let still = |_| Raw::default();
    moment("cutscene", &|iso, a| st::story(iso.to_path_buf(), a.clone(), 11), &still, (300, 300), st::STREAMED);
}

/// OPENING playing with its sound: each state's picture is the movie's,
/// so the ring keeps the most here; a frame more or less on the picture
/// parts the frames.
#[test]
fn a_movie_rewinds() {
    let still = |_| Raw::default();
    moment("movie", &st::at_opening, &still, (400, 300), st::MOVIE);
}

/// Taking the rewind's states changes nothing: 900 frames from power-on in
/// the field with event 3 and its sound, and in Mac Anu, are the same
/// frames, events, save and samples with the rewind on as with it off.
#[test]
fn keeping_states_changes_nothing() {
    let Some((iso, archive)) = st::disc() else { return };
    let moments: [(&str, st::Make); 2] = [
        ("event", &|iso, a| st::story(iso.to_path_buf(), a.clone(), 3)),
        ("town", &|iso, a| st::mode(iso, a, "world", false)),
    ];
    for (name, make) in moments {
        let told = |config: Config| {
            let mut run = Run::new(make(&iso, &archive), Some(Audio::headless(&iso).unwrap()));
            let mut ring = Ring::default();
            let told = play(&mut run, &mut ring, &config, (0, 900), &st::walker);
            (told, ring.len())
        };
        let (on, kept) = told(defaults());
        let (off, none) = told(Config { on: false, ..defaults() });
        assert_eq!((kept, none), (225, 0), "{name}: a state every {EVERY} frames with it on, none off");
        let parted = on.iter().zip(&off).position(|(a, b)| a != b);
        assert_eq!(parted, None, "{name}: the rewind's states changed frame {parted:?}");
        let heard = on.iter().filter(|p| p.2).count();
        assert!(heard > 300, "{name}: only {heard} frames heard");
        eprintln!("{name}: 900 frames the same with the rewind on and off ({kept} states kept, {heard} frames heard)");
    }
}

/// The ring stays inside its budget and its reach over a long run: three
/// minutes walking event 4's dungeon with its sound, 16 MiB and 30 s; the
/// oldest state it still keeps, read back through every difference, is
/// the state taken then (it plays on as the run did).
#[test]
fn the_ring_keeps_to_its_budget() {
    let Some((iso, archive)) = st::disc() else { return };
    let config = Config { budget: 16 << 20, seconds: 30, ..defaults() };
    let mut run = Run::new(st::story(iso.clone(), archive.clone(), 4), Some(Audio::headless(&iso).unwrap()));
    let mut ring = Ring::default();
    let (mut most, mut pooled, mut longest) = (0, 0, 0);
    let mut told = Vec::new();
    for f in 0..10_800u64 {
        told.push(frame(&mut run, &mut ring, &config, &st::walker(f)));
        if run.frame_no.is_multiple_of(EVERY) {
            assert!(ring.bytes() <= config.budget, "frame {f}: {} bytes kept", ring.bytes());
            let (first, last) = ring.span().unwrap();
            let vblanks = (last - first) * u64::from(run.mode.frame_rate().max(1));
            assert!(vblanks <= config.reach(), "frame {f}: frames {first} to {last} kept");
            most = most.max(ring.bytes());
            pooled = pooled.max(ring.pooled());
            longest = longest.max(last - first);
        }
    }
    assert!(most > (12 << 20), "the budget never bound: at most {most} bytes");
    let (first, last) = ring.span().unwrap();
    eprintln!(
        "budget: 10800 frames, at most {:.1} MiB of 16 kept (at the end {} states, {:.1} MiB, frames {first} to {last}; the longest {longest} frames), at most {pooled} disc values",
        most as f64 / f64::from(1 << 20),
        ring.len(),
        ring.bytes() as f64 / f64::from(1 << 20),
    );
    let s = ring.land_at(first, against(&iso, &archive)).unwrap();
    assert_eq!(s.frame_no, first);
    run.restore(s);
    let off = Config { on: false, ..config };
    let again = play(&mut run, &mut Ring::default(), &off, (first, 600), &st::walker);
    let parted = again.iter().zip(&told[first as usize..]).position(|(a, b)| a != b);
    assert_eq!(
        parted,
        None,
        "the oldest state kept parted from the run at frame {:?}",
        parted.map(|p| first + p as u64)
    );
}

/// What the ring costs the process: ten minutes of event 4's dungeon, or
/// of the town (`PINEY_REWIND_SCENE=town`), with its sound, the rewind on
/// (256 MiB, a minute) and off: `cargo test -p piney-game ring_memory --
/// --ignored --nocapture`. The battle's is `battle_ring_memory`.
#[test]
#[ignore]
fn ring_memory() {
    let Some((iso, archive)) = st::disc() else { return };
    let town = std::env::var("PINEY_REWIND_SCENE").is_ok_and(|s| s == "town");
    let start = || {
        let mode =
            if town { st::mode(&iso, &archive, "world", false) } else { st::story(iso.clone(), archive.clone(), 4) };
        Run::new(mode, Some(Audio::headless(&iso).unwrap()))
    };
    memory(if town { "town" } else { "dungeon" }, &start, &st::walker);
}

/// [`ring_memory`] from where `start`'s run stands, the pads `player`'s:
/// 36,000 frames, the rewind on and off (`PINEY_REWIND_ON=1|0` one only,
/// as a process of its own measures it), the resident memory each grew by.
pub(crate) fn memory(name: &str, start: &dyn Fn() -> Run, player: Player) {
    let only = std::env::var("PINEY_REWIND_ON").ok().map(|v| v == "1");
    for on in [false, true].into_iter().filter(|&on| only.is_none_or(|o| o == on)) {
        let config = Config { on, ..defaults() };
        let mut run = start();
        let mut ring = Ring::default();
        let before = resident();
        let t = Instant::now();
        let from = run.frame_no;
        for f in (from..from + 36_000).step_by(6000) {
            let _ = play(&mut run, &mut ring, &config, (f, 6000), player);
            let grew = resident().zip(before).map(|(a, b)| a.saturating_sub(b) >> 20);
            eprintln!(
                "  {name} frame {}: resident grew {grew:?} MiB, {:.1} MiB kept, {} disc values",
                f + 6000 - from,
                ring.bytes() as f64 / f64::from(1 << 20),
                ring.pooled()
            );
        }
        let grew = resident().zip(before).map(|(a, b)| a.saturating_sub(b) >> 20);
        eprintln!(
            "{name}, rewind {}: 36000 frames in {:.0} s, {} states, {:.1} MiB kept, {} disc values; resident grew {grew:?} MiB",
            if on { "on" } else { "off" },
            t.elapsed().as_secs_f64(),
            ring.len(),
            ring.bytes() as f64 / f64::from(1 << 20),
            ring.pooled()
        );
    }
}

/// Pages resident, in bytes (Linux; None elsewhere).
fn resident() -> Option<u64> {
    let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
    Some(statm.split_whitespace().nth(1)?.parse::<u64>().ok()? * 4096)
}

/// The controls: the key alone, or the button with the hold button (L3
/// and L2 by default), never either half alone; rebound, the buttons
/// chosen; with no hold button the button alone, taken from the game's
/// pad; nothing while off, and then the game keeps the button.
#[test]
fn the_controls_are_the_ports() {
    let c = defaults();
    assert_eq!((c.key, c.button), (Keycap::parse("r").flatten(), Some(PadButton::L2)));
    let raw = |b: Buttons| Raw { buttons: b, ..Raw::default() };
    let l3 = Some(PadButton::L3);
    assert!(c.held(true, &raw(Buttons::NONE), l3));
    assert!(c.held(false, &raw(Buttons::L3 | Buttons::L2 | Buttons::CROSS), l3));
    assert!(!c.held(false, &raw(Buttons::L2), l3), "L2 alone is the game's");
    assert!(!c.held(false, &raw(Buttons::L3), l3), "the hold button alone");
    assert_eq!(c.taken(l3), Buttons::NONE, "with a hold button, the hold lets the pad go");
    // Rebound: Select, held with R1 as the hold button.
    let select = Config { button: Some(PadButton::Select), ..c };
    let r1 = Some(PadButton::R1);
    assert!(select.held(false, &raw(Buttons::R1 | Buttons::SELECT), r1));
    assert!(!select.held(false, &raw(Buttons::L3 | Buttons::L2), r1), "the old buttons do nothing");
    assert!(!select.held(false, &raw(Buttons::SELECT), r1));
    // No hold button: the button alone, which the game no longer gets.
    assert!(c.held(false, &raw(Buttons::L2), None));
    assert_eq!(c.taken(None), Buttons::L2);
    let unset = Config { button: None, ..c };
    assert!(!unset.held(false, &raw(Buttons::L3 | Buttons::L2), l3) && unset.taken(None) == Buttons::NONE);
    let off = Config { on: false, ..c };
    assert!(!off.held(true, &raw(Buttons::L3 | Buttons::L2), l3));
    assert_eq!(off.taken(None), Buttons::NONE, "off, the game keeps it");
    // The speed: twice, four times after three seconds held, eight after six.
    assert_eq!([0, 179, 180, 359, 360, 5000].map(|h| speed(h, 1)), [2, 2, 4, 4, 8, 8]);
    assert_eq!(speed(90, 2), 4, "three seconds of a 30-a-second scene");
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

/// The mean and the largest of `v`.
fn spread(v: &[f64]) -> (f64, f64) {
    (v.iter().sum::<f64>() / v.len().max(1) as f64, v.iter().copied().fold(0.0, f64::max))
}

/// `data` compressed at `level`, against `base` as the window's start when
/// there is one: the bytes and the time.
fn squeeze(base: Option<&[u8]>, data: &[u8], level: i32) -> (Vec<u8>, f64) {
    squeeze_with(base, data, level, &[])
}

/// [`squeeze`] with more of zstd's parameters.
fn squeeze_with(base: Option<&[u8]>, data: &[u8], level: i32, more: &[CParameter]) -> (Vec<u8>, f64) {
    let t = Instant::now();
    let mut c = CCtx::create();
    c.set_parameter(CParameter::CompressionLevel(level)).unwrap();
    c.set_parameter(CParameter::WindowLog(25)).unwrap();
    for &p in more {
        c.set_parameter(p).unwrap();
    }
    if let Some(b) = base {
        c.ref_prefix(b).unwrap();
    }
    let mut out = Vec::with_capacity(zstd::zstd_safe::compress_bound(data.len()));
    c.compress2(&mut out, data).unwrap();
    (out, ms(t))
}

/// [`squeeze`]'s bytes back: the time.
fn unsqueeze(base: Option<&[u8]>, z: &[u8], len: usize) -> f64 {
    let t = Instant::now();
    let mut d = DCtx::create();
    d.set_parameter(DParameter::WindowLogMax(25)).unwrap();
    if let Some(b) = base {
        d.ref_prefix(b).unwrap();
    }
    let mut out = Vec::with_capacity(len);
    d.decompress(&mut out, z).unwrap();
    assert_eq!(out.len(), len);
    ms(t)
}

/// What a ring of states would cost, at the save states' moments: per
/// frame, a state taken (the copy) and written as a state file's body
/// (the keys); its picture alone; the body compressed whole, and against
/// the body `d` frames later (a ring that keeps the newest whole and each
/// older one as its difference from the next); those read back; a body
/// read into a state against the running game's archive (its disc data
/// built again). Printed, not asserted, one moment a process:
/// `PINEY_REWIND_MOMENT=N cargo test -p piney-game a_ring_costs --
/// --ignored --nocapture`.
#[test]
#[ignore]
fn a_ring_costs() {
    let Some((iso, archive)) = st::disc() else { return };
    let still = |_: u64| Raw::default();
    let moments: [(&str, st::Make, u64, bool, Player); 7] = [
        ("town", &|iso, a| st::mode(iso, a, "world", false), 200, false, &st::walker),
        ("field", &|iso, a| st::mode(iso, a, "field:14", false), 300, false, &st::walker),
        ("event 3 in the field", &|iso, a| st::story(iso.to_path_buf(), a.clone(), 3), 300, true, &st::walker),
        ("dungeon", &|iso, a| st::story(iso.to_path_buf(), a.clone(), 4), 300, true, &st::walker),
        ("desktop", &|iso, a| st::story(iso.to_path_buf(), a.clone(), 10), 900, true, &st::menus),
        ("movie", &st::at_opening, 400, true, &still),
        ("cutscene", &|iso, a| st::story(iso.to_path_buf(), a.clone(), 11), 300, true, &still),
    ];
    let only = std::env::var("PINEY_REWIND_MOMENT").ok().and_then(|n| n.parse::<usize>().ok());
    const K: usize = 240;
    for (k, (name, make, n, sound, player)) in moments.into_iter().enumerate() {
        if only.is_some_and(|o| o != k) {
            continue;
        }
        let audio = sound.then(|| Audio::headless(&iso).unwrap());
        let mut run = Run::new(make(&iso, &archive), audio);
        let _ = run.play(0, n, player);
        let (mut step, mut take, mut write, mut restore) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (mut bodies, mut pictures) = (Vec::with_capacity(K), Vec::with_capacity(K));
        let mut pool = piney_data::keyed::Pool::default();
        for f in n..n + K as u64 {
            let t = Instant::now();
            let _ = run.frame(&player(f));
            step.push(ms(t));
            let t = Instant::now();
            let s = run.snapshot();
            take.push(ms(t));
            let t = Instant::now();
            let mut body = Vec::new();
            piney_data::keyed::write_pooled(&s, Volume::Inf, &mut pool, f, &mut body).unwrap();
            write.push(ms(t));
            pictures.push(postcard::to_allocvec(&s.picture).unwrap());
            bodies.push(body);
            if f % 30 == 0 {
                let t = Instant::now();
                run.restore(s);
                restore.push(ms(t));
            }
        }
        let kib = |v: &[usize]| v.iter().sum::<usize>() as f64 / v.len().max(1) as f64 / 1024.0;
        let body = kib(&bodies.iter().map(Vec::len).collect::<Vec<_>>());
        let picture = kib(&pictures.iter().map(Vec::len).collect::<Vec<_>>());
        eprintln!("{name}: frame {n}, {}{}", run.mode.title(), if sound { ", with the sound" } else { "" });
        let (s, sm) = spread(&step);
        let (t, tm) = spread(&take);
        let (w, wm) = spread(&write);
        let (r, rm) = spread(&restore);
        eprintln!(
            "  a frame stepped {s:.2} ms (max {sm:.2}); a state taken {t:.2} ({tm:.2}), written {w:.2} ({wm:.2}), restored {r:.2} ({rm:.2})"
        );
        eprintln!("  a body {body:.0} KiB, its picture {picture:.0} KiB");
        for level in [1, 3] {
            let (mut size, mut c, mut d) = (Vec::new(), Vec::new(), Vec::new());
            for b in bodies.iter().step_by(20) {
                let (z, t) = squeeze(None, b, level);
                d.push(unsqueeze(None, &z, b.len()));
                size.push(z.len());
                c.push(t);
            }
            let p: Vec<usize> = pictures.iter().step_by(20).map(|p| squeeze(None, p, level).0.len()).collect();
            eprintln!(
                "  whole, level {level}: {:.0} KiB ({:.2} ms, read {:.2} ms); the picture alone {:.0} KiB",
                kib(&size),
                spread(&c).0,
                spread(&d).0,
                kib(&p)
            );
        }
        // What changes from one frame's body to the next, and other ways
        // of writing the difference.
        let (mut same_len, mut differ, mut chunks) = (0, Vec::new(), Vec::new());
        for at in 0..K - 1 {
            let (a, b) = (&bodies[at], &bodies[at + 1]);
            if a.len() == b.len() {
                same_len += 1;
                differ.push(a.iter().zip(b).filter(|(x, y)| x != y).count());
                chunks.push(a.chunks(4096).zip(b.chunks(4096)).filter(|(x, y)| x != y).count());
            }
        }
        eprintln!(
            "  next frame's body: the same length {same_len} of {}; {:.1} KiB of bytes differ, {:.1} of {} 4 KiB chunks",
            K - 1,
            differ.iter().sum::<usize>() as f64 / differ.len().max(1) as f64 / 1024.0,
            chunks.iter().sum::<usize>() as f64 / chunks.len().max(1) as f64,
            bodies[0].len().div_ceil(4096)
        );
        for d in [1usize, 4, 15] {
            let variants: [(&str, i32, Vec<CParameter>); 4] = [
                ("level 1, long matches", 1, vec![CParameter::EnableLongDistanceMatching(true)]),
                ("level 3, long matches", 3, vec![CParameter::EnableLongDistanceMatching(true)]),
                ("level 1, hash 2^20", 1, vec![CParameter::HashLog(20)]),
                ("level 1, hash 2^22 chain 2^22", 1, vec![CParameter::HashLog(22), CParameter::ChainLog(22)]),
            ];
            for (what, level, more) in &variants {
                let (mut size, mut c, mut r) = (Vec::new(), Vec::new(), Vec::new());
                for at in (0..K - d).step_by(7) {
                    let (old, new) = (&bodies[at], &bodies[at + d]);
                    let (z, t) = squeeze_with(Some(new), old, *level, more);
                    r.push(unsqueeze(Some(new), &z, old.len()));
                    size.push(z.len());
                    c.push(t);
                }
                let (cm, cx) = spread(&c);
                eprintln!(
                    "  every {d:>2} frames, {what}: {:.1} KiB ({cm:.2} ms, max {cx:.2}; read {:.2} ms)",
                    kib(&size),
                    spread(&r).0
                );
            }
            let (mut size, mut c) = (Vec::new(), Vec::new());
            for at in (0..K - d).step_by(7) {
                let (old, new) = (&bodies[at], &bodies[at + d]);
                if old.len() != new.len() {
                    continue;
                }
                let t = Instant::now();
                let x: Vec<u8> = old.iter().zip(new).map(|(a, b)| a ^ b).collect();
                let (z, _) = squeeze(None, &x, 1);
                c.push(ms(t));
                size.push(z.len());
            }
            eprintln!(
                "  every {d:>2} frames, xor then level 1 ({} of the same length): {:.1} KiB ({:.2} ms)",
                size.len(),
                kib(&size),
                spread(&c).0
            );
        }
        for d in [1usize, 2, 4, 8, 15, 30, 60] {
            for level in [1, 3] {
                let (mut size, mut c, mut r) = (Vec::new(), Vec::new(), Vec::new());
                for at in (0..K - d).step_by(7) {
                    let (old, new) = (&bodies[at], &bodies[at + d]);
                    let (z, t) = squeeze(Some(new), old, level);
                    r.push(unsqueeze(Some(new), &z, old.len()));
                    size.push(z.len());
                    c.push(t);
                }
                let pd: Vec<usize> = (0..K - d)
                    .step_by(7)
                    .map(|at| squeeze(Some(&pictures[at + d]), &pictures[at], level).0.len())
                    .collect();
                let (cm, cx) = spread(&c);
                eprintln!(
                    "  every {d:>2} frames, level {level}: a state {:.1} KiB against the next ({cm:.2} ms, max {cx:.2}; read {:.2} ms); its picture {:.1} KiB",
                    kib(&size),
                    spread(&r).0,
                    kib(&pd)
                );
            }
        }
        let against = || piney_data::keyed::Against {
            archive: archive.clone(),
            volume: Volume::Inf,
            disc: Some(iso.clone()),
            card: None,
        };
        let plain = piney_data::keyed::write(&run.snapshot(), Volume::Inf).unwrap();
        let t = Instant::now();
        let back: crate::extra::states::Snapshot = piney_data::keyed::read(&plain, against()).unwrap();
        let built = ms(t);
        drop(back);
        let mut read = Vec::new();
        for b in bodies.iter().rev().step_by(40) {
            let t = Instant::now();
            let back: crate::extra::states::Snapshot = piney_data::keyed::read_pooled(b, against(), &mut pool).unwrap();
            read.push(ms(t));
            drop(back);
        }
        let (r, rm) = spread(&read);
        eprintln!(
            "  a body read into a state: its disc data built again {built:.1} ms; from the pool ({} values) {r:.2} ms (max {rm:.2})",
            pool.len()
        );
    }
}

/// The mark at a window's size: a band with the box at its right, its text
/// in the console's font, nothing at its left.
#[test]
fn the_mark_is_drawn() {
    let Some((iso, archive)) = st::disc() else { return };
    let fonts = crate::console_fonts(&iso, &archive).expect("the console's font");
    for (w, h) in [(960, 720), (1920, 1440)] {
        let o = mark(&fonts, w, h, 2).expect("a mark");
        assert_eq!(o.width, w);
        let lit: Vec<u32> =
            (0..w).filter(|&x| (0..o.height).any(|y| o.rgba[((y * w + x) * 4 + 3) as usize] > 0)).collect();
        let (first, last) = (lit[0], lit[lit.len() - 1]);
        assert!(first > w * 3 / 4 && last < w && last > w - 40, "{w}x{h}: the box spans {first} to {last}");
    }
}
