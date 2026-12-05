//! Keyboard and gamepad to what a PS2 pad reports ([`Raw`]); the game reads
//! that as `ccPad::Read` does ([`piney_input::Pad`]).
//! Keyboard: each button and stick direction on the key the settings give
//! it ([`Bindings`], the Keyboard section; by default the keys the game
//! always had). Gamepad: through [`piney_pads`] (gilrs's pads and our own
//! HID reading of Sony's), buttons where a DualShock 2 has them; one pad is
//! read, the last moved.

use std::collections::HashMap;
use std::time::Instant;

use gilrs::Gilrs;
use piney_input::{Buttons, Raw};
pub use piney_pads::Pads;
use winit::event::KeyEvent;
use winit::keyboard::{Key as Logical, KeyCode, NamedKey, PhysicalKey};

use crate::settings::keys::{Keycap, Named};
use crate::settings::{Key, Settings};

/// The settings' keys for the pad's buttons.
const BUTTON_KEYS: [(Key, Buttons); 16] = [
    (Key::KeyUp, Buttons::UP),
    (Key::KeyDown, Buttons::DOWN),
    (Key::KeyLeft, Buttons::LEFT),
    (Key::KeyRight, Buttons::RIGHT),
    (Key::KeyCross, Buttons::CROSS),
    (Key::KeyCircle, Buttons::CIRCLE),
    (Key::KeySquare, Buttons::SQUARE),
    (Key::KeyTriangle, Buttons::TRIANGLE),
    (Key::KeyL1, Buttons::L1),
    (Key::KeyR1, Buttons::R1),
    (Key::KeyL2, Buttons::L2),
    (Key::KeyR2, Buttons::R2),
    (Key::KeyStart, Buttons::START),
    (Key::KeySelect, Buttons::SELECT),
    (Key::KeyL3, Buttons::L3),
    (Key::KeyR3, Buttons::R3),
];

/// Each stick's keys: up, down, left, right.
const LEFT_STICK_KEYS: [Key; 4] =
    [Key::KeyLeftStickUp, Key::KeyLeftStickDown, Key::KeyLeftStickLeft, Key::KeyLeftStickRight];
const RIGHT_STICK_KEYS: [Key; 4] =
    [Key::KeyRightStickUp, Key::KeyRightStickDown, Key::KeyRightStickLeft, Key::KeyRightStickRight];

/// The keys for the pad's buttons and stick directions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bindings {
    buttons: [(Option<Keycap>, Buttons); 16],
    left: [Option<Keycap>; 4],
    right: [Option<Keycap>; 4],
}

impl Bindings {
    pub fn of(s: &Settings) -> Bindings {
        Bindings {
            buttons: BUTTON_KEYS.map(|(k, b)| (s.get(k).as_key(), b)),
            left: LEFT_STICK_KEYS.map(|k| s.get(k).as_key()),
            right: RIGHT_STICK_KEYS.map(|k| s.get(k).as_key()),
        }
    }
}

impl Default for Bindings {
    fn default() -> Bindings {
        Bindings::of(&Settings::default())
    }
}

/// The key `event` is, for the bindings: what is printed on it in the
/// layout (winit's key without modifiers, so Shift+Z is still Z), else, for
/// a layout without Latin letters, the key in the same place on a US one.
pub fn keycap(event: &KeyEvent) -> Option<Keycap> {
    #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
    let logical = winit::platform::modifier_supplement::KeyEventExtModifierSupplement::key_without_modifiers(event);
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    let logical = event.logical_key.clone();
    let by_name = match &logical {
        Logical::Named(n) => named(*n),
        Logical::Character(c) => {
            let mut chars = c.chars();
            match (chars.next(), chars.next()) {
                (Some(ch), None) => Keycap::of_char(ch),
                _ => None,
            }
        }
        _ => None,
    };
    match event.physical_key {
        PhysicalKey::Code(code) => by_name.or_else(|| us_keycap(code)),
        PhysicalKey::Unidentified(_) => by_name,
    }
}

fn named(n: NamedKey) -> Option<Keycap> {
    Some(Keycap::Named(match n {
        NamedKey::Space => Named::Space,
        NamedKey::Enter => Named::Enter,
        NamedKey::Backspace => Named::Backspace,
        NamedKey::Tab => Named::Tab,
        NamedKey::ArrowUp => Named::Up,
        NamedKey::ArrowDown => Named::Down,
        NamedKey::ArrowLeft => Named::Left,
        NamedKey::ArrowRight => Named::Right,
        NamedKey::Home => Named::Home,
        NamedKey::End => Named::End,
        NamedKey::PageUp => Named::PageUp,
        NamedKey::PageDown => Named::PageDown,
        NamedKey::Insert => Named::Insert,
        NamedKey::Delete => Named::Delete,
        NamedKey::Shift => Named::Shift,
        NamedKey::Control => Named::Control,
        _ => return None,
    }))
}

