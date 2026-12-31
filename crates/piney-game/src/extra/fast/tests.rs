use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use piney_controls::PadButton;
use piney_data::archive::Archive;
use piney_data::volume::Volume;
use piney_input::{Buttons, Pad};

use super::*;
use crate::extra::catch_up::CatchUp;
use crate::extra::padlog::{self, Record};
use crate::mode::Mode;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// At normal speed a redraw runs the frames the time owes, at most four,
/// as the window always has; fast, `n` times as many, at most `4n`.
#[test]
fn the_frames_a_redraw_runs() {
    let now = Instant::now();
    let mut p = Pace::default();
    // A 30 fps mode (2 blanks a frame) on a 60 Hz display: a frame every
    // other redraw.
    let ran: Vec<Due> = (0..4).map(|_| p.due(ms(17), 2.0, None, now)).collect();
    assert_eq!(ran, [Due::Ticks(0), Due::Ticks(1), Due::Ticks(0), Due::Ticks(1)]);
    for n in 2..=4 {
        let mut p = Pace::default();
        let ran: u32 = (0..60)
            .map(|_| match p.due(Duration::from_secs_f64(1.0 / 60.0), 1.0, Some(Speed::Times(n)), now) {
                Due::Ticks(k) => k,
                Due::Until(_) => panic!(),
            })
            .sum();
        // A second's 59.94 frames times n, give or take the one owed.
        assert!((ran as f64 - 59.94 * f64::from(n)).abs() <= 1.0 + f64::from(n), "{n}x ran {ran}");
        // A stall: capped, and only a frame's worth owed after it.
        assert_eq!(p.due(ms(1000), 1.0, Some(Speed::Times(n)), now), Due::Ticks(4 * n));
        assert!(p.vblanks <= 1.0);
    }
    let mut p = Pace::default();
    p.due(ms(25), 1.0, None, now);
    assert_eq!(p.due(ms(5), 1.0, Some(Speed::Max), now), Due::Until(now + MAX_BUDGET));
    assert_eq!(p.vblanks, 0.0, "Max owes nothing after it");
    assert!(Due::Until(now).another(0), "Max runs one frame at least");
    assert!(!Due::Until(now).another(1));
    assert!(Due::Ticks(2).another(1) && !Due::Ticks(2).another(2));
}

/// The redraws each frame of the game stays up in ten minutes: a frame
/// every `rate` blanks on a display of `hz`, each redraw up to `late` after
/// the refresh. Starts at `from` of a redraw into a frame.
fn stays(hz: f64, rate: f64, late: f64, from: f64) -> Vec<u32> {
    let now = Instant::now();
    let mut p = Pace { vblanks: from, ..Pace::default() };
    let (mut last, mut redraws, mut seed, mut out) = (0.0, 0, 1u32, Vec::new());
    for k in 1..=(hz * 600.0) as u32 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let at = f64::from(k) / hz + late * f64::from(seed >> 16) / 65536.0;
        redraws += 1;
        let Due::Ticks(n) = p.due(Duration::from_secs_f64(at - last), rate, None, now) else { unreachable!() };
        last = at;
        assert!(n <= 1, "{hz} Hz: {n} frames in a redraw at {at:.3} s");
        if n == 1 {
            out.push(std::mem::take(&mut redraws));
        }
    }
    out
}

/// A display whose refresh is near a multiple of the game's shows each
/// frame for the same number of redraws, however late each redraw is, but
/// for one frame when a whole redraw has been gained on the game. The game's
/// speed is its own on any display.
#[test]
fn a_frame_stays_up_as_long_as_the_last() {
    for (hz, rate, up) in [
        (60.0, 2.0, 2),
        (59.94, 2.0, 2),
        (90.0, 2.0, 3),
        (120.0, 2.0, 4),
        (119.88, 2.0, 4),
        (240.0, 2.0, 8),
        (60.0, 1.0, 1),
        (120.0, 1.0, 2),
    ] {
        for from in [0.0, 0.3, 0.7] {
            let stays = stays(hz, rate, 0.001, from);
            let frames = 600.0 * VBLANK_HZ / rate;
            assert!((stays.len() as f64 - frames).abs() <= 2.0, "{hz} Hz: {} frames of {frames}", stays.len());
            let gained = 600.0 * hz - frames * f64::from(up);
            let odd = stays[1..].iter().filter(|&&n| n != up).count();
            assert!(odd as f64 <= gained + 2.0, "{hz} Hz, {rate}: {odd} odd frames, {gained:.0} redraws gained");
        }
    }
    // Any other display: as even as its refresh allows.
    for hz in [75.0, 144.0, 165.0] {
        let stays = stays(hz, 2.0, 0.001, 0.0);
        let even = 2.0 * hz / VBLANK_HZ;
        assert!((stays.len() as f64 - 600.0 * VBLANK_HZ / 2.0).abs() <= 2.0, "{hz} Hz: {}", stays.len());
        assert!(stays[1..].iter().all(|&n| (f64::from(n) - even).abs() < 1.5), "{hz} Hz");
    }
}

