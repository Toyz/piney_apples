//! The player's sensitivity settings, applied to the PS2 pad's stick bytes
//! before the game sees them: each stick's sensitivity and dead zone (after
//! the guard), and how far a stick key pushes its stick. The defaults are
//! the identity: every byte as it was without them.

/// One stick's sensitivity and dead zone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stick {
    /// The push from the centre times this; 1 is the pad as it is.
    pub sensitivity: f32,
    /// A push shorter than this share of full is none; 0 is none at all.
    pub deadzone: f32,
}

impl Default for Stick {
    fn default() -> Stick {
        Stick { sensitivity: 1.0, deadzone: 0.0 }
    }
}

impl Stick {
    /// The stick's two bytes (128 the centre) through the dead zone, round
    /// (a diagonal is as long as a straight push), then the sensitivity,
    /// each byte kept in 0..=255.
    pub fn apply(&self, x: u8, y: u8) -> (u8, u8) {
        let (dx, dy) = (f32::from(x) - 128.0, f32::from(y) - 128.0);
        if self.deadzone > 0.0 && dx.hypot(dy) < self.deadzone * 128.0 {
            return (128, 128);
        }
        (scale(dx, self.sensitivity), scale(dy, self.sensitivity))
    }
}

/// `128 + d * k` as a byte.
fn scale(d: f32, k: f32) -> u8 {
    (128.0 + (d * k).round()).clamp(0.0, 255.0) as u8
}

/// Everything the player tunes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    pub left: Stick,
    pub right: Stick,
    /// How far the left stick's keys push it: 1 all the way (Kite runs).
    pub left_keys: f32,
    /// How far the right stick's keys push it: the camera's speed.
    pub right_keys: f32,
}

impl Default for Tuning {
    fn default() -> Tuning {
        Tuning { left: Stick::default(), right: Stick::default(), left_keys: 1.0, right_keys: 1.0 }
    }
}

/// A stick's bytes from its keys (0, 128 or 255 each) pushed `strength`
/// of the way.
pub fn key_push((x, y): (u8, u8), strength: f32) -> (u8, u8) {
    (scale(f32::from(x) - 128.0, strength), scale(f32::from(y) - 128.0, strength))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The defaults change no byte.
    #[test]
    fn the_defaults_are_the_identity() {
        let s = Stick::default();
        for x in 0..=255u8 {
            for y in [0, 1, 64, 127, 128, 129, 200, 255] {
                assert_eq!(s.apply(x, y), (x, y));
            }
        }
        for b in [(0, 0), (128, 128), (255, 0), (128, 255)] {
            assert_eq!(key_push(b, 1.0), b);
        }
    }

    #[test]
    fn sensitivity_scales_then_clamps() {
        let s = Stick { sensitivity: 0.5, deadzone: 0.0 };
        assert_eq!(s.apply(255, 0), (192, 64));
        assert_eq!(s.apply(128, 129), (128, 129), "half of 1 rounds to 1");
        let s = Stick { sensitivity: 2.0, deadzone: 0.0 };
        assert_eq!(s.apply(200, 60), (255, 0));
        assert_eq!(s.apply(140, 120), (152, 112));
    }

    /// The dead zone is round and centres what is inside it, keeping what
    /// is outside as it is.
    #[test]
    fn the_dead_zone() {
        let s = Stick { sensitivity: 1.0, deadzone: 0.25 };
        assert_eq!(s.apply(129, 129), (128, 128), "a drifting stick at rest");
        assert_eq!(s.apply(150, 150), (128, 128), "31 out on the diagonal, under 32");
        assert_eq!(s.apply(161, 128), (161, 128));
        assert_eq!(s.apply(150, 160), (150, 160), "38 out, past the zone");
    }

    #[test]
    fn keys_part_way() {
        assert_eq!(key_push((255, 0), 0.5), (192, 64));
        assert_eq!(key_push((128, 0), 0.25), (128, 96));
    }
}
