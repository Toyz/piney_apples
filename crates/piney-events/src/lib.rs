//! What happens in play, told to whoever listens. The port's game code
//! raises an [`Event`] where the game does the thing (a chest opened, a foe
//! killed, a gate's warp), once, with [`raise`]; the session's [`Events`]
//! hub hands the frame's events to each [`Observer`] at the frame's end,
//! with a read-only [`View`] of the save. Listening never changes the game:
//! an observer gets `&Event` and the view, never anything to write. Events
//! are typed ids (an item's category and row, an enemy's table row, a word
//! address); names are piney-codex's, where they are shown.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

mod hub;
pub mod journal;
mod view;

pub use hub::{Events, Listening, Observer, Raised, listening, raise, raise_of};
pub use piney_data::volume::Volume;
pub use piney_data::world::{Server, Town};
use serde::{Deserialize, Serialize};
pub use view::View;

/// A game frame: `ccSys.count`, the frames since power-on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Frame(pub u64);

/// An item: its category (0-15) and its row, the console's two numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Item {
    pub category: u8,
    pub id: u16,
}

impl Item {
    /// The item `category`, `id` name; None for no item (either below 0,
    /// or a category past the sixteen).
    pub fn new(category: i32, id: i32) -> Option<Item> {
        Some(Item { category: u8::try_from(category).ok().filter(|&c| c < 16)?, id: u16::try_from(id).ok()? })
    }

    /// An item code (`category << 16 | row`), None for none.
    pub fn of_code(code: i32) -> Option<Item> {
        if code < 0 {
            return None;
        }
        Item::new(code >> 16, code & 0xffff)
    }
}

/// A foe, by its table row: `enemyTbl`'s for an enemy, `bossTbl`'s for a
/// boss.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Foe {
    Enemy(u16),
    Boss(u16),
}

/// Where the party is: a Root Town, an area of The World by its three
/// words on a server (the story area they make, if any), or a story place
/// with no address (a story map, a boss's arena).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Place {
    Town(Town),
    Area { server: Server, words: [i32; 3], story: Option<u16> },
    Story(u16),
}

/// A floor of the area's dungeon: `ccGame.dungeon` (field type 4's lake is
/// dungeon 0, its floors below dungeon 1) and `ccGame.floor` (0 the first).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Floor {
    pub dungeon: u8,
    pub floor: u8,
}

/// Where an item got came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Source {
    /// A treasure box (`ItemBoxMenu`, the item tutorial's box).
    Chest,
    /// A trapped box opened as it is (`TrapBoxMenu`).
    TrappedChest,
    /// A Gott statue (`ItemIdolMenu`).
    Idol,
    /// A Zeit statue (`TimeIdolMenu`).
    TimeStatue,
    /// A Spring of Myst (`FountainMenu`).
    Spring,
    /// A merchant (`BuyMenu`).
    Shop,
    /// A breakable object, a virus core, a Grunty food (menus 34-37, 43).
    Drop,
    /// A trade with a PC.
    Trade,
    /// A Grunty's present.
    Gift,
    /// A Data Drain's take, or the bracelet's growth after one.
    Drain,
    /// The story's events.
    Event,
}

/// On whom an item was used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum On {
    Member(u8),
    Foe(Foe),
}