/// From The World's frame every two blanks to the desktop's every one, and
/// back, the pace is the new one's within a few redraws.
#[test]
fn the_pace_follows_a_new_rate() {
    let now = Instant::now();
    let mut p = Pace::default();
    for (rate, redraws) in [(2.0, 200), (1.0, 200), (2.0, 200)] {
        let ran: Vec<u32> = (0..redraws)
            .map(|_| match p.due(Duration::from_secs_f64(1.0 / 60.0), rate, None, now) {
                Due::Ticks(n) => n,
                Due::Until(_) => panic!(),
            })
            .collect();
        // One in every redraw, or in every other one.
        let settled = &ran[6..150];
        let even = settled.iter().zip(&settled[1..]).all(|(&a, &b)| match rate {
            1.0 => (a, b) == (1, 1),
            _ => a + b == 1,
        });
        assert!(even, "{rate}: {settled:?}");
    }
}

/// Hold follows the control; Toggle switches on each press; the pad's
/// button never reaches the game, the other buttons do.
#[test]
fn hold_toggle_and_the_button_taken() {
    let config = Config { how: How::Hold, speed: Speed::Times(3), key: None, button: Some(PadButton::R3) };
    let mut f = FastForward::new(config);
    let mut raw = Raw { buttons: Buttons::R3 | Buttons::CROSS, ..Raw::default() };
    f.see(false, &mut raw);
    assert_eq!((f.speed(), raw.buttons), (Some(Speed::Times(3)), Buttons::CROSS));
    f.see(false, &mut Raw::default());
    assert_eq!(f.speed(), None);
    f.see(true, &mut Raw::default());
    assert_eq!(f.speed(), Some(Speed::Times(3)), "the key");
    let mut f = FastForward::new(Config { how: How::Toggle, speed: Speed::Max, ..config });
    let presses = [true, true, false, false, true, false, true];
    let on: Vec<bool> = presses
        .iter()
        .map(|&down| {
            f.see(down, &mut Raw::default());
            f.speed().is_some()
        })
        .collect();
    assert_eq!(on, [true, true, true, true, false, false, true]);
    // No button chosen: R3 is the game's.
    let mut f = FastForward::new(Config { button: None, ..config });
    let mut raw = Raw { buttons: Buttons::R3, ..Raw::default() };
    f.see(false, &mut raw);
    assert_eq!((f.speed(), raw.buttons), (None, Buttons::R3));
}

/// The settings' defaults: hold, 3x, Space, R3.
#[test]
fn the_defaults() {
    let c = Config::of(&Settings::default());
    assert_eq!(c.how, How::Hold);
    assert_eq!(c.speed, Speed::Times(3));
    assert_eq!(c.key, Keycap::parse("space").flatten());
    assert_eq!(c.button, Some(PadButton::R3));
    let c = Config::of(&Settings::read(
        "fast_forward_mode = 1\nfast_forward_speed = 0\nfast_forward_key = \"f\"\nfast_forward_button = 0\n",
    ));
    assert_eq!((c.how, c.speed, c.key, c.button), (How::Toggle, Speed::Max, Keycap::parse("f").flatten(), None));
    // The button as the file had it before buttons were named (L3's bit),
    // and by name: any of the pad's.
    assert_eq!(Config::of(&Settings::read("fast_forward_button = 512\n")).button, Some(PadButton::L3));
    assert_eq!(Config::of(&Settings::read("fast_forward_button = \"select\"\n")).button, Some(PadButton::Select));
    // Space given to Cross: fast-forward's default key gives way.
    assert_eq!(Config::of(&Settings::read("key_cross = \"space\"\n")).key, None);
}

/// Max's sound follows the measured pace, at most 8x, and is not heard.
#[test]
fn the_sound_at_each_speed() {
    use piney_sound::Pace as P;
    let mut f = FastForward::new(Config::of(&Settings::default()));
    assert_eq!(f.sound(None, 1.0, 1.0), P::Normal);
    assert_eq!(f.sound(Some(Speed::Times(4)), 4.0, 1.0), P::Fast { times: 4, heard: true });
    let mut last = P::Normal;
    for _ in 0..40 {
        last = f.sound(Some(Speed::Max), 5.0, 1.0);
    }
    assert_eq!(last, P::Fast { times: 5, heard: false });
    for _ in 0..40 {
        last = f.sound(Some(Speed::Max), 30.0, 1.0);
    }
    assert_eq!(last, P::Fast { times: 8, heard: false });
}

