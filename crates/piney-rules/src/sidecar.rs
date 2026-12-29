//! The rules' sidecar beside a card's slot file: `dhdataNN.rules`, JSON,
//! the blake3 hash of the slot file it was written beside and each rule's
//! saved state, mails and ranches by id, what Elf's Haven has beside the
//! save ([`crate::haven`]) and what numbers the mods' own rows have in it
//! ([`Rows`]). One file per slot for every rule: one hash check,
//! one file for an import, a backup, the save editor and its undo to carry. A
//! load takes it only when the hash is the slot's, so a slot written since by
//! anything else (another program, a copy of the slot alone) is not given
//! another save's rules. 0.1.13 wrote the no-cheese mode's own,
//! `dhdataNN.nocheese`: read still, migrated on the next save.

use std::collections::BTreeMap;

use piney_data::edits::Names;
use piney_data::save::{Rows, SaveData};
use serde::{Deserialize, Serialize};

use crate::book::{Json, State};
use crate::haven::Beside;
use crate::mail::PortMail;
use crate::ranch::Herd;

/// The sidecar's extension.
pub const EXT: &str = "rules";

/// 0.1.13's no-cheese sidecar's extension.
pub const LEGACY_EXT: &str = "nocheese";

/// The layout this port writes.
const FORMAT: u32 = 2;

/// The layout of 0.1.13's `.nocheese`.
const LEGACY_FORMAT: u32 = 1;

/// A sidecar found beside a slot.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Side {
    Rules(Vec<u8>),
    NoCheese(Vec<u8>),
}

impl Side {
    pub fn ext(&self) -> &'static str {
        match self {
            Side::Rules(_) => EXT,
            Side::NoCheese(_) => LEGACY_EXT,
        }
    }

    pub fn bytes(&self) -> &[u8] {
        match self {
            Side::Rules(b) | Side::NoCheese(b) => b,
        }
    }
}

/// One rule's part of the file.
#[derive(Serialize, Deserialize)]
struct Kept {
    #[serde(default)]
    saved: serde_json::Value,
    #[serde(default)]
    mails: Vec<PortMail>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    herds: BTreeMap<String, Herd>,
}

#[derive(Serialize, Deserialize)]
struct File {
    format: u32,
    slot: String,
    rules: BTreeMap<String, Kept>,
    #[serde(default, skip_serializing_if = "Beside::is_empty")]
    haven: Beside,
    #[serde(default, skip_serializing_if = "Rows::is_empty")]
    rows: Rows,
}

/// 0.1.13's: its dungeons are the Dungeons remember rule's memory.
#[derive(Serialize, Deserialize)]
struct Legacy {
    format: u32,
    slot: String,
    dungeons: serde_json::Value,
}

fn hash(slot: &[u8]) -> String {
    blake3::hash(slot).to_hex().to_string()
}

/// The sidecar for the slot file `slot` of the rules' states `kept`, what
/// Elf's Haven has beside the save, the mods' rows that are `gone` and the
/// numbers of those there are `now`, where one of the three or the save has
/// them; None with nothing to keep.
pub fn write(kept: &BTreeMap<&str, &State>, haven: &Beside, gone: &Rows, now: &Names, slot: &[u8]) -> Option<Vec<u8>> {
    let save = SaveData::from_bytes(slot).unwrap_or_default();
    let rows = gone.with(now, &save, |moved| {
        haven.has_any(&moved.items) || kept.values().any(|s| s.kept().0.has_any(&moved.words))
    });
    if kept.is_empty() && haven.is_empty() && rows.is_empty() {
        return None;
    }
    let rules = kept
        .iter()
        .map(|(id, s)| {
            let (saved, mails, herds) = s.kept();
            (id.to_string(), Kept { saved: saved.value(), mails: mails.to_vec(), herds: herds.clone() })
        })
        .collect();
    Some(pretty(&File { format: FORMAT, slot: hash(slot), rules, haven: haven.clone(), rows }))
}

/// What a sidecar found beside the slot file `slot` gives: the rules'
/// states, the Haven's and the rows' numbers (from a `.rules`) or 0.1.13's
/// dungeons (from a `.nocheese`).
/// None when it was written beside other bytes or is no sidecar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Read {
    pub states: BTreeMap<String, State>,
    pub beside: Beside,
    pub no_cheese: Option<serde_json::Value>,
    pub rows: Rows,
}

impl Read {
    /// This, and the `save` it goes with, by the numbers the mods' rows have
    /// `now`; its `rows` are then those that are in no table.
    pub fn put_right(mut self, save: &mut SaveData, now: &Names) -> Read {
        let moved = self.rows.put_right(save, now);
        if !moved.is_empty() {
            self.states.values_mut().for_each(|s| s.move_words(&moved.words));
            self.beside.move_items(&moved.items);
        }
        self
    }
}

pub fn read(side: &Side, slot: &[u8]) -> Option<Read> {
    match side {
        Side::Rules(b) => {
            let f: File = serde_json::from_slice(b).ok()?;
            (f.format == FORMAT && f.slot == hash(slot)).then(|| Read {
                states: f
                    .rules
                    .into_iter()
                    .map(|(id, k)| (id, State::of_kept(Json::of_value(&k.saved), k.mails, k.herds)))
                    .collect(),
                beside: f.haven,
                no_cheese: None,
                rows: f.rows,
            })
        }
        Side::NoCheese(b) => {
            let f: Legacy = serde_json::from_slice(b).ok()?;
            (f.format == LEGACY_FORMAT && f.slot == hash(slot))
                .then(|| Read { no_cheese: Some(f.dungeons), ..Read::default() })
        }
    }
}

