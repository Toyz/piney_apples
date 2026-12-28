//! The healing done in a fight as a rule has it (docs/port/healing.md).

use serde::{Deserialize, Serialize};

use crate::harm::Side;

/// What gives HP or SP back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin {
    /// Somebody's own skill.
    Spell,
    Item,
    /// A spell or an item that gives for a while.
    Regeneration,
    /// Nothing but time: the SP that comes back every second, which no hook
    /// tells of.
    Time,
    /// The one it was taken from, by a blow.
    Drain,
    /// The element of a blow, which the one it hits takes in.
    Element,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pool {
    Hp,
    Sp,
}

/// What `by` gives to `on` is so many per cent of what the game says it is;
/// from anything and of either where it is not said.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Share {
    pub by: Side,
    pub on: Side,
    pub from: Option<Origin>,
    pub pool: Option<Pool>,
    pub percent: i32,
}

impl Share {
    /// Whether both say how much of the same healing there is.
    pub(crate) fn is_of(&self, other: &Share) -> bool {
        Share { percent: 0, ..*self } == Share { percent: 0, ..*other }
    }
}