/// Infection's disc and its tables; None without them (CI).
fn disc() -> Option<(PathBuf, Arc<Archive>)> {
    let iso = crate::check_image("infection");
    if !iso.exists() || !piney_data::store::has_tables(Volume::Inf) {
        eprintln!("infection.iso or its tables not present; skipped");
        return None;
    }
    let data = crate::open_disc(&iso).ok()?.read_path("DATA/DATA.BIN").ok()?;
    Some((iso, Arc::new(Archive::new(data).ok()?)))
}

/// Event 3's start: Kite in story area 14's field, the pad his from frame
/// 153 on (event 11's town start plays its scene past 2000 frames).
fn field(iso: &Path, archive: &Arc<Archive>) -> Box<dyn Mode> {
    Box::new(crate::mode::start::session(iso.to_path_buf(), archive.clone(), None, 3).unwrap())
}

/// The player's pad for game frame `f`: walking, turning the camera,
/// a press now and then, and R3 (fast-forward's button) held at times.
fn player(f: u64) -> Raw {
    let mut raw = Raw::default();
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
    if f % 120 >= 60 {
        raw.buttons |= Buttons::R3;
    }
    raw
}

/// A hasher a `Debug` writes into.
struct Hashed<'a>(&'a mut DefaultHasher);

impl std::fmt::Write for Hashed<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.write(s.as_bytes());
        Ok(())
    }
}

/// The game after a frame: its title, the frame's draw list and events,
/// and the save.
fn print(mode: &mut dyn Mode, frame: &piney_render::Frame, events: &[crate::mode::Event]) -> u64 {
    use std::fmt::Write as _;
    let mut h = DefaultHasher::new();
    let _ = write!(Hashed(&mut h), "{} {frame:?} {events:?}", mode.title());
    if let Some(s) = mode.save_copy() {
        s.record().hash(&mut h);
    }
    h.finish()
}

/// A run as the window makes it: each redraw runs its frames, each frame
/// its pad through fast-forward's controls into the pad log and the game,
/// and draws what is seen ([`CatchUp`]); the picture then.
struct Run {
    mode: Box<dyn Mode>,
    pad: Pad,
    gs: Box<dyn piney_render::Renderer>,
    record: Record,
    fast: FastForward,
    frame_no: u64,
    /// Every frame's print.
    prints: Vec<u64>,
}

impl Run {
    fn new(iso: &Path, archive: &Arc<Archive>, fast: FastForward) -> Run {
        let gs = crate::render::headless(archive.clone()).unwrap();
        let record = Record::new(None);
        Run { mode: field(iso, archive), pad: Pad::default(), gs, record, fast, frame_no: 0, prints: Vec::new() }
    }

    /// One redraw of `ticks` frames, the pads from `pad`; the picture's
    /// hash.
    fn redraw(&mut self, ticks: u32, pad: &mut impl FnMut(u64) -> Raw) -> u64 {
        let mut undrawn = CatchUp::default();
        for _ in 0..ticks {
            let mut raw = pad(self.frame_no);
            self.fast.see(false, &mut raw);
            self.frame_no += 1;
            let n = self.frame_no;
            self.record.pad(&raw, || format!("{n} | {} |", crate::pad_bytes(&raw)));
            self.pad.read(&raw);
            let frame = self.mode.step(&self.pad);
            let events = self.mode.take_events();
            self.prints.push(print(self.mode.as_mut(), &frame, &events));
            let gs = &mut self.gs;
            undrawn.stepped(frame, self.mode.archive(), |f, overlay| {
                gs.set_overlay(overlay);
                gs.render(f);
            });
        }
        let gs = &mut self.gs;
        undrawn.draw(|f, overlay| {
            gs.set_overlay(overlay);
            gs.render(f);
        });
        let mut h = DefaultHasher::new();
        h.write(&self.gs.read_back());
        h.finish()
    }
}

