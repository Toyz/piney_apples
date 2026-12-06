//! The merge driven by fake pads, poll by poll.

use super::*;

const SONY: (u16, u16) = (0x054c, 0x0ce6);
const XBOX: (u16, u16) = (0x045e, 0x028e);

fn pad(key: PadKey, ids: Option<(u16, u16)>, known: bool, buttons: Buttons, ly: f32) -> Seen {
    let axes = [Some(0.0), Some(ly), Some(0.0), Some(0.0), None, None];
    Seen { key, ids, known, reading: Reading { buttons, tapped: buttons, axes, triggers: [0.0; 2] } }
}

/// Polls every 10 ms from `t0`.
struct Clock {
    t0: Instant,
    ms: u64,
}

impl Clock {
    fn new() -> Clock {
        Clock { t0: Instant::now(), ms: 0 }
    }
    fn tick(&mut self) -> Instant {
        self.ms += 10;
        self.t0 + Duration::from_millis(self.ms)
    }
}

fn step(m: &mut Merge, c: &mut Clock, seen: &[Seen]) -> Option<Chosen> {
    m.step(seen, c.tick(), &mut Vec::new())
}

/// A pad whose trigger rests at -1 under a wrong mapping (its "left stick
/// y") beside a real pad: it never holds a direction, never takes over.
#[test]
fn a_resting_trigger_at_minus_one() {
    let (mut m, mut c) = (Merge::default(), Clock::new());
    let real = PadKey::Gilrs(0);
    let odd = PadKey::Gilrs(1);
    let mut notes = Vec::new();
    for i in 0..100 {
        let press = if (20..40).contains(&i) { Buttons::CROSS } else { Buttons::NONE };
        let seen = [pad(odd, None, false, Buttons::NONE, -1.0), pad(real, None, true, press, 0.0)];
        let got = m.step(&seen, c.tick(), &mut notes).expect("a pad");
        assert_eq!(got.input.axes[1], 0.0, "poll {i}: no direction held");
        if i >= 20 {
            assert_eq!(got.key, real, "poll {i}");
        }
    }
    assert!(notes.contains(&Note::Learnt(odd, Learnt::RestsAt(crate::pads::reading::Axis::LeftY, -1.0))));
}

/// A real DualSense on HID and Steam's virtual Xbox pad mirroring it a few
/// milliseconds late: whichever moved first stays read while held; the
/// other never takes over mid-press.
#[test]
fn a_virtual_pad_mirroring_a_real_one() {
    let (mut m, mut c) = (Merge::default(), Clock::new());
    let real = PadKey::Hid(0);
    let virt = PadKey::Gilrs(0);
    let mut held_by: Option<PadKey> = None;
    for i in 0..200 {
        // Held polls 10..60 and 100..150 on the real pad; the virtual one
        // a poll behind.
        let on = |i: i32| (10..60).contains(&i) || (100..150).contains(&i);
        let b = |on: bool| if on { Buttons::DOWN } else { Buttons::NONE };
        let seen = [pad(virt, Some(XBOX), true, b(on(i - 1)), 0.0), pad(real, Some(SONY), true, b(on(i)), 0.0)];
        let got = step(&mut m, &mut c, &seen).unwrap();
        if got.input.buttons.is_empty() {
            held_by = None;
        } else {
            let k = *held_by.get_or_insert(got.key);
            assert_eq!(got.key, k, "poll {i}: the read pad changed mid-press");
        }
    }
    assert_eq!(m.active(), Some(real));
}

/// A virtual pad frozen holding Down (its feed stopped mid-press) is read;
/// a press on the real pad takes over once the frozen one has not
/// followed it for FOLLOW.
#[test]
fn a_frozen_pad_gives_way() {
    let (mut m, mut c) = (Merge::default(), Clock::new());
    let frozen = PadKey::Gilrs(0);
    let real = PadKey::Hid(0);
    let still = |b| [pad(frozen, Some(XBOX), true, b, 0.0), pad(real, Some(SONY), true, Buttons::NONE, 0.0)];
    for _ in 0..5 {
        step(&mut m, &mut c, &still(Buttons::NONE));
    }
    // It presses Down, then freezes.
    for _ in 0..60 {
        assert_eq!(step(&mut m, &mut c, &still(Buttons::DOWN)).unwrap().input.buttons, Buttons::DOWN);
    }
    let press = [pad(frozen, Some(XBOX), true, Buttons::DOWN, 0.0), pad(real, Some(SONY), true, Buttons::CROSS, 0.0)];
    let polls: Vec<PadKey> = (0..15).map(|_| step(&mut m, &mut c, &press).unwrap().key).collect();
    assert_eq!(polls[0], frozen);
    assert_eq!(*polls.last().unwrap(), real);
    let after = step(&mut m, &mut c, &press).unwrap();
    assert_eq!(after.input.buttons, Buttons::CROSS, "the frozen Down is gone");
}

