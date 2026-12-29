//! Not the game's: how much of a kind of sound the player wants, beside the
//! main, effects and music volumes the game has ([`Share`]).

/// A share in 256ths: all of it unless asked, which leaves the game's own
/// numbers alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Share(u16);

impl Share {
    pub const ALL: Share = Share(256);
    pub const NONE: Share = Share(0);

    /// `n` 256ths, held to 0 to 256.
    pub fn new(n: i32) -> Share {
        Share(n.clamp(0, 256) as u16)
    }

    /// This much of `volume`.
    pub fn of(self, volume: i64) -> i64 {
        (volume * i64::from(self.0)) >> 8
    }

    /// This much of the input's volume as the game sends it: the left side
    /// in the high half, the right in the low.
    pub(crate) fn of_sides(self, vol: u32) -> (u16, u16) {
        let side = |v: u32| self.of(i64::from(v & 0xffff)) as u16;
        (side(vol >> 16), side(vol))
    }
}

impl Default for Share {
    fn default() -> Share {
        Share::ALL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_of_a_volume_is_the_games_own_number() {
        assert!((0..=0x7fff).all(|v| Share::ALL.of(v) == v && Share::NONE.of(v) == 0));
        assert_eq!(Share::ALL.of_sides(0x6fff_1234), (0x6fff, 0x1234));
        assert_eq!(Share::new(128).of_sides(0x6fff_1234), (0x37ff, 0x091a));
        assert_eq!((Share::new(-1), Share::new(300)), (Share::NONE, Share::ALL));
    }
}
