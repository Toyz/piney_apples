//! One of the PS2 pad's sixteen buttons, by name: what the port's own pad
//! controls (fast-forward, the save states, the rewind) are bound to, and
//! how the settings file, the console and scripted presses name it.

use piney_input::Buttons;

/// A button of the pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PadButton {
    Cross,
    Circle,
    Square,
    Triangle,
    Up,
    Down,
    Left,
    Right,
    L1,
    R1,
    L2,
    R2,
    L3,
    R3,
    Start,
    Select,
}

impl PadButton {
    /// Every button, in the order a press of several at once is read.
    pub const ALL: [PadButton; 16] = [
        PadButton::Cross,
        PadButton::Circle,
        PadButton::Square,
        PadButton::Triangle,
        PadButton::Up,
        PadButton::Down,
        PadButton::Left,
        PadButton::Right,
        PadButton::L1,
        PadButton::R1,
        PadButton::L2,
        PadButton::R2,
        PadButton::L3,
        PadButton::R3,
        PadButton::Start,
        PadButton::Select,
    ];

    /// Its bit as the game's pad holds it.
    pub const fn bits(self) -> Buttons {
        match self {
            PadButton::Cross => Buttons::CROSS,
            PadButton::Circle => Buttons::CIRCLE,
            PadButton::Square => Buttons::SQUARE,
            PadButton::Triangle => Buttons::TRIANGLE,
            PadButton::Up => Buttons::UP,
            PadButton::Down => Buttons::DOWN,
            PadButton::Left => Buttons::LEFT,
            PadButton::Right => Buttons::RIGHT,
            PadButton::L1 => Buttons::L1,
            PadButton::R1 => Buttons::R1,
            PadButton::L2 => Buttons::L2,
            PadButton::R2 => Buttons::R2,
            PadButton::L3 => Buttons::L3,
            PadButton::R3 => Buttons::R3,
            PadButton::Start => Buttons::START,
            PadButton::Select => Buttons::SELECT,
        }
    }

    /// Its name in the settings file and the console: `cross`, `l3`.
    pub const fn name(self) -> &'static str {
        match self {
            PadButton::Cross => "cross",
            PadButton::Circle => "circle",
            PadButton::Square => "square",
            PadButton::Triangle => "triangle",
            PadButton::Up => "up",
            PadButton::Down => "down",
            PadButton::Left => "left",
            PadButton::Right => "right",
            PadButton::L1 => "l1",
            PadButton::R1 => "r1",
            PadButton::L2 => "l2",
            PadButton::R2 => "r2",
            PadButton::L3 => "l3",
            PadButton::R3 => "r3",
            PadButton::Start => "start",
            PadButton::Select => "select",
        }
    }

    /// As a player reads it: `Cross`, `L3`, `Left`.
    pub const fn label(self) -> &'static str {
        match self {
            PadButton::Cross => "Cross",
            PadButton::Circle => "Circle",
            PadButton::Square => "Square",
            PadButton::Triangle => "Triangle",
            PadButton::Up => "Up",
            PadButton::Down => "Down",
            PadButton::Left => "Left",
            PadButton::Right => "Right",
            PadButton::L1 => "L1",
            PadButton::R1 => "R1",
            PadButton::L2 => "L2",
            PadButton::R2 => "R2",
            PadButton::L3 => "L3",
            PadButton::R3 => "R3",
            PadButton::Start => "Start",
            PadButton::Select => "Select",
        }
    }

    /// The button `name` names (any case; `x` and `o` too).
    pub fn parse(name: &str) -> Option<PadButton> {
        match name.to_ascii_lowercase().as_str() {
            "x" => Some(PadButton::Cross),
            "o" => Some(PadButton::Circle),
            n => PadButton::ALL.into_iter().find(|b| b.name() == n),
        }
    }

    /// The button `bits` is, when it is exactly one.
    pub fn of(bits: Buttons) -> Option<PadButton> {
        PadButton::ALL.into_iter().find(|b| b.bits() == bits)
    }

    /// The first of [`PadButton::ALL`] that `held` has.
    pub fn first_in(held: Buttons) -> Option<PadButton> {
        PadButton::ALL.into_iter().find(|b| held.intersects(b.bits()))
    }

    /// The bit of a button that may be none.
    pub fn mask(b: Option<PadButton>) -> Buttons {
        b.map_or(Buttons::NONE, PadButton::bits)
    }

    /// Whether the game reads it: every button but the stick clicks (no
    /// part of the port tests L3 or R3).
    pub const fn game_reads(self) -> bool {
        !matches!(self, PadButton::L3 | PadButton::R3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every button is one bit, its own, and reads back by its name and
    /// its bit; the sixteen are the whole pad.
    #[test]
    fn names_and_bits() {
        let all = PadButton::ALL.into_iter().fold(Buttons::NONE, |a, b| a | b.bits());
        assert_eq!(all, Buttons(0xffff));
        for b in PadButton::ALL {
            assert_eq!(b.bits().bits().count_ones(), 1, "{b:?}");
            assert_eq!(PadButton::parse(b.name()), Some(b));
            assert_eq!(PadButton::parse(b.label()), Some(b));
            assert_eq!(PadButton::of(b.bits()), Some(b));
        }
        assert_eq!(PadButton::parse("x"), Some(PadButton::Cross));
        assert_eq!(PadButton::of(Buttons::L1 | Buttons::R1), None);
        assert_eq!(PadButton::of(Buttons::NONE), None);
        assert_eq!(PadButton::first_in(Buttons::R1 | Buttons::CROSS), Some(PadButton::Cross));
        assert_eq!(PadButton::first_in(Buttons::NONE), None);
        let unread: Vec<PadButton> = PadButton::ALL.into_iter().filter(|b| !b.game_reads()).collect();
        assert_eq!(unread, [PadButton::L3, PadButton::R3]);
    }
}
