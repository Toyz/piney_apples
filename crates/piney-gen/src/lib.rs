//! The table generator as a library: piney-gen's command (`main.rs`) and
//! piney-build use it. See `main.rs` for the commands.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

pub mod carry;
pub mod classes;
pub mod context;
pub mod data;
pub mod dtype;
pub mod dwarf;
pub mod elf;
pub mod japan;
pub mod layout;
pub mod locate;
pub mod manifest;
pub mod names;
pub mod placement;
pub mod program;
pub mod race;
pub mod registry;
pub mod render;
pub mod ride_seek;
pub mod rtownpc;
pub mod shown;
pub mod sinit;
pub mod source;
pub mod syms;
pub mod talk;
pub mod text;
pub mod volume;
pub mod xfer;
