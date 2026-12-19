//! Not the game's: what the port adds around it. The debug console
//! ([`console`]), the pad log ([`padlog`]), save states ([`states`]),
//! rewind ([`rewind`]), fast-forward ([`fast`]) and the redraw's catch-up
//! ([`catch_up`]), the disc's timing ([`dvd`]), fullscreen ([`fullscreen`]),
//! the quit prompt ([`quit`]), the port's messages ([`logging`]) and
//! animated shots ([`webp`]).

pub mod catch_up;
pub mod console;
pub mod dvd;
pub mod fast;
pub mod fullscreen;
pub mod logging;
pub mod padlog;
pub mod quit;
pub mod rewind;
pub mod states;
pub mod webp;
