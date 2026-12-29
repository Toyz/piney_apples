//! The save's item lists as the game changes them: `ccSaveData`'s `AddItem`,
//! `DelItem` and the rest, for a character's bag, Kite's important items and
//! the storage. Every giver of items (scripts, chests, shops, trades, the
//! Data Drain) goes through [`add_item`], which sorts by the disc's own
//! table ([`category_order`]).

use super::rows::NOWHERE;
use super::{BAG_SLOTS, FULL, SIZE, STORAGE_SLOTS, SaveData, offset};
use crate::volume::Volume;

/// The category of the important items, which Kite keeps apart, a count
/// per row (`impItemList`).
pub const IMPORTANT: i32 = 15;

/// `addItemCategoryTbl`: the order `AddItem` sorts a list in, 15
/// (category, rows) pairs; an item of a category not listed, or of a row
/// not below the count, is dropped by the sort.
pub type CategoryOrder = [(i16, i16); 15];

/// The volume's `addItemCategoryTbl` (`tables::fieldui`). It counts every row
/// of a category's list on all eight discs, and so it does where a mod has
/// made a list longer.
pub fn category_order(volume: Volume) -> CategoryOrder {
    let t = crate::tables::fieldui::of(volume).category_order;
    let b = crate::tables::battle::of(volume);
    let rows = |category| match category {
        0 => b.weapon1.len(),
        1 => b.weapon2.len(),
        2 => b.weapon3.len(),
        3 => b.weapon4.len(),
        4 => b.weapon5.len(),
        5 => b.weapon6.len(),
        6 => b.head.len(),
        7 => b.body.len(),
        8 => b.arm.len(),
        9 => b.leg.len(),
        10 => b.item_r.len(),
        11 => b.item_d.len(),
        12 => b.item_u.len(),
        13 => b.item_x.len(),
        14 => b.item_t.len(),
        _ => 0,
    };
    std::array::from_fn(|k| t.get(k).map_or((0, 0), |&[c, n]| (c, n.max(rows(c) as i16))))
}

#[derive(Clone, Copy)]
struct Slot {
    id: i16,
    cat: i8,
    num: i8,
}

impl Slot {
    /// Whether it is a mod's item whose mod is not there now, as
    /// [`super::Rows::put_right`] leaves one: of a category the bag has, by a
    /// number that is in no table, and as many as a slot can hold.
    fn waits(self, order: &CategoryOrder) -> bool {
        i32::from(self.id) >= NOWHERE
            && order.iter().any(|&(cat, _)| cat == i16::from(self.cat))
            && (1..=99).contains(&self.num)
    }
}

const EMPTY: Slot = Slot { id: -1, cat: -1, num: 0 };

fn get(save: &SaveData, at: usize) -> Slot {
    Slot { id: save.i16(at), cat: save.u8(at + 2) as i8, num: save.u8(at + 3) as i8 }
}

fn put(save: &mut SaveData, at: usize, s: Slot) {
    save.set_i16(at, s.id);
    save.set_u8(at + 2, s.cat as u8);
    save.set_u8(at + 3, s.num as u8);
}

/// Where character `ch`'s list starts, if it lies in the save (the game
/// does not check `ch`): characters 18-20's in the extension (Mutation's
/// `GetItemList` 0x0017a9d0).
fn list_at(ch: i32) -> Option<usize> {
    if ch >= 18 {
        let at = super::by_id::item_list(ch as usize);
        return (at + 4 * BAG_SLOTS <= FULL).then_some(at);
    }
    let at = offset::ITEM_LIST as i64 + 160 * i64::from(ch);
    (at >= 0 && at as usize + 4 * BAG_SLOTS <= SIZE).then_some(at as usize)
}

/// The important-item count of row `id`, if it lies in the save.
fn imp_at(id: i32) -> Option<usize> {
    let at = offset::IMP_ITEM_LIST as i64 + i64::from(id);
    (at >= 0 && (at as usize) < SIZE).then_some(at as usize)
}

fn matches(s: Slot, cat: i32, id: i32) -> bool {
    i32::from(s.id) == id && i32::from(s.cat) == cat
}

/// An item list in the save: where it starts, its slots, and whether it is
/// the player's storage.
#[derive(Clone, Copy)]
struct List {
    at: usize,
    slots: usize,
    storage: bool,
}

