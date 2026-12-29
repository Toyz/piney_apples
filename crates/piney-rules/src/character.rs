//! A character as the save has them, for a rule that asks: their level, their
//! lasting numbers and what they wear.

use std::collections::BTreeMap;

use piney_data::save::{Class, SaveData, Stat, by_id, offset};
use piney_data::volume::Volume;
use serde::{Deserialize, Serialize};

/// `ccSpcParam`'s equipment (six shorts, head to shield).
const EQUIPMENT: usize = 0xc8;
const WEAPON: usize = EQUIPMENT + 8;

/// What a character has on: the category and the row of an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Worn {
    pub cat: i32,
    pub id: i32,
}

/// A character, whether in the party or not.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Character {
    /// Their number, 0 Kite.
    pub id: i32,
    /// Kite has their member address; himself he always has.
    pub address: bool,
    /// None for a class the game has not.
    pub class: Option<Class>,
    pub level: i32,
    /// What they have of the 1000 to the next level.
    pub experience: i32,
    pub gold: i32,
    pub friendship: i32,
    /// Their own numbers, without what they wear
    /// ([`crate::Action::Raise`]).
    pub stats: BTreeMap<Stat, i32>,
    /// The weapon, then head, body, hands and legs, as far as they have any
    /// on.
    pub worn: Vec<Worn>,
}

impl Character {
    /// Character `id` of `save`; None for a number the volume does not have.
    pub fn of(volume: Volume, save: &SaveData, id: i32) -> Option<Character> {
        let n = usize::try_from(id).ok().filter(|&n| n < volume.characters())?;
        let record = by_id::spc_param(n);
        let short = |at: usize| i32::from(save.i16(record + at));
        let weapon = [(short(offset::SPC_JOB), short(WEAPON))];
        let armor = (0..4).map(|k| (6 + k as i32, short(EQUIPMENT + 2 * k)));
        let on = weapon.into_iter().chain(armor).filter(|&(_, row)| row >= 0);
        Some(Character {
            id,
            address: id == 0 || save.party_member_flag() >> n & 1 != 0,
            class: save.class(n),
            level: short(offset::SPC_LEVEL),
            experience: short(offset::SPC_EXPERIENCE),
            gold: save.i32(record + offset::SPC_GOLD),
            friendship: short(offset::SPC_FRIENDSHIP),
            stats: Stat::ALL.into_iter().map(|s| (s, save.stat(n, s))).collect(),
            worn: on.map(|(cat, id)| Worn { cat, id }).collect(),
        })
    }
}
