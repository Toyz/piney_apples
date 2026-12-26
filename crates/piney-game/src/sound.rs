//! Which backend makes the game's sound: the only place that names one. It
//! plays as the PS2 or clearer, as the `sound` setting says. The rest of the
//! port knows `piney-sound`'s types and these.

pub(crate) use piney_sound_modern::{Audio, AudioState, Hold};
