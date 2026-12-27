//! The keyboard, the pads and the mouse camera as one PS2 pad report, and
//! buttons by name.

use std::time::Instant;

use piney_input::{Buttons, Raw};

use crate::keyboard::Keyboard;
use crate::mouse::MouseCamera;
use crate::pad_button::PadButton;
use crate::pads::Pads;
use crate::tuning::{Tuning, key_push};

/// This frame's report: the keyboard, the pad read ([`Pads`]) and the
/// mouse camera together, through the player's [`Tuning`]. With `log`,
/// what was read is described there for the pad log ([`Pads::frame_line`]).
pub fn read(
    keyboard: &Keyboard,
    pads: Option<&mut Pads>,
    mouse: Option<&mut MouseCamera>,
    tuning: &Tuning,
    log: Option<&mut String>,
) -> Raw {
    let mut pad = None;
    if let Some(pads) = pads {
        pad = pads.poll(Instant::now()).map(|input| crate::pads::raw::raw(&input));
        if let Some(log) = log {
            *log = pads.frame_line();
        }
    }
    combine(keyboard, pad, mouse.and_then(MouseCamera::take), tuning)
}

/// The pad's report (its sticks through the tuning), the mouse camera's
/// right stick over it, and a stick's keys (pushed as far as the tuning
/// says) over both; the keys' buttons with the pad's.
fn combine(keyboard: &Keyboard, pad: Option<Raw>, mouse: Option<(u8, u8)>, tuning: &Tuning) -> Raw {
    let mut raw = Raw { buttons: keyboard.buttons(), ..Raw::default() };
    if let Some(pad) = pad {
        raw = Raw { buttons: raw.buttons | pad.buttons, ..pad };
        (raw.lx, raw.ly) = tuning.left.apply(pad.lx, pad.ly);
        (raw.rx, raw.ry) = tuning.right.apply(pad.rx, pad.ry);
    }
    if let Some((x, y)) = mouse {
        (raw.rx, raw.ry) = (x, y);
    }
    if let Some(stick) = keyboard.left_stick() {
        (raw.lx, raw.ly) = key_push(stick, tuning.left_keys);
    }
    if let Some(stick) = keyboard.right_stick() {
        (raw.rx, raw.ry) = key_push(stick, tuning.right_keys);
    }
    raw.ly = off_level(raw.lx, raw.ly);
    raw.ry = off_level(raw.rx, raw.ry);
    raw
}

/// `y`, or a step up from it for a stick pushed exactly level: the game reads
/// that as down (`SetAnalogStick`, INF main 0x00102464, has a y of 128 give
/// direction 0). A DualShock 2 hardly ever stands there; a key, the mouse and
/// a pad with its dead zone cut out do.
fn off_level(x: u8, y: u8) -> u8 {
    if x != 128 && y == 128 { 127 } else { y }
}

/// Buttons by name, for scripted presses: `cross`, `circle`, `square`,
/// `triangle`, `up`, `down`, `left`, `right`, `start`, `select`, `l1`,
/// `r1`, `l2`, `r2`, `l3`, `r3` ([`PadButton::parse`]).
pub fn button(name: &str) -> Option<Buttons> {
    PadButton::parse(name).map(PadButton::bits)
}

#[cfg(test)]
mod tests {
    use winit::keyboard::{KeyCode, PhysicalKey};

    use super::*;
    use crate::keyboard::us_keycap;

    /// The report as it was before the tuning: the pad, the keys' sticks
    /// all the way over it, neither exactly level.
    fn untuned(keyboard: &Keyboard, pad: Option<Raw>) -> Raw {
        let mut raw = Raw { buttons: keyboard.buttons(), ..Raw::default() };
        if let Some(pad) = pad {
            raw = Raw { buttons: raw.buttons | pad.buttons, ..pad };
        }
        if let Some((x, y)) = keyboard.left_stick() {
            (raw.lx, raw.ly) = (x, y);
        }
        if let Some((x, y)) = keyboard.right_stick() {
            (raw.rx, raw.ry) = (x, y);
        }
        (raw.ly, raw.ry) = (off_level(raw.lx, raw.ly), off_level(raw.rx, raw.ry));
        raw
    }

