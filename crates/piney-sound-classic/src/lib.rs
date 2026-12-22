//! The game's sound as the PlayStation 2 makes it: `piney-sound`'s engine
//! played by the SPU2 ([`spu`]) with its reverb ([`reverb`]), mixed at 48 kHz.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

pub mod reverb;
pub mod spu;

pub use spu::Spu;

/// The sound system, played by the SPU2.
pub type Audio = piney_sound::Audio<Spu>;
/// Its part of a save state.
pub type AudioState = piney_sound::AudioState<Spu>;
/// One of the port's own screens holding it.
pub type Hold = piney_sound::Hold<Spu>;
