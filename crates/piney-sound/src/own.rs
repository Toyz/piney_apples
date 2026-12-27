//! Not the game's: sounds of a player's own in place of its music, its voice
//! lines and the tracks it streams (docs/port/sounds.md): which there are
//! ([`Recordings`]) and those that play ([`Own`]). The game's own go on
//! unheard, so nothing it asks about them changes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use piney_data::sound::BgmPcm;

use crate::midi::{Course, Sequencer};
use crate::recording::{Recording, Tape, Turn};

/// The endings of the files that can be read.
const ENDINGS: [&str; 4] = ["flac", "ogg", "mp3", "wav"];
/// How many are kept read: a field's and its battle's, and those of the
/// places one goes back and forth between. A long one takes some 40 MB.
const KEPT: usize = 4;

/// What a `BGM.BIN` track is known by.
pub fn track_sum(track: &BgmPcm) -> u32 {
    let bytes: Vec<u8> = track.0.iter().flat_map(|s| s.to_le_bytes()).collect();
    piney_data::sound::sum(&bytes)
}

/// A player's own sounds, by the sums of those they stand for.
#[derive(Default)]
pub struct Recordings {
    files: HashMap<u32, PathBuf>,
    /// The last asked for, the newest last.
    kept: Mutex<Vec<(u32, Arc<Recording>)>>,
    /// Rendering waits for a file to be read, so it is the same every time.
    pub waits: bool,
}

impl Recordings {
    /// The sound files under `dirs`, a later folder's before an earlier's.
    pub fn of(dirs: impl IntoIterator<Item = impl AsRef<Path>>) -> Recordings {
        let mut files = HashMap::new();
        for dir in dirs {
            files.extend(files_in(dir.as_ref(), 8));
        }
        Recordings { files, ..Recordings::default() }
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The one for the sound that sums to `sum`, being read. The log names
    /// each sound asked for, so a mod's author can learn what they hear.
    fn find(&self, sum: u32) -> Option<Arc<Recording>> {
        let path = self.files.get(&sum);
        match path {
            Some(own) => tracing::debug!("sound {sum:08x}: {}", own.display()),
            None => tracing::debug!("sound {sum:08x}: the game's"),
        }
        let path = path?;
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let had = kept.iter().position(|(s, _)| *s == sum).map(|n| kept.remove(n).1);
        let recording = had.unwrap_or_else(|| Recording::open(path));
        if kept.len() >= KEPT {
            kept.remove(0);
        }
        kept.push((sum, recording.clone()));
        Some(recording)
    }
}

/// The sum a file is called after: `town-1.386221d5.ogg`, `386221d5.ogg`.
fn sum_of(path: &Path) -> Option<u32> {
    let ending = path.extension()?.to_str()?;
    let name = path.file_stem()?.to_str()?;
    let sum = name.rsplit('.').next()?;
    let known = ENDINGS.iter().any(|e| ending.eq_ignore_ascii_case(e)) && sum.len() == 8;
    known.then(|| u32::from_str_radix(sum, 16).ok()).flatten()
}

/// The sound files under `dir`; of two alike the first in the order of their
/// paths.
fn files_in(dir: &Path, deep: u32) -> HashMap<u32, PathBuf> {
    let mut found = HashMap::new();
    let Ok(entries) = std::fs::read_dir(dir) else { return found };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| Some(e.ok()?.path())).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            if deep > 0 {
                for (sum, path) in files_in(&path, deep - 1) {
                    found.entry(sum).or_insert(path);
                }
            }
        } else if let Some(sum) = sum_of(&path) {
            found.entry(sum).or_insert(path);
        }
    }
    found
}

/// The input's volumes as what a sample is multiplied by.
fn sides(volume: (u16, u16)) -> [f32; 2] {
    [volume.0, volume.1].map(|v| f32::from(v) / 32768.0)
}

/// The recordings playing in the game's sounds' places.
#[derive(Clone, Default)]
pub(crate) struct Own {
    from: Option<Arc<Recordings>>,
    /// For each sequencer's sequence.
    music: [Option<Tape>; 3],
    /// For what the sound-data input streams, at these volumes; it goes on
    /// after a line that is shorter.
    input: Option<(Tape, [f32; 2])>,
}

impl Own {
    pub(crate) fn from(&self) -> Option<&Arc<Recordings>> {
        self.from.as_ref()
    }

