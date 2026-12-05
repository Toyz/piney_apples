//! The Keyboard section's rows as piney-controls' bindings: which setting
//! holds the key for which of the pad's buttons and stick directions.

use piney_controls::keyboard::{Bindings, Bound, Dir};
use piney_input::Buttons;

use super::{Key, Settings};

/// Each Keyboard setting and what its key is bound to.
pub const KEYS: [(Key, Bound); 24] = [
    (Key::KeyUp, Bound::Button(Buttons::UP)),
    (Key::KeyDown, Bound::Button(Buttons::DOWN)),
    (Key::KeyLeft, Bound::Button(Buttons::LEFT)),
    (Key::KeyRight, Bound::Button(Buttons::RIGHT)),
    (Key::KeyCross, Bound::Button(Buttons::CROSS)),
    (Key::KeyCircle, Bound::Button(Buttons::CIRCLE)),
    (Key::KeySquare, Bound::Button(Buttons::SQUARE)),
    (Key::KeyTriangle, Bound::Button(Buttons::TRIANGLE)),
    (Key::KeyL1, Bound::Button(Buttons::L1)),
    (Key::KeyR1, Bound::Button(Buttons::R1)),
    (Key::KeyL2, Bound::Button(Buttons::L2)),
    (Key::KeyR2, Bound::Button(Buttons::R2)),
    (Key::KeyL3, Bound::Button(Buttons::L3)),
    (Key::KeyR3, Bound::Button(Buttons::R3)),
    (Key::KeyStart, Bound::Button(Buttons::START)),
    (Key::KeySelect, Bound::Button(Buttons::SELECT)),
    (Key::KeyLeftStickUp, Bound::LeftStick(Dir::Up)),
    (Key::KeyLeftStickDown, Bound::LeftStick(Dir::Down)),
    (Key::KeyLeftStickLeft, Bound::LeftStick(Dir::Left)),
    (Key::KeyLeftStickRight, Bound::LeftStick(Dir::Right)),
    (Key::KeyRightStickUp, Bound::RightStick(Dir::Up)),
    (Key::KeyRightStickDown, Bound::RightStick(Dir::Down)),
    (Key::KeyRightStickLeft, Bound::RightStick(Dir::Left)),
    (Key::KeyRightStickRight, Bound::RightStick(Dir::Right)),
];

/// What the Keyboard setting `k` binds (for the table's defaults).
pub const fn bound(k: Key) -> Bound {
    let mut i = 0;
    while i < KEYS.len() {
        if KEYS[i].0 as usize == k as usize {
            return KEYS[i].1;
        }
        i += 1;
    }
    panic!("not a Keyboard setting")
}

/// The keys the settings give.
pub fn bindings(s: &Settings) -> Bindings {
    Bindings::from_fn(|b| KEYS.iter().find(|(_, x)| *x == b).and_then(|&(k, _)| s.get(k).as_key()))
}

#[cfg(test)]
mod tests {
    use piney_controls::keyboard::{Keyboard, Keycap, us_keycap};
    use winit::keyboard::{KeyCode, PhysicalKey};

    use super::*;

    fn press(k: &mut Keyboard, code: KeyCode, down: bool) {
        k.key(PhysicalKey::Code(code), us_keycap(code), down);
    }

    /// The file's defaults are piney-controls' own.
    #[test]
    fn the_defaults_are_the_keyboards() {
        assert_eq!(bindings(&Settings::default()), Bindings::DEFAULT);
    }

    /// Keys from the file: WASD on the left stick, Cross on Space, and a
    /// key taken from Square leaves it with none.
    #[test]
    fn keys_from_the_settings() {
        let s = Settings::read(
            "key_left_stick_up = \"w\"\nkey_left_stick_left = \"a\"\nkey_cross = \"space\"\nkey_square = \"none\"\nkey_r1 = \"e\"\n",
        );
        let mut k = Keyboard::new(bindings(&s));
        press(&mut k, KeyCode::KeyW, true);
        press(&mut k, KeyCode::KeyA, true);
        assert_eq!(k.left_stick(), Some((0, 0)));
        assert_eq!(k.buttons(), Buttons::NONE, "A is no longer Square");
        press(&mut k, KeyCode::Space, true);
        assert_eq!(k.buttons(), Buttons::CROSS);
        let raw = piney_controls::read(&k, None, None, &piney_controls::Tuning::default(), None);
        assert_eq!((raw.lx, raw.ly, raw.buttons), (0, 0, Buttons::CROSS));
        // A key let go after the modifier that changed what it printed is
        // still let go: it is held by its place.
        k.key(PhysicalKey::Code(KeyCode::KeyE), Some(Keycap::Char('e')), true);
        assert!(k.buttons().contains(Buttons::R1));
        k.key(PhysicalKey::Code(KeyCode::KeyE), None, false);
        assert!(!k.buttons().contains(Buttons::R1));
        k.release_all();
        assert_eq!(k.buttons(), Buttons::NONE);
    }

    /// Enter for Cross and Tab for Start are the defaults; a player's own
    /// line keeps its key, and the default row on that key has none.
    #[test]
    fn a_players_own_key_stays_theirs() {
        let mut k = Keyboard::new(bindings(&Settings::default()));
        for (code, b) in [(KeyCode::Enter, Buttons::CROSS), (KeyCode::Tab, Buttons::START)] {
            press(&mut k, code, true);
            assert_eq!(k.buttons(), b, "{code:?}");
            press(&mut k, code, false);
        }
        let s = Settings::read("key_start = \"enter\"\nkey_select = \"tab\"\n");
        assert_eq!(s.get(Key::KeyCross).as_key(), None);
        assert_eq!(s.get(Key::KeyStart).as_key(), Keycap::parse("enter").flatten());
        let mut k = Keyboard::new(bindings(&s));
        for (code, b) in [(KeyCode::Enter, Buttons::START), (KeyCode::Tab, Buttons::SELECT)] {
            press(&mut k, code, true);
            assert_eq!(k.buttons(), b, "{code:?}");
            press(&mut k, code, false);
        }
    }
}
