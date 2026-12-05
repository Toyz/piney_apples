//! A pad's input as a DualShock 2 reports it ([`Raw`]): the buttons, the
//! hat as the D-pad, and each stick squared and put on a byte.

use piney_input::{Buttons, Raw};

use crate::pads::guard::Input;

/// A modern stick as a DualShock 2 reports it. A DualShock 2's pots
/// saturate before its round gate, so a full push in any direction reads at
/// or near the ends of both axes; the game's strength (`SetAnalogStick`,
/// 255 over 80 steps past its dead zone) is built on that, and its run/walk
/// threshold sits where a round stick pushed diagonally only reaches 0.7 per
/// axis. So the stick's radius is carried to the square: the vector is
/// scaled so its larger axis is its length (at most 1). No dead zone of
/// our own: the game applies its own.
pub fn square_stick(x: f32, y: f32) -> (f32, f32) {
    let r = (x * x + y * y).sqrt().min(1.0);
    let m = x.abs().max(y.abs());
    if m <= 0.0 { (0.0, 0.0) } else { (x * r / m, y * r / m) }
}

/// A stick axis (-1 left or down, 1 right or up) as the pad's byte: 0 left
/// or up, 255 right or down, 128 centred.
pub fn axis_byte(v: f32, flip: bool) -> u8 {
    let v = if flip { -v } else { v };
    (128.0 + v.clamp(-1.0, 1.0) * 127.5).floor().clamp(0.0, 255.0) as u8
}

/// A hat given as two axes (a pad with no mapping): its directions, y up
/// positive.
pub fn hat(x: f32, y: f32) -> Buttons {
    let mut b = Buttons::NONE;
    if x > 0.5 {
        b |= Buttons::RIGHT;
    } else if x < -0.5 {
        b |= Buttons::LEFT;
    }
    if y > 0.5 {
        b |= Buttons::UP;
    } else if y < -0.5 {
        b |= Buttons::DOWN;
    }
    b
}

/// The pad's report: its buttons and hat, its sticks squared.
pub fn raw(i: &Input) -> Raw {
    let (lx, ly) = square_stick(i.axes[0], i.axes[1]);
    let (rx, ry) = square_stick(i.axes[2], i.axes[3]);
    Raw {
        buttons: i.buttons | hat(i.axes[4], i.axes[5]),
        lx: axis_byte(lx, false),
        ly: axis_byte(ly, true),
        rx: axis_byte(rx, false),
        ry: axis_byte(ry, true),
        ..Raw::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hat_directions() {
        assert_eq!(hat(0.0, 0.0), Buttons::NONE);
        assert_eq!(hat(1.0, 0.0), Buttons::RIGHT);
        assert_eq!(hat(-1.0, 1.0), Buttons::LEFT | Buttons::UP);
        assert_eq!(hat(0.0, -1.0), Buttons::DOWN);
    }

    #[test]
    fn stick_bytes() {
        assert_eq!(axis_byte(0.0, false), 128);
        assert_eq!(axis_byte(1.0, false), 255);
        assert_eq!(axis_byte(-1.0, false), 0);
        // Up is positive; the pad has up at 0.
        assert_eq!(axis_byte(1.0, true), 0);
    }

    /// A round stick pushed fully north-west reads as a DualShock 2's does:
    /// both axes at their ends, so the game sees full strength and runs.
    #[test]
    fn a_full_diagonal_reaches_the_corner() {
        let d = std::f32::consts::FRAC_1_SQRT_2;
        let (x, y) = square_stick(-d, d);
        assert!((x + 1.0).abs() < 1e-5 && (y - 1.0).abs() < 1e-5, "{x} {y}");
        let raw = Raw { lx: axis_byte(x, false), ly: axis_byte(y, true), ..Raw::default() };
        assert_eq!((raw.lx, raw.ly), (0, 0));
        let mut pad = piney_input::Pad::default();
        pad.read(&raw);
        assert_eq!(pad.pow_l, 255);
        // Straight pushes and the centre are unchanged; half a push stays half.
        assert_eq!(square_stick(0.0, 1.0), (0.0, 1.0));
        assert_eq!(square_stick(0.0, 0.0), (0.0, 0.0));
        let (x, y) = square_stick(0.5 * d, 0.5 * d);
        assert!((x - 0.5).abs() < 1e-5 && (y - 0.5).abs() < 1e-5);
    }
}
