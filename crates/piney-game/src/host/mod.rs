//! The game's world as the ported crates ask it of the run-time: the event
//! scripts' host ([`ev_host`], [`field_host`], the story areas [`story`],
//! Piros's colour [`piros`]), the field's effects ([`fx`]), the in-engine
//! streams and movies ([`stream`], [`movie`]) and the loading display
//! ([`loaddisp`]).

pub mod ev_host;
pub mod field_host;
pub mod fx;
pub mod loaddisp;
pub mod movie;
pub mod piros;
pub mod story;
pub mod stream;
