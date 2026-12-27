//! The game's sound played clearer than the PlayStation 2 plays it, or as it
//! does: one backend ([`Switched`]) whose voices, envelopes and registers are
//! the SPU2's ([`piney_sound_classic::Spu`]) either way. The synthesizer reads
//! them back to choose the voices it takes, so what is played, and when, is
//! the game's; only how a voice becomes samples and how they are added
//! differ ([`fine`]). A save state holds the SPU2 alone.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

mod fine;
mod limit;

use fine::Fine;
use piney_data::keyed::KeyedSync;
use piney_data::sound::Bank;
use piney_sound::AudioBackend;
use piney_sound::regs::{Regs, switch};
use piney_sound_classic::Spu;

/// The sound system, played as the player chose.
pub type Audio = piney_sound::Audio<Switched>;
/// Its part of a save state.
pub type AudioState = piney_sound::AudioState<Switched>;
/// One of the port's own screens holding it.
pub type Hold = piney_sound::Hold<Switched>;

/// The SPU2, and what plays it finer while that is asked for.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct Switched {
    pub spu: Spu,
    /// None: the SPU2's own sound.
    #[serde(skip)]
    fine: Option<Box<Fine>>,
}

impl Regs for Switched {
    fn set_param(&mut self, entry: u16, value: u16) {
        self.spu.set_param(entry, value);
    }

    fn get_param(&mut self, entry: u16) -> u16 {
        Spu::get_param(&self.spu, entry)
    }

    fn set_switch(&mut self, entry: u16, value: u32) {
        self.spu.set_switch(entry, value);
        if let Some(fine) = self.fine.as_mut().filter(|_| entry >> 8 == switch::KON) {
            fine.key_on(&self.spu, usize::from(entry & 1), value);
        }
    }

    fn get_switch(&mut self, entry: u16) -> u32 {
        self.spu.get_switch(entry)
    }

    fn set_addr(&mut self, entry: u16, value: u32) {
        self.spu.set_addr(entry, value);
    }

    fn set_core_attr(&mut self, entry: u16, value: u16) {
        self.spu.set_core_attr(entry, value);
    }
}

impl AudioBackend for Switched {
    fn load(&mut self, at: u32, bank: KeyedSync<Bank>) {
        self.spu.load(at, bank);
    }

    fn set_master(&mut self, volume: u16) {
        self.spu.set_master(volume);
    }

    fn set_input_volume(&mut self, left: u16, right: u16) {
        self.spu.set_input_volume(left, right);
    }

    fn set_reverb(&mut self, on: bool) {
        self.spu.set_reverb(on);
    }

    fn set_modern(&mut self, on: bool) {
        if on != self.fine.is_some() {
            self.fine = on.then(|| Box::new(Fine::new(&self.spu)));
        }
    }

    fn sounding(&self) -> bool {
        self.spu.sounding()
    }

    fn input_volume(&self) -> (u16, u16) {
        self.spu.input_volume()
    }

    fn sample(&mut self, input: (i16, i16), own: [f32; 2]) -> (i16, i16) {
        match &mut self.fine {
            Some(fine) => fine.sample(&mut self.spu, input, own),
            None => AudioBackend::sample(&mut self.spu, input, own),
        }
    }
}
