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
    Foe(Box<Monster>),
    /// A treasure box, holding this item (category, number) or what the game
    /// draws for one.
    Chest {
        item: Option<[i32; 2]>,
        trapped: bool,
    },
    /// A closed portal, holding these foes or what the game draws for one.
    Portal(Option<Vec<Monster>>),
    /// Someone to meet, in a town as well.
    Person(Person),
    /// A place to come to, in a town as well.
    Spot(Site),
}

/// A foe a rule brings: a row of the game's table (`battle.enemies`), and
/// what is its own about it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Monster {
    pub row: i32,
    pub own: Traits,
}

impl From<i32> for Monster {
    fn from(row: i32) -> Monster {
        Monster { row, own: Traits::default() }
    }
}

impl From<Monster> for What {
    fn from(foe: Monster) -> What {
        What::Foe(Box::new(foe))
    }
}

/// What a rule makes of a foe. What is left out stays as its row has it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Traits {
    /// The rule, which the book writes in.
    pub rule: String,
    /// What the rule calls it ([`crate::hook::Foe`]); more than one may have
    /// the same.
    pub who: String,
    /// The name the player sees.
    pub name: Option<String>,
    /// In percent of its row's.
    pub size: Option<i32>,
    /// The shape of a mod's it has, on the bones of its row's model.
    pub model: Option<String>,
    pub tint: Option<Tint>,
    pub level: Option<i32>,
    pub hp: Option<i32>,
    pub sp: Option<i32>,
    /// How much its Protect stands before it breaks.
    pub protect: Option<i32>,
    pub physical: Powers,
    pub magical: Powers,
    /// Earth, water, fire, wood, thunder and darkness.
    pub elements: Option<[i32; 6]>,
    pub mind: Option<i32>,
    pub body: Option<i32>,
    /// What Data Drain makes of it (category, number): one to three, from the
    /// likeliest to the rarest.
    pub gives: Vec<[i32; 2]>,
    pub habits: Habits,
}

/// How a foe goes about things, and what it does to one. What is left out
/// stays as its row has it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Habits {
    /// In percent of its row's.
    pub speed: Option<i32>,
    /// From how far it goes for someone; never at 0.
    pub sees: Option<i32>,
    /// How far from where it came it follows them.
    pub roams: Option<i32>,
    /// How far from them it stands to attack.
    pub stands: Option<i32>,
    /// The frames between its attacks, at least.
    pub pause: Option<i32>,
    pub prefers: Option<Prefers>,
    /// The numbers of the skills it casts, at most two.
    pub spells: Option<Vec<i32>>,
    /// How strong its blows are and how sure, as a skill's are.
    pub power: Option<i32>,
    pub accuracy: Option<i32>,
    pub element: Option<Element>,
}

/// Whom of the party a foe goes for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Prefers {
    Nearest,
    LeastHp,
    LowestLevel,
}

/// What a foe's blows are of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Element {
    Plain,
    Earth,
    Water,
    Fire,
    Wood,
    Thunder,
    Darkness,
}

/// The physical or the magical four of [`Traits`], as in
/// [`crate::hook::Power`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Powers {
    pub attack: Option<i32>,
    pub defence: Option<i32>,
    pub accuracy: Option<i32>,
    pub evasion: Option<i32>,
}

/// How strong a foe is, in percent of what it has. What is left out stays.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Might {
    pub level: Option<i32>,
    pub hp: Option<i32>,
    pub sp: Option<i32>,
    pub protect: Option<i32>,
    pub physical: Powers,
    pub magical: Powers,
    pub mind: Option<i32>,
    pub body: Option<i32>,
}

/// A colour laid over a foe, and how much of it, in percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tint {
    pub colour: [u8; 3],
    pub depth: i32,
}

/// Someone of a rule's own. The action button on them is told of
/// ([`crate::hook::Operate`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    /// What the rule calls them. A place has one of a rule's by one name.
    pub who: String,
    /// The name the player sees.
    pub name: String,
    pub look: Likeness,
    /// The shape of a mod's (docs/port/models.md) that they have on the bones
    /// of that look, and nobody else of it has.
    pub model: Option<String>,
    /// What they say to the player where no rule does anything about it.
    pub says: Vec<String>,
    /// They come as through the Chaos Gate, and do not just stand there.
    pub arrives: bool,
    /// How near is with them ([`crate::hook::SpotEntered`]); 0, never.
    pub radius: i32,
}

/// Whose looks a person has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Likeness {
    /// A row's of the game's table of the people in the towns
    /// (`battle.npcs`).
    Row(i32),
    /// One of the party's, with the weapon they have by now: 0 is Kite, 15
    /// BlackRose.
    Member(i32),
}

impl Default for Likeness {
    fn default() -> Likeness {
        Likeness::Row(0)
    }
}

impl From<i32> for Likeness {
    fn from(row: i32) -> Likeness {
        Likeness::Row(row)
    }
}

/// A place on the ground of a rule's own, which nothing marks but its
/// [`Thing`].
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
    /// How far one comes; None, they go through it.
    pub solid: Option<Solid>,
    /// What stands there.
    pub thing: Option<Thing>,
    pub shines: Vec<Lamp>,
}

/// A light a [`Site`] throws on who and what is near.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lamp {
    pub colour: [u8; 3],
    /// How far; None, to everyone in the place, and as bright everywhere.
    pub reach: Option<i32>,
    /// How far from the place it is, and how high over it; of a [`Thing`], as
    /// its model was made, turned and as large as it is.
    pub x: i32,
    pub y: i32,
    pub up: i32,
}

/// What of a [`Site`] is in the way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Solid {
    /// Nobody comes nearer to it than so much.
    Round(i32),
    /// What its [`Thing`] is made of: they walk on its floors, up its stairs
    /// and against its walls.
    Shaped,
}

/// A model of a mod's that stands somewhere by itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Thing {
    pub model: String,
    /// Where its front looks, in degrees: 0 is along -y, 90 along x. Left out,
    /// to the player as it is put.
    pub turn: Option<i32>,
    /// In percent of what it was made.
    pub size: Option<i32>,
    /// It is not drawn, and only solid.
    pub unseen: bool,
    /// It is seen from everywhere, as a town's houses are, and does not fade as
    /// everyone does.
    pub far: bool,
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

/// A place, in the units the map counts in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
    /// How high; None, on the ground there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<i32>,
}

impl Point {
    /// The ground at `x`, `y`.
    pub const fn on(x: i32, y: i32) -> Point {
        Point { x, y, z: None }
    }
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
    /// Whether one is in it whose way to its middle is `off`.
    pub fn reaches(&self, off: Point) -> bool {
        let [dx, dy, r] = [off.x, off.y, self.radius].map(i64::from);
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
