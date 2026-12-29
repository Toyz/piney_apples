//! A town's map as a rule has it ([`crate::Action::TownMap`],
//! docs/port/town-maps.md).

use serde::{Deserialize, Serialize};

/// The map at the top right of a Root Town, drawn as the towns' own are: a
/// picture that goes up and down under the player's arrow, and signs at the
/// places to know.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TownMap {
    /// A mod's own picture, by its name. North is up.
    pub picture: String,
    /// What it is counted as from top to bottom: [`TownMap::WIDE`] across, and
    /// [`TownMap::VIEW`] of these are seen at a time.
    pub height: i32,
    /// How far a hundred units of the town are on it, in thousandths.
    pub scale: i32,
    /// Where the town's middle, (0, 0), lies on it, across and down.
    pub middle: [i32; 2],
    pub signs: Vec<Sign>,
}

impl TownMap {
    pub const WIDE: i32 = 140;
    pub const VIEW: i32 = 160;
    /// The most signs of one.
    pub const SIGNS: usize = 16;

    /// Where the place (`x`, `y`) of the town lies on the picture.
    pub fn on_it(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let long = |d: f32| d / 100.0 * self.scale as f32 / 1000.0;
        [self.middle[0] as f32 + long(x), self.middle[1] as f32 - long(y)]
    }
}

/// A balloon on the map that says what is there, its tail at the place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sign {
    pub at: [i32; 2],
    pub shows: Shows,
    /// It hangs under the place, not over it.
    pub below: bool,
    /// To which side; if not said, to the left in the map's left half, as the
    /// towns' own do.
    pub side: Option<Side>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Left,
    Right,
}

/// What a sign has in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shows {
    /// What the towns' own have.
    Games(Known),
    /// A mod's own picture, by its name, drawn as large as those.
    Own(String),
}

/// The pictures on the towns' own signs, as their sheet has them from the top
/// down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Known {
    Weapons,
    Haven,
    Items,
    Magic,
    Recorder,
    Gate,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn north_is_up() {
        let map = TownMap { picture: "p".into(), height: 256, scale: 1500, middle: [70, 100], signs: vec![] };
        assert_eq!(map.on_it([0.0, 0.0]), [70.0, 100.0]);
        assert_eq!(map.on_it([1000.0, 2000.0]), [85.0, 70.0]);
    }
}
