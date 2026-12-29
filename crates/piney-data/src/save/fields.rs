//! Typed access to the members a save editor changes, at the offsets of
//! [`super::offset`]: the player's name, the play time, the bracelet, the
//! drain count, the item lists (a character's bag, the storage) and the key
//! items' counts, and the bit lists whose bits the docs name (member
//! addresses, the towns of Other Servers, the keywords held, the clear
//! flag). Each writes only its own bytes (docs/formats/save.md).

use serde::{Deserialize, Serialize};

use super::{SaveData, offset};

/// A character's item list holds 40 `ccItemList`, the storage
/// (`plItemList`) 99, and `impItemList` a count per key item row.
pub const BAG_SLOTS: usize = 40;
pub const STORAGE_SLOTS: usize = 99;
pub const KEY_ITEMS: usize = 320;
/// `wordList[15]`: a bit per keyword id.
pub const WORD_BITS: usize = 15 * 32;
/// `gateOrderList[5][64]`: the story areas a server's Word List has room for.
const AREAS_LISTED: usize = 64;
/// `plName` as the name entry writes it: at most `GAME_MAX` (14) bytes and
/// its NUL, in a 24-byte field.
pub const NAME_FIELD: usize = 24;

/// One `ccItemList` entry that holds something: `short id; char
/// category; char num`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Held {
    pub category: i8,
    pub id: i16,
    pub count: i8,
}

/// What a character's record (`ccSpcParam`) holds of them for good: the most
/// HP and SP they can have, then the sixteen of `ccCharParamElement`, in the
/// record's order. The equipment and an effect of a fight come on top.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stat {
    MaxHp,
    MaxSp,
    PhysicalAttack,
    PhysicalDefence,
    PhysicalAccuracy,
    PhysicalEvasion,
    MagicalAttack,
    MagicalDefence,
    MagicalAccuracy,
    MagicalEvasion,
    Earth,
    Water,
    Fire,
    Wood,
    Thunder,
    Darkness,
    Mind,
    Body,
}

impl Stat {
    pub const ALL: [Stat; 18] = [
        Stat::MaxHp,
        Stat::MaxSp,
        Stat::PhysicalAttack,
        Stat::PhysicalDefence,
        Stat::PhysicalAccuracy,
        Stat::PhysicalEvasion,
        Stat::MagicalAttack,
        Stat::MagicalDefence,
        Stat::MagicalAccuracy,
        Stat::MagicalEvasion,
        Stat::Earth,
        Stat::Water,
        Stat::Fire,
        Stat::Wood,
        Stat::Thunder,
        Stat::Darkness,
        Stat::Mind,
        Stat::Body,
    ];

    /// Its short in the record: they lie one after another from `maxHP` on.
    fn at(self) -> usize {
        0x24 + 2 * self as usize
    }

    /// What it may be, as the books and the levels hold it.
    fn range(self) -> std::ops::RangeInclusive<i32> {
        match self {
            Stat::MaxHp => 1..=9999,
            _ => 0..=999,
        }
    }
}

/// A character's class (`ccSpcParam.job`), which says what weapons they bear,
/// each class those of the category of its number, and how heavy an armour.
/// The game gives it for good.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    TwinBlade,
    Blademaster,
    HeavyBlade,
    HeavyAxeman,
    LongArm,
    Wavemaster,
}

impl Class {
    pub const ALL: [Class; 6] = [
        Class::TwinBlade,
        Class::Blademaster,
        Class::HeavyBlade,
        Class::HeavyAxeman,
        Class::LongArm,
        Class::Wavemaster,
    ];

    /// The game's number for it.
    pub fn job(self) -> i16 {
        self as i16
    }

    /// The class of the game's number `job`.
    pub fn of(job: i16) -> Option<Class> {
        Class::ALL.into_iter().find(|c| c.job() == job)
    }
}

/// The most gold a character holds.
pub const GOLD_MAX: i32 = 9_999_999;

/// An item list of the save.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stock {
    /// Character `n`'s `itemList` (0 Kite's bag; 18-20 in the extension).
    Bag(usize),
    /// `plItemList`, the storage the shops' Deposit and Withdraw use.
    Storage,
}

impl Stock {
    /// Where the list starts and how many entries it has.
    pub fn place(self) -> (usize, usize) {
        match self {
            Stock::Bag(n) => (super::by_id::item_list(n), BAG_SLOTS),
            Stock::Storage => (offset::PL_ITEM_LIST, STORAGE_SLOTS),
        }
    }
}