/// The key at `code`'s place on a US layout.
pub fn us_keycap(code: KeyCode) -> Option<Keycap> {
    const LETTERS: [KeyCode; 26] = [
        KeyCode::KeyA,
        KeyCode::KeyB,
        KeyCode::KeyC,
        KeyCode::KeyD,
        KeyCode::KeyE,
        KeyCode::KeyF,
        KeyCode::KeyG,
        KeyCode::KeyH,
        KeyCode::KeyI,
        KeyCode::KeyJ,
        KeyCode::KeyK,
        KeyCode::KeyL,
        KeyCode::KeyM,
        KeyCode::KeyN,
        KeyCode::KeyO,
        KeyCode::KeyP,
        KeyCode::KeyQ,
        KeyCode::KeyR,
        KeyCode::KeyS,
        KeyCode::KeyT,
        KeyCode::KeyU,
        KeyCode::KeyV,
        KeyCode::KeyW,
        KeyCode::KeyX,
        KeyCode::KeyY,
        KeyCode::KeyZ,
    ];
    const DIGITS: [KeyCode; 10] = [
        KeyCode::Digit0,
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    if let Some(i) = LETTERS.iter().position(|&c| c == code) {
        return Keycap::of_char(char::from(b'a' + i as u8));
    }
    if let Some(i) = DIGITS.iter().position(|&c| c == code) {
        return Keycap::of_char(char::from(b'0' + i as u8));
    }
    let mark = match code {
        KeyCode::Minus => '-',
        KeyCode::Equal => '=',
        KeyCode::BracketLeft => '[',
        KeyCode::BracketRight => ']',
        KeyCode::Backslash => '\\',
        KeyCode::Semicolon => ';',
        KeyCode::Quote => '\'',
        KeyCode::Comma => ',',
        KeyCode::Period => '.',
        KeyCode::Slash => '/',
        _ => {
            return Some(Keycap::Named(match code {
                KeyCode::Space => Named::Space,
                KeyCode::Enter | KeyCode::NumpadEnter => Named::Enter,
                KeyCode::Backspace => Named::Backspace,
                KeyCode::Tab => Named::Tab,
                KeyCode::ArrowUp => Named::Up,
                KeyCode::ArrowDown => Named::Down,
                KeyCode::ArrowLeft => Named::Left,
                KeyCode::ArrowRight => Named::Right,
                KeyCode::Home => Named::Home,
                KeyCode::End => Named::End,
                KeyCode::PageUp => Named::PageUp,
                KeyCode::PageDown => Named::PageDown,
                KeyCode::Insert => Named::Insert,
                KeyCode::Delete => Named::Delete,
                KeyCode::ShiftLeft | KeyCode::ShiftRight => Named::Shift,
                KeyCode::ControlLeft | KeyCode::ControlRight => Named::Control,
                _ => return None,
            }));
        }
    };
    Keycap::of_char(mark)
}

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

/// This frame's report: the keyboard and the pad read ([`Pads`]) together,
/// a stick's keys over the pad's stick. With `log`, what was read is
/// described there for the pad log ([`Pads::frame_line`]).
pub fn read(keyboard: &Keyboard, pads: Option<&mut Pads>, log: Option<&mut String>) -> Raw {
    let mut raw = Raw { buttons: keyboard.buttons(), ..Raw::default() };
    if let Some(pads) = pads {
        if let Some(input) = pads.poll(Instant::now()) {
            let pad = piney_pads::raw::raw(&input);
            raw = Raw { buttons: raw.buttons | pad.buttons, ..pad };
        }
        if let Some(log) = log {
            *log = pads.frame_line();
        }
    }
    if let Some((x, y)) = keyboard.left_stick() {
        (raw.lx, raw.ly) = (x, y);
    }
    if let Some((x, y)) = keyboard.right_stick() {
        (raw.rx, raw.ry) = (x, y);
    }
    raw
}

/// Buttons by name, for scripted presses: `cross`, `circle`, `square`,
/// `triangle`, `up`, `down`, `left`, `right`, `start`, `select`, `l1`,
/// `r1`, `l2`, `r2`, `l3`, `r3`.
pub fn button(name: &str) -> Option<Buttons> {
    Some(match name {
        "cross" | "x" => Buttons::CROSS,
        "circle" | "o" => Buttons::CIRCLE,
        "square" => Buttons::SQUARE,
        "triangle" => Buttons::TRIANGLE,
        "up" => Buttons::UP,
        "down" => Buttons::DOWN,
        "left" => Buttons::LEFT,
        "right" => Buttons::RIGHT,
        "start" => Buttons::START,
        "select" => Buttons::SELECT,
        "l1" => Buttons::L1,
        "r1" => Buttons::R1,
        "l2" => Buttons::L2,
        "r2" => Buttons::R2,
        "l3" => Buttons::L3,
        "r3" => Buttons::R3,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let raw = read(&k, None, None);
        assert_eq!((raw.lx, raw.ly, raw.rx, raw.ry), (128, 128, 128, 255));
    }

    /// The defaults are the keys the game always had.
    #[test]
    fn the_default_keys() {
        let mut k = Keyboard::default();
        for (code, b) in [
            (KeyCode::ArrowUp, Buttons::UP),
            (KeyCode::KeyZ, Buttons::CROSS),
            (KeyCode::KeyX, Buttons::CIRCLE),
            (KeyCode::KeyA, Buttons::SQUARE),
            (KeyCode::KeyS, Buttons::TRIANGLE),
            (KeyCode::KeyQ, Buttons::L1),
            (KeyCode::KeyW, Buttons::R1),
            (KeyCode::Digit1, Buttons::L2),
            (KeyCode::Digit2, Buttons::R2),
            (KeyCode::Enter, Buttons::START),
            (KeyCode::Backspace, Buttons::SELECT),
            (KeyCode::KeyC, Buttons::L3),
            (KeyCode::KeyV, Buttons::R3),
        ] {
            press(&mut k, code, true);
            assert_eq!(k.buttons(), b, "{code:?}");
            press(&mut k, code, false);
        }
        assert_eq!(k.left_stick(), None, "the left stick has no keys by default");
    }

    /// Keys from the file: WASD on the left stick, Cross on Space, and a
    /// key taken from Square leaves it with none.
    #[test]
    fn keys_from_the_settings() {
        let s = Settings::read(
            "key_left_stick_up = \"w\"\nkey_left_stick_left = \"a\"\nkey_cross = \"space\"\nkey_square = \"none\"\nkey_r1 = \"e\"\n",
        );
        let mut k = Keyboard::new(Bindings::of(&s));
        press(&mut k, KeyCode::KeyW, true);
        press(&mut k, KeyCode::KeyA, true);
        assert_eq!(k.left_stick(), Some((0, 0)));
        assert_eq!(k.buttons(), Buttons::NONE, "A is no longer Square");
        press(&mut k, KeyCode::Space, true);
        assert_eq!(k.buttons(), Buttons::CROSS);
        let raw = read(&k, None, None);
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
}

/// The pad's two motors on the gamepad, through gilrs' force feedback:
/// the large motor as its strong rumble (at the power's share of full),
/// the small one as its weak rumble (on or off). Each is an effect that
/// plays until stopped.
pub struct Rumble {
    strong: gilrs::ff::Effect,
    weak: gilrs::ff::Effect,
}

impl Rumble {
    /// The first connected gamepad that takes force feedback; None without
    /// one.
    pub fn new(gilrs: &mut Gilrs) -> Option<Rumble> {
        use gilrs::ff::{BaseEffect, BaseEffectType, EffectBuilder, Replay, Ticks};
        let id = gilrs.gamepads().find(|(_, p)| p.is_connected() && p.is_ff_supported()).map(|(id, _)| id)?;
        let effect = |kind: BaseEffectType, gilrs: &mut Gilrs| {
            EffectBuilder::new()
                .add_effect(BaseEffect {
                    kind,
                    scheduling: Replay { play_for: Ticks::from_ms(1000), ..Default::default() },
                    ..Default::default()
                })
                .gamepads(&[id])
                .finish(gilrs)
                .map_err(|e| eprintln!("rumble: {e}"))
                .ok()
        };
        let strong = effect(BaseEffectType::Strong { magnitude: u16::MAX }, gilrs)?;
        let weak = effect(BaseEffectType::Weak { magnitude: u16::MAX }, gilrs)?;
        Some(Rumble { strong, weak })
    }

    /// What `scePadSetActDirect` sends: the motors as they are to run.
    pub fn set(&self, m: piney_input::actuator::Motors) {
        let r = if m.large > 0 {
            self.strong.set_gain(f32::from(m.large) / 255.0).and_then(|_| self.strong.play())
        } else {
            self.strong.stop()
        };
        let r = r.and_then(|_| if m.small { self.weak.play() } else { self.weak.stop() });
        if let Err(e) = r {
            eprintln!("rumble: {e}");
        }
    }
}

#[cfg(test)]
mod rumble_tests {
    /// By hand, with a pad connected: `cargo test -p piney-game
    /// rumble_on_the_pad -- --ignored --nocapture` rumbles it (the large
    /// motor at 160, then both, then off) and prints what gilrs reports.
    #[test]
    #[ignore]
    fn rumble_on_the_pad() {
        let mut gilrs = gilrs::Gilrs::new().expect("gilrs");
        for (id, p) in gilrs.gamepads() {
            eprintln!("{id}: {} connected {} ff {}", p.name(), p.is_connected(), p.is_ff_supported());
        }
        let r = super::Rumble::new(&mut gilrs).expect("no pad with force feedback");
        let wait = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
        r.set(piney_input::actuator::Motors { small: false, large: 160 });
        wait(500);
        r.set(piney_input::actuator::Motors { small: true, large: 255 });
        wait(500);
        r.set(piney_input::actuator::Motors::default());
        wait(200);
    }
}
