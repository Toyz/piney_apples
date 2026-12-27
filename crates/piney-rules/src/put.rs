//! What a rule puts in a field or a dungeon ([`crate::Action::Put`],
//! docs/port/encounters.md).

use serde::{Deserialize, Serialize};

/// A thing and its place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Put {
    pub what: What,
    pub at: Spot,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum What {
    /// A foe, by its row of the game's table (`battle.enemies`).
    Foe(i32),
    /// A treasure box, holding this item (category, number) or what the game
    /// draws for one.
    Chest { item: Option<[i32; 2]>, trapped: bool },
    /// A closed portal, holding these foes or what the game draws for one.
    Portal(Option<Vec<i32>>),
}

/// A place on the ground, in the units the map counts in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spot {
    At(Point),
    /// So far before the one under the pad, and to their right; nearer where
    /// a wall is in between.
    Ahead {
        by: i32,
        aside: i32,
    },
}

/// Where one of the party stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stand {
    pub member: i32,
    pub at: Point,
}
