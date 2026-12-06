//! Windows's Xbox-type pads read through XInput ourselves, the way Sony's
//! are read over HID: a thread asks each of the four user slots for its
//! state ([`reader`]), and an `XINPUT_GAMEPAD` becomes a [`Reading`] here,
//! a pure function on every platform. Only the calls into xinput1_4 are
//! Windows's ([`win32`]). Through gilrs (Windows.Gaming.Input) Steam
//! Input's virtual pad lost presses and repeated others (#84).

pub mod reader;
#[cfg(windows)]
mod win32;

use piney_input::Buttons;

use crate::pads::reading::{PRESSED, RELEASED, Reading, btn_value};

/// The four user slots XInput has (`XUSER_MAX_COUNT`).
pub const SLOTS: u8 = 4;

/// `ERROR_DEVICE_NOT_CONNECTED`: a slot with no pad.
pub const NOT_CONNECTED: u32 = 1167;

/// `XINPUT_GAMEPAD`'s button bits, as Microsoft documents them.
pub mod bits {
    pub const DPAD_UP: u16 = 0x0001;
    pub const DPAD_DOWN: u16 = 0x0002;
    pub const DPAD_LEFT: u16 = 0x0004;
    pub const DPAD_RIGHT: u16 = 0x0008;
    pub const START: u16 = 0x0010;
    pub const BACK: u16 = 0x0020;
    pub const LEFT_THUMB: u16 = 0x0040;
    pub const RIGHT_THUMB: u16 = 0x0080;
    pub const LEFT_SHOULDER: u16 = 0x0100;
    pub const RIGHT_SHOULDER: u16 = 0x0200;
    pub const A: u16 = 0x1000;
    pub const B: u16 = 0x2000;
    pub const X: u16 = 0x4000;
    pub const Y: u16 = 0x8000;
}

/// Each XInput button as the PS2's, where a DualShock 2 has it (as gilrs
/// named them: A South, B East, X West, Y North). L2 and R2 are the
/// triggers'.
const BUTTONS: [(u16, Buttons); 14] = [
    (bits::DPAD_UP, Buttons::UP),
    (bits::DPAD_DOWN, Buttons::DOWN),
    (bits::DPAD_LEFT, Buttons::LEFT),
    (bits::DPAD_RIGHT, Buttons::RIGHT),
    (bits::A, Buttons::CROSS),
    (bits::B, Buttons::CIRCLE),
    (bits::X, Buttons::SQUARE),
    (bits::Y, Buttons::TRIANGLE),
    (bits::LEFT_SHOULDER, Buttons::L1),
    (bits::RIGHT_SHOULDER, Buttons::R1),
    (bits::START, Buttons::START),
    (bits::BACK, Buttons::SELECT),
    (bits::LEFT_THUMB, Buttons::L3),
    (bits::RIGHT_THUMB, Buttons::R3),
];

/// An `XINPUT_GAMEPAD`: the buttons, the triggers 0..=255, the sticks
/// -32768..=32767 (left x, left y, right x, right y), y up positive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gamepad {
    pub buttons: u16,
    pub triggers: [u8; 2],
    pub thumbs: [i16; 4],
}

/// An `XINPUT_STATE`: the pad and its packet number, which changes when
/// the state does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub packet: u32,
    pub pad: Gamepad,
}

/// A stick axis on gilrs's scale, -1..=1 and y up as XInput has it: 0 is
/// the centre, each end a full push.
pub fn stick(v: i16) -> f32 {
    (f32::from(v) / 32767.0).max(-1.0)
}

/// An `XINPUT_GAMEPAD` to readings. The triggers are L2 and R2 past 0.75
/// of their travel, and stay down until back under 0.65: gilrs's
/// thresholds, so a pad reads the same as when gilrs read it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Decoder {
    from_triggers: Buttons,
}

impl Decoder {
    pub fn read(&mut self, g: &Gamepad) -> Reading {
        let mut buttons =
            BUTTONS.iter().filter(|(bit, _)| g.buttons & bit != 0).fold(Buttons::NONE, |acc, &(_, b)| acc | b);
        let triggers = g.triggers.map(|t| btn_value(i32::from(t), 0, 255));
        for (value, bits) in triggers.into_iter().zip([Buttons::L2, Buttons::R2]) {
            let down = if self.from_triggers.contains(bits) { value > RELEASED } else { value >= PRESSED };
            self.from_triggers = if down { self.from_triggers | bits } else { self.from_triggers & !bits };
            if down {
                buttons |= bits;
            }
        }
        let [lx, ly, rx, ry] = g.thumbs.map(stick);
        Reading { buttons, tapped: buttons, axes: [Some(lx), Some(ly), Some(rx), Some(ry), None, None], triggers }
    }
}

/// What `XInputGetCapabilities` tells of a slot's device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub kind: u8,
    pub subtype: u8,
    pub flags: u16,
}

impl std::fmt::Display for Capabilities {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kind = if self.kind == 1 { "gamepad" } else { "unknown" };
        let subtype = match self.subtype {
            1 => "gamepad",
            2 => "wheel",
            3 => "arcade stick",
            4 => "flight stick",
            5 => "dance pad",
            6 => "guitar",
            7 => "alternate guitar",
            8 => "drum kit",
            11 => "bass guitar",
            19 => "arcade pad",
            _ => "unknown",
        };
        let flags: Vec<&str> = [
            (0x01, "force feedback"),
            (0x02, "wireless"),
            (0x04, "voice"),
            (0x08, "plug-in modules"),
            (0x10, "no navigation"),
        ]
        .into_iter()
        .filter(|(bit, _)| self.flags & bit != 0)
        .map(|(_, name)| name)
        .collect();
        let flags = if flags.is_empty() { "none".into() } else { flags.join(", ") };
        write!(
            f,
            "type {} ({kind}), subtype {} ({subtype}), flags {:04x} ({flags})",
            self.kind, self.subtype, self.flags
        )
    }
}

