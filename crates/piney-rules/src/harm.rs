//! The harm done in a fight as a rule has it (docs/port/blows.md).

use serde::{Deserialize, Serialize};

/// Whose harm it is, or whom it meets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    /// Anybody, and a trap and a poison too.
    #[default]
    Any,
    Party,
    Foes,
    /// One of the party, by the character's number: 0 is Kite.
    Member(i32),
    /// A poison's, which is nobody's.
    Poison,
}

/// What `by` does to `on` is so many per cent of what the game says it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Share {
    pub by: Side,
    pub on: Side,
    pub percent: i32,
}

/// The blows of a plain attack of `who`'s are swung so many per cent as fast as
/// the game has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pace {
    pub who: Side,
    pub percent: i32,
}

/// One of the two a blow has to do with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fighter {
    /// Whose blow it was.
    By,
    /// Whom it met.
    On,
}
