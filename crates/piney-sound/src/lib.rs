//! The game's sound up to the SPU2's registers (`docs/engine/sound.md`). The
//! EE decides what to play ([`driver`], [`se3d`]); the IOP's MIDI sequencer
//! ([`midi`], MODMIDI.IRX) and the sound effects drive the hardware
//! synthesizer ([`hsyn`], MODHSYN.IRX); BGM.BIN's tracks and the voice lines
//! ([`seword`]) go to the sound-data input. An [`AudioBackend`] in a crate of
//! its own makes sound of it. [`Audio::open`] plays through the default
//! output (silence when none); [`Audio::headless`] renders.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

mod ahead;
mod alone;
mod audio;
mod backend;
pub mod brought;
pub mod driver;
mod engine;
pub mod flac;
pub mod hsyn;
pub mod midi;
mod mixer;
pub mod output;
pub mod own;
pub mod recording;
pub mod regs;
pub mod scene;
pub mod se3d;
#[rustfmt::skip]
pub mod setbl;
pub mod seword;
mod share;
pub mod sinc;
pub mod stream;
pub mod wav;

pub use alone::Piece;
pub use audio::{Audio, AudioState, OtherVolume, PgBgm};
pub use backend::AudioBackend;
pub use driver::{AreaMusic, BgmPlan, BgmWorld, SqContext, WATER_TOWN, bgm_plan, setup_context};
pub use engine::Engine;
pub use mixer::{Hold, Mixer, Pace};
pub use piney_data::Error;
pub use se3d::{Listener, NoteSe};
pub use share::Share;
pub type Result<T> = std::result::Result<T, Error>;

/// The rate everything is mixed at.
pub const RATE: u32 = 48_000;
/// SNDBASE.IRX's hard timer: sceMidi_ATick and sceHSyn_ATick every
/// 4,167 us.
pub const TICK_US: u64 = 4167;
/// Where the banks' sample data sits in sound RAM: the common SE bank at
/// 0x5010 (`ccSndCommSeLoad`), a music bank after it at
/// `commseTbl[2] + 0x5020` (`ccSndSQLoad`).
pub const SE_SPU_ADDR: u32 = 0x5010;
pub const MUSIC_SPU_BASE: u32 = 0x5020;
