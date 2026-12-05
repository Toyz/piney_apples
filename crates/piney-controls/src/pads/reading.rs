//! A pad's state the same whichever way it was read: the PS2 buttons it
//! holds, and its sticks and hat as gilrs gives axes (-1 to 1, y up
//! positive). A HID pad's values are put on gilrs's scale with gilrs's own
//! sums, so a stick reads the same bytes either way.

use piney_input::Buttons;

use crate::pads::hid::layout::{Layout, State};
use crate::pads::mapping::{Control, Half, Mapping, Source};

/// The axes a reading carries, by index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    LeftX,
    LeftY,
    RightX,
    RightY,
    /// A hat that gilrs reports as two axes (a pad with no mapping).
    HatX,
    HatY,
}

impl Axis {
    pub const ALL: [Axis; 6] = [Axis::LeftX, Axis::LeftY, Axis::RightX, Axis::RightY, Axis::HatX, Axis::HatY];

    /// Whether it is a hat's: switches, not a travel.
    pub fn is_hat(self) -> bool {
        matches!(self, Axis::HatX | Axis::HatY)
    }

    pub fn name(self) -> &'static str {
        match self {
            Axis::LeftX => "left stick x",
            Axis::LeftY => "left stick y",
            Axis::RightX => "right stick x",
            Axis::RightY => "right stick y",
            Axis::HatX => "hat x",
            Axis::HatY => "hat y",
        }
    }
}

/// One pad's state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    pub buttons: Buttons,
    /// Buttons pressed since the last reading, let go again or not.
    pub tapped: Buttons,
    /// By [`Axis`]; None while the pad has not reported the axis.
    pub axes: [Option<f32>; 6],
    /// L2 and R2's travel, 0 to 1, for the pad log.
    pub triggers: [f32; 2],
}

/// gilrs's value for an axis at `v` of `min..=max` (gilrs 0.11.2's
/// `axis_value`): an odd range is widened by one so its middle step reads 0.
pub fn axis_value(v: i32, min: i32, max: i32) -> f32 {
    let mut range = max as f32 - min as f32;
    let mut val = v as f32 - min as f32;
    if max.checked_sub(min).is_some_and(|r| r % 2 == 1) {
        range += 1.0;
        val += 1.0;
    }
    (val / range * 2.0 - 1.0).clamp(-1.0, 1.0)
}

/// gilrs's value for an axis read as a button (its `btn_value`), 0 to 1.
pub fn btn_value(v: i32, min: i32, max: i32) -> f32 {
    let range = max as f32 - min as f32;
    ((v as f32 - min as f32) / range).clamp(0.0, 1.0)
}

/// gilrs's thresholds for an axis read as a button: down at 0.75, up again
/// at 0.65 (its `axis_to_btn` defaults).
pub const PRESSED: f32 = 0.75;
pub const RELEASED: f32 = 0.65;

/// The PS2 button each pad control is.
pub const BUTTONS: [(Control, Buttons); 16] = [
    (Control::DpadUp, Buttons::UP),
    (Control::DpadDown, Buttons::DOWN),
    (Control::DpadLeft, Buttons::LEFT),
    (Control::DpadRight, Buttons::RIGHT),
    (Control::South, Buttons::CROSS),
    (Control::East, Buttons::CIRCLE),
    (Control::West, Buttons::SQUARE),
    (Control::North, Buttons::TRIANGLE),
    (Control::LeftShoulder, Buttons::L1),
    (Control::RightShoulder, Buttons::R1),
    (Control::LeftTrigger, Buttons::L2),
    (Control::RightTrigger, Buttons::R2),
    (Control::Start, Buttons::START),
    (Control::Back, Buttons::SELECT),
    (Control::LeftStick, Buttons::L3),
    (Control::RightStick, Buttons::R3),
];

/// A HID pad's reports to readings: its layout, its mapping, and the
/// buttons that come from an axis (the triggers), which keep their state
/// between reports for gilrs's two thresholds.
#[derive(Clone, Debug)]
pub struct Decoder {
    pub layout: Layout,
    pub mapping: Mapping,
    from_axes: Buttons,
}

impl Decoder {
    pub fn new(layout: Layout, mapping: Mapping) -> Decoder {
        Decoder { layout, mapping, from_axes: Buttons::NONE }
    }

    /// An axis's raw value and range, by the mapping's index.
    fn axis(&self, s: &State, index: usize) -> Option<(i32, i32, i32)> {
        let f = &self.layout.axes.get(index)?.field;
        Some((*s.axes.get(index)?, f.logical_min, f.logical_max))
    }

    /// A stick axis on gilrs's scale, y turned up positive as gilrs turns it.
    fn stick(&self, s: &State, c: Control) -> Option<f32> {
        let Some(Source::Axis { index, half, inverted }) = self.mapping.source(c) else { return None };
        let (v, min, max) = self.axis(s, index)?;
        let mut val = axis_value(v, min, max);
        if inverted {
            val = -val;
        }
        val = match half {
            Half::Whole => val,
            Half::Positive => val.max(0.0),
            Half::Negative => val.min(0.0),
        };
        if matches!(c, Control::LeftY | Control::RightY) && val != 0.0 {
            val = -val;
        }
        Some(val)
    }