/// What `XInputGetBatteryInformation` tells of a slot's pad.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Battery {
    pub kind: u8,
    pub level: u8,
}

impl std::fmt::Display for Battery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let level = ["empty", "low", "medium", "full"].get(usize::from(self.level)).copied().unwrap_or("unknown");
        match self.kind {
            0 => write!(f, "battery: none reported"),
            1 => write!(f, "wired"),
            2 => write!(f, "alkaline battery, {level}"),
            3 => write!(f, "NiMH battery, {level}"),
            _ => write!(f, "battery of an unknown kind, {level}"),
        }
    }
}

/// The pad's motors as `XInputSetState`'s two speeds, as gilrs drove them
/// through Windows.Gaming.Input: the large motor on the left (low
/// frequency) at its power's share of full, the small one on the right,
/// on or off.
pub fn vibration(m: piney_input::actuator::Motors) -> [u16; 2] {
    [u16::from(m.large) * 257, if m.small { u16::MAX } else { 0 }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pads::guard::Input;
    use crate::pads::raw;

    fn input(r: &Reading) -> Input {
        Input { buttons: r.buttons, tapped: r.tapped, axes: r.axes.map(|a| a.unwrap_or(0.0)), triggers: r.triggers }
    }

    /// Every XInput button lands where a DualShock 2 has it, one each.
    #[test]
    fn every_button_where_a_dualshock_2_has_it() {
        let mut d = Decoder::default();
        let mut all = Buttons::NONE;
        for (bit, want) in BUTTONS {
            let r = d.read(&Gamepad { buttons: bit, ..Gamepad::default() });
            assert_eq!(r.buttons, want, "bit {bit:04x}");
            assert_eq!(r.tapped, want);
            all |= want;
        }
        let r = d.read(&Gamepad { buttons: u16::MAX, triggers: [255, 255], ..Gamepad::default() });
        assert_eq!(r.buttons, all | Buttons::L2 | Buttons::R2);
        assert_eq!(r.buttons.bits().count_ones(), 16);
    }

    /// The sticks: XInput's centre is the PS2's 128, its ends 0 and 255,
    /// y up (positive) the byte's 0.
    #[test]
    fn sticks_y_up_on_the_ps2s_bytes() {
        let mut d = Decoder::default();
        let at = |d: &mut Decoder, thumbs| raw::raw(&input(&d.read(&Gamepad { thumbs, ..Gamepad::default() })));
        let r = at(&mut d, [0; 4]);
        assert_eq!((r.lx, r.ly, r.rx, r.ry), (128, 128, 128, 128));
        let r = at(&mut d, [i16::MIN, i16::MAX, i16::MAX, i16::MIN]);
        assert_eq!((r.lx, r.ly, r.rx, r.ry), (0, 0, 255, 255));
        assert_eq!(stick(i16::MIN), -1.0);
        assert_eq!(stick(i16::MAX), 1.0);
        assert_eq!(stick(0), 0.0);
        let r = d.read(&Gamepad::default());
        assert_eq!(r.axes[4..], [None, None], "the D-pad is buttons, no hat");
    }

    /// A trigger is a button past 0.75 of its travel, and stays one until
    /// back under 0.65, as gilrs has it; its travel goes to the pad log.
    #[test]
    fn the_triggers_thresholds() {
        let mut d = Decoder::default();
        let l2 = |d: &mut Decoder, v: u8| d.read(&Gamepad { triggers: [v, 0], ..Gamepad::default() });
        assert_eq!(l2(&mut d, 180).buttons, Buttons::NONE, "0.706: not yet");
        assert_eq!(l2(&mut d, 192).buttons, Buttons::L2, "0.753");
        assert_eq!(l2(&mut d, 170).buttons, Buttons::L2, "0.667: still");
        assert_eq!(l2(&mut d, 165).buttons, Buttons::NONE, "0.647: let go");
        assert_eq!(l2(&mut d, 255).triggers, [1.0, 0.0]);
    }

    /// The motors at the speeds gilrs's effects gave them: the large
    /// motor's 160 of 255 is 160/255 of full.
    #[test]
    fn vibration_as_gilrs_gave_it() {
        use piney_input::actuator::Motors;
        assert_eq!(vibration(Motors { small: false, large: 0 }), [0, 0]);
        assert_eq!(vibration(Motors { small: false, large: 160 }), [41120, 0]);
        assert_eq!(vibration(Motors { small: true, large: 255 }), [u16::MAX, u16::MAX]);
    }

    /// The connect line's parts.
    #[test]
    fn capabilities_and_battery_described() {
        let c = Capabilities { kind: 1, subtype: 1, flags: 0x03 };
        assert_eq!(c.to_string(), "type 1 (gamepad), subtype 1 (gamepad), flags 0003 (force feedback, wireless)");
        assert_eq!(Capabilities::default().to_string(), "type 0 (unknown), subtype 0 (unknown), flags 0000 (none)");
        assert_eq!(Battery { kind: 1, level: 3 }.to_string(), "wired");
        assert_eq!(Battery { kind: 2, level: 2 }.to_string(), "alkaline battery, medium");
    }
}
