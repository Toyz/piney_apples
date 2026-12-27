//! Samples read between their places ([`Kernel`]): the band-limited
//! interpolation the modern backend plays its voices with, and the output
//! what it makes at a device's own rate.

/// The samples a value is made of, half of them on each side of it.
pub const TAPS: usize = 32;
/// The places between two samples that have a row of their own; one between
/// two rows is made of both.
const PHASES: usize = 256;
/// The Kaiser window's shape: what is left of a tone past the band is some
/// 60 dB down.
const BETA: f64 = 6.0;
/// The part of the band kept whole, so what lies past it is gone at its end.
const KEPT: f64 = 0.9;

/// A windowed sinc, a row of weights for each place between two samples.
pub struct Kernel {
    rows: Box<[[f32; TAPS]]>,
}

impl Kernel {
    /// For samples read `step` at a time: above one, the band is cut to what
    /// the output has room for, so nothing folds back into it.
    pub fn new(step: f64) -> Kernel {
        let band = KEPT / step.max(1.0);
        let row = |phase: usize| {
            let at = phase as f64 / PHASES as f64;
            let weights: [f64; TAPS] = std::array::from_fn(|tap| {
                let d = tap as f64 - (TAPS / 2 - 1) as f64 - at;
                sinc(band * d) * kaiser(d / (TAPS / 2) as f64)
            });
            // A level stays what it is at every place.
            let sum: f64 = weights.iter().sum();
            weights.map(|w| (w / sum) as f32)
        };
        Kernel { rows: (0..=PHASES).map(row).collect() }
    }

    /// The value `part` of the way, 0 to 1, from the middle pair's first
    /// sample to its second.
    #[inline]
    pub fn at(&self, samples: &[f32; TAPS], part: f32) -> f32 {
        const LANES: usize = 8;
        let place = part.clamp(0.0, 1.0) * PHASES as f32;
        let row = (place as usize).min(PHASES - 1);
        let t = place - row as f32;
        let mut sums = [0.0; LANES];
        let rows = self.rows[row].as_chunks::<LANES>().0.iter().zip(self.rows[row + 1].as_chunks::<LANES>().0);
        for (s, (a, b)) in samples.as_chunks::<LANES>().0.iter().zip(rows) {
            for lane in 0..LANES {
                sums[lane] += s[lane] * (a[lane] + (b[lane] - a[lane]) * t);
            }
        }
        sums.iter().sum()
    }
}

/// Stereo sound at one rate made into another's: for each frame that goes in,
/// those that come out. They come [`TAPS`] / 2 frames in later.
pub(crate) struct Resampler {
    from: u64,
    to: u64,
    /// How far the next frame out is past the middle of `past`, in 1/`to` of
    /// a frame in; from `to` on, one more has to go in.
    phase: u64,
    /// Each side's last samples.
    past: [[f32; TAPS]; 2],
    kernel: Kernel,
}

impl Resampler {
    pub(crate) fn new(from: u32, to: u32) -> Resampler {
        let kernel = Kernel::new(f64::from(from) / f64::from(to));
        Resampler { from: from.into(), to: to.into(), phase: to.into(), past: [[0.0; TAPS]; 2], kernel }
    }

    /// One more frame in, when [`Resampler::next`] has none left.
    pub(crate) fn push(&mut self, new: [f32; 2]) {
        self.phase -= self.to;
        self.lead(new);
    }

    /// One in that lets none out: the first few, for sound whose first frame
    /// out is to be its first in.
    pub(crate) fn lead(&mut self, new: [f32; 2]) {
        for (past, s) in self.past.iter_mut().zip(new) {
            past.copy_within(1.., 0);
            past[TAPS - 1] = s;
        }
    }

    /// The next frame out, None until another goes in.
    pub(crate) fn next(&mut self) -> Option<[f32; 2]> {
        let part = self.phase as f32 / self.to as f32;
        (self.phase < self.to).then(|| {
            self.phase += self.from;
            self.past.each_ref().map(|past| self.kernel.at(past, part))
        })
    }
}

fn sinc(x: f64) -> f64 {
    let x = x * std::f64::consts::PI;
    if x.abs() < 1e-9 { 1.0 } else { x.sin() / x }
}

/// The Kaiser window at `x`, -1 to 1.
fn kaiser(x: f64) -> f64 {
    bessel(BETA * (1.0 - x * x).max(0.0).sqrt()) / bessel(BETA)
}

/// The modified Bessel function of the first kind, order 0, by its series.
fn bessel(x: f64) -> f64 {
    let mut term = 1.0;
    let mut sum = 1.0;
    for k in 1..32 {
        term *= (x / (2 * k) as f64).powi(2);
        sum += term;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tone of `per` cycles a sample read `step` at a time: how loud what
    /// comes out is beside what went in, and how loud what is not the tone.
    fn heard(per: f64, step: f64) -> (f64, f64) {
        let kernel = Kernel::new(step);
        let tone = |n: f64| (n * per * std::f64::consts::TAU).sin();
        let count = 4000;
        let (mut wrong, mut loud) = (0.0, 0.0);
        for n in 0..count {
            let at = 100.0 + n as f64 * step;
            let first = at.floor() as i64 - (TAPS / 2 - 1) as i64;
            let window = std::array::from_fn(|tap| tone((first + tap as i64) as f64) as f32);
            let got = f64::from(kernel.at(&window, (at - at.floor()) as f32));
            wrong += (got - tone(at)).powi(2);
            loud += got.powi(2);
        }
        let db = |power: f64| 10.0 * (power / (f64::from(count) / 2.0)).log10();
        (db(loud), db(wrong))
    }

    #[test]
    fn a_tone_in_the_band_is_kept() {
        for (per, step) in [(0.01, 0.3), (0.1, 0.7), (0.25, 0.459), (0.35, 0.91), (0.1, 1.5), (0.05, 3.3)] {
            let (_, wrong) = heard(per, step);
            assert!(wrong < -55.0, "{per} cycles a sample, step {step}: {wrong:.1} dB off");
        }
    }

    /// Read twice as fast, a tone the output has no room for is gone, where
    /// taking the nearest samples would fold it back as another.
    #[test]
    fn a_tone_past_the_band_is_gone() {
        for (per, step) in [(0.4, 2.0), (0.3, 3.0), (0.48, 1.5)] {
            let (loud, _) = heard(per, step);
            assert!(loud < -55.0, "{per} cycles a sample, step {step}: {loud:.1} dB left");
        }
    }

    #[test]
    fn a_level_stays() {
        for step in [0.5, 1.0, 1.7, 4.0] {
            let kernel = Kernel::new(step);
            for part in [0.0, 0.123, 0.5, 0.999, 1.0] {
                assert!((kernel.at(&[1.0; TAPS], part) - 1.0).abs() < 1e-5, "{step} {part}");
            }
        }
    }
}