/// A sidecar of the slot file `old` stamped again for `new` (a save edited
/// in place, with the mods' rows by the numbers they have `now`), in its own
/// layout; None when it was not `old`'s or there is nothing left to keep.
pub fn restamp(side: &Side, old: &[u8], new: &[u8], now: &Names) -> Option<Side> {
    match side {
        Side::Rules(_) => {
            let mut save = SaveData::from_bytes(old).unwrap_or_default();
            let Read { states, beside, rows, .. } = read(side, old)?.put_right(&mut save, now);
            let kept = states.iter().map(|(id, s)| (id.as_str(), s)).collect();
            write(&kept, &beside, &rows, now, new).map(Side::Rules)
        }
        Side::NoCheese(b) => {
            let mut f: Legacy = serde_json::from_slice(b).ok()?;
            if f.format != LEGACY_FORMAT || f.slot != hash(old) {
                return None;
            }
            f.slot = hash(new);
            Some(Side::NoCheese(pretty(&f)))
        }
    }
}

/// 0.1.13's `.nocheese` for the slot file `slot`, byte for byte as it
/// wrote one (an old card for the tests).
pub fn legacy(dungeons: serde_json::Value, slot: &[u8]) -> Vec<u8> {
    pretty(&Legacy { format: LEGACY_FORMAT, slot: hash(slot), dungeons })
}

/// Written as the port writes a sidecar.
fn pretty<T: Serialize>(v: &T) -> Vec<u8> {
    serde_json::to_vec_pretty(v).expect("plain data")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sidecar_is_its_slot_s_alone() {
        let mut s = State::default();
        s.set_saved(&vec![1, 2, 3]);
        let kept = BTreeMap::from([("dungeons_remember", &s)]);
        let (slot, other) = (vec![1u8; 64], vec![2u8; 64]);
        let names = |all: &[(&str, usize)]| -> Names { all.iter().map(|&(place, n)| (place.into(), n)).collect() };
        let written =
            |kept: &BTreeMap<_, _>, haven: &Beside, now: &Names| write(kept, haven, &Rows::default(), now, &slot);
        let was = names(&[("battle.item_r.a", 23), ("battle.item_r.cold-drink", 24)]);
        assert_eq!(written(&BTreeMap::new(), &Beside::default(), &was), None, "a save that has none of a mod's");
        let bare = String::from_utf8(written(&kept, &Beside::default(), &was).unwrap()).unwrap();
        assert!(!bare.contains("haven") && !bare.contains("rows"), "as before without anything beside the save");
        let holds =
            |id| serde_json::from_value::<Beside>(serde_json::json!([{ "cat": 10, "id": id, "count": 2 }])).unwrap();
        let haven = holds(24);
        let side = Side::Rules(written(&kept, &haven, &was).unwrap());
        let got = read(&side, &slot).expect("its slot's");
        assert_eq!(got.beside, haven);
        assert_eq!(got.states["dungeons_remember"].saved::<Vec<i32>>(), [1, 2, 3]);
        assert_eq!(read(&side, &other), None, "another slot's bytes");
        assert_eq!(read(&Side::Rules(b"{}".to_vec()), &slot), None, "no sidecar");
        // Edited with other mods in use: what is beside the save as well is by
        // the numbers of now, and no more is told of than there is.
        let now = names(&[("battle.item_r.a", 23), ("battle.item_r.b", 24), ("battle.item_r.cold-drink", 25)]);
        let moved = restamp(&side, &slot, &other, &now).unwrap();
        let got = read(&moved, &other).unwrap();
        assert_eq!((&got.beside, &got.states), (&holds(25), &read(&side, &slot).unwrap().states));
        let again = got.put_right(&mut SaveData::default(), &was);
        assert_eq!((again.beside, again.rows.is_empty()), (haven, true));
        assert!(read(&moved, &slot).is_none());
        assert_eq!(restamp(&side, &other, &slot, &now), None);
    }

    /// 0.1.13's file, as it wrote it: read for its slot only, its
    /// dungeons handed on as they are; re-stamped in its own layout.
    #[test]
    fn a_nocheese_file_reads() {
        let slot = vec![7u8; 32];
        let dungeons = serde_json::json!([{"key": {"server": 0, "words": [1, 13, 26], "dungeon": 0, "seed": 9}, "standing": null, "rooms": []}]);
        let side = Side::NoCheese(legacy(dungeons.clone(), &slot));
        let got = read(&side, &slot).expect("its slot's");
        assert!(got.states.is_empty());
        assert_eq!(got.no_cheese.unwrap()[0]["key"]["words"][2], 26);
        assert_eq!(read(&side, &[0u8; 32]), None);
        let moved = restamp(&side, &slot, &[0u8; 32], &Names::new()).unwrap();
        assert_eq!(moved.ext(), LEGACY_EXT);
        assert_eq!(moved, Side::NoCheese(legacy(dungeons, &[0u8; 32])), "as 0.1.13 would write it");
    }
}
