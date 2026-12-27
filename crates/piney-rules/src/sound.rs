//! The sounds a rule plays when it wants to: music of its own in place of the
//! place's, and what is heard over the rest (docs/port/music.md).

use serde::{Deserialize, Serialize};

use crate::put::Point;

/// The music of a place as a rule wants it, by the names of a mod's
/// recordings; None stays as the place has it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tune {
    pub place: Option<String>,
    /// While the party fights.
    pub battle: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sound {
    pub what: Source,
    /// In a hundred of what it is.
    pub volume: i32,
    /// Where it comes from; None, from nowhere, as loud on both sides.
    pub from: Option<Origin>,
    /// How far from there it is not heard any more.
    pub reach: i32,
    /// Again and again, until it is stopped, the place is left or the rule
    /// goes off.
    pub loops: bool,
    /// A recording as loud as the player has the voices. From nowhere, it is
    /// the voice of who speaks in the window: there is one at a time, and it
    /// ends as the window goes on.
    pub voice: bool,
}

/// How far a sound that comes from somewhere is heard, where nothing says.
pub const REACH: i32 = 3000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    /// A mod's recording, by its name.
    Own(String),
    /// A sound effect of the game's, by its number.
    Game(i32),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin {
    At(Point),
    /// With the person, the spot or the foe the rule calls so, wherever they
    /// go.
    With(String),
}

/// What the sound has been told last of the rules' music, in a place and in
/// its battles, and of what goes on and on there, how loud on either side.
/// It goes on from room to room and over a dungeon's stairs; loading the
/// music of a place ends it all.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told {
    pub music: [Option<String>; 2],
    pub lasting: Vec<(String, [u16; 2])>,
}

/// What a rule has asked of the sounds that do not go on, and which rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cry {
    Play(String, Sound),
    Stop(String),
}