/// The read pad unplugged while it holds Down: nothing stays held.
#[test]
fn unplugged_while_held() {
    let (mut m, mut c) = (Merge::default(), Clock::new());
    let a = PadKey::Gilrs(0);
    let b = PadKey::Gilrs(1);
    step(&mut m, &mut c, &[pad(a, None, true, Buttons::NONE, 0.0), pad(b, None, true, Buttons::NONE, 0.0)]);
    let got = step(&mut m, &mut c, &[pad(a, None, true, Buttons::NONE, 0.0), pad(b, None, true, Buttons::DOWN, 1.0)]);
    assert_eq!(got.unwrap().key, b);
    let got = step(&mut m, &mut c, &[pad(a, None, true, Buttons::NONE, 0.0)]).unwrap();
    assert_eq!((got.key, got.input.buttons, got.input.axes[1]), (a, Buttons::NONE, 0.0));
    assert_eq!(m.active(), None);
    assert_eq!(step(&mut m, &mut c, &[]), None);
}

/// A pad seen by gilrs with its mapping and by HID: gilrs's is read and
/// HID's never takes over while gilrs follows.
#[test]
fn twins_read_once() {
    let (mut m, mut c) = (Merge::default(), Clock::new());
    let g = PadKey::Gilrs(0);
    let h = PadKey::Hid(0);
    for i in 0i32..100 {
        let b = if (i / 10) % 2 == 1 { Buttons::CIRCLE } else { Buttons::NONE };
        // HID's report always lands first.
        let late = if (((i - 1) / 10) % 2 == 1) && i > 0 { Buttons::CIRCLE } else { Buttons::NONE };
        let got = step(&mut m, &mut c, &[pad(h, Some(SONY), true, b, 0.0), pad(g, Some(SONY), true, late, 0.0)]);
        assert_eq!(got.unwrap().key, g, "poll {i}");
    }
}

/// The same twins with gilrs listing the pad but never reporting it (its
/// reader gone): HID takes over after FOLLOW and stays.
#[test]
fn a_silent_twin_is_replaced() {
    let (mut m, mut c) = (Merge::default(), Clock::new());
    let g = PadKey::Gilrs(0);
    let h = PadKey::Hid(0);
    let mut notes = Vec::new();
    let mut keys = Vec::new();
    for i in 0..40 {
        let b = if i >= 20 { Buttons::CROSS } else { Buttons::NONE };
        let seen = [pad(g, Some(SONY), true, Buttons::NONE, 0.0), pad(h, Some(SONY), true, b, 0.0)];
        keys.push(m.step(&seen, c.tick(), &mut notes).unwrap().key);
    }
    assert_eq!(keys[19], g);
    assert_eq!(keys[39], h);
    assert!(notes.contains(&Note::TookOver { standby: h, from: g }));
    // Let go: HID is still the one read.
    let seen = [pad(g, Some(SONY), true, Buttons::NONE, 0.0), pad(h, Some(SONY), true, Buttons::NONE, 0.0)];
    assert_eq!(step(&mut m, &mut c, &seen).unwrap().key, h);
}

/// gilrs sees the pad with no mapping (its guesses): HID's is the pad.
#[test]
fn an_unmapped_twin_gives_way_to_hid() {
    let (mut m, mut c) = (Merge::default(), Clock::new());
    let g = PadKey::Gilrs(0);
    let h = PadKey::Hid(0);
    let seen = [pad(g, Some(SONY), false, Buttons::NONE, 0.0), pad(h, Some(SONY), true, Buttons::NONE, 0.0)];
    assert_eq!(step(&mut m, &mut c, &seen).unwrap().key, h, "with none active, the first not standing by");
    let seen = [pad(g, Some(SONY), false, Buttons::CROSS, 0.0), pad(h, Some(SONY), true, Buttons::CROSS, 0.0)];
    for _ in 0..20 {
        assert_eq!(step(&mut m, &mut c, &seen).unwrap().key, h);
    }
}

