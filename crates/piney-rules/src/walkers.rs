//! The player characters who walk about a town (`ccRtownPC`), over ways a
//! rule lays ([`crate::Action::Walkers`], docs/port/walkers.md).

use serde::{Deserialize, Serialize};

use crate::hook::Carried;
use crate::put::Point;

/// Who walks about a town, and where. Nobody does over the default, or where
/// there is no way from one end to another.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Walkers {
    /// How many, up to [`Walkers::MOST`].
    pub count: usize,
    /// Whose looks they have: rows of the game's table of the people in the
    /// towns (`battle.npcs`), or those the game would draw.
    pub who: Vec<i32>,
    pub places: Vec<Stop>,
    /// The places, by their numbers, between which one goes straight.
    pub ways: Vec<[usize; 2]>,
    /// What they have with them: each offers one of these in a trade, in the
    /// place of the piece the game picks near Kite's own.
    pub offers: Vec<Carried>,
}

impl Walkers {
    /// As many as the game has in a town (`randomNpc`).
    pub const MOST: usize = 16;
    /// The most places: a town's marks are counted in a byte.
    pub const PLACES: usize = 120;
}

/// A place they pass or go to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stop {
    pub at: Point,
    pub does: Does,
}

/// What one does at a place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Does {
    /// They come there, and go on to somewhere else.
    #[default]
    Turns,
    /// A corner: nobody is ever on the way to it.
    Passes,
    /// They leave the town through the gate's light, and come back into it.
    Leaves,
    /// Three stand round it and talk.
    Talks,
    /// They look this way for a moment, and say what one says who comes from
    /// such a shop.
    Shops { looks: Point, sells: Sells },
}

/// The shops of a town, in the order of `rtpcChatMesShop`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sells {
    Weapons,
    Magic,
    Items,
    Storage,
    Records,
}