impl SaveData {
    /// `plName` written as `strcpy` writes it: the bytes and a NUL, the
    /// field's bytes after the NUL left as they were. Longer names are cut
    /// to leave room for the NUL.
    pub fn set_name(&mut self, name: &[u8]) {
        let n = name.len().min(NAME_FIELD - 1);
        let at = offset::PL_NAME;
        self.record_mut()[at..at + n].copy_from_slice(&name[..n]);
        self.set_u8(at + n, 0);
    }

    pub fn set_play_time(&mut self, frames: i32) {
        self.set_i32(offset::PLAY_TIME, frames);
    }

    /// One of character `id`'s lasting numbers.
    pub fn stat(&self, id: usize, stat: Stat) -> i32 {
        self.i16(super::by_id::spc_param(id) + stat.at()).into()
    }

    /// The same raised by `n`, or lowered, as far as it goes.
    pub fn raise(&mut self, id: usize, stat: Stat, n: i32) {
        let range = stat.range();
        let v = self.stat(id, stat).saturating_add(n).clamp(*range.start(), *range.end());
        self.set_i16(super::by_id::spc_param(id) + stat.at(), v as i16);
    }

    /// Character `id`'s class; None for a number that is none.
    pub fn class(&self, id: usize) -> Option<Class> {
        Class::of(self.i16(super::by_id::spc_param(id) + offset::SPC_JOB))
    }

    /// `plcol`: Kite wears the bracelet (Data Drain).
    pub fn plcol(&self) -> bool {
        self.u8(offset::PLCOL) != 0
    }

    pub fn set_plcol(&mut self, on: bool) {
        self.set_u8(offset::PLCOL, u8::from(on));
    }

    /// `drainCount`: the Data Drains done; `drainEvolution`: the stage the
    /// bracelet has grown to.
    pub fn drain_count(&self) -> i16 {
        self.i16(offset::DRAIN_COUNT)
    }

    pub fn set_drain_count(&mut self, n: i16) {
        self.set_i16(offset::DRAIN_COUNT, n);
    }

    pub fn drain_evolution(&self) -> i16 {
        self.i16(offset::DRAIN_EVOLUTION)
    }

    /// `areaCount`: the areas entered through a Chaos Gate, up to 10000.
    pub fn area_count(&self) -> i16 {
        self.i16(offset::AREA_COUNT)
    }

