//! The host's controls as the PS2 pad, for the launcher and the game: the
//! gamepads as one source ([`pads`]: gilrs's, our own HID reading of
//! Sony's and XInput reading of Windows's Xbox-type pads, merged and
//! guarded), the keyboard through its bindings
//! ([`keyboard`]), the mouse as the camera ([`mouse`]), all read together
//! as one report through the player's sensitivity ([`read`], [`tuning`]),
//! and the pad's motors on a gamepad ([`Rumble`]). The PS2 side, what the game
//! reads, is `piney-input`'s and stays free of all of this.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
// Denied but for xinput1_4's calls (pads::xinput::win32, Windows only).
#![deny(unsafe_code)]

mod error;
pub mod keyboard;
pub mod mouse;
pub mod pad_button;
pub mod pads;
mod read;
mod rumble;
pub mod tuning;

pub use error::ControlError;
pub use keyboard::{Bindings, Keyboard, Keycap};
pub use mouse::MouseCamera;
pub use pad_button::PadButton;
pub use pads::Pads;
pub use read::{button, read};
pub use rumble::Rumble;
pub use tuning::Tuning;
