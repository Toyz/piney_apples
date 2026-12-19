//! The desktop's drawing: animations ([`anm`], [`frames`]), sprites and
//! text ([`sprite`], [`kanji`]), the layers and their views ([`layers`],
//! [`view`], [`camera`]), the screen effects ([`fade`], [`noiz`]), the
//! shadows ([`shadow`]), the draws' statics ([`statics`]) and a software
//! GS for checking frames ([`soft`]).

pub mod anm;
pub mod camera;
pub mod fade;
pub mod frames;
pub mod kanji;
pub mod layers;
pub mod noiz;
pub mod shadow;
pub mod soft;
pub mod sprite;
pub mod statics;
pub mod view;
