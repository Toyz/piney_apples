//! Rows a mod has added to the game's lists by a name
//! ([`crate::edits::Names`]), in a save. The save has them by their numbers,
//! as it has the game's own, and with other mods in use a row has another
//! number, or is not there. So what each was called goes with the save, and a
//! load puts the numbers right.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{BAG_SLOTS, KEY_ITEMS, STORAGE_SLOTS, SaveData, WORD_BITS, by_id, offset};
use crate::edits::{self, ITEM_LISTS, Names};
use crate::volume::Volume;

/// Where the numbers begin of rows that are in no table: past any list's end,
/// so that nothing takes one for another's.
pub(super) const NOWHERE: i32 = 0x7000;
/// The characters a save has records of.
const CHARACTERS: usize = 21;
const SKILLS: usize = 20;
const TRADES: usize = 16;
/// The category of the key items, of which a save has only how many.
const KEYS: i32 = 15;
/// The areas last gone to, 20 of each of five servers.
const RECORDS: usize = 100;
/// Of a character's record: what is worn on head, body, arms and legs, the
/// weapon, and which kind it is.
const WORN: usize = 0xc8;
const WEAPON: usize = WORN + 8;
const JOB: usize = 0xd8;

/// Whether item `id` of category `cat` in a save of volume `v` is a mod's: one
/// it has added to the list, or one that waits for its mod to be back.
pub fn is_a_mods(v: Volume, cat: i32, id: i32) -> bool {
    let list = usize::try_from(cat).ok().and_then(|cat| ITEM_LISTS.get(cat)?.split_once('.'));
    let added = |(group, list)| usize::try_from(id).is_ok_and(|id| edits::added(v, group, list, id));
    id >= NOWHERE || list.is_some_and(added)
}

/// What a save has of such rows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rows {
    /// The number each is by in the save, by the row's place.
    numbers: BTreeMap<String, i32>,
    /// Of those that are in no table, what a save can say of a small number
    /// alone: a keyword held, how many of a key item.
    kept: BTreeMap<String, u8>,
}

/// The rows of a save that have got other numbers, each by its old one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    pub items: BTreeMap<(i32, i32), i32>,
    pub skills: BTreeMap<i32, i32>,
    pub words: BTreeMap<i32, i32>,
}

impl Moved {
    fn note(&mut self, place: &str, was: i32, now: i32) {
        match List::of(place) {
            Some(List::Items(cat)) => drop(self.items.insert((cat, was), now)),
            Some(List::Skills) => drop(self.skills.insert(was, now)),
            Some(List::Words) => drop(self.words.insert(was, now)),
            None => {}
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.skills.is_empty() && self.words.is_empty()
    }
}

/// The lists whose rows a save has.
enum List {
    Items(i32),
    Skills,
    Words,
}

impl List {
    fn of(place: &str) -> Option<List> {
        match place.rsplit_once('.')?.0 {
            "battle.skills" => Some(List::Skills),
            "area.words" => Some(List::Words),
            list => ITEM_LISTS.iter().position(|l| *l == list).map(|cat| List::Items(cat as i32)),
        }
    }
}

impl Rows {
    pub fn is_empty(&self) -> bool {
        self.numbers.is_empty() && self.kept.is_empty()
    }

    /// These with those of the rows there are `now` that are in `save`, or in
    /// what is kept `beside` it, which is asked with the row moved: what is to
    /// go with the save.
    pub fn with(&self, now: &Names, save: &SaveData, beside: impl Fn(&Moved) -> bool) -> Rows {
        let there = |(place, n): &(String, i32)| {
            let mut alone = Rows { numbers: [(place.clone(), *n)].into(), ..Rows::default() };
            let mut other = save.clone();
            let moved = alone.put_right(&mut other, &Names::new());
            other != *save || beside(&moved)
        };
        let mut rows = self.clone();
        rows.numbers.extend(now.iter().map(|(place, &n)| (place.clone(), n as i32)).filter(there));
        rows
    }

    /// `save`, which has these numbers, given those the rows have `now`. What
    /// is left are those that are in no table, for [`Rows::with`].
    pub fn put_right(&mut self, save: &mut SaveData, now: &Names) -> Moved {
        let mut nowhere = self.numbers.values().copied().max().unwrap_or_default().max(NOWHERE - 1);
        let mut moved = Moved::default();
        let was = std::mem::take(&mut self.numbers);
        for (place, &old) in &was {
            let new = match now.get(place) {
                Some(&n) => n as i32,
                None if old >= NOWHERE => old,
                None => {
                    nowhere += 1;
                    nowhere
                }
            };
            if !now.contains_key(place) {
                self.numbers.insert(place.clone(), new);
            }
            if new != old {
                moved.note(place, old, new);
            }
        }
        save.move_rows(&moved);
        self.move_counted(save, &was, now);
        moved
    }

