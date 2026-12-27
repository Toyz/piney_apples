//! What a rule puts in the world ([`crate::Action::Put`],
//! docs/port/encounters.md, docs/port/people.md).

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
    /// Someone to meet, in a town as well.
    Person(Person),
    /// A place to come to, in a town as well.
    Spot(Site),
}

/// Someone of a rule's own. The action button on them is told of
/// ([`crate::hook::Operate`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    /// What the rule calls them. A place has one of a rule's by one name.
    pub who: String,
    /// The name the player sees.
    pub name: String,
    /// Whose looks they have: a row of the game's table of the people in the
    /// towns (`battle.npcs`).
    pub look: i32,
    /// What they say to the player where no rule does anything about it.
    pub says: Vec<String>,
    /// They come as through the Chaos Gate, and do not just stand there.
    pub arrives: bool,
    /// How near is with them ([`crate::hook::SpotEntered`]); 0, never.
    pub radius: i32,
}

/// A place on the ground of a rule's own, which nothing marks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Site {
    /// What the rule calls it, among its people's names.
    pub who: String,
    /// The player is told of within so much of it
    /// ([`crate::hook::SpotEntered`]); 0, never.
    pub radius: i32,
    /// With a name it can be examined, by the action button
    /// ([`crate::hook::Operate`]), and the player sees it.
    pub name: String,
    /// What is to be read then where no rule does anything about it.
    pub says: Vec<String>,
}

/// What a person of a rule's own is asked to do ([`crate::Action::Send`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Errand {
    /// Straight there, on foot, through what is in between.
    Walk(Spot),
    /// Straight there, running.
    Run(Spot),
    /// Away, as through the Chaos Gate.
    Leave,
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

/// The circle round a spot or a person of a rule's own, and whether the
/// player is in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Circle {
    pub by: String,
    pub who: String,
    pub at: Point,
    pub radius: i32,
    pub inside: bool,
}

impl Circle {
    /// Whether `p` is in it.
    pub fn holds(&self, p: Point) -> bool {
        let [dx, dy, r] = [p.x - self.at.x, p.y - self.at.y, self.radius].map(i64::from);
        dx * dx + dy * dy <= r * r
    }
}

/// Where someone a rule has put there stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Met {
    pub rule: String,
    pub who: String,
    pub at: Point,
}