    /// Left and right are left and right to the game, by the keys, the mouse
    /// and a pad alike.
    #[test]
    fn a_level_push_is_not_down() {
        let tuning = Tuning { left_keys: 0.7, ..Tuning::default() };
        let turned = |raw: &Raw| {
            let mut pad = piney_input::Pad::default();
            pad.read(raw);
            [(pad.dirc_l, pad.pow_l), (pad.dirc_r, pad.pow_r)]
        };
        let level = |(dirc, pow): (f32, u8), side: f32| {
            assert!(pow > 0 && (dirc - side * std::f32::consts::FRAC_PI_2).abs() < 0.02, "{dirc} {pow}");
        };
        for (code, x, side) in [(KeyCode::KeyJ, 0, 1.0), (KeyCode::KeyL, 255, -1.0)] {
            let mut keys = Keyboard::default();
            keys.key(PhysicalKey::Code(code), us_keycap(code), true);
            level(turned(&combine(&keys, None, None, &tuning))[1], side);
            let pad = Raw { analog: true, lx: x, ly: 128, rx: 128, ry: 128, ..Raw::default() };
            let both = turned(&combine(&Keyboard::default(), Some(pad), Some((x, 128)), &tuning));
            both.into_iter().for_each(|stick| level(stick, side));
        }
        let still = Raw { analog: true, lx: 128, ly: 128, rx: 140, ry: 128, ..Raw::default() };
        assert_eq!(turned(&combine(&Keyboard::default(), Some(still), None, &tuning)), [(0.0, 0); 2]);
    }

    /// With the default tuning and the mouse camera off, every report is
    /// byte for byte what it was: each stick byte pair, with keys held and
    /// without, with a pad and without.
    #[test]
    fn the_defaults_change_no_byte() {
        let tuning = Tuning::default();
        let mut off = MouseCamera::new(false, 1.0, false);
        off.motion(30.0, -30.0);
        assert_eq!(off.take(), None);
        let mut keys = Keyboard::default();
        for held in [None, Some(KeyCode::KeyI), Some(KeyCode::Enter)] {
            if let Some(code) = held {
                keys.release_all();
                keys.key(PhysicalKey::Code(code), us_keycap(code), true);
            }
            assert_eq!(combine(&keys, None, None, &tuning), untuned(&keys, None));
            for v in 0..=255u8 {
                let w = v.wrapping_mul(37);
                let pad = Raw { buttons: Buttons::CIRCLE, analog: true, lx: v, ly: w, rx: w, ry: v, ..Raw::default() };
                assert_eq!(combine(&keys, Some(pad), None, &tuning), untuned(&keys, Some(pad)));
            }
        }
    }

    /// The tuning on the pad, the mouse over it, the keys over both.
    #[test]
    fn tuned_mouse_and_keys() {
        let tuning = Tuning {
            left: crate::tuning::Stick { sensitivity: 0.5, deadzone: 0.0 },
            right: crate::tuning::Stick { sensitivity: 1.0, deadzone: 0.2 },
            left_keys: 0.5,
            right_keys: 1.0,
        };
        let pad = Raw { lx: 255, ly: 128, rx: 130, ry: 126, ..Raw::default() };
        let keys = Keyboard::default();
        let raw = combine(&keys, Some(pad), None, &tuning);
        assert_eq!((raw.lx, raw.ly, raw.rx, raw.ry), (192, 127, 128, 128));
        let raw = combine(&keys, Some(pad), Some((200, 100)), &tuning);
        assert_eq!((raw.rx, raw.ry), (200, 100), "the mouse over the pad's stick");
        let mut keys = Keyboard::default();
        keys.key(PhysicalKey::Code(KeyCode::KeyK), us_keycap(KeyCode::KeyK), true);
        let raw = combine(&keys, Some(pad), Some((200, 100)), &tuning);
        assert_eq!((raw.rx, raw.ry), (128, 255), "the keys over the mouse");
    }
}