/// `AddItem`'s and `AddPlItem`'s common part: the stack of `(cat, id)`
/// (the last one in the list) or else the first empty slot takes `num`
/// (`cap` counts the sum; the storage caps the stored byte instead), then
/// the list is rebuilt in `order`: for each category, its items by row
/// ascending, the first of equal rows first, from the list's front.
fn add_to_list(save: &mut SaveData, list: List, order: &CategoryOrder, cat: i32, id: i32, num: i32) {
    let List { at, slots: n, storage: pl } = list;
    let mut tmp: Vec<Slot> = Vec::with_capacity(n);
    let mut pick: Option<usize> = None;
    for k in 0..n {
        let s = get(save, at + 4 * k);
        tmp.push(s);
        // A later stack of the item wins over an earlier one; an empty
        // slot only while nothing has been picked.
        if matches(s, cat, id) || (pick.is_none() && s.id < 0) {
            pick = Some(k);
        }
        put(save, at + 4 * k, EMPTY);
    }
    if let Some(k) = pick {
        let s = &mut tmp[k];
        s.id = id as i16;
        s.cat = cat as i8;
        if pl {
            let v = s.num.wrapping_add(num as i8);
            s.num = if v >= 100 { 99 } else { v };
        } else {
            let v = i32::from(s.num) + num;
            s.num = if v < 100 { v as i8 } else { 99 };
        }
    }
    for &(c, rows) in order {
        for _ in 0..n {
            let mut best = i32::from(rows);
            let mut count = 0i8;
            let mut found = None;
            for (k, s) in tmp.iter().enumerate() {
                if i32::from(c) == i32::from(s.cat) && i32::from(s.id) < best {
                    best = i32::from(s.id);
                    count = s.num;
                    found = Some(k);
                }
            }
            let Some(k) = found else { break };
            tmp[k] = EMPTY;
            if let Some(j) = (0..n).find(|&j| get(save, at + 4 * j).id < 0) {
                put(save, at + 4 * j, Slot { id: best as i16, cat: c as i8, num: count });
            }
        }
    }
    // Not the game's: after them what is of a mod that is not there now. The
    // game never has such a row; what else is in no list it drops.
    for s in tmp.into_iter().filter(|s| s.waits(order)) {
        if let Some(j) = (0..n).find(|&j| get(save, at + 4 * j).id < 0) {
            put(save, at + 4 * j, s);
        }
    }
}

fn del_from_list(save: &mut SaveData, at: usize, n: usize, cat: i32, id: i32, num: i32) {
    for k in 0..n {
        let mut s = get(save, at + 4 * k);
        if matches(s, cat, id) {
            if num < i32::from(s.num) {
                s.num = (i32::from(s.num) - num) as i8;
                put(save, at + 4 * k, s);
            } else {
                put(save, at + 4 * k, EMPTY);
            }
            return;
        }
    }
}

fn num_in_list(save: &SaveData, at: usize, n: usize, cat: i32, id: i32) -> i32 {
    (0..n).map(|k| get(save, at + 4 * k)).find(|&s| matches(s, cat, id)).map_or(0, |s| i32::from(s.num))
}

fn free_slot(save: &SaveData, at: usize, n: usize) -> i32 {
    (0..n)
        .find(|&k| {
            let s = get(save, at + 4 * k);
            s.id < 0 && s.cat < 0
        })
        .map_or(-1, |k| k as i32)
}

/// `ccSaveData::AddItem(ch, category, id, num)` (main 0x00177730): `num`
/// more of an item in character `ch`'s list. Kite's important items
/// (category 15) are counted in `impItemList`, up to 99. Otherwise the
/// item's stack (or else the first empty slot) grows to at most 99 and the
/// list is sorted by [`CategoryOrder`], which drops what it does not list;
/// a full list without the item gains nothing.
pub fn add_item(save: &mut SaveData, order: &CategoryOrder, ch: i32, category: i32, id: i32, num: i32) {
    if ch == 0 && category == IMPORTANT {
        return add_important(save, id, num);
    }
    if let Some(at) = list_at(ch) {
        add_to_list(save, List { at, slots: BAG_SLOTS, storage: false }, order, category, id, num);
    }
}

/// `AddItem`'s own case for Kite's important items: `num` more of row `id`,
/// up to 99.
pub fn add_important(save: &mut SaveData, id: i32, num: i32) {
    if let Some(at) = imp_at(id) {
        let v = i32::from(save.u8(at) as i8) + num;
        save.set_u8(at, if v < 100 { v as u8 } else { 99 });
    }
}

/// `ccSaveData::DelItem(ch, category, id, num)` (main 0x00177af0): `num`
/// fewer of an item: Kite's important items down to 0; otherwise the first
/// stack of it loses `num`, emptied when that is all it had.
pub fn del_item(save: &mut SaveData, ch: i32, category: i32, id: i32, num: i32) {
    if ch == 0 && category == IMPORTANT {
        if let Some(at) = imp_at(id) {
            let v = i32::from(save.u8(at) as i8) - num;
            save.set_u8(at, if v < 0 { 0 } else { v as u8 });
        }
        return;
    }
    if let Some(at) = list_at(ch) {
        del_from_list(save, at, BAG_SLOTS, category, id, num);
    }
}

