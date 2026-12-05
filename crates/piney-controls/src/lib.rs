//! The host's controls as the PS2 pad, for the launcher and the game: the
//! gamepads as one source ([`pads`]: gilrs's and our own HID reading of
//! Sony's, merged and guarded), the keyboard through its bindings
//! ([`keyboard`]), the two read together as one report ([`read`]), and the
//! pad's motors on a gamepad ([`Rumble`]). The PS2 side, what the game
//! reads, is `piney-input`'s and stays free of all of this.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

pub mod keyboard;
pub mod pads;
mod read;
mod rumble;

pub use keyboard::{Bindings, Keyboard, Keycap};
pub use pads::Pads;
pub use read::{button, read};
pub use rumble::Rumble;
