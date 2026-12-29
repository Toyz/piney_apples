//! What the output plays ([`Mixer`]): the engine at its pace, held while one
//! of the port's own screens has the game ([`Hold`]), and those screens' sounds.

use std::sync::{Arc, Mutex, MutexGuard};

use piney_data::keyed::KeyedSync;
use piney_data::sound::{Bank, Tables};
use piney_data::volume::Volume;

use crate::AudioBackend;
use crate::driver;
use crate::engine::{Engine, Ticker, se_port};
use crate::hsyn::Synth;

/// What the output plays: the game's engine and, over it, the port's own
/// sounds. While one of the port's own screens holds the game (the quit
/// prompt, [`Hold`]), the engine is not rendered at all: its ticks,
/// voices, reverb and input stand on the sample they reached, and go on
/// from it when let go, as if never held.
pub struct Mixer<B> {
    pub(crate) engine: Engine<B>,
    /// How many of the port's screens hold the game now.
    holds: u32,
    /// The port's own sounds, made at the first hold and kept.
    aside: Option<Aside<B>>,
    se_bank: KeyedSync<Bank>,
    /// The game's speed against the clock (the port's fast-forward).
    pub(crate) pace: Pace,
    /// The backend asked for clearer sound ([`AudioBackend::set_modern`]).
    modern: bool,
    /// The engine's samples for one output buffer while fast.
    fast: Vec<i16>,
}

/// How fast the game runs against the clock, and so its sound: the
/// engine renders `times` samples for each one played, so it keeps in
/// step with the game's frames (a cutscene's queued samples, a voice line
/// against its window). Played, each `times` are averaged into one: the
/// sound at that speed and pitch, never stalled; or not played at all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Pace {
    #[default]
    Normal,
    Fast {
        times: u32,
        heard: bool,
    },
}

impl<B: AudioBackend> Mixer<B> {
    pub(crate) fn new(se_bank: KeyedSync<Bank>, tables: &'static Tables, volume: Volume) -> Mixer<B> {
        Mixer {
            engine: Engine::new(se_bank.clone(), tables, volume),
            holds: 0,
            aside: None,
            se_bank,
            pace: Pace::Normal,
            modern: false,
            fast: Vec::new(),
        }
    }

    /// Fill `out` with interleaved 48 kHz stereo: the game's sound at its
    /// [`Pace`], or silence while it is held, with the port's own sounds
    /// mixed over it until they have died away.
    pub fn render(&mut self, out: &mut [i16]) {
        match (self.holds, self.pace) {
            (0, Pace::Normal) => self.engine.render(out),
            (0, Pace::Fast { times, heard }) => {
                let times = times.max(1) as usize;
                self.fast.resize(out.len() * times, 0);
                self.engine.render(&mut self.fast);
                if heard {
                    for (frame, run) in out.as_chunks_mut::<2>().0.iter_mut().zip(self.fast.chunks(2 * times)) {
                        let mean = |side: usize| {
                            let sum: i32 = run.iter().skip(side).step_by(2).map(|&x| i32::from(x)).sum();
                            (sum / times as i32) as i16
                        };
                        *frame = [mean(0), mean(1)];
                    }
                } else {
                    out.fill(0);
                }
            }
            _ => out.fill(0),
        }
        if let Some(a) = self.aside.as_mut().filter(|a| a.sounding()) {
            a.mix(out);
        }
    }

    /// The game's sound and the port's own clearer than the PS2's, or as it.
    pub(crate) fn set_modern(&mut self, on: bool) {
        self.modern = on;
        self.engine.spu.set_modern(on);
        if let Some(a) = &mut self.aside {
            a.spu.set_modern(on);
        }
    }

    /// The engine a save state held in place of this one, heard as this one.
    pub(crate) fn restore(&mut self, mut engine: Engine<B>) {
        engine.spu.set_modern(self.modern);
        engine.set_recordings(self.engine.recordings().cloned());
        engine.set_shares(self.engine.shares);
        self.engine = engine;
    }

    /// One more screen holding the game. The port's own sounds take the
    /// player's SE and main volumes and output mode as the game has them.
    pub(crate) fn hold(&mut self) {
        let d = &self.engine.driver;
        let (se, master) = (d.se_vol.clamp(0, 256) as u16, driver::master_volume(d.main_vol));
        let mono = self.engine.synth.mono;
        let aside = self.aside.get_or_insert_with(|| Aside::new(self.se_bank.clone()));
        aside.spu.set_modern(self.modern);
        aside.synth.set_volume(0, se);
        aside.synth.mono = mono;
        aside.spu.set_master(master);
        self.holds += 1;
    }
}

impl<B> Mixer<B> {
    fn release(&mut self) {
        self.holds = self.holds.saturating_sub(1);
    }

    /// Whether the game's sound is held now.
    pub fn held(&self) -> bool {
        self.holds > 0
    }
}

/// The port's own sounds (the quit prompt's cursor and OK): the common SE
/// bank on a synthesizer and a backend of their own, ticked on their own
/// clock, so they never take a voice, a tick or a sample of the game's.
/// Dry: the game's hall reverb is the game's.
struct Aside<B> {
    spu: B,
    synth: Synth,
    port0: Vec<u8>,
    clock: Ticker,
}

impl<B: AudioBackend> Aside<B> {
    fn new(se_bank: KeyedSync<Bank>) -> Aside<B> {
        let (mut spu, synth) = se_port::<B>(se_bank);
        spu.set_reverb(false);
        Aside { spu, synth, port0: Vec::new(), clock: Ticker::default() }
    }

    /// Whether anything is still to be heard or delivered.
    fn sounding(&self) -> bool {
        !self.port0.is_empty() || self.synth.busy_voices() > 0 || self.spu.sounding()
    }

    /// Its sound added over `out`, saturating.
    fn mix(&mut self, out: &mut [i16]) {
        for frame in out.as_chunks_mut::<2>().0 {
            if self.clock.sample() {
                self.synth.input(0, &self.port0);
                self.port0.clear();
                self.synth.tick(&mut self.spu);
            }
            let (l, r) = self.spu.sample((0, 0), [0.0; 2]);
            frame[0] = frame[0].saturating_add(l);
            frame[1] = frame[1].saturating_add(r);
        }
    }
}

/// A lock taken, a poisoned one as it is: a callback that panicked left
/// the engine whole between samples.
pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// One of the port's own screens over the game ([`Audio::hold`](crate::Audio::hold)): while it
/// is kept the game's sound stands still and the output is silent but for
/// the screen's own sounds ([`Hold::se_on`]); dropped, the game's sound
/// goes on from the very sample it stopped at.
#[must_use = "the game's sound goes on as soon as the hold is dropped"]
#[derive(Clone)]
pub struct Hold<B> {
    pub(crate) mixer: Arc<Mutex<Mixer<B>>>,
    pub(crate) tables: &'static Tables,
}

impl<B: AudioBackend> Hold<B> {
    /// Sound effect `n` of `seData` as `ccSeOn(n)` makes it, played on the
    /// port's own voices: the game's driver and voices are not touched.
    pub fn se_on(&self, n: usize) {
        let Some(se) = self.tables.se.get(n) else { return };
        let mut m = lock(&self.mixer);
        let msg = m.engine.driver.se_on(se);
        if let Some(a) = &mut m.aside {
            a.port0.extend(msg);
        }
    }
}

impl<B> Drop for Hold<B> {
    fn drop(&mut self) {
        lock(&self.mixer).release();
    }
}
