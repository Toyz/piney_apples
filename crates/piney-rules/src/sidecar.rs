//! The rules' sidecar beside a card's slot file: `dhdataNN.rules`, JSON,
//! the blake3 hash of the slot file it was written beside and each rule's
//! saved state, mails and ranches by id, and what Elf's Haven has beside the
//! save ([`crate::haven`]). One file per slot for every rule: one hash check,
//! one file for an import, a backup, the save editor and its undo to carry. A
//! load takes it only when the hash is the slot's, so a slot written since by
//! anything else (another program, a copy of the slot alone) is not given
//! another save's rules. 0.1.13 wrote the no-cheese mode's own,
//! `dhdataNN.nocheese`: read still, migrated on the next save.

use std::collections::BTreeMap;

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

/// The sidecar for the slot file `slot` of the rules' states `kept` and what
/// Elf's Haven has beside the save.
pub fn write(kept: &BTreeMap<&str, &State>, haven: &Beside, slot: &[u8]) -> Vec<u8> {
    let rules = kept
        .iter()
        .map(|(id, s)| {
            let (saved, mails, herds) = s.kept();
            (id.to_string(), Kept { saved: saved.value(), mails: mails.to_vec(), herds: herds.clone() })
        })
        .collect();
    pretty(&File { format: FORMAT, slot: hash(slot), rules, haven: haven.clone() })
}

/// What a sidecar found beside the slot file `slot` gives: the rules'
/// states and the Haven's (from a `.rules`) or 0.1.13's dungeons (from a
/// `.nocheese`).
/// None when it was written beside other bytes or is no sidecar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Read {
    pub states: BTreeMap<String, State>,
    pub beside: Beside,
    pub no_cheese: Option<serde_json::Value>,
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
/// in place), in its own layout; None when it was not `old`'s.
pub fn restamp(side: &Side, old: &[u8], new: &[u8]) -> Option<Side> {
    match side {
        Side::Rules(b) => {
            let mut f: File = serde_json::from_slice(b).ok()?;
            if f.format != FORMAT || f.slot != hash(old) {
                return None;
            }
            f.slot = hash(new);
            Some(Side::Rules(pretty(&f)))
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
        let bare = write(&kept, &Beside::default(), &slot);
        assert!(!String::from_utf8(bare).unwrap().contains("haven"), "as before without anything beside the save");
        let haven: Beside = serde_json::from_str(r#"[{"cat": 1, "id": 7, "count": 2}]"#).unwrap();
        let side = Side::Rules(write(&kept, &haven, &slot));
        let got = read(&side, &slot).expect("its slot's");
        assert_eq!(got.beside, haven);
        assert_eq!(got.states["dungeons_remember"].saved::<Vec<i32>>(), [1, 2, 3]);
        assert_eq!(read(&side, &other), None, "another slot's bytes");
        assert_eq!(read(&Side::Rules(b"{}".to_vec()), &slot), None, "no sidecar");
        let moved = restamp(&side, &slot, &other).unwrap();
        assert!(read(&moved, &other).is_some_and(|r| r.beside == haven) && read(&moved, &slot).is_none());
        assert_eq!(restamp(&side, &other, &slot), None);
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
        let moved = restamp(&side, &slot, &[0u8; 32]).unwrap();
        assert_eq!(moved.ext(), LEGACY_EXT);
        assert_eq!(moved, Side::NoCheese(legacy(dungeons, &[0u8; 32])), "as 0.1.13 would write it");
    }
}