/// Fast-forward changes only how many frames a redraw runs: at 2x, 3x and
/// 4x, and in Max's uneven runs, the game after K redraws is the game after
/// the same frames at one a redraw, frame for frame, and each picture shown
/// is the normal run's picture of that frame. The pad's R3, fast-forward's
/// button, reaches neither.
#[test]
fn fast_forward_is_the_same_game() {
    let Some((iso, archive)) = disc() else { return };
    const FRAMES: u32 = 360;
    let off = FastForward::new(Config { how: How::Hold, speed: Speed::Times(3), key: None, button: None });
    let mut normal = Run::new(&iso, &archive, off);
    let mut plain = |f| {
        let mut raw = player(f);
        raw.buttons = raw.buttons & !Buttons::R3;
        raw
    };
    let pictures: Vec<u64> = (0..FRAMES).map(|_| normal.redraw(1, &mut plain)).collect();
    // The field moves: the pictures and the game change as it goes.
    let distinct = |v: &[u64]| v.iter().collect::<std::collections::HashSet<_>>().len();
    assert!(distinct(&pictures) > FRAMES as usize / 2, "{} pictures", distinct(&pictures));
    assert!(distinct(&normal.prints) > FRAMES as usize / 2);
    // And the pad matters: with the pad let go the game goes otherwise.
    let mut idle = Run::new(&iso, &archive, FastForward::new(off.config));
    let idle_pictures: Vec<u64> = (0..FRAMES).map(|_| idle.redraw(1, &mut |_| Raw::default())).collect();
    let first = idle.prints.iter().zip(&normal.prints).position(|(a, b)| a != b);
    assert!(first.is_some() && idle_pictures != pictures, "the pad changed nothing");
    let runs: [(&str, Vec<u32>); 4] = [
        ("2x", vec![2; FRAMES as usize / 2]),
        ("3x", vec![3; FRAMES as usize / 3]),
        ("4x", vec![4; FRAMES as usize / 4]),
        ("max", uneven(FRAMES)),
    ];
    for (name, redraws) in runs {
        assert_eq!(redraws.iter().sum::<u32>(), FRAMES, "{name}");
        let held =
            FastForward::new(Config { how: How::Hold, speed: Speed::Times(3), key: None, button: Some(PadButton::R3) });
        let mut fast = Run::new(&iso, &archive, held);
        let mut shown = 0;
        for k in redraws {
            let picture = fast.redraw(k, &mut player);
            shown += k;
            assert_eq!(picture, pictures[shown as usize - 1], "{name}: the picture at frame {shown}");
        }
        let first = normal.prints.iter().zip(&fast.prints).position(|(a, b)| a != b);
        assert_eq!(first, None, "{name}: the game parted at frame {first:?}");
        assert_eq!(fast.prints.len(), normal.prints.len());
    }
}

/// Redraws of uneven lengths, as Max's time budget makes them, `total`
/// frames in all.
fn uneven(total: u32) -> Vec<u32> {
    let mut out = Vec::new();
    let mut n = 0;
    for &k in [1u32, 7, 3, 12, 1, 1, 9, 30, 2, 5].iter().cycle() {
        if n == total {
            break;
        }
        let k = k.min(total - n);
        out.push(k);
        n += k;
    }
    out
}

/// A run recorded while fast-forwarding (3x, Max's uneven runs) replays
/// from its pad log at one frame a redraw, fast-forward off, as the same
/// game frame for frame and the same last picture.
#[test]
fn a_fast_recording_replays_without_it() {
    let Some((iso, archive)) = disc() else { return };
    let dir = std::env::temp_dir().join(format!("piney-ff-padlog-{}", std::process::id()));
    for (name, redraws) in [("3x", vec![3u32; 120]), ("max", uneven(360))] {
        let held =
            FastForward::new(Config { how: How::Hold, speed: Speed::Times(3), key: None, button: Some(PadButton::R3) });
        let mut fast = Run::new(&iso, &archive, held);
        let log = dir.join(format!("{name}.log"));
        fast.record.start(&log, "fast-forward test").unwrap();
        let mut last = 0;
        for &k in &redraws {
            last = fast.redraw(k, &mut player);
        }
        fast.record.stop();
        let mut steps = padlog::read(log.to_str().unwrap()).unwrap();
        assert_eq!(steps.len(), fast.prints.len(), "{name}: a line a frame");
        assert!(
            steps.iter().all(|s| matches!(s, padlog::Step::Pad(r) if !r.buttons.intersects(Buttons::R3))),
            "{name}: fast-forward's button is not in the log"
        );
        let off = FastForward::new(Config { how: How::Hold, speed: Speed::Times(3), key: None, button: None });
        let mut replay = Run::new(&iso, &archive, off);
        let mut from_log = |_| match steps.pop_front() {
            Some(padlog::Step::Pad(r)) => r,
            other => panic!("{other:?}"),
        };
        let mut replayed = 0;
        for _ in 0..fast.prints.len() {
            replayed = replay.redraw(1, &mut from_log);
        }
        let first = fast.prints.iter().zip(&replay.prints).position(|(a, b)| a != b);
        assert_eq!(first, None, "{name}: the replay parted at frame {first:?}");
        assert_eq!(replayed, last, "{name}: the last picture");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
