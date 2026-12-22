//! What the game asks to be drawn, and what a renderer is (plans/modern.md,
//! "Crates"): the frames ([`frame`]), the files they name ([`assets`]), and
//! with the `gpu` feature the [`Renderer`] trait, the [`Gpu`] it draws with
//! and the [`Presenter`] that shows its picture. The game's logic builds
//! frames and needs no more; `piney-render-classic` draws them.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

pub mod assets;
pub mod frame;
#[cfg(feature = "gpu")]
pub mod gpu;
#[cfg(feature = "gpu")]
mod present;
#[cfg(feature = "gpu")]
mod renderer;

pub use assets::Assets;
pub use frame::*;
#[cfg(feature = "gpu")]
pub use gpu::{Gpu, GpuError};
#[cfg(feature = "gpu")]
pub use present::{DISPLAY_ASPECT, Overlay, Pcrtc, Presenter};
#[cfg(feature = "gpu")]
pub use renderer::{GpuHeap, Memory, Picture, Renderer};
