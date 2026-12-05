//! The Controls and Keyboard sections' sensitivity rows as piney-controls'
//! tuning and mouse camera.

use piney_controls::MouseCamera;
use piney_controls::tuning::{Stick, Tuning};

use super::{Key, Settings};

/// The sticks' sensitivity and dead zones, and how far their keys push.
pub fn tuning(s: &Settings) -> Tuning {
    let f = |k: Key| s.get(k).as_float() as f32;
    Tuning {
        left: Stick { sensitivity: f(Key::LeftStickSensitivity), deadzone: f(Key::LeftStickDeadzone) },
        right: Stick { sensitivity: f(Key::RightStickSensitivity), deadzone: f(Key::RightStickDeadzone) },
        left_keys: f(Key::KeyLeftStickStrength),
        right_keys: f(Key::KeyRightStickStrength),
    }
}

/// The mouse camera, on or off as the settings say.
pub fn mouse(s: &Settings) -> MouseCamera {
    MouseCamera::new(
        s.get(Key::MouseCamera).as_bool(),
        s.get(Key::MouseSensitivity).as_float() as f32,
        s.get(Key::MouseInvertY).as_bool(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The file's defaults are the identity tuning and no mouse camera.
    #[test]
    fn the_defaults_change_nothing() {
        let s = Settings::default();
        assert_eq!(tuning(&s), Tuning::default());
        assert!(!mouse(&s).on);
    }

    #[test]
    fn the_rows_read() {
        let s = Settings::read(
            "left_stick_sensitivity = 0.5\nright_stick_deadzone = 0.2\nkey_left_stick_strength = 0.6\nmouse_camera = true\nmouse_invert_y = true\nmouse_sensitivity = 2\n",
        );
        let t = tuning(&s);
        assert_eq!((t.left.sensitivity, t.right.deadzone, t.left_keys, t.right_keys), (0.5, 0.2, 0.6, 1.0));
        let m = mouse(&s);
        assert!(m.on && m.invert_y);
        assert_eq!(m.sensitivity, 2.0);
    }
}
