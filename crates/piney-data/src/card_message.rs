//! The memory card's messages (`saveSysMsg`), by the number the engine asks
//! for: America's. America words six of them once for each card slot, the
//! second right after the first; Japan has the one wording for both, so its
//! table counts on without the seconds (INF main's `ccSaveSys` results beside
//! INFJ's: 0x28 "not inserted, start anyway" is 0x22 there).

use crate::tables::title;
use crate::volume::{Region, Volume};

/// America's messages that word the one before them for card slot 2.
const SECOND_SLOT: [usize; 6] = [6, 20, 22, 27, 33, 37];

/// `v`'s own number for the engine's message `n`.
fn own(v: Volume, n: usize) -> usize {
    match v.region() {
        Region::America => n,
        Region::Japan => n - SECOND_SLOT.iter().filter(|&&second| second <= n).count(),
    }
}

/// `v`'s messages in the engine's order, each its five lines, or `None` where
/// the pointer is null.
pub fn all(v: Volume) -> impl Iterator<Item = Option<&'static [&'static str]>> {
    let table = title::of(v).save_sys_msg;
    (0..).map_while(move |n| table.get(own(v, n)).copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn japan_has_one_message_for_both_slots() {
        let v = Volume::InfJp;
        assert_eq!([5, 6, 7, 19, 20, 21, 22, 23].map(|n| own(v, n)), [5, 5, 6, 18, 18, 19, 19, 20]);
        assert_eq!([0x28, 0x29].map(|n| own(v, n)), [0x22, 0x23]);
        assert_eq!(own(Volume::Inf, 0x28), 0x28);
    }
}