    /// The report's reading; None for a report not the layout's.
    pub fn read(&mut self, report: &[u8]) -> Option<Reading> {
        let s = self.layout.decode(report)?;
        let mut r = Reading::default();
        for (c, bits) in BUTTONS {
            let down = match self.mapping.source(c) {
                Some(Source::Button(n)) => s.buttons.get(n).copied().unwrap_or(false),
                Some(Source::Hat { hat, mask }) => s.hats.get(hat).is_some_and(|h| h & mask != 0),
                Some(Source::Axis { index, inverted, .. }) => {
                    let Some((v, min, max)) = self.axis(&s, index) else { continue };
                    let mut val = btn_value(v, min, max);
                    if inverted {
                        val = 1.0 - val;
                    }
                    if let Some(t) = [Control::LeftTrigger, Control::RightTrigger].iter().position(|&t| t == c) {
                        r.triggers[t] = val;
                    }
                    let was = self.from_axes.contains(bits);
                    let down = if was { val > RELEASED } else { val >= PRESSED };
                    self.from_axes = if down { self.from_axes | bits } else { self.from_axes & !bits };
                    down
                }
                None => false,
            };
            if down {
                r.buttons |= bits;
            }
        }
        r.tapped = r.buttons;
        for (i, c) in [Control::LeftX, Control::LeftY, Control::RightX, Control::RightY].into_iter().enumerate() {
            r.axes[i] = self.stick(&s, c);
        }
        Some(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// gilrs's sums: a byte's middle (127 of 0..=255) is 0, its ends just
    /// short of -1 and at 1.
    #[test]
    fn gilrs_scale() {
        assert_eq!(axis_value(127, 0, 255), 0.0);
        assert_eq!(axis_value(128, 0, 255), 1.0 / 128.0);
        assert_eq!(axis_value(0, 0, 255), -1.0 + 1.0 / 128.0);
        assert_eq!(axis_value(255, 0, 255), 1.0);
        assert_eq!(axis_value(0, -1, 1), 0.0);
        assert_eq!(btn_value(255, 0, 255), 1.0);
        assert_eq!(btn_value(0, 0, 255), 0.0);
    }

    /// The hand-made pad (sticks X Y Z Rz, triggers Rx Ry, a hat, fourteen
    /// buttons) through the PS5 line: the DualShock 2's bytes.
    #[test]
    fn a_report_as_the_ps2_reads_it() {
        use crate::pads::hid::descriptor::Descriptor;
        use crate::pads::hid::testpad::{pad_descriptor, pad_report};
        let layout = Layout::of(&Descriptor::parse(&pad_descriptor()).unwrap()).unwrap();
        let ps5 = crate::pads::sony::model(crate::pads::sony::VENDOR, 0x0ce6).unwrap();
        let mut d = Decoder::new(layout, Mapping::parse(ps5.line).unwrap());
        let input = |r: Reading| crate::pads::guard::Input {
            buttons: r.buttons,
            tapped: r.tapped,
            axes: r.axes.map(|a| a.unwrap_or(0.0)),
            triggers: r.triggers,
        };
        // Left stick full left and down, right stick a little up; button 2
        // (Cross) and 14 (no PS2 button); R2 at 200 of 255.
        let r = d.read(&pad_report([0, 255, 128, 64], 8, 0b10_0000_0000_0010, [0, 200])).unwrap();
        let raw = crate::pads::raw::raw(&input(r));
        assert_eq!(raw.buttons, Buttons::CROSS | Buttons::R2);
        assert_eq!((raw.lx, raw.ly, raw.rx, raw.ry), (1, 255, 128, 65));
        // gilrs's 0 is 127; 128, a stick at rest, is 1/128 off on both
        // axes, which the square takes to 129: as the gilrs path reads it.
        let r = d.read(&pad_report([127; 4], 8, 0, [0, 0])).unwrap();
        let raw = crate::pads::raw::raw(&input(r));
        assert_eq!((raw.buttons, raw.lx, raw.ly, raw.rx, raw.ry), (Buttons::NONE, 128, 128, 128, 128));
        let r = d.read(&pad_report([128; 4], 8, 0, [0, 0])).unwrap();
        let raw = crate::pads::raw::raw(&input(r));
        assert_eq!((raw.lx, raw.ly, raw.rx, raw.ry), (129, 129, 129, 129));
        // The hat north-east; Square, Triangle, L1, R1, Create, Options, L3, R3.
        let r = d.read(&pad_report([128; 4], 1, 0b1111_0011_1001, [0, 0])).unwrap();
        let want = Buttons::UP | Buttons::RIGHT | Buttons::SQUARE | Buttons::TRIANGLE | Buttons::L1 | Buttons::R1;
        assert_eq!(r.buttons, want | Buttons::SELECT | Buttons::START | Buttons::L3 | Buttons::R3);
    }

    /// A trigger is a button past 0.75 of its travel, and stays one until
    /// back under 0.65, as gilrs has it.
    #[test]
    fn the_triggers_thresholds() {
        use crate::pads::hid::descriptor::Descriptor;
        use crate::pads::hid::testpad::{pad_descriptor, pad_report};
        let layout = Layout::of(&Descriptor::parse(&pad_descriptor()).unwrap()).unwrap();
        let ps5 = crate::pads::sony::model(crate::pads::sony::VENDOR, 0x0ce6).unwrap();
        let mut d = Decoder::new(layout, Mapping::parse(ps5.line).unwrap());
        let l2 = |d: &mut Decoder, v: u8| d.read(&pad_report([128; 4], 8, 0, [v, 0])).unwrap().buttons;
        assert_eq!(l2(&mut d, 180), Buttons::NONE, "0.706: not yet");
        assert_eq!(l2(&mut d, 192), Buttons::L2, "0.753");
        assert_eq!(l2(&mut d, 170), Buttons::L2, "0.667: still");
        assert_eq!(l2(&mut d, 165), Buttons::NONE, "0.647: let go");
        assert_eq!(l2(&mut d, 180), Buttons::NONE);
    }
}
