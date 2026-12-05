//! Which key is each of the pad's buttons and stick directions. The
//! defaults are [`Bindings::DEFAULT`]; the game's settings give the rest
//! ([`Bindings::from_fn`]).

use piney_input::Buttons;

use super::keycaps::{Keycap, Named};

/// A stick direction, in the order the bindings keep them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    pub const ALL: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];
}

/// What a key can be bound to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    Button(Buttons),
    LeftStick(Dir),
    RightStick(Dir),
}

/// The keys for the pad's buttons and stick directions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bindings {
    pub(super) buttons: [(Option<Keycap>, Buttons); 16],
    pub(super) left: [Option<Keycap>; 4],
    pub(super) right: [Option<Keycap>; 4],
}

const fn ch(c: char) -> Option<Keycap> {
    Some(Keycap::Char(c))
}

const fn named(n: Named) -> Option<Keycap> {
    Some(Keycap::Named(n))
}

impl Bindings {
    /// Arrows the D-pad, Enter Cross (confirm), X A S the other face
    /// buttons, Q W 1 2 the shoulders, Tab Start, Backspace Select, C V L3
    /// R3, I K J L the right stick; the left stick none. A button has one
    /// key, so Z, Cross's key before Enter, is free.
    pub const DEFAULT: Bindings = Bindings {
        buttons: [
            (named(Named::Up), Buttons::UP),
            (named(Named::Down), Buttons::DOWN),
            (named(Named::Left), Buttons::LEFT),
            (named(Named::Right), Buttons::RIGHT),
            (named(Named::Enter), Buttons::CROSS),
            (ch('x'), Buttons::CIRCLE),
            (ch('a'), Buttons::SQUARE),
            (ch('s'), Buttons::TRIANGLE),
            (ch('q'), Buttons::L1),
            (ch('w'), Buttons::R1),
            (ch('1'), Buttons::L2),
            (ch('2'), Buttons::R2),
            (named(Named::Tab), Buttons::START),
            (named(Named::Backspace), Buttons::SELECT),
            (ch('c'), Buttons::L3),
            (ch('v'), Buttons::R3),
        ],
        left: [None; 4],
        right: [ch('i'), ch('k'), ch('j'), ch('l')],
    };

    /// Each button and stick direction given its key by `key`.
    pub fn from_fn(mut key: impl FnMut(Bound) -> Option<Keycap>) -> Bindings {
        Bindings {
            buttons: Bindings::DEFAULT.buttons.map(|(_, b)| (key(Bound::Button(b)), b)),
            left: Dir::ALL.map(|d| key(Bound::LeftStick(d))),
            right: Dir::ALL.map(|d| key(Bound::RightStick(d))),
        }
    }

    /// The key bound to `b`; None for none (or a button not one of the
    /// pad's sixteen).
    pub const fn key(&self, b: Bound) -> Option<Keycap> {
        match b {
            Bound::Button(bits) => {
                let mut i = 0;
                while i < self.buttons.len() {
                    if self.buttons[i].1.0 == bits.0 {
                        return self.buttons[i].0;
                    }
                    i += 1;
                }
                None
            }
            Bound::LeftStick(d) => self.left[d as usize],
            Bound::RightStick(d) => self.right[d as usize],
        }
    }
}

impl Default for Bindings {
    fn default() -> Bindings {
        Bindings::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A binding read back as given, every target once.
    #[test]
    fn from_fn_and_key_agree() {
        let b = Bindings::from_fn(|t| Bindings::DEFAULT.key(t));
        assert_eq!(b, Bindings::DEFAULT);
        assert_eq!(b.key(Bound::Button(Buttons::CROSS)), named(Named::Enter));
        assert_eq!(b.key(Bound::RightStick(Dir::Down)), ch('k'));
        assert_eq!(b.key(Bound::LeftStick(Dir::Up)), None);
        assert_eq!(b.key(Bound::Button(Buttons::NONE)), None);
    }
}