/// The DualSense on both paths (a user's log): gilrs knows no axis until
/// its first event, so the D-pad's first press is the hat's first value.
/// gilrs follows the press as HID does, and stays the one read.
#[test]
fn a_first_dpad_press_keeps_the_twin() {
    let (mut m, mut c) = (Merge::default(), Clock::new());
    let g = PadKey::Gilrs(0);
    let h = PadKey::Hid(0);
    let gilrs = |hat: Option<f32>| {
        let axes = [None, None, None, None, hat, None];
        Seen { key: g, ids: Some(SONY), known: true, reading: Reading { axes, ..Reading::default() } }
    };
    let hid = |hat: f32| {
        let axes = [Some(0.0), Some(0.0), Some(0.0), Some(0.0), Some(hat), Some(0.0)];
        Seen { key: h, ids: Some(SONY), known: true, reading: Reading { axes, ..Reading::default() } }
    };
    let mut notes = Vec::new();
    for i in 0..60 {
        let (gh, hh) = match i {
            0..20 => (None, 0.0),
            20..40 => (Some(-1.0), -1.0),
            _ => (Some(0.0), 0.0),
        };
        let chosen = m.step(&[gilrs(gh), hid(hh)], c.tick(), &mut notes).unwrap();
        assert_eq!(chosen.key, g, "poll {i}");
        if (20..40).contains(&i) {
            assert_eq!(chosen.input.axes[4], -1.0, "poll {i}: the press is read");
        }
    }
    assert!(!notes.iter().any(|n| matches!(n, Note::TookOver { .. } | Note::Learnt(..))), "{notes:?}");
}

/// DS4Windows: the real DualSense on HID and its virtual Xbox pad on
/// XInput (no ids, so no twin), mirroring it a poll late: as with gilrs's
/// copy, whichever moved first stays read while held, and neither stands
/// by for the other.
#[test]
fn an_xinput_copy_is_no_twin() {
    let (mut m, mut c) = (Merge::default(), Clock::new());
    let real = PadKey::Hid(0);
    let virt = PadKey::XInput(0);
    assert!(m.standbys().is_empty());
    let mut notes = Vec::new();
    let mut held_by: Option<PadKey> = None;
    for i in 0..200 {
        let on = |i: i32| (10..60).contains(&i) || (100..150).contains(&i);
        let b = |on: bool| if on { Buttons::CROSS } else { Buttons::NONE };
        let seen = [pad(real, Some(SONY), true, b(on(i)), 0.0), pad(virt, None, true, b(on(i - 1)), 0.0)];
        let got = m.step(&seen, c.tick(), &mut notes).unwrap();
        assert!(m.standbys().is_empty(), "poll {i}");
        if got.input.buttons.is_empty() {
            held_by = None;
        } else {
            let k = *held_by.get_or_insert(got.key);
            assert_eq!(got.key, k, "poll {i}: the read pad changed mid-press");
        }
    }
    assert_eq!(m.active(), Some(real));
    assert!(!notes.iter().any(|n| matches!(n, Note::TookOver { .. })), "{notes:?}");
}

/// Steam Input's virtual pad alone on XInput (#84): read from its first
/// state, a stale stick at an end learnt as its rest, and a press read.
#[test]
fn a_steam_pad_on_xinput() {
    let (mut m, mut c) = (Merge::default(), Clock::new());
    let k = PadKey::XInput(3);
    let mut notes = Vec::new();
    let got = m.step(&[pad(k, None, true, Buttons::NONE, 1.0)], c.tick(), &mut notes).unwrap();
    assert_eq!((got.key, got.input.axes[1]), (k, 0.0));
    assert_eq!(notes, [Note::Learnt(k, Learnt::RestsAt(crate::pads::reading::Axis::LeftY, 1.0))]);
    let got = step(&mut m, &mut c, &[pad(k, None, true, Buttons::CIRCLE, 1.0)]).unwrap();
    assert_eq!((got.input.buttons, got.input.tapped), (Buttons::CIRCLE, Buttons::CIRCLE));
}
