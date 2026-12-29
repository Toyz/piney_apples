//! What the game asks to be drawn, and what a renderer is (plans/modern.md,
//! "Crates"): the frames ([`frame`]), the files they name ([`assets`]), and
//! with the `gpu` feature the [`Renderer`] trait, the [`Gpu`] it draws with,
//! the [`canvas`] it draws on and the [`Presenter`] that shows its picture.
//! The game's logic builds frames and needs no more; `piney-render-classic`
//! and `piney-render-modern` draw them.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

// Only what draws has pictures in the textures' place.
#[cfg_attr(not(feature = "gpu"), expect(dead_code))]
pub mod assets;
#[cfg(feature = "gpu")]
pub mod buffer;
#[cfg(feature = "gpu")]
pub mod canvas;
mod enlarge;
#[cfg(feature = "gpu")]
mod figure;
pub mod frame;
#[cfg(feature = "gpu")]
pub mod gpu;
// What a line of text says is the frame's, the rest what draws it.
#[cfg_attr(not(feature = "gpu"), expect(dead_code))]
pub mod letters;
#[cfg(feature = "gpu")]
mod moves;
pub mod near;
mod packs;
mod paint;
#[cfg(feature = "gpu")]
mod present;
#[cfg(feature = "gpu")]
mod renderer;
#[cfg(feature = "gpu")]
mod rest;
#[cfg(feature = "gpu")]
mod shape;
mod wide;

pub use assets::Assets;
#[cfg(feature = "gpu")]
pub use canvas::read_png;
pub use enlarge::enlarged;
#[cfg(feature = "gpu")]
pub use figure::{Figure, Figures, Likeness, Places, Worn};
pub use frame::*;
#[cfg(feature = "gpu")]
pub use gpu::{Gpu, GpuError};
#[cfg(feature = "gpu")]
pub use moves::Body;
pub use packs::{Given, Packs, Pictures, Shown, picture_name, pictures_of};
pub use paint::{Paint, Paints};
#[cfg(feature = "gpu")]
pub use present::{DISPLAY_ASPECT, Overlay, Pcrtc, Presenter, Shape};
#[cfg(feature = "gpu")]
pub use renderer::{GpuHeap, Memory, Picture, Renderer};
#[cfg(feature = "gpu")]
pub use shape::{disc_picture, shape_of, triangles};
pub use wide::{MAX_MARGIN, margin_of};