    /// The keywords and the key items: a bit or a byte at the row's number.
    fn move_counted(&mut self, save: &mut SaveData, was: &BTreeMap<String, i32>, now: &Names) {
        let mut held = std::mem::take(&mut self.kept);
        for (place, &n) in was.iter().filter(|(_, n)| **n < NOWHERE) {
            let count = take(save, place, n);
            if count > 0 {
                held.insert(place.clone(), count);
            }
        }
        for (place, count) in held {
            match now.get(&place) {
                Some(&n) => give(save, &place, n as i32, count),
                None => drop(self.kept.insert(place, count)),
            }
        }
    }
}

/// How many `save` has of the counted row `n`, which is taken out.
fn take(save: &mut SaveData, place: &str, n: i32) -> u8 {
    let Ok(at) = usize::try_from(n) else { return 0 };
    match List::of(place) {
        Some(List::Words) if save.word(at) => {
            save.set_word(at, false);
            1
        }
        Some(List::Items(KEYS)) if at < KEY_ITEMS => {
            let count = save.u8(offset::IMP_ITEM_LIST + at);
            save.set_u8(offset::IMP_ITEM_LIST + at, 0);
            count
        }
        _ => 0,
    }
}

fn give(save: &mut SaveData, place: &str, n: i32, count: u8) {
    let Ok(at) = usize::try_from(n) else { return };
    match List::of(place) {
        Some(List::Words) => save.set_word(at, true),
        Some(List::Items(KEYS)) if at < KEY_ITEMS => save.set_u8(offset::IMP_ITEM_LIST + at, count),
        _ => {}
    }
}

impl SaveData {
    /// Every place of the save that has a row's number alone or beside others.
    fn move_rows(&mut self, moved: &Moved) {
        if moved.is_empty() {
            return;
        }
        let bags = (0..CHARACTERS).map(|who| (by_id::item_list(who), BAG_SLOTS));
        let trades = (0..CHARACTERS - 1).map(by_id::spc_trade_list).chain((0..54).map(by_id::npc_trade_list));
        let lists = bags.chain(trades.map(|at| (at, TRADES))).chain([(offset::PL_ITEM_LIST, STORAGE_SLOTS)]);
        for at in lists.flat_map(|(at, slots)| (0..slots).map(move |k| at + 4 * k)) {
            self.move_item(moved, at, i32::from(self.u8(at + 2) as i8));
        }
        for who in 0..CHARACTERS {
            let record = by_id::spc_param(who);
            (0..4).for_each(|k| self.move_item(moved, record + WORN + 2 * k, 6 + k as i32));
            self.move_item(moved, record + WEAPON, self.i16(record + JOB).into());
            for at in (0..SKILLS).map(|k| by_id::skill_list(who) + 2 * k) {
                if let Some(&now) = moved.skills.get(&self.i16(at).into()) {
                    self.set_i16(at, now as i16);
                }
            }
        }
        for at in (0..RECORDS).map(|k| offset::GATE_RECORD + 4 * k) {
            let code = self.i32(at);
            if code < 0 {
                continue;
            }
            let words = [code / 1_000_000, code / 1000 % 1000, code % 1000];
            let now = words.map(|w| moved.words.get(&w).copied().unwrap_or(w));
            let there = now.iter().all(|&w| w < WORD_BITS as i32);
            self.set_i32(at, if there { now[0] * 1_000_000 + now[1] * 1000 + now[2] } else { -1 });
        }
    }

