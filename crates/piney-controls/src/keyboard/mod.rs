//! The keyboard as the PS2 pad: the keys held, read through the bindings
//! ([`Bindings`]: which key is each button and stick direction), each key
//! by what is printed on it ([`Keycap`], from winit's events by [`events`]).

pub mod bindings;
pub mod events;
pub mod keycaps;

use std::collections::HashMap;

use piney_input::Buttons;
use winit::keyboard::{KeyCode, PhysicalKey};

pub use bindings::{Bindings, Bound, Dir};
pub use events::{keycap, us_keycap};
pub use keycaps::{Keycap, Named};

/// Keys held (each by its place, with the key it was when pressed, so a
/// Shift let go first does not strand it), read through the bindings.
#[derive(Default)]
pub struct Keyboard {
    held: HashMap<KeyCode, Keycap>,
    binds: Bindings,
}

impl Keyboard {
    pub fn new(binds: Bindings) -> Keyboard {
        Keyboard { held: HashMap::new(), binds }
    }

    /// Nothing held (the window lost the keys, or a prompt took them).
    pub fn release_all(&mut self) {
        self.held.clear();
    }

    pub fn key(&mut self, key: PhysicalKey, cap: Option<Keycap>, pressed: bool) {
        let PhysicalKey::Code(code) = key else { return };
        match (pressed, cap) {
            (true, Some(cap)) => {
                self.held.insert(code, cap);
            }
            _ => {
                self.held.remove(&code);
            }
        }
    }

    fn down(&self, k: Option<Keycap>) -> bool {
        k.is_some_and(|k| self.held.values().any(|&h| h == k))
    }

    /// Whether `k` is held: a key of the port's own (fast-forward's), not
    /// one of the pad's.
    pub fn holds(&self, k: Keycap) -> bool {
        self.down(Some(k))
    }

    /// Whether any key of the pad's is held.
    pub fn in_use(&self) -> bool {
        !self.buttons().is_empty() || self.left_stick().is_some() || self.right_stick().is_some()
    }

    pub fn buttons(&self) -> Buttons {
        self.binds.buttons.iter().filter(|(k, _)| self.down(*k)).fold(Buttons::NONE, |b, &(_, bits)| b | bits)
    }

    /// A stick from its keys as the pad's bytes (a diagonal in the corner,
    /// as a DualShock 2's saturates), or None with none held.
    fn stick(&self, keys: &[Option<Keycap>; 4]) -> Option<(u8, u8)> {
        const DIRS: [(i32, i32); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];
        let held = keys.iter().zip(DIRS).filter(|(k, _)| self.down(**k));
        let (n, x, y) = held.fold((0, 0, 0), |(n, x, y), (_, (dx, dy))| (n + 1, x + dx, y + dy));
        let byte = |v: i32| match v.signum() {
            -1 => 0,
            1 => 255,
            _ => 128,
        };
        (n > 0).then(|| (byte(x), byte(y)))
    }

    pub fn left_stick(&self) -> Option<(u8, u8)> {
        self.stick(&self.binds.left)
    }

    pub fn right_stick(&self) -> Option<(u8, u8)> {
        self.stick(&self.binds.right)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read;

    fn press(k: &mut Keyboard, code: KeyCode, down: bool) {
        k.key(PhysicalKey::Code(code), us_keycap(code), down);
    }

    #[test]
    fn the_right_stick_on_the_keyboard() {
        let mut k = Keyboard::default();
        assert_eq!(k.right_stick(), None);
        press(&mut k, KeyCode::KeyI, true);
        assert_eq!(k.right_stick(), Some((128, 0)));
        press(&mut k, KeyCode::KeyL, true);
        assert_eq!(k.right_stick(), Some((255, 0)));
        press(&mut k, KeyCode::KeyK, true);
        assert_eq!(k.right_stick(), Some((255, 128)), "up and down cancel");
        press(&mut k, KeyCode::KeyI, false);
        press(&mut k, KeyCode::KeyL, false);
        assert_eq!(k.right_stick(), Some((128, 255)));
        let raw = read(&k, None, None, &crate::Tuning::default(), None);
        assert_eq!((raw.lx, raw.ly, raw.rx, raw.ry), (128, 128, 128, 255));
    }

    /// The defaults are the keys the game always had.
    #[test]
    fn the_default_keys() {
        let mut k = Keyboard::default();
        for (code, b) in [
            (KeyCode::ArrowUp, Buttons::UP),
            (KeyCode::Enter, Buttons::CROSS),
            (KeyCode::KeyX, Buttons::CIRCLE),
            (KeyCode::KeyA, Buttons::SQUARE),
            (KeyCode::KeyS, Buttons::TRIANGLE),
            (KeyCode::KeyQ, Buttons::L1),
            (KeyCode::KeyW, Buttons::R1),
            (KeyCode::Digit1, Buttons::L2),
            (KeyCode::Digit2, Buttons::R2),
            (KeyCode::Tab, Buttons::START),
            (KeyCode::Backspace, Buttons::SELECT),
            (KeyCode::KeyC, Buttons::L3),
            (KeyCode::KeyV, Buttons::R3),
        ] {
            press(&mut k, code, true);
            assert_eq!(k.buttons(), b, "{code:?}");
            press(&mut k, code, false);
        }
        assert_eq!(k.left_stick(), None, "the left stick has no keys by default");
        press(&mut k, KeyCode::KeyZ, true);
        assert_eq!(k.buttons(), Buttons::NONE, "Z is free");
    }
}