/// Something that happened in play.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
#[non_exhaustive]
pub enum Event {
    /// The game started on this volume (power-on).
    VolumeStarted { volume: Volume },
    /// A new scene set up (`ccSetupGameCtrl`): a town, a field, a dungeon
    /// (with its floor), a story map.
    Entered { place: Place, floor: Option<Floor> },
    /// Another floor of the same dungeon.
    FloorChanged { floor: Floor },
    /// The battle mode is on (`ccGame::SetInBattle`): a foe is near.
    FightBegan,
    /// It is off again, the foes felled or left behind. Not told where the
    /// party leaves the place in the middle of a fight.
    FightEnded,
    /// One of the party is down, by a blow of `by` or by none (a poison, an
    /// event).
    MemberFell { member: u8, by: Option<Foe> },
    /// One of the party who was down is brought back.
    MemberRevived { member: u8 },
    /// A foe came into the fight: an enemy's entry, a boss's start.
    Fought { foe: Foe },
    /// An enemy's death (`ccExpDistributor`'s call), or a boss's exit with
    /// its HP gone.
    Defeated { foe: Foe },
    /// A hit filled the protect gauge and broke it: Data Drain's window.
    ProtectBroken { foe: Foe },
    /// A Data Drain on a foe, and the items its rules gave.
    Drained { foe: Foe, got: Vec<Item> },
    /// An item into Kite's bag.
    GotItem { item: Item, n: u16, from: Source },
    /// `n` of an item out of Kite's bag to a merchant (`SellMenu`), for `gold`
    /// in all; `price` is what a shop asks for one.
    Sold { item: Item, n: u16, price: i32, gold: i32 },
    /// Someone of the party used an item (`ccUseItemRequest`), on whom; None
    /// on a thing.
    UsedItem { member: u8, item: Item, on: Option<On> },
    /// A gift to a party member (`PresentMenu`).
    Gave { member: u8, item: Item },
    /// A skill into a character's skill list (`ccSaveData::AddSkill`).
    LearnedSkill { member: u8, skill: u16 },
    /// A character's level up, to `level`.
    LevelUp { member: u8, level: u8 },
    /// The game written to the memory card (`ccSaveSys`'s write).
    Saved { slot: u8 },
    /// An event of the story is over, by its number (`event_end` as it plays,
    /// not as a later volume runs the earlier ones').
    StoryEnded { event: u16 },
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An event's journal line is the event as JSON, tagged by its kind,
    /// and reads back the same.
    #[test]
    fn events_read_back() {
        let all = [
            Event::VolumeStarted { volume: Volume::Mut },
            Event::Entered {
                place: Place::Area { server: Server::Theta, words: [131, 7, 52], story: Some(108) },
                floor: Some(Floor { dungeon: 1, floor: 3 }),
            },
            Event::Entered { place: Place::Town(Town::MacAnu), floor: None },
            Event::Entered { place: Place::Story(15), floor: None },
            Event::FloorChanged { floor: Floor { dungeon: 0, floor: 1 } },
            Event::FightBegan,
            Event::FightEnded,
            Event::MemberFell { member: 1, by: Some(Foe::Enemy(12)) },
            Event::MemberRevived { member: 1 },
            Event::Fought { foe: Foe::Enemy(12) },
            Event::Defeated { foe: Foe::Boss(3) },
            Event::ProtectBroken { foe: Foe::Enemy(40) },
            Event::Drained { foe: Foe::Enemy(40), got: vec![Item { category: 10, id: 2 }] },
            Event::GotItem { item: Item { category: 15, id: 9 }, n: 1, from: Source::TrappedChest },
            Event::UsedItem { member: 0, item: Item { category: 10, id: 0 }, on: Some(On::Member(2)) },
            Event::UsedItem { member: 1, item: Item { category: 11, id: 3 }, on: Some(On::Foe(Foe::Enemy(12))) },
            Event::Gave { member: 2, item: Item { category: 12, id: 4 } },
            Event::LearnedSkill { member: 0, skill: 2 },
            Event::LevelUp { member: 0, level: 12 },
            Event::Saved { slot: 1 },
            Event::StoryEnded { event: 31 },
        ];
        for e in all {
            let line = serde_json::to_string(&e).unwrap();
            assert!(line.starts_with("{\"kind\":"), "{line}");
            assert_eq!(serde_json::from_str::<Event>(&line).unwrap(), e);
        }
    }

    #[test]
    fn item_codes() {
        assert_eq!(Item::of_code(10 << 16 | 3), Some(Item { category: 10, id: 3 }));
        assert_eq!(Item::of_code(0xf_001a), Some(Item { category: 15, id: 26 }));
        assert_eq!(Item::of_code(-1), None);
        assert_eq!(Item::new(16, 0), None);
        assert_eq!(Item::new(3, -1), None);
    }
}
