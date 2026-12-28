//! A ranch of a rule's own in a town ([`crate::Action::Ranch`],
//! docs/port/ranches.md): the game's young Grunty, raised where it has none.

use piney_data::save::Growth;
use piney_data::world::grown_grunty;
use serde::{Deserialize, Serialize};

use crate::put::Point;

/// Where a young Grunty is raised, and where those stand that have grown up
/// there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ranch {
    /// The rule's name for it, under which what lives there is kept.
    pub who: String,
    /// The town whose ranch it is like, 1 to 4: which kinds grow up there, on
    /// how much food and of which.
    pub like: i32,
    /// Where the young one walks, from place to place and round again.
    pub route: Vec<Point>,
    /// Where the grown ones stand: the one of a bad diet, that of the right
    /// one and that of nearly the right one.
    pub stalls: [Stall; 3],
    /// Where the young one stands to be fed, and the way it looks: Kite is
    /// before it.
    pub feeding: Stall,
    /// Where one runs that has grown into a kind the ranch has already; if not
    /// said, away behind the feeding place.
    pub runs: Option<Point>,
}

impl Ranch {
    /// The most places on a young one's way.
    pub const ROUTE: usize = 16;
}

/// A place and the way one looks there, in degrees.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stall {
    pub at: Point,
    pub turn: i32,
}

/// What lives on a rule's ranch, kept beside the save.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Herd {
    pub like: i32,
    /// The server its town is on: the Grunty Flute calls the grown ones in
    /// that one's fields.
    pub server: i32,
    pub growth: Growth,
}

impl Herd {
    /// The kinds that have grown up there, 0 to 8.
    pub fn kinds(self) -> impl Iterator<Item = i32> {
        let grown = (0..).zip(self.growth.ty).filter(|&(_, ty)| ty != 0);
        grown.filter_map(move |(slot, _)| Some(grown_grunty(slot, self.like)? - 145))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kinds_are_those_of_the_town_it_is_like() {
        let herd = |like, ty| Herd { like, server: 0, growth: Growth { ty, ..Growth::default() } };
        assert_eq!(herd(2, [1, 1, 1]).kinds().collect::<Vec<_>>(), [0, 3, 4]);
        assert_eq!(herd(4, [0, 0, 1]).kinds().collect::<Vec<_>>(), [8]);
        assert_eq!(herd(1, [0, 0, 0]).kinds().count(), 0);
    }
}
