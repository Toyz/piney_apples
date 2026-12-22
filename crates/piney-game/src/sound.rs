//! Which backend makes the game's sound: the only place that names one. The
//! rest of the port knows `piney-sound`'s types and these.

pub(crate) use piney_sound_classic::{Audio, AudioState, Hold};
