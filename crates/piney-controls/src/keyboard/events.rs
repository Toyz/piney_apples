//! winit's key events as [`Keycap`]s: what is printed on the key, else its
//! place on a US layout.

use winit::event::KeyEvent;
use winit::keyboard::{Key as Logical, KeyCode, NamedKey, PhysicalKey};

use super::keycaps::{Keycap, Named};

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
        NamedKey::F2 => Named::F2,
        NamedKey::F3 => Named::F3,
        NamedKey::F4 => Named::F4,
        NamedKey::F5 => Named::F5,
        NamedKey::F6 => Named::F6,
        NamedKey::F7 => Named::F7,
        NamedKey::F8 => Named::F8,
        NamedKey::F9 => Named::F9,
        NamedKey::F10 => Named::F10,
        NamedKey::F12 => Named::F12,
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
                KeyCode::F2 => Named::F2,
                KeyCode::F3 => Named::F3,
                KeyCode::F4 => Named::F4,
                KeyCode::F5 => Named::F5,
                KeyCode::F6 => Named::F6,
                KeyCode::F7 => Named::F7,
                KeyCode::F8 => Named::F8,
                KeyCode::F9 => Named::F9,
                KeyCode::F10 => Named::F10,
                KeyCode::F12 => Named::F12,
                _ => return None,
            }));
        }
    };
    Keycap::of_char(mark)
}
