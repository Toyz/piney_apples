//! What Elf's Haven keeps that the save has no place for. The save holds 99
//! kinds of item; a rule may give the Haven more room
//! ([`crate::Action::Room`]), and what goes in past the 99 is kept here, in
//! the book, and with the save in its sidecar. The save's own places are
//! filled first and filled again as they come free, so a save taken
//! elsewhere has all it can hold. It belongs to no rule: with the rule off
//! nothing more goes in, and what is here can still be taken out.

use std::collections::BTreeMap;

use piney_data::save::bag::{self, CategoryOrder};
use piney_data::save::{STORAGE_SLOTS, SaveData, Stock};
use serde::{Deserialize, Serialize};

use crate::hook::Carried;

/// The most of one item the Haven keeps, as in the save.
const MOST: i32 = 99;

/// The kinds past the save's, each once and none that the save has too.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Beside(Vec<Carried>);

/// Where `AddItem`'s sort puts an item, `None` for one it would drop.
fn rank(order: &CategoryOrder, c: &Carried) -> Option<(usize, i32)> {
    let row = order.iter().position(|&(cat, _)| i32::from(cat) == c.cat)?;
    (0..i32::from(order[row].1)).contains(&c.id).then_some((row, c.id))
}

fn in_save(save: &SaveData) -> impl Iterator<Item = Carried> + '_ {
    let held = (0..STORAGE_SLOTS).filter_map(|k| save.held(Stock::Storage, k));
    held.map(|h| Carried { cat: h.category.into(), id: h.id.into(), count: h.count.into() })
}

impl Beside {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// How many kinds.
    pub fn kinds(&self) -> usize {
        self.0.len()
    }

    /// The items that have got other numbers, by those.
    pub(crate) fn move_items(&mut self, moved: &BTreeMap<(i32, i32), i32>) {
        for c in &mut self.0 {
            c.id = moved.get(&(c.cat, c.id)).copied().unwrap_or(c.id);
        }
    }

    /// Whether one of the items `moved` is here, each by its category and its
    /// number.
    pub(crate) fn has_any(&self, moved: &BTreeMap<(i32, i32), i32>) -> bool {
        self.0.iter().any(|c| moved.contains_key(&(c.cat, c.id)))
    }

    fn at(&self, cat: i32, id: i32) -> Option<usize> {
        self.0.iter().position(|c| (c.cat, c.id) == (cat, id))
    }

    /// All the Haven keeps, the save's and these, in the order the game sorts
    /// its lists in.
    pub fn all(&self, save: &SaveData, order: &CategoryOrder) -> Vec<Carried> {
        let mut all: Vec<Carried> = in_save(save).collect();
        if !self.is_empty() {
            all.extend(&self.0);
            all.sort_by_key(|c| rank(order, c).unwrap_or((order.len(), c.id)));
        }
        all
    }

    /// How many of an item the Haven keeps.
    pub fn count(&self, save: &SaveData, cat: i32, id: i32) -> i32 {
        self.at(cat, id).map_or_else(|| bag::get_pl_item_num(save, cat, id), |k| self.0[k].count)
    }

    /// Whether one kind more finds a place: with `room` for so many, or in
    /// the save's own alone.
    pub fn has_place(&self, save: &SaveData, room: Option<i32>) -> bool {
        match room {
            Some(room) => ((in_save(save).count() + self.0.len()) as i32) < room,
            None => bag::get_pl_item_slot(save) >= 0,
        }
    }

    /// `num` more of an item, which the caller has seen a place for.
    pub fn add(&mut self, save: &mut SaveData, order: &CategoryOrder, cat: i32, id: i32, num: i32) {
        let new = Carried { cat, id, count: num.min(MOST) };
        if let Some(k) = self.at(cat, id) {
            self.0[k].count = (self.0[k].count + num).min(MOST);
        } else if bag::get_pl_item_num(save, cat, id) > 0
            || bag::get_pl_item_slot(save) >= 0
            || rank(order, &new).is_none()
        {
            bag::add_pl_item(save, order, cat, id, num);
        } else {
            self.0.push(new);
        }
    }

    /// `num` fewer of an item.
    pub fn del(&mut self, save: &mut SaveData, order: &CategoryOrder, cat: i32, id: i32, num: i32) {
        match self.at(cat, id) {
            Some(k) if num < self.0[k].count => self.0[k].count -= num,
            Some(k) => _ = self.0.remove(k),
            None => bag::del_pl_item(save, cat, id, num),
        }
        self.settle(save, order);
    }

