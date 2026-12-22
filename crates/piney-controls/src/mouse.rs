//! The mouse camera: the mouse's motion as the right stick, off unless the
//! player turns it on. Each game frame takes the motion since the last
//! (`take`): its push is that motion times the sensitivity, kept within the
//! stick; a frame with no motion halves the last push, so the stick comes
//! back to the centre a few frames after the mouse stops rather than
//! flickering between frames the mouse sent nothing in. The pointer is held
//! only while the game has the window and nothing else wants the pointer.

use winit::window::{CursorGrabMode, Window};

/// Stick units (of 128) per count of the mouse at sensitivity 1.
const UNITS_PER_COUNT: f32 = 4.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MouseCamera {
    pub on: bool,
    /// 1 is [`UNITS_PER_COUNT`] stick units for each count.
    pub sensitivity: f32,
    pub invert_y: bool,
    /// Motion since the last frame, in the mouse's counts.
    pending: (f64, f64),
    /// The last frame's push, in stick units from the centre.
    push: (f32, f32),
}

impl MouseCamera {
    pub fn new(on: bool, sensitivity: f32, invert_y: bool) -> MouseCamera {
        MouseCamera { on, sensitivity, invert_y, ..MouseCamera::default() }
    }

    /// Raw motion from the mouse (counts, not the pointer's pixels).
    pub fn motion(&mut self, dx: f64, dy: f64) {
        self.pending.0 += dx;
        self.pending.1 += dy;
    }

    /// The pointer let go: nothing pending, the stick at rest.
    pub fn release(&mut self) {
        self.pending = (0.0, 0.0);
        self.push = (0.0, 0.0);
    }

    /// This frame's right stick, or None at rest (the pad's and the keys'
    /// stick then stand).
    pub fn take(&mut self) -> Option<(u8, u8)> {
        if !self.on {
            return None;
        }
        let (dx, dy) = std::mem::take(&mut self.pending);
        let k = self.sensitivity * UNITS_PER_COUNT;
        let follow = |d: f64, last: f32| {
            if d == 0.0 { (last / 2.0).trunc() } else { (d as f32 * k).clamp(-128.0, 127.0) }
        };
        let dy = if self.invert_y { -dy } else { dy };
        self.push = (follow(dx, self.push.0), follow(dy, self.push.1));
        let byte = |p: f32| (128.0 + p.round()).clamp(0.0, 255.0) as u8;
        (self.push != (0.0, 0.0)).then(|| (byte(self.push.0), byte(self.push.1)))
    }

    /// Whether the pointer is to be held: the camera on, the game's window
    /// in front, and neither the console nor the quit prompt open (they
    /// want the pointer, and Escape and F1 always get it back).
    pub fn wants_pointer(&self, focused: bool, console: bool, prompt: bool) -> bool {
        self.on && focused && !console && !prompt
    }
}

/// The pointer held in `window` and hidden, or let go. Locked where the
/// system can (Wayland, macOS), else kept inside the window (X11,
/// Windows); the motion comes as raw mouse events either way.
pub fn hold_pointer(window: &Window, hold: bool) -> Result<(), crate::ControlError> {
    let grab = if hold {
        window.set_cursor_grab(CursorGrabMode::Locked).or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined))
    } else {
        window.set_cursor_grab(CursorGrabMode::None)
    };
    grab.map_err(crate::ControlError::Pointer)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Motion pushes the stick, kept within it, and a frame without motion
    /// halves the push until it is back at the centre.
    #[test]
    fn motion_then_decay() {
        let mut m = MouseCamera::new(true, 1.0, false);
        m.motion(5.0, -2.0);
        m.motion(5.0, 0.0);
        assert_eq!(m.take(), Some((168, 120)), "10 and -2 counts, 4 units each");
        assert_eq!(m.take(), Some((148, 124)));
        assert_eq!(m.take(), Some((138, 126)));
        assert_eq!(m.take(), Some((133, 127)));
        let rest: Vec<_> = std::iter::from_fn(|| m.take()).collect();
        assert_eq!(rest, [(130, 128), (129, 128)]);
        assert_eq!(m.take(), None);
        m.motion(1000.0, 1000.0);
        assert_eq!(m.take(), Some((255, 255)), "kept within the stick");
        m.motion(-1000.0, 0.0);
        assert_eq!(m.take(), Some((0, 191)), "y halves from 127");
        m.release();
        assert_eq!(m.take(), None);
    }

    #[test]
    fn off_inverted_and_held() {
        let mut m = MouseCamera::new(false, 1.0, false);
        m.motion(10.0, 10.0);
        assert_eq!(m.take(), None, "off: no stick");
        assert!(!m.wants_pointer(true, false, false));
        let mut m = MouseCamera::new(true, 0.5, true);
        m.motion(0.0, 10.0);
        assert_eq!(m.take(), Some((128, 108)), "down is up, at half");
        assert!(m.wants_pointer(true, false, false));
        assert!(!m.wants_pointer(false, false, false), "another window in front");
        assert!(!m.wants_pointer(true, true, false), "the console open");
        assert!(!m.wants_pointer(true, false, true), "the quit prompt open");
    }
}
