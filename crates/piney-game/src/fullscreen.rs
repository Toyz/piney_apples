//! Not the game's: the window filling its screen, borderless (winit's
//! `Fullscreen::Borderless` on the monitor the window is on). F11 or
//! Alt+Enter switches it and the choice is kept (`fullscreen` in
//! `settings.toml`); the pointer is hidden while it fills the screen, unless
//! the console (which has a scroll bar) is open. Escape still asks to quit.

use winit::keyboard::KeyCode;
use winit::window::{Fullscreen, Window};

/// Whether a key (with Alt held or not) is the window's switch: F11, or
/// Enter with Alt. Such a key never reaches the game's pad, so Alt+Enter
/// does not press Start.
pub fn is_switch(code: KeyCode, alt: bool) -> bool {
    matches!(code, KeyCode::F11) || alt && matches!(code, KeyCode::Enter | KeyCode::NumpadEnter)
}

/// `window` filling its screen or not, the pointer hidden while it does
/// unless `pointer` wants it.
pub fn set(window: &Window, on: bool, pointer: bool) {
    if window.fullscreen().is_some() != on {
        window.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
    }
    window.set_cursor_visible(!on || pointer);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// F11 and Alt+Enter are the window's; Enter alone is Start's, and Alt
    /// with another key is nothing of the window's.
    #[test]
    fn the_switch_keys() {
        assert!(is_switch(KeyCode::F11, false));
        assert!(is_switch(KeyCode::F11, true));
        assert!(is_switch(KeyCode::Enter, true));
        assert!(is_switch(KeyCode::NumpadEnter, true));
        assert!(!is_switch(KeyCode::Enter, false));
        assert!(!is_switch(KeyCode::KeyZ, true));
        assert!(!is_switch(KeyCode::Escape, false));
    }

    /// Alt+Enter does not leak: the keyboard the game reads never sees the
    /// Enter it swallows, so Cross (Enter's button) stays up.
    #[test]
    fn alt_enter_is_not_cross() {
        use winit::keyboard::PhysicalKey;
        let mut keys = piney_controls::Keyboard::default();
        for (code, pressed) in [(KeyCode::Enter, true), (KeyCode::Enter, false)] {
            if !is_switch(code, true) {
                keys.key(PhysicalKey::Code(code), piney_controls::keyboard::us_keycap(code), pressed);
            }
            assert_eq!(keys.buttons(), piney_input::Buttons::NONE);
        }
        keys.key(PhysicalKey::Code(KeyCode::Enter), piney_controls::keyboard::us_keycap(KeyCode::Enter), true);
        assert_eq!(keys.buttons(), piney_input::Buttons::CROSS, "Enter alone is Cross");
    }
}