    /// `gateOrderList[server]`: the story areas on the server's Word List,
    /// from the top.
    pub fn listed_areas(&self, server: usize) -> impl Iterator<Item = i16> + '_ {
        let at = offset::GATE_ORDER_LIST + 2 * AREAS_LISTED * server;
        (0..AREAS_LISTED).map(move |k| self.i16(at + 2 * k)).filter(|&n| n >= 0)
    }

    /// `ccSaveData::SetGateList(server, area)` (INF 0x00178160): a story area
    /// on its server's Word List, at the top, and nowhere else on it.
    pub fn set_gate_list(&mut self, server: i32, area: i16) {
        let Some(server) = usize::try_from(server).ok().filter(|&s| s < 5) else { return };
        if let Ok(n) = usize::try_from(area)
            && n < 32 * 5
        {
            let at = offset::GATE_LIST + 20 * server + 4 * (n / 32);
            self.set_i32(at, self.i32(at) | 1 << (n % 32));
        }
        let at = offset::GATE_ORDER_LIST + 2 * AREAS_LISTED * server;
        let old: [i16; AREAS_LISTED] = std::array::from_fn(|k| self.i16(at + 2 * k));
        let old = old.map(|n| if n == area { -1 } else { n });
        for (k, n) in std::iter::once(area).chain(old).take(AREAS_LISTED).enumerate() {
            self.set_i16(at + 2 * k, n);
        }
    }

    /// Entry `k` of an item list; None for an empty one (a negative id or
    /// category) or past the list.
    pub fn held(&self, stock: Stock, k: usize) -> Option<Held> {
        let (at, n) = stock.place();
        if k >= n {
            return None;
        }
        let at = at + 4 * k;
        let h = Held { id: self.i16(at), category: self.u8(at + 2) as i8, count: self.u8(at + 3) as i8 };
        (h.id >= 0 && h.category >= 0).then_some(h)
    }

    /// Every entry of an item list that holds something, in order.
    pub fn stock(&self, stock: Stock) -> impl Iterator<Item = Held> + '_ {
        (0..stock.place().1).filter_map(move |k| self.held(stock, k))
    }

    /// `impItemList[id]`: how many of key item `id` Kite has.
    pub fn key_item(&self, id: usize) -> u8 {
        self.u8(offset::IMP_ITEM_LIST + id)
    }

    pub fn set_key_item(&mut self, id: usize, n: u8) {
        self.set_u8(offset::IMP_ITEM_LIST + id, n);
    }

    /// `partyMemberFlag`, `partyMemberExp`: a bit per character, its
    /// member address had and it sharing the party's experience (the
    /// event op `member_add` sets both).
    pub fn party_member_flag(&self) -> u32 {
        self.i32(offset::PARTY_MEMBER_FLAG) as u32
    }

    pub fn party_member_exp(&self) -> u32 {
        self.i32(offset::PARTY_MEMBER_EXP) as u32
    }

    /// Character `id`'s member address is Kite's, and they share in the
    /// party's experience, as `member_add` has it.
    pub fn add_party_member(&mut self, id: usize) {
        let bit = 1u32.checked_shl(id as u32).unwrap_or(0);
        self.set_party_member_flag(self.party_member_flag() | bit);
        self.set_party_member_exp(self.party_member_exp() | bit);
    }

    pub fn set_party_member_flag(&mut self, bits: u32) {
        self.set_i32(offset::PARTY_MEMBER_FLAG, bits as i32);
    }

    pub fn set_party_member_exp(&mut self, bits: u32) {
        self.set_i32(offset::PARTY_MEMBER_EXP, bits as i32);
    }

    /// `townMoveFlag`: a bit per town the gate's Other Servers lists.
    pub fn town_move_flag(&self) -> u16 {
        self.i16(offset::TOWN_MOVE_FLAG) as u16
    }

    pub fn set_town_move_flag(&mut self, bits: u16) {
        self.set_i16(offset::TOWN_MOVE_FLAG, bits as i16);
    }

    /// Whether keyword `id` is held (`wordList`, bit `id % 32` of word
    /// `id / 32`); false past the list.
    pub fn word(&self, id: usize) -> bool {
        id < WORD_BITS && self.i32(offset::WORD_LIST + 4 * (id / 32)) as u32 & (1 << (id % 32)) != 0
    }

    pub fn set_word(&mut self, id: usize, held: bool) {
        if id >= WORD_BITS {
            return;
        }
        let at = offset::WORD_LIST + 4 * (id / 32);
        let bit = 1u32 << (id % 32);
        let w = self.i32(at) as u32;
        self.set_i32(at, (if held { w | bit } else { w & !bit }) as i32);
    }

    pub fn set_clear_flag(&mut self, n: i8) {
        self.set_u8(offset::CLEAR_FLAG, n as u8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each setter writes its own bytes and nothing else.
    #[test]
    fn each_writes_its_own_bytes() {
        let mut s = SaveData::new();
        s.record_mut().iter_mut().enumerate().for_each(|(i, b)| *b = (i * 7 % 251) as u8);
        let before = s.clone();
        let touched = |a: &SaveData, b: &SaveData| -> Vec<usize> {
            a.record().iter().zip(b.record()).enumerate().filter(|(_, (x, y))| x != y).map(|(i, _)| i).collect()
        };
        s.set_name(b"Kite");
        assert_eq!(touched(&before, &s), (0..5).collect::<Vec<_>>());
        assert_eq!(s.name(), b"Kite");
        let mut t = before.clone();
        t.set_word(33, true);
        t.set_word(34, false);
        assert!(t.word(33) && !t.word(34));
        assert!(touched(&before, &t).iter().all(|&i| (offset::WORD_LIST + 4..offset::WORD_LIST + 8).contains(&i)));
        let mut u = before;
        u.set_key_item(273, 1);
        u.set_plcol(true);
        u.set_drain_count(10000);
        u.set_town_move_flag(3);
        assert_eq!((u.key_item(273), u.plcol(), u.drain_count(), u.town_move_flag()), (1, true, 10000, 3));
    }

    #[test]
    fn item_lists_read_by_entry() {
        let mut s = SaveData::new();
        let (at, _) = Stock::Bag(0).place();
        s.record_mut()[at..at + 8].copy_from_slice(&[3, 0, 10, 5, 0xff, 0xff, 0xff, 0]);
        assert_eq!(s.held(Stock::Bag(0), 0), Some(Held { category: 10, id: 3, count: 5 }));
        assert_eq!(s.held(Stock::Bag(0), 1), None);
        assert_eq!(s.held(Stock::Bag(0), BAG_SLOTS), None);
        assert_eq!(Stock::Storage.place(), (offset::PL_ITEM_LIST, STORAGE_SLOTS));
        assert_eq!(Stock::Bag(19).place().0, super::super::ext::ITEM_LIST + 0xa0);
    }
}
