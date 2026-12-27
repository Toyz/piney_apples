//! What an observer may look at besides the event: the volume, and the
//! save's fields a rule asks about (Kite's level, gold, an item's count,
//! an event done), read-only. None where the game holds no save (the
//! title before a load).

use std::time::Duration;

use piney_data::save::{EVENT_CLOSED, EVENT_DONE, SaveData, by_id, offset};

use crate::{Item, Volume};

/// `ccItemList itemList[0][40]`: Kite's bag.
const BAG: usize = 40;

/// The save as the frame left it.
#[derive(Clone, Copy, Debug)]
pub struct View<'a> {
    volume: Volume,
    save: Option<&'a SaveData>,
}

impl<'a> View<'a> {
    pub fn new(volume: Volume, save: Option<&'a SaveData>) -> View<'a> {
        View { volume, save }
    }

    pub fn volume(&self) -> Volume {
        self.volume
    }

    /// `playTime`.
    pub fn play_time(&self) -> Option<Duration> {
        let t = u64::try_from(self.save?.play_time()).unwrap_or(0);
        Some(Duration::from_millis(t * 1000 / 60))
    }

    /// Kite's level (`spcParam[0].base.level`).
    pub fn level(&self) -> Option<u8> {
        Some(self.save?.level().max(0) as u8)
    }

    /// Kite's gold (`spcParam[0].base.gold`).
    pub fn gold(&self) -> Option<i32> {
        Some(self.save?.i32(by_id::spc_param(0) + offset::SPC_GOLD))
    }

    /// How many of `item` Kite carries: a key item's count in
    /// `impItemList`, else the bag's entry.
    pub fn count(&self, item: Item) -> Option<u16> {
        let s = self.save?;
        if item.category == 15 {
            return Some(u16::from(s.u8(offset::IMP_ITEM_LIST + usize::from(item.id).min(319))));
        }
        let n = (0..BAG)
            .map(|k| offset::ITEM_LIST + 4 * k)
            .find(|&at| s.i16(at) == item.id as i16 && s.u8(at + 2) == item.category)
            .map_or(0, |at| s.u8(at + 3));
        Some(u16::from(n))
    }

    /// Whether story event `n` is done (`eventFlag[n]`'s done bit).
    pub fn event_done(&self, n: usize) -> Option<bool> {
        Some(self.save?.event_flag(n) & EVENT_DONE != 0)
    }

    /// Whether story event `n` is over: closed by its script, or done, which a
    /// closed one is from the next scene on.
    pub fn event_over(&self, n: usize) -> Option<bool> {
        Some(self.save?.event_flag(n) & (EVENT_DONE | EVENT_CLOSED) != 0)
    }

    /// The Data Drains Kite has done (`drainCount`).
    pub fn drains(&self) -> Option<i32> {
        Some(self.save?.drain_count().into())
    }

    /// The volumes cleared (`clearFlag`).
    pub fn cleared(&self) -> Option<u8> {
        Some(self.save?.clear_flag().max(0) as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_save() {
        let mut s = SaveData::new();
        s.set_i16(offset::ITEM_LIST + 8, 7);
        s.set_u8(offset::ITEM_LIST + 10, 10);
        s.set_u8(offset::ITEM_LIST + 11, 5);
        s.set_u8(offset::IMP_ITEM_LIST + 3, 2);
        s.set_i32(offset::PLAY_TIME, 60 * 90);
        let v = View::new(Volume::Inf, Some(&s));
        assert_eq!(v.count(Item { category: 10, id: 7 }), Some(5));
        assert_eq!(v.count(Item { category: 10, id: 8 }), Some(0));
        assert_eq!(v.count(Item { category: 15, id: 3 }), Some(2));
        assert_eq!(v.play_time(), Some(Duration::from_secs(90)));
        assert_eq!(View::new(Volume::Inf, None).level(), None);
    }
}
