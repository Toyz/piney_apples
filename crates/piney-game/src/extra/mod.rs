//! Not the game's: what the port adds around it. The debug console
//! ([`console`]), the pad log ([`padlog`]), save states ([`states`]),
//! rewind ([`rewind`]), fast-forward ([`fast`]) and the redraw's catch-up
//! ([`catch_up`]), the disc's timing ([`dvd`]), fullscreen ([`fullscreen`]),
//! the quit prompt ([`quit`]), the player's controls ([`hands`]), the port's messages ([`logging`]), animated
//! shots ([`webp`]), the textures as pictures ([`export`]), the sounds as
//! recordings ([`sounds`]), the texts and the tables as files ([`texts`],
//! [`tables`]), a list of what is said ([`lines`]), the models ([`models`]),
//! the achievements ([`earned`]), what comes of a reply to a mail ([`answers`])
//! and the game for another program ([`stage`]).

pub mod answers;
pub mod catch_up;
pub mod console;
pub mod convert;
pub mod dvd;
pub mod earned;
pub mod export;
pub mod fast;
pub mod files;
pub mod frame_cap;
pub mod fullscreen;
pub mod hands;
pub mod lines;
pub mod logging;
pub mod models;
pub mod padlog;
pub mod po;
pub mod quit;
pub mod rewind;
pub mod sounds;
pub mod stage;
pub mod states;
pub mod tables;
pub mod texts;
pub mod webp;
