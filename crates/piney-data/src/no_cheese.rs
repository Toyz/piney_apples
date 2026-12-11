//! Not the game's: what the no-cheese dungeon mode remembers of the random
//! dungeons the player left before opening their Gott statue
//! (docs/port/no-cheese.md). The game makes a dungeon's boxes, portals
//! and statue anew on every entry from its field; with the mode on, the
//! port takes away again what the player had opened, broken or cleared.
//! It travels with the save state and beside the card's slot, never in
//! the PS2 save.

use serde::{Deserialize, Serialize};

/// The dungeons remembered, in the order first entered.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memory {
    pub dungeons: Vec<Dungeon>,
}

/// Which dungeon: `game.server`, the area's three words (`WORLD_MAN` A, B,
/// C), `game.dungeon`, and `dungeonSeed[dungeon]` the layout came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    pub server: i32,
    pub words: [i32; 3],
    pub dungeon: i32,
    pub seed: u32,
}

/// One dungeon's memory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dungeon {
    pub key: Key,
    /// What `WORLD_MAN::EntryGimmick`'s setters placed that still stood
    /// when the party last left the dungeon; None until it first leaves.
    pub standing: Option<Vec<Standing>>,
    /// Each room's breakables, by the room's dummies' order.
    pub rooms: Vec<Room>,
}

/// A box, food, portal or idol left standing: its list, row, room and
/// place (x and y as the setter put them).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standing {
    pub circle: bool,
    pub id: i32,
    pub floor: i32,
    pub block: i32,
    pub at: [u32; 2],
}

impl Standing {
    /// The same object: list, row and room, and within a unit of the place
    /// (a portal's `w2p`/`p2w` round trip may move its last bit).
    pub fn matches(&self, other: &Standing) -> bool {
        let near = |a: u32, b: u32| (f32::from_bits(a) - f32::from_bits(b)).abs() < 1.0;
        (self.circle, self.id, self.floor, self.block) == (other.circle, other.id, other.floor, other.block)
            && near(self.at[0], other.at[0])
            && near(self.at[1], other.at[1])
    }
}

/// A room's breakables: each dummy's row while it stands, None once broken.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    pub floor: i32,
    pub block: i32,
    pub breakables: Vec<Option<i32>>,
}

impl Memory {
    pub fn is_empty(&self) -> bool {
        self.dungeons.is_empty()
    }

    pub fn get(&self, key: &Key) -> Option<&Dungeon> {
        self.dungeons.iter().find(|d| d.key == *key)
    }

    /// The dungeon's memory, begun empty if there is none.
    pub fn entry(&mut self, key: Key) -> &mut Dungeon {
        match self.dungeons.iter().position(|d| d.key == key) {
            Some(i) => &mut self.dungeons[i],
            None => {
                self.dungeons.push(Dungeon { key, standing: None, rooms: Vec::new() });
                self.dungeons.last_mut().expect("just pushed")
            }
        }
    }

    /// The statue opened: the dungeon is the game's again.
    pub fn forget(&mut self, key: &Key) {
        self.dungeons.retain(|d| d.key != *key);
    }
}

impl Dungeon {
    pub fn room(&self, floor: i32, block: i32) -> Option<&Room> {
        self.rooms.iter().find(|r| (r.floor, r.block) == (floor, block))
    }

    /// The room's breakables as the party leaves it.
    pub fn set_room(&mut self, floor: i32, block: i32, breakables: Vec<Option<i32>>) {
        match self.rooms.iter_mut().find(|r| (r.floor, r.block) == (floor, block)) {
            Some(r) => r.breakables = breakables,
            None => self.rooms.push(Room { floor, block, breakables }),
        }
    }
}

/// The sidecar's extension: `dhdataNN.nocheese` beside slot file
/// `dhdataNN`.
pub const EXT: &str = "nocheese";

/// The sidecar's layout version.
const FORMAT: u32 = 1;

/// What the sidecar holds (JSON): the slot file's hash it was written
/// beside, so a slot written since by anything else (another program, an
/// import, a copy of the slot alone) is not given another save's dungeons.
#[derive(Serialize, Deserialize)]
struct Sidecar {
    format: u32,
    slot: String,
    dungeons: Vec<Dungeon>,
}

fn hash(slot: &[u8]) -> String {
    blake3::hash(slot).to_hex().to_string()
}

impl Memory {
    /// The sidecar for the slot file `slot`.
    pub fn sidecar(&self, slot: &[u8]) -> Vec<u8> {
        let s = Sidecar { format: FORMAT, slot: hash(slot), dungeons: self.dungeons.clone() };
        serde_json::to_vec_pretty(&s).expect("plain data")
    }

    /// The memory a sidecar holds for the slot file `slot`; None when it
    /// was written beside other bytes, or is no sidecar of this layout.
    pub fn of_sidecar(bytes: &[u8], slot: &[u8]) -> Option<Memory> {
        let s: Sidecar = serde_json::from_slice(bytes).ok()?;
        (s.format == FORMAT && s.slot == hash(slot)).then_some(Memory { dungeons: s.dungeons })
    }

    /// A sidecar of the slot file `old` written again for `new` (a save
    /// edited in place); None when it was not `old`'s.
    pub fn restamp(bytes: &[u8], old: &[u8], new: &[u8]) -> Option<Vec<u8>> {
        Some(Memory::of_sidecar(bytes, old)?.sidecar(new))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32) -> [u32; 2] {
        [x.to_bits(), y.to_bits()]
    }

    #[test]
    fn a_standing_object_matches_its_place_within_a_unit() {
        let a = Standing { circle: true, id: 15, floor: 0, block: 2, at: at(12000.0, 30000.0) };
        assert!(a.matches(&Standing { at: at(12000.5, 29999.5), ..a }));
        assert!(!a.matches(&Standing { at: at(12002.0, 30000.0), ..a }));
        assert!(!a.matches(&Standing { block: 3, ..a }));
        assert!(!a.matches(&Standing { circle: false, ..a }));
    }

    #[test]
    fn memory_keeps_one_entry_a_dungeon_and_forgets_it() {
        let key = Key { server: 0, words: [1, 13, 26], dungeon: 0, seed: 7 };
        let mut m = Memory::default();
        m.entry(key).set_room(0, 1, vec![Some(8), None]);
        m.entry(key).set_room(0, 1, vec![None, None]);
        m.entry(Key { dungeon: 1, ..key });
        assert_eq!(m.dungeons.len(), 2);
        assert_eq!(m.get(&key).and_then(|d| d.room(0, 1)).map(|r| r.breakables.clone()), Some(vec![None, None]));
        m.forget(&key);
        assert!(m.get(&key).is_none() && !m.is_empty());
    }

    #[test]
    fn a_sidecar_is_its_slot_s_alone() {
        let key = Key { server: 1, words: [3, 4, 5], dungeon: 0, seed: 9 };
        let mut m = Memory::default();
        m.entry(key).standing = Some(vec![Standing { circle: false, id: 0, floor: 1, block: 2, at: [7, 8] }]);
        let (slot, other) = (vec![1u8; 64], vec![2u8; 64]);
        let side = m.sidecar(&slot);
        assert_eq!(Memory::of_sidecar(&side, &slot), Some(m.clone()));
        assert_eq!(Memory::of_sidecar(&side, &other), None, "another slot's bytes");
        assert_eq!(Memory::of_sidecar(b"{}", &slot), None, "no sidecar");
        let moved = Memory::restamp(&side, &slot, &other).unwrap();
        assert_eq!(Memory::of_sidecar(&moved, &other), Some(m));
        assert_eq!(Memory::restamp(&side, &other, &slot), None);
    }
}
