//! Readers for the .hack PS2 discs, following the reference pages under
//! `docs/` and the Python tools under `tools/` that established them: the
//! image ([`iso`], [`archive`] for `DATA.BIN` and the streams), CCSF scenes
//! ([`ccs`], [`texture`], [`model`], [`scene`], [`anim`]), the game's maths
//! ([`libm`], [`vu0`]) and light group ([`light`]), the Chaos Gate words and
//! areas ([`area`]), dungeons and fields ([`dungeon`], [`field`]), town
//! statics ([`statics`]), the save ([`save`]) and the disc ([`volume`]); the
//! executables' tables are generated into the build by `piney-gen`.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

// `#[derive(Load, Store)]` names `::piney_data::store`, here too.
extern crate self as piney_data;

pub mod anim;
pub mod archive;
pub mod area;
pub mod card_message;
pub mod cc;
pub mod ccs;
pub mod classes;
pub mod dungeon;
pub mod edits;
pub mod exe;
pub mod field;
pub mod home;
pub mod iso;
pub mod keyed;
pub mod le;
pub mod letters;
pub mod libm;
pub mod light;
pub mod model;
pub mod names;
pub mod operate;
pub mod pack;
pub mod pcm;
pub mod png;
pub mod ps2card;
pub mod pss;
pub mod rand;
pub mod save;
pub mod scene;
pub mod shadow;
pub mod sound;
pub mod statics;
pub mod store;
pub mod streams;
pub mod tables;
pub mod texture;
pub mod volume;
pub mod vu0;
pub mod vu1;
pub mod words;
pub mod world;

use std::fmt;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    /// The bytes are not what the format says they should be.
    Format(String),
    NotFound(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Format(s) => write!(f, "format: {s}"),
            Error::NotFound(s) => write!(f, "not found: {s}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn format_err<T>(msg: impl Into<String>) -> Result<T> {
    Err(Error::Format(msg.into()))
}

/// A NUL-terminated name in a fixed field, as Latin-1.
pub(crate) fn cstr(field: &[u8]) -> String {
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    field[..end].iter().map(|&b| b as char).collect()
}

pub(crate) fn align4(q: usize) -> usize {
    (q + 3) & !3
}
