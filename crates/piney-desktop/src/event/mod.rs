//! What the event engine opens on the desktop: the menu layer that holds
//! the event windows ([`dtmenu`]) and their speech ([`message`]), the new
//! game's name entry ([`name_entry`]), the passes before the desktop exists
//! ([`setup`]) and the staff roll ([`staffroll`]).

pub mod dtmenu;
pub mod message;
pub mod name_entry;
pub mod setup;
pub mod staffroll;
