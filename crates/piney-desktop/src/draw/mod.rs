//! The desktop's drawing: animations ([`anm`], [`frames`]), sprites and
//! text ([`sprite`], [`kanji`], [`font`], [`rows`]), the layers and their views ([`layers`],
//! [`view`], [`camera`]), the screen effects ([`fade`], [`noiz`]), the
//! shadows ([`shadow`]), the draws' statics ([`statics`]) and a software
//! GS for checking frames ([`soft`]).

pub mod anm;
pub mod camera;
pub mod cursor;
pub mod fade;
pub mod font;
pub mod frames;
pub mod kanji;
pub mod layers;
pub mod noiz;
pub mod own;
pub mod rows;
pub mod shadow;
pub mod signs;
pub mod soft;
pub mod sprite;
pub mod statics;
#[cfg(feature = "trace")]
pub mod trace;
pub mod view;
