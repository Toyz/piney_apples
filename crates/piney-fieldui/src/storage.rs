//! Elf's Haven's storage as the pages see it: the save's 99 places, and not
//! the game's, what a rule gave it room for past them (piney-rules'
//! `StorageListed` hook and `haven`, docs/port/rules.md). Without such a rule
//! it is the save's list alone.

use piney_data::save::STORAGE_SLOTS;
use piney_rules::hook::StorageListed;
use piney_rules::{Action, Hook, HookKind};

use crate::ctrl::Ctx;
use crate::items::{self, Item};

/// All that is kept, in the order it is listed in.
pub fn kept(x: &Ctx) -> Vec<Item> {
    let save = &x.save;
    if save.rules.beside.is_empty() {
        return (0..STORAGE_SLOTS).map(|k| items::pl_item(save, k)).collect();
    }
    let all = save.rules.beside.all(&save.save, &x.texts.talk.shop.order);
    all.into_iter().map(|c| Item { cat: c.cat as i8, id: c.id as i16, num: c.count as i8 }).collect()
}

/// How many kinds a rule has room made for, `None` for the save's 99.
pub fn room(x: &mut Ctx) -> Option<i32> {
    if !x.save.rules.listening(HookKind::StorageListed) {
        return None;
    }
    let kept = x.save.rules.beside.all(&x.save.save, &x.texts.talk.shop.order);
    let hook = Hook::StorageListed(StorageListed { kept, room: STORAGE_SLOTS as i32 });
    let mut room = None;
    for a in x.save.rules.hook(x.texts.volume, &hook, &mut x.save.save) {
        match a {
            Action::Room(n) => room = Some(n.max(0)),
            a => tracing::warn!("{a:?} is not taken at StorageListed"),
        }
    }
    room
}

/// How many of an item are kept.
pub fn count(x: &Ctx, cat: i32, id: i32) -> i32 {
    x.save.rules.beside.count(&x.save.save, cat, id)
}

/// Whether one kind more finds a place.
pub fn has_place(x: &mut Ctx) -> bool {
    let room = room(x);
    x.save.rules.beside.has_place(&x.save.save, room)
}

/// `num` of an item from the bag into the storage, or out of it (`AddPlItem`
/// and `DelPlItem`, wherever it is kept).
pub fn add(x: &mut Ctx, cat: i32, id: i32, num: i32) {
    let order = x.texts.talk.shop.order;
    x.save.rules.beside.add(&mut x.save.save, &order, cat, id, num);
}

pub fn del(x: &mut Ctx, cat: i32, id: i32, num: i32) {
    let order = x.texts.talk.shop.order;
    x.save.rules.beside.del(&mut x.save.save, &order, cat, id, num);
}

/// A page of the storage opens: a save edited outside the game may have places
/// free that what is beside it can take.
pub fn settle(x: &mut Ctx) {
    if !x.save.rules.beside.is_empty() {
        let order = x.texts.talk.shop.order;
        x.save.rules.beside.settle(&mut x.save.save, &order);
    }
}