/// `ccSaveData::GetItemNum(ch, category, id)` (main 0x00177990): how many
/// of an item a character carries.
pub fn get_item_num(save: &SaveData, ch: i32, category: i32, id: i32) -> i32 {
    if ch == 0 && category == IMPORTANT {
        return imp_at(id).map_or(0, |at| i32::from(save.u8(at) as i8));
    }
    stack_num(save, ch, category, id)
}

/// How many the first stack of an item in character `ch`'s list holds, 0
/// without one: what the party AI looks through, important items or not.
pub fn stack_num(save: &SaveData, ch: i32, category: i32, id: i32) -> i32 {
    list_at(ch).map_or(0, |at| num_in_list(save, at, BAG_SLOTS, category, id))
}

/// `ccSaveData::GetItemSlot(ch)` (main 0x00177a20): the first empty slot
/// of a character's list, -1 when full.
pub fn get_item_slot(save: &SaveData, ch: i32) -> i32 {
    list_at(ch).map_or(-1, |at| free_slot(save, at, BAG_SLOTS))
}

/// `ccSaveData::AddPlItem(category, id, num)` (main 0x00177bc0): the same
/// as [`add_item`] on the storage (99 slots); the stack's count is kept as
/// a byte before it is capped at 99.
pub fn add_pl_item(save: &mut SaveData, order: &CategoryOrder, category: i32, id: i32, num: i32) {
    add_to_list(save, List { at: offset::PL_ITEM_LIST, slots: STORAGE_SLOTS, storage: true }, order, category, id, num);
}

/// `ccSaveData::DelPlItem(category, id, num)` (main 0x00177dd0).
pub fn del_pl_item(save: &mut SaveData, category: i32, id: i32, num: i32) {
    del_from_list(save, offset::PL_ITEM_LIST, STORAGE_SLOTS, category, id, num);
}

/// `ccSaveData::GetPlItemNum(category, id)` (main 0x00177e50).
pub fn get_pl_item_num(save: &SaveData, category: i32, id: i32) -> i32 {
    num_in_list(save, offset::PL_ITEM_LIST, STORAGE_SLOTS, category, id)
}

/// `ccSaveData::GetPlItemSlot()` (main 0x00177a90).
pub fn get_pl_item_slot(save: &SaveData) -> i32 {
    free_slot(save, offset::PL_ITEM_LIST, STORAGE_SLOTS)
}

