//! The SPU2's voices heard clearer ([`Fine`]). Each voice's sample is read
//! with a band-limited kernel in place of the SPU2's 4-point one, which dulls
//! what is played below its own rate and folds what is played above it; a
//! volume or pan that changes slides there; what is too loud for 16 bits is
//! turned down ([`Limiter`]), not cut off.

use std::sync::LazyLock;

use piney_data::sound::adpcm::PER_FRAME;
use piney_sound::sinc::{Kernel, TAPS};
use piney_sound_classic::Spu;
use piney_sound_classic::spu::{VOICES, Voice, fixed_volume};

use crate::limit::Limiter;

/// The part of the way to a new volume made each sample: most of it in 2 ms,
/// half the time between two of the synthesizer's ticks.
const SLIDE: f32 = 1.0 / 96.0;

/// A kernel for each quarter octave a voice can be played above its own rate,
/// up to the SPU2's most, two octaves.
static KERNELS: LazyLock<[Kernel; 9]> = LazyLock::new(|| std::array::from_fn(|k| Kernel::new((k as f64 / 4.0).exp2())));

/// The kernel for a voice at `pitch`, 0x1000 its own rate.
fn kernel(pitch: u16) -> &'static Kernel {
    let above = (f32::from(pitch) / 4096.0).max(1.0).log2() * 4.0;
    &KERNELS[(above.ceil() as usize).min(KERNELS.len() - 1)]
}

/// Volumes on both sides, 1 full, on their way to what was last asked for.
#[derive(Clone, Copy)]
struct Slide([f32; 2]);

impl Slide {
    fn towards(&mut self, end: [f32; 2]) -> [f32; 2] {
        for (now, end) in self.0.iter_mut().zip(end) {
            *now += (end - *now) * SLIDE;
        }
        self.0
    }
}

/// What two volume registers say.
fn volumes(registers: (u16, u16)) -> [f32; 2] {
    [registers.0, registers.1].map(|v| fixed_volume(v) as f32 / 32768.0)
}

/// The sound-data input's, which count to 0x7fff.
fn input_volume(spu: &Spu) -> [f32; 2] {
    [spu.input_vol.0, spu.input_vol.1].map(|v| f32::from(v) / 32768.0)
}

/// One voice as it is heard.
#[derive(Clone)]
struct Ear {
    /// The samples before the frame being played, as many as the kernel
    /// reads, then the frame's own.
    samples: [f32; TAPS - 1 + PER_FRAME],
    volume: Slide,
    /// `pitch`'s kernel, found again when it changes.
    pitch: u16,
    kernel: &'static Kernel,
}

impl Ear {
    /// `voice` from here on. Of what it played before it knows three samples;
    /// what came before them is taken as silence.
    fn new(voice: &Voice) -> Ear {
        let mut samples = [0.0; TAPS - 1 + PER_FRAME];
        let known = voice.samples();
        let from = samples.len() - known.len();
        for (to, s) in samples[from..].iter_mut().zip(known) {
            *to = f32::from(*s);
        }
        Ear {
            samples,
            volume: Slide(volumes((voice.vol_l, voice.vol_r))),
            pitch: voice.pitch,
            kernel: kernel(voice.pitch),
        }
    }

    /// The voice's next sample on both sides, and the voice one on.
    fn sample(&mut self, voice: &mut Voice, ram: &[u8]) -> [f32; 2] {
        if self.pitch != voice.pitch {
            (self.pitch, self.kernel) = (voice.pitch, kernel(voice.pitch));
        }
        let place = voice.place();
        let window = self.samples[(place >> 12) as usize..].first_chunk().expect("a place within the frame");
        let heard = self.kernel.at(window, (place & 0xfff) as f32 / 4096.0) * voice.env.level() as f32 / 32768.0;
        if voice.advance(ram) {
            self.samples.copy_within(PER_FRAME.., 0);
            let frame = &voice.samples()[voice.samples().len() - PER_FRAME..];
            for (to, s) in self.samples[TAPS - 1..].iter_mut().zip(frame) {
                *to = f32::from(*s);
            }
        }
        self.volume.towards(volumes((voice.vol_l, voice.vol_r))).map(|v| heard * v)
    }
}

/// The SPU2's 48 voices and its input as they are heard, its reverb its own.
#[derive(Clone)]
pub(crate) struct Fine {
    ears: Vec<Ear>,
    input: Slide,
    master: Slide,
    limiter: Limiter,
}

impl Fine {
    pub(crate) fn new(spu: &Spu) -> Fine {
        Fine {
            ears: spu.voices.iter().map(Ear::new).collect(),
            input: Slide(input_volume(spu)),
            master: Slide(volumes(spu.master)),
            limiter: Limiter::new(),
        }
    }

    /// The voices of `mask` on `core` begun.
    pub(crate) fn key_on(&mut self, spu: &Spu, core: usize, mask: u32) {
        for k in (0..VOICES).filter(|k| mask & 1 << k != 0) {
            let at = core * VOICES + k;
            self.ears[at] = Ear::new(&spu.voices[at]);
        }
    }

    /// The next output sample, `input` the sound-data input's and `own` the
    /// player's own: the mix [`Spu::sample`] makes, core 0 into core 1.
    pub(crate) fn sample(&mut self, spu: &mut Spu, input: (i16, i16), own: [f32; 2]) -> (i16, i16) {
        let mut wet = [[0.0f32; 2]; 2];
        let volume = self.input.towards(input_volume(spu));
        let mut mix = [f32::from(input.0) * volume[0] + own[0], f32::from(input.1) * volume[1] + own[1]];
        let ram = &spu.ram;
        for (k, (voice, ear)) in spu.voices.iter_mut().zip(&mut self.ears).enumerate() {
            if !voice.active() {
                continue;
            }
            let heard = ear.sample(voice, ram);
            for (side, (dry, sent)) in [(voice.dry_l, voice.wet_l), (voice.dry_r, voice.wet_r)].into_iter().enumerate()
            {
                if dry {
                    mix[side] += heard[side];
                }
                if sent {
                    wet[k / VOICES][side] += heard[side];
                }
            }
        }
        if spu.reverb_on {
            for (reverb, sent) in spu.reverb.iter_mut().zip(wet) {
                let [l, r] = sent.map(|s| s.round() as i32);
                let (l, r) = reverb.sample((l.clamp(-0x8000, 0x7fff), r.clamp(-0x8000, 0x7fff)));
                mix[0] += l as f32;
                mix[1] += r as f32;
            }
        }
        let out = self.limiter.sample(mix);
        let volume = self.master.towards(volumes(spu.master));
        ((out[0] * volume[0]).round() as i16, (out[1] * volume[1]).round() as i16)
    }
}