    /// The save's free places filled from here, the first in the game's order
    /// first: after one came free, or a save edited outside the game. What the
    /// save was given of a kind that is here goes with it.
    pub fn settle(&mut self, save: &mut SaveData, order: &CategoryOrder) {
        let all = std::mem::take(&mut self.0).into_iter();
        let (both, rest): (Vec<_>, Vec<_>) = all.partition(|c| bag::get_pl_item_num(save, c.cat, c.id) > 0);
        self.0 = rest;
        for c in both {
            bag::add_pl_item(save, order, c.cat, c.id, c.count);
        }
        while bag::get_pl_item_slot(save) >= 0 {
            let ranked = self.0.iter().enumerate().filter_map(|(k, c)| Some((rank(order, c)?, k)));
            let Some((_, k)) = ranked.min() else { return };
            let c = self.0.remove(k);
            bag::add_pl_item(save, order, c.cat, c.id, c.count);
        }
    }
}

#[cfg(test)]
mod tests {
    use piney_data::save::offset;

    use super::*;

    /// The Haven with `n` kinds in it, weapons by their rows, with room for
    /// all of them; the categories in the order of their numbers, which no
    /// disc is needed for.
    fn filled(n: i32) -> (SaveData, Beside, CategoryOrder) {
        let (mut save, mut beside) = (SaveData::new(), Beside::default());
        for at in (0..STORAGE_SLOTS).map(|k| offset::PL_ITEM_LIST + 4 * k) {
            save.set_i16(at, -1);
            save.set_u8(at + 2, 0xff);
        }
        let order: CategoryOrder = std::array::from_fn(|c| (c as i16, 1000));
        for k in 0..n {
            assert!(beside.has_place(&save, Some(n)), "{k} of {n}");
            beside.add(&mut save, &order, k / 40, k % 40, 1 + k % 3);
        }
        assert!(!beside.has_place(&save, Some(n)));
        (save, beside, order)
    }

    #[test]
    fn the_saves_places_come_first() {
        let (save, beside, order) = filled(99);
        assert!(beside.is_empty() && !beside.has_place(&save, None));
        assert_eq!(beside.all(&save, &order).len(), 99);
        let (save, beside, order) = filled(150);
        assert_eq!((in_save(&save).count(), beside.0.len()), (99, 51));
        let all = beside.all(&save, &order);
        let want: Vec<Carried> = (0..150).map(|k| Carried { cat: k / 40, id: k % 40, count: 1 + k % 3 }).collect();
        assert_eq!(all, want, "one list, in the game's order");
    }

    #[test]
    fn a_place_come_free_is_filled_from_beside() {
        let (mut save, mut beside, order) = filled(120);
        // One of the save's out: the first beside it takes its place.
        beside.del(&mut save, &order, 0, 5, 99);
        assert_eq!((in_save(&save).count(), beside.0.len()), (99, 20));
        assert_eq!(bag::get_pl_item_num(&save, 2, 19), 1);
        // One of those beside it (the 118th, one of it) out, by its count and
        // then wholly.
        assert_eq!(beside.count(&save, 2, 37), 1);
        beside.add(&mut save, &order, 2, 37, 200);
        assert_eq!(beside.count(&save, 2, 37), 99);
        beside.del(&mut save, &order, 2, 37, 98);
        assert_eq!(beside.count(&save, 2, 37), 1);
        beside.del(&mut save, &order, 2, 37, 1);
        assert_eq!((beside.count(&save, 2, 37), beside.0.len()), (0, 19));
        // The save emptied by something else.
        for h in in_save(&save.clone()) {
            bag::del_pl_item(&mut save, h.cat, h.id, h.count);
        }
        assert_eq!(in_save(&save).count(), 0);
        beside.settle(&mut save, &order);
        assert_eq!((in_save(&save).count(), beside.0.len()), (19, 0));
        // The save given some of a kind that is beside it.
        beside.0.push(Carried { cat: 2, id: 30, count: 4 });
        let had = bag::get_pl_item_num(&save, 2, 30);
        beside.settle(&mut save, &order);
        assert_eq!((beside.0.len(), bag::get_pl_item_num(&save, 2, 30)), (0, had + 4));
        assert!(had > 0);
    }

    /// Without room given nothing is ever beside the save, whatever is asked.
    #[test]
    fn a_smaller_room_is_kept_to() {
        let (save, beside, _) = filled(30);
        assert!(beside.has_place(&save, None) && !beside.has_place(&save, Some(30)));
        assert!(beside.has_place(&save, Some(31)));
    }
}