/// `ccAI::ConsumeItemList(code)` (gcmn 0x00588860): one of item `code`
/// taken from character `char_id`'s list (its first stack; emptied at 0 or
/// below). Returns what is left, -1 when it carries none. The row is the
/// code's low half as unsigned, so a row of 0x8000 up is never found.
pub fn consume_item_list(save: &mut SaveData, char_id: i32, code: i32) -> i32 {
    let (cat, id) = (code >> 16, code & 0xffff);
    let Some(at) = list_at(char_id) else { return -1 };
    for k in 0..BAG_SLOTS {
        let mut s = get(save, at + 4 * k);
        if matches(s, cat, id) {
            s.num = s.num.wrapping_sub(1);
            if s.num <= 0 {
                s = EMPTY;
            }
            put(save, at + 4 * k, s);
            return i32::from(s.num);
        }
    }
    -1
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORDER: CategoryOrder = [
        (10, 24),
        (13, 3),
        (11, 72),
        (12, 34),
        (14, 22),
        (0, 82),
        (1, 77),
        (2, 97),
        (3, 75),
        (4, 74),
        (5, 76),
        (6, 69),
        (7, 68),
        (8, 67),
        (9, 68),
    ];

    fn slots(save: &SaveData, ch: i32) -> Vec<(i16, i8, i8)> {
        let at = list_at(ch).unwrap();
        (0..BAG_SLOTS).map(|k| get(save, at + 4 * k)).filter(|s| s.id >= 0).map(|s| (s.id, s.cat, s.num)).collect()
    }

    fn empty_lists() -> SaveData {
        let mut save = SaveData::new();
        for ch in 0..18 {
            let at = list_at(ch).unwrap();
            for k in 0..BAG_SLOTS {
                put(&mut save, at + 4 * k, EMPTY);
            }
        }
        save
    }

    #[test]
    fn add_sorts_and_caps() {
        let mut save = empty_lists();
        add_item(&mut save, &ORDER, 1, 11, 5, 3);
        add_item(&mut save, &ORDER, 1, 10, 7, 98);
        add_item(&mut save, &ORDER, 1, 10, 2, 1);
        add_item(&mut save, &ORDER, 1, 10, 7, 5);
        // Recovery before spells, rows ascending; the stack capped at 99.
        assert_eq!(slots(&save, 1), [(2, 10, 1), (7, 10, 99), (5, 11, 3)]);
        // Category 15 is not in the order: dropped from anyone but Kite.
        add_item(&mut save, &ORDER, 1, 15, 3, 1);
        assert_eq!(slots(&save, 1).len(), 3);
        add_item(&mut save, &ORDER, 0, 15, 3, 120);
        assert_eq!(get_item_num(&save, 0, 15, 3), 99);
    }

    #[test]
    fn delete_and_consume() {
        let mut save = empty_lists();
        add_item(&mut save, &ORDER, 2, 10, 0, 3);
        del_item(&mut save, 2, 10, 0, 1);
        assert_eq!(get_item_num(&save, 2, 10, 0), 2);
        assert_eq!(consume_item_list(&mut save, 2, 10 << 16), 1);
        assert_eq!(consume_item_list(&mut save, 2, 10 << 16), 0);
        assert_eq!(consume_item_list(&mut save, 2, 10 << 16), -1);
        assert_eq!(get_item_slot(&save, 2), 0);
    }

    /// The row past Infection's last twin blade is Mutation's own: dropped
    /// by Infection's table with everything it packs, kept by Mutation's.
    #[test]
    fn the_later_discs_keep_their_own_rows() {
        let mut later = ORDER;
        later[5] = (0, 83);
        let mut save = empty_lists();
        add_item(&mut save, &later, 0, 0, 82, 1);
        add_item(&mut save, &later, 0, 10, 0, 1);
        assert_eq!(slots(&save, 0), [(0, 10, 1), (82, 0, 1)]);
        add_item(&mut save, &ORDER, 0, 10, 0, 1);
        assert_eq!(slots(&save, 0), [(0, 10, 2)]);
    }

    /// What is in no list goes with the next item, as in the game, but for a
    /// mod's item that waits for its mod: that is last, in the bag and the
    /// storage.
    #[test]
    fn what_waits_for_its_mod_stays() {
        let waits = Slot { id: NOWHERE as i16 + 2, cat: 10, num: 2 };
        let junk = [
            Slot { id: 0x7dfa, cat: 0x70, num: 5 },
            Slot { id: 0x7dfa, cat: 15, num: 5 },
            Slot { num: -35, ..waits },
            Slot { num: 0, ..waits },
            Slot { id: 24, ..waits },
        ];
        let mut save = empty_lists();
        for (at, n) in [(list_at(0).unwrap(), BAG_SLOTS), (offset::PL_ITEM_LIST, STORAGE_SLOTS)] {
            (0..n).for_each(|k| put(&mut save, at + 4 * k, EMPTY));
            junk.into_iter().chain([waits]).enumerate().for_each(|(k, s)| put(&mut save, at + 4 * k, s));
        }
        add_item(&mut save, &ORDER, 0, 11, 5, 3);
        add_pl_item(&mut save, &ORDER, 11, 5, 3);
        assert_eq!(slots(&save, 0), [(5, 11, 3), (waits.id, 10, 2)]);
        let kept = [0, 1, 2].map(|k| get(&save, offset::PL_ITEM_LIST + 4 * k));
        assert_eq!(kept.map(|s| (s.id, s.cat, s.num)), [(5, 11, 3), (waits.id, 10, 2), (-1, -1, 0)]);
    }

    /// The discs' own tables: Infection's rows, and from Japan's Vol. 3 on
    /// one more twin blade, heavy axe and staff; Japan's first two have fewer
    /// of the weapons, the first of the scrolls, talismans and armor as well.
    #[test]
    fn each_disc_has_its_order() {
        for v in Volume::PLAYED.into_iter().filter(|&v| crate::store::has_tables(v)) {
            let mut want = ORDER;
            if v.after_inf() {
                (want[5].1, want[8].1, want[10].1) = (83, 76, 77);
            }
            let japans = match v {
                Volume::InfJp => Some([23, 3, 72, 30, 22, 76, 69, 90, 68, 67, 68, 68, 67, 66, 67]),
                Volume::MutJp => Some([24, 3, 72, 34, 22, 81, 75, 95, 73, 72, 74, 69, 68, 67, 68]),
                _ => None,
            };
            if let Some(rows) = japans {
                want = std::array::from_fn(|k| (ORDER[k].0, rows[k]));
            }
            assert_eq!(category_order(v), want, "{v}");
        }
    }
}
