//! Loud passages turned down instead of clipped ([`Limiter`]). The SPU2 cuts
//! off what goes past 16 bits, and the game's music does go past them.

/// How far ahead it hears, in samples at 48 kHz: 1.3 ms, by which the sound
/// comes later.
const AHEAD: usize = 64;
/// The loudest let through, 0.3 dB under full: what a device draws between
/// two samples can be a little past both.
const CEILING: f32 = 31_650.0;
/// The part of the way back to full loudness made each sample: most of it
/// within 0.15 s.
const BACK: f32 = 1.0 / (0.15 * 48_000.0);

/// Both sides turned down together, as little as keeps them under the
/// ceiling, down over [`AHEAD`] samples before the peak and slowly up after.
#[derive(Clone)]
pub(crate) struct Limiter {
    /// The last samples, played [`AHEAD`] - 1 later.
    held: [[f32; 2]; AHEAD],
    /// The loudness each of them allows, falling at once and rising slowly.
    allowed: [f32; AHEAD],
    /// The least allowed over the samples before each of them.
    least: [f32; AHEAD],
    at: usize,
}

impl Limiter {
    pub(crate) fn new() -> Limiter {
        Limiter { held: [[0.0; 2]; AHEAD], allowed: [1.0; AHEAD], least: [1.0; AHEAD], at: 0 }
    }

    pub(crate) fn sample(&mut self, new: [f32; 2]) -> [f32; 2] {
        let before = self.allowed[(self.at + AHEAD - 1) % AHEAD];
        let peak = new[0].abs().max(new[1].abs());
        self.held[self.at] = new;
        self.allowed[self.at] = (before + (1.0 - before) * BACK).min(CEILING / peak.max(CEILING));
        self.least[self.at] = self.allowed.iter().copied().fold(1.0, f32::min);
        self.at = (self.at + 1) % AHEAD;
        // Each of these is at most what the oldest sample, played now, allows.
        let gain = self.least.iter().sum::<f32>() / AHEAD as f32;
        self.held[self.at].map(|s| s * gain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn played(sound: impl Iterator<Item = f32>) -> Vec<f32> {
        let mut limiter = Limiter::new();
        let silence = std::iter::repeat_n(0.0, AHEAD - 1);
        sound.chain(silence).map(|s| limiter.sample([s, -s / 2.0])[0]).skip(AHEAD - 1).collect()
    }

    #[test]
    fn a_sound_that_fits_is_untouched() {
        let sound: Vec<f32> = (0..2000).map(|n| 31_000.0 * (n as f32 * 0.05).sin()).collect();
        assert_eq!(played(sound.iter().copied()), sound);
    }

    /// Never past the ceiling, whatever comes, and never turned down in a
    /// step: what a cut wave would add is not there.
    #[test]
    fn a_loud_sound_is_turned_down_smoothly() {
        let loud = |n: usize| if (3000..5000).contains(&n) { 2.0 } else { 0.5 };
        let sound: Vec<f32> = (0..40_000).map(|n| loud(n) * 32_767.0 * (n as f32 * 0.05).sin()).collect();
        let got = played(sound.iter().copied());
        assert!(got.iter().all(|s| s.abs() <= CEILING * 1.0001));
        let gains: Vec<f32> = got.iter().zip(&sound).filter(|(_, s)| s.abs() > 8000.0).map(|(g, s)| g / s).collect();
        assert!(gains.windows(2).all(|g| (g[1] - g[0]).abs() < 0.12), "a step in the loudness");
        assert!((gains.last().unwrap() - 1.0).abs() < 0.05, "it does not come back: {:?}", gains.last());
        let least = gains.iter().copied().fold(1.0, f32::min);
        assert!((0.45..0.51).contains(&least), "{least}");
    }
}
