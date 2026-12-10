//! Not the game's: the samples the game queues for the sound-data input (a
//! PSS movie's sound, a STREAM cutscene's Pcm blocks) with what they were
//! decoded from. A save state writes the pieces, never the samples, and a
//! load decodes them again ([`crate::keyed::OwnKey`]): the samples a load
//! makes are the samples play queued, and the sound's place in them is the
//! engine's own.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::archive::FileKey;
use crate::keyed::{self, Disc, OwnKey, Source};
use crate::{Error, Result};

/// `count` Pcm blocks of a stream file from byte `at`, `words` 32-bit words
/// each: `2 * words` bytes of left samples, then as many of right ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blocks {
    pub at: usize,
    pub words: usize,
    pub count: usize,
}

impl Blocks {
    /// The blocks of `count` from `at` that a file of `len` bytes holds
    /// whole (DecodeF_Pcm reads one only when it is there); None for none.
    pub fn within(at: usize, words: usize, count: usize, len: usize) -> Option<Blocks> {
        let room = len.checked_sub(at)?;
        let whole = if words == 0 { count } else { room / (4 * words) };
        Some(Blocks { at, words, count: count.min(whole) }).filter(|b| b.count > 0)
    }

    fn end(&self) -> usize {
        self.at + 4 * self.words * self.count
    }

    /// The blocks' samples in `data`, interleaved left, right.
    fn decode(&self, data: &[u8], out: &mut Vec<i16>) {
        let sample = |at: usize| data.get(at..at + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]));
        for b in 0..self.count {
            let block = self.at + 4 * self.words * b;
            for i in 0..self.words {
                out.push(sample(block + 2 * i));
                out.push(sample(block + 2 * (self.words + i)));
            }
        }
    }
}

/// What a run of samples was decoded from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Piece {
    /// A PSS movie's sound, whole (`PSS/OPENING.PSS`).
    Movie(String),
    /// Pcm blocks of a stream file, in the order queued.
    Stream { file: FileKey, runs: Vec<Blocks> },
}

/// Samples queued for the sound-data input (interleaved 48 kHz stereo),
/// and the pieces they were decoded from, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pcm {
    pieces: Vec<Piece>,
    samples: Vec<i16>,
}

impl Pcm {
    /// The movie at `path`'s sound, `samples` as [`crate::pss::Audio::pcm`]
    /// decoded them from it.
    pub fn movie(path: &str, samples: Vec<i16>) -> Pcm {
        Pcm { pieces: vec![Piece::Movie(path.to_string())], samples }
    }

    /// `runs` of the Pcm blocks of the stream file `file`, whose bytes
    /// are `data`.
    pub fn blocks(file: FileKey, data: &[u8], runs: &[Blocks]) -> Pcm {
        let mut samples = Vec::with_capacity(runs.iter().map(|r| 2 * r.words * r.count).sum());
        runs.iter().for_each(|r| r.decode(data, &mut samples));
        let mut pcm = Pcm { pieces: vec![Piece::Stream { file, runs: Vec::new() }], samples };
        runs.iter().for_each(|&r| pcm.push_run(r));
        pcm
    }

    pub fn samples(&self) -> &[i16] {
        &self.samples
    }

    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// `more` queued after these.
    pub fn append(&mut self, more: Pcm) {
        self.samples.extend_from_slice(&more.samples);
        for p in more.pieces {
            match p {
                Piece::Stream { file, runs } => {
                    self.push(Piece::Stream { file, runs: Vec::new() });
                    runs.into_iter().for_each(|r| self.push_run(r));
                }
                movie => self.push(movie),
            }
        }
    }

    /// A piece after the last, none where it is a stream file's (with no
    /// runs yet) and the last is the same file's.
    fn push(&mut self, p: Piece) {
        let same = match (self.pieces.last(), &p) {
            (Some(Piece::Stream { file: a, .. }), Piece::Stream { file: b, runs }) => a == b && runs.is_empty(),
            _ => false,
        };
        if !same {
            self.pieces.push(p);
        }
    }

    /// A run after the last stream piece's, one with it where it follows
    /// on in the file.
    fn push_run(&mut self, r: Blocks) {
        let Some(Piece::Stream { runs, .. }) = self.pieces.last_mut() else { return };
        match runs.last_mut() {
            Some(last) if last.words == r.words && last.end() == r.at => last.count += r.count,
            _ => runs.push(r),
        }
    }
}

impl Disc for Pcm {
    type Key = Vec<Piece>;

    fn build(key: &Vec<Piece>, from: &Source<'_>) -> Result<Pcm> {
        let mut samples = Vec::new();
        // A cutscene's pieces are mostly of one file: inflated once.
        let mut held: Option<(&FileKey, Vec<u8>)> = None;
        for p in key {
            match p {
                Piece::Movie(path) => {
                    let bytes = from.open_disc()?.read_path(path)?;
                    let audio = crate::pss::demux(&bytes)?.audio;
                    samples.extend(audio.ok_or_else(|| Error::NotFound(format!("{path}'s sound")))?.pcm()?);
                }
                Piece::Stream { file, runs } => {
                    if held.as_ref().is_none_or(|(f, _)| *f != file) {
                        let data = from.with_archive(&file.from, |a| a.inflate_named(&file.stem))?;
                        held = Some((file, data));
                    }
                    let data = held.as_ref().map_or(&[][..], |(_, d)| d.as_slice());
                    runs.iter().for_each(|r| r.decode(data, &mut samples));
                }
            }
        }
        Ok(Pcm { pieces: key.clone(), samples })
    }
}

impl OwnKey for Pcm {
    fn own_key(&self) -> &Vec<Piece> {
        &self.pieces
    }
}

impl Serialize for Pcm {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        keyed::by_key::serialize(self, s)
    }
}

impl<'de> Deserialize<'de> for Pcm {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        keyed::by_key::deserialize(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two blocks of two words: left samples first, then right, each
    /// block interleaved; a block past the file's end is not read.
    #[test]
    fn blocks_interleave_and_stop_at_the_end() {
        let data: Vec<u8> = [1i16, 2, -1, -2, 3, 4, -3, -4].iter().flat_map(|s| s.to_le_bytes()).collect();
        let b = Blocks::within(0, 2, 5, data.len()).unwrap();
        assert_eq!(b.count, 2);
        let file = FileKey { from: crate::archive::Origin::Data, stem: "s".into() };
        let pcm = Pcm::blocks(file.clone(), &data, &[b]);
        assert_eq!(pcm.samples(), [1, -1, 2, -2, 3, -3, 4, -4]);
        assert_eq!(Blocks::within(data.len(), 2, 1, data.len()), None);
        assert_eq!(Blocks::within(data.len() + 1, 0, 1, data.len()), None);
        assert_eq!(Blocks::within(4, 0, 3, data.len()).map(|b| b.count), Some(3));
        // Runs that follow on in one file are one run.
        let mut q = Pcm::blocks(file.clone(), &data, &[Blocks { count: 1, ..b }]);
        q.append(Pcm::blocks(file.clone(), &data, &[Blocks { at: 8, count: 1, ..b }]));
        assert_eq!(q.pieces(), pcm.pieces());
        assert_eq!(q.samples(), pcm.samples());
        q.append(Pcm::movie("PSS/X.PSS", vec![9]));
        q.append(Pcm::blocks(file, &data, &[Blocks { count: 1, ..b }]));
        assert_eq!(q.pieces().len(), 3);
    }
}
