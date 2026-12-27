//! The port's achievements (docs/port/achievements.md). A set is data: what
//! each one is called and what it asks, checked against what happens in play
//! ([`piney_events::Event`]) and the save, read-only. Nothing here can write to
//! the game, so a run is the same with them and without. What is earned goes
//! into the player's own list ([`ledger::Ledger`]), one for all the volumes and
//! cards: a save state or the rewind takes the game back, not the player.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

pub mod ledger;
pub mod set;
mod watch;
mod when;

pub use ledger::Ledger;
pub use set::{Achievement, Set};
pub use watch::{Earned, Watch};
pub use when::{Pattern, When};
