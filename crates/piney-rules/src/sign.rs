//! What the pad's buttons are shown as, where the game shows one
//! (docs/port/buttons.md): the disc's own sign, or what a rule has in its
//! place. The keys are the player's: a rule asks for "the key", and is not
//! told which it is.

use serde::{Deserialize, Serialize};

use crate::hook::Button;

impl Button {
    pub const ALL: [Button; 8] = [
        Button::L1,
        Button::R1,
        Button::L2,
        Button::R2,
        Button::Triangle,
        Button::Circle,
        Button::Cross,
        Button::Square,
    ];

    /// Where it is in [`Button::ALL`].
    pub fn place(self) -> usize {
        self as usize
    }
}

/// What a rule has a button shown as; the default is the game's own sign.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown {
    /// The key the player has on it, where they have one.
    pub key: bool,
    /// Else these words.
    pub text: Option<String>,
    /// In the windows a picture of the mod's own, in the place of either.
    pub picture: Option<Face>,
    /// Only while the player is at this; None for always.
    pub with: Option<Used>,
}

/// A mod's picture of a button and how large it is drawn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Face {
    pub name: String,
    pub size: [i32; 2],
}

/// What the player plays with: what they last pressed something on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Used {
    #[default]
    Pad,
    Keyboard,
}

/// The player's controls, told by the program each frame and kept nowhere:
/// what is read of them is only drawn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hands {
    pub used: Used,
    /// What is printed on the key of each button, as [`Button::ALL`] has
    /// them.
    pub keys: [Option<String>; 8],
}

impl Hands {
    pub fn key(&self, button: Button) -> Option<&str> {
        self.keys[button.place()].as_deref()
    }
}