    /// `from` from now on, the sequencers and the input as they stand: what
    /// plays is taken up where the game's sound is.
    pub(crate) fn set(&mut self, from: Option<Arc<Recordings>>, seq: &[Sequencer; 3]) {
        *self = Own { from: from.filter(|r| !r.is_empty()), ..Own::default() };
        for (n, s) in seq.iter().enumerate() {
            self.load(n, s);
        }
    }

    /// Sequencer `n` loaded, or found with a sequence loaded.
    pub(crate) fn load(&mut self, n: usize, seq: &Sequencer) {
        self.music[n] = self.from.as_ref().filter(|_| !seq.data().is_empty()).and_then(|from| {
            let recording = from.find(piney_data::sound::sum(seq.data()))?;
            let course = Course::of(seq);
            let game = course.back.map(|from| Turn { from, back: Some(course.end) });
            Some(Tape::new(recording, game, course.reached(seq.position), seq.playing()))
        });
    }

    /// Every sequence gone.
    pub(crate) fn unload(&mut self) {
        self.music = Default::default();
    }

    /// Sequencer `n` played from its start.
    pub(crate) fn play(&mut self, n: usize, seq: &Sequencer) {
        if let Some(t) = &mut self.music[n] {
            (t.at, t.running) = (0, seq.playing());
        }
    }

    pub(crate) fn stop(&mut self, n: usize) {
        if let Some(t) = &mut self.music[n] {
            t.running = false;
        }
    }

    /// Sequencer `to` played from where `from` is.
    pub(crate) fn change(&mut self, from: Option<usize>, to: usize, seq: &Sequencer) {
        let at = from.and_then(|n| self.music[n].as_ref()).map(|t| t.at);
        if let Some(t) = &mut self.music[to] {
            let course = || Course::of(seq).reached(seq.position);
            (t.at, t.running) = (at.unwrap_or_else(course), seq.playing());
        }
    }

    /// Whether sequencer `n` is heard as a recording.
    pub(crate) fn stands_for(&self, n: usize) -> bool {
        self.music[n].as_ref().is_some_and(Tape::stands)
    }

    /// The input begins to stream what sums to `sum` at `volume` (0x7fff
    /// full), its samples from `at` on, again and again if it `loops`.
    pub(crate) fn stream(&mut self, sum: impl FnOnce() -> u32, volume: (u16, u16), at: usize, loops: bool) {
        let recording = self.from.as_ref().and_then(|from| from.find(sum()));
        self.input = recording.map(|r| {
            let game = loops.then_some(Turn { from: 0, back: None });
            (Tape::new(r, game, at, true), sides(volume))
        });
    }

    /// What the input streams at another volume.
    pub(crate) fn stream_volume(&mut self, volume: (u16, u16)) {
        if let Some((_, v)) = &mut self.input {
            *v = sides(volume);
        }
    }

    pub(crate) fn stream_stop(&mut self) {
        self.input = None;
    }

    /// Whether what the input streams is heard as a recording.
    pub(crate) fn stands_for_the_input(&self) -> bool {
        self.input.as_ref().is_some_and(|(t, _)| t.stands())
    }

    /// The next sample of all of them, each sequencer's music at its `volume`
    /// (0 to 256).
    pub(crate) fn sample(&mut self, volume: impl Fn(usize) -> f32) -> [f32; 2] {
        let mut out = [0.0; 2];
        let Some(from) = &self.from else { return out };
        for (n, tape) in self.music.iter_mut().enumerate() {
            let Some(tape) = tape.as_mut().filter(|t| t.running) else { continue };
            let volume = volume(n) / 256.0;
            for (o, s) in out.iter_mut().zip(tape.next(from.waits)) {
                *o += s * volume;
            }
        }
        if let Some((tape, volume)) = &mut self.input {
            for ((o, s), v) in out.iter_mut().zip(tape.next(from.waits)).zip(volume) {
                *o += s * *v;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_known_by_its_sum() {
        for (name, sum) in [
            ("town-1.386221d5.ogg", Some(0x3862_21d5)),
            ("386221D5.FLAC", Some(0x3862_21d5)),
            ("My own. Really.386221d5.wav", Some(0x3862_21d5)),
            ("town-1.ogg", None),
            ("386221d5.txt", None),
            ("town-1.386221d.ogg", None),
            ("town-1.386221g5.ogg", None),
        ] {
            assert_eq!(sum_of(Path::new(name)), sum, "{name}");
        }
    }
}