    /// The row of category `cat` whose number is at `at`.
    fn move_item(&mut self, moved: &Moved, at: usize, cat: i32) {
        if let Some(&now) = moved.items.get(&(cat, self.i16(at).into())) {
            self.set_i16(at, now as i16);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::bag;
    use super::*;

    const DRINK: &str = "battle.item_r.cold-drink";
    const TONIC: &str = "battle.item_r.tonic";
    const BLADE: &str = "battle.weapon1.ember";
    const WORD: &str = "area.words.lantern";
    const KEY: &str = "battle.item_e.lantern";
    const SKILL: &str = "battle.skills.gan-ember";

    fn names(all: &[(&str, usize)]) -> Names {
        all.iter().map(|&(place, n)| (place.to_string(), n)).collect()
    }

    /// Kite's third slot, the Haven's first, his weapon, a skill of Mia's,
    /// what an area was reached by, the word and the key item.
    fn told(save: &SaveData, [word, key]: [usize; 2]) -> ([i16; 4], i32, bool, u8) {
        let [bag, haven] = [by_id::item_list(0) + 8, offset::PL_ITEM_LIST].map(|at| save.i16(at));
        let numbers = [bag, haven, save.i16(by_id::spc_param(0) + WEAPON), save.i16(by_id::skill_list(1))];
        (numbers, save.i32(offset::GATE_RECORD + 4), save.word(word), save.key_item(key))
    }

    /// With another mod before it each has another number, with its own gone
    /// it is nobody's, and with that back it is what it was.
    #[test]
    fn a_save_keeps_its_rows() {
        let mut save = SaveData::new();
        let put = |save: &mut SaveData, at, id, cat| {
            save.set_i16(at, id);
            save.set_u8(at + 2, cat);
            save.set_u8(at + 3, 2);
        };
        (0..BAG_SLOTS).for_each(|k| put(&mut save, by_id::item_list(0) + 4 * k, -1, 0xff));
        put(&mut save, by_id::item_list(0) + 8, 24, 10);
        put(&mut save, by_id::item_list(0) + 12, 24, 11);
        put(&mut save, offset::PL_ITEM_LIST, 24, 10);
        save.set_i16(by_id::spc_param(0) + WEAPON, 82);
        save.set_i16(by_id::skill_list(1), 304);
        save.set_i32(offset::GATE_RECORD, 1_100_200);
        save.set_i32(offset::GATE_RECORD + 4, 305_100_200);
        save.set_word(305, true);
        save.set_key_item(291, 3);
        let first = names(&[(DRINK, 24), (BLADE, 82), (WORD, 305), (KEY, 291), (SKILL, 304)]);
        let alone = |_: &Moved| false;
        let as_written = Rows::default().with(&first, &save, alone);
        assert_eq!(as_written.numbers.len(), first.len());
        let before = save.clone();

        // The same mods: nothing moves.
        let mut rows = as_written.clone();
        assert!(rows.put_right(&mut save, &first).is_empty() && rows.is_empty());
        assert!(save == before);

        let second = names(&[
            (DRINK, 25),
            (TONIC, 24),
            (BLADE, 83),
            (WORD, 307),
            (KEY, 292),
            (SKILL, 306),
            ("area.words.a", 305),
        ]);
        let mut rows = as_written;
        let moved = rows.put_right(&mut save, &second);
        assert_eq!((moved.items[&(10, 24)], moved.words[&305]), (25, 307));
        assert_eq!(told(&save, [307, 292]), ([25, 25, 83, 306], 307_100_200, true, 3));
        assert_eq!(save.i16(by_id::item_list(0) + 12), 24, "a scroll is no drink");
        assert_eq!(save.i32(offset::GATE_RECORD), 1_100_200);
        assert!(!save.word(305) && save.key_item(291) == 0 && rows.is_empty());

        // Gone, and written down so: no table has them and no other mod's row
        // is taken for one.
        let none = names(&[(TONIC, 24)]);
        let mut rows = Rows::default().with(&second, &save, alone);
        assert!(rows.numbers.keys().eq([WORD, KEY, DRINK, SKILL, BLADE]), "what it has not is not told of: {rows:?}");
        let tonic = |moved: &Moved| moved.items.contains_key(&(10, 24));
        assert_eq!(Rows::default().with(&second, &save, tonic).numbers.len(), 6, "but for what is beside it");
        rows.put_right(&mut save, &none);
        bag::add_item(&mut save, &[(10, 25); 15], 0, 10, 3, 1);
        assert_eq!(save.i16(by_id::item_list(0)), 3, "first what there is");
        put(&mut save, by_id::item_list(0), -1, 0xff);
        let gone = save.i16(offset::PL_ITEM_LIST);
        assert_eq!(bag::get_item_num(&save, 0, 10, gone.into()), 2, "it is not lost by that");
        let at = (0..BAG_SLOTS).map(|k| by_id::item_list(0) + 4 * k).find(|&at| save.i16(at) == gone).unwrap();
        put(&mut save, at, -1, 0xff);
        put(&mut save, by_id::item_list(0) + 8, gone, 10);
        let (numbers, code, word, key) = told(&save, [307, 292]);
        assert!(numbers.iter().all(|&n| i32::from(n) >= NOWHERE) && numbers[0] == numbers[1], "{numbers:?}");
        assert_eq!((code, word, key), (-1, false, 0));

        // Another row gone meanwhile, and all of them back.
        let mut rows = rows.with(&none, &save, alone);
        rows.put_right(&mut save, &Names::new());
        assert_eq!(told(&save, [307, 292]).0, numbers, "they stay where they are");
        let mut rows = rows.with(&Names::new(), &save, alone);
        rows.put_right(&mut save, &first);
        assert_eq!(told(&save, [305, 291]), ([24, 24, 82, 304], -1, true, 3));
        assert!(rows.is_empty(), "{rows:?}");
        assert_eq!(bag::get_item_num(&save, 0, 10, 24), 2);
    }
}
