//! The contract between the engine and what makes the sound
//! ([`AudioBackend`]).

use piney_data::keyed::KeyedSync;
use piney_data::sound::Bank;

use crate::regs::Regs;

/// A way of making the sound. The synthesizer writes it the SPU2's registers
/// ([`Regs`]); SNDBASE and SEWORDS set the volumes and the effects and lay
/// the banks in sound RAM; [`Engine`](crate::Engine) takes a sample of it for
/// each one played. A clone goes on as the original does: a save state holds
/// one.
pub trait AudioBackend: Regs + Default + Clone + Send + 'static {
    /// `bank`'s samples laid in sound RAM at `at` (`sceSdVoiceTrans`).
    fn load(&mut self, at: u32, bank: KeyedSync<Bank>);

    /// The output's volume on both sides, 0..0x3fff.
    fn set_master(&mut self, volume: u16);

    /// The sound-data input's volume, 0..0x7fff a side.
    fn set_input_volume(&mut self, left: u16, right: u16);

    /// What [`AudioBackend::set_input_volume`] set.
    fn input_volume(&self) -> (u16, u16);

    /// The effects on, starting from silence, or off.
    fn set_reverb(&mut self, on: bool);

    /// Heard clearer than the PS2 plays it, where the backend can: the same
    /// voices at the same time.
    fn set_modern(&mut self, _on: bool) {}

    /// Whether any voice is still to be heard.
    fn sounding(&self) -> bool;

    /// The next 48 kHz stereo sample, `input` the sound-data input's; `own`,
    /// the player's own sounds, is added under the output's volume alone.
    fn sample(&mut self, input: (i16, i16), own: [f32; 2]) -> (i16, i16);
}
