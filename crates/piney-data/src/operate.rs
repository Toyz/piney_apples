//! `ccEvent::CheckOperate` (main 0x001b32f0, INFJ 0x001aada0): whether the
//! events let the player do operation `n`, and the note of what was tried
//! (`operateSet`), which a script can wait on.

use crate::volume::{Revision, Volume};

/// A 32-bit `sllv` sign-extended to 64 bits: the mask the game builds to
/// test or set bit `n` of the 64-bit `operate` word.
pub fn sllv64(n: i32) -> u64 {
    (1u32 << (n & 31)) as i32 as i64 as u64
}

/// Whether operation `n` is open: none of `operate`'s locks is its own.
/// With `note`, `operate_set` takes `n`: the first tried since a script
/// last looked, in Japan's Vol. 1 and 2 the last.
pub fn check(volume: Volume, operate: u64, operate_set: &mut i16, n: i32, note: bool) -> bool {
    if n < 0 {
        return true;
    }
    if note && (*operate_set < 0 || volume.revision() < Revision::Inf) {
        *operate_set = n as i16;
    }
    operate & sllv64(n) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_tried_or_the_last() {
        let mut set = [-1i16; 2];
        for (volume, set) in [Volume::Inf, Volume::InfJp].into_iter().zip(&mut set) {
            assert!(!check(volume, 1 << 1, set, 1, true));
            assert!(check(volume, 1 << 1, set, 2, true));
            assert!(check(volume, 1 << 1, set, 3, false));
            assert!(check(volume, 1 << 1, set, -1, true));
        }
        assert_eq!(set, [1, 2]);
    }
}
