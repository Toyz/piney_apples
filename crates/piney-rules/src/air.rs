//! The air of a place as a rule wants it: its fog, what of that lies over
//! the sky, and the light on those who stand there (docs/port/air.md).

use serde::{Deserialize, Serialize};

/// What is None stays as the place has it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Air {
    /// How far from the camera the fog begins to thicken, and where it is
    /// thickest.
    pub near: Option<i32>,
    pub far: Option<i32>,
    /// How much of a thing it hides up to the one and from the other on, in
    /// a hundred.
    pub least: Option<i32>,
    pub most: Option<i32>,
    pub colour: Option<[u8; 3]>,
    /// How much of its colour lies over the sky, in a hundred.
    pub sky: Option<i32>,
    /// What the light on the characters is multiplied by, 128 for as it is.
    pub light: Option<[u8; 3]>,
}

impl Air {
    /// Whether it has anything to say of the fog.
    pub fn has_fog(&self) -> bool {
        self.near.is_some()
            || self.far.is_some()
            || self.least.is_some()
            || self.most.is_some()
            || self.colour.is_some()
    }
}
