//! A sound of a player's own, read from a file ([`Recording`]) and played in
//! place of one of the game's ([`Tape`]). A thread of its own reads the file
//! through as fast as it can; the start of it is there in milliseconds.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as Fault;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::RawValue;

use crate::RATE;
use crate::sinc::{Resampler, TAPS};

/// The frames read at a time, a third of a second.
const BLOCK: usize = 16_384;

type Frame = [i16; 2];
type Block = Arc<[Frame]>;

/// The file's sound at 48 kHz, as much of it as has been read.
pub struct Recording {
    path: PathBuf,
    read: Mutex<Read>,
    more: Condvar,
    failed: AtomicBool,
}

#[derive(Default)]
struct Read {
    /// Each [`BLOCK`] frames, the last what is left.
    blocks: Vec<Block>,
    /// There are no more.
    whole: bool,
    /// Where the file says it goes round ([`Turn::tagged`]).
    turn: Option<Turn>,
}

/// A file within half a second of the game's sound is as long as it.
const AS_LONG: usize = RATE as usize / 2;

/// How much of what follows a turn an exported piece of music holds
/// ([`crate::alone`]), so what rang on as it turned is in it both times.
pub const TAIL: usize = 4 * RATE as usize;

impl Read {
    fn length(&self) -> usize {
        self.blocks.iter().map(|b| b.len()).sum()
    }

    /// Where it goes round, for a sound of the game's that does as `game`
    /// says: where the file says; where the game's does, if the file is as
    /// long, as it is or as it is exported; else from its end to its start.
    /// None for one that ends.
    fn turn(&self, game: Option<Turn>) -> Option<Turn> {
        let game = game?;
        let as_long = |t: &Turn| self.whole && t.back.is_some_and(|b| self.length().abs_diff(b) < AS_LONG);
        let exported = Turn { from: game.from + TAIL, back: game.back.map(|b| b + TAIL) };
        let turn = self.turn.or_else(|| [game, exported].into_iter().find(as_long));
        let turn = turn.unwrap_or(Turn { from: 0, back: None });
        Some(turn).filter(|t| t.from < self.length()).or(Some(Turn { from: 0, back: None }))
    }

    /// The frame played for `at`, past the end of what is heard; None if it
    /// does not go round.
    fn round(&self, game: Option<Turn>, at: usize) -> Option<usize> {
        let turn = self.turn(game)?;
        let back = turn.back.map_or(self.length(), |b| b.min(self.length()));
        Some(turn.from + at.saturating_sub(back).checked_rem(back.checked_sub(turn.from)?)?)
    }
}

/// Where a sound goes back from and to, in frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turn {
    pub from: usize,
    /// None: from its end.
    pub back: Option<usize>,
}

/// A block, if it is there, and how much of it is before the end.
enum Got {
    Here(Block, usize),
    NotYet,
    PastTheEnd,
}

impl Recording {
    /// The file at `path`, being read.
    pub fn open(path: &Path) -> Arc<Recording> {
        let made = Arc::new(Recording {
            path: path.into(),
            read: Mutex::default(),
            more: Condvar::new(),
            failed: AtomicBool::new(false),
        });
        let reading = Arc::downgrade(&made);
        let path = made.path.clone();
        let thread = std::thread::Builder::new().name("recording".into());
        if let Err(e) = thread.spawn(move || fill(&reading, &path)) {
            made.end(Some(&e.to_string()));
        }
        made
    }

    /// Nothing in it can be played.
    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }

    /// All of it, once it has been read.
    pub fn whole(&self) -> (Vec<Frame>, Option<Turn>) {
        let mut read = self.lock();
        while !read.whole {
            read = self.more.wait(read).unwrap_or_else(PoisonError::into_inner);
        }
        (read.blocks.iter().flat_map(|b| b.iter().copied()).collect(), read.turn)
    }

    fn lock(&self) -> MutexGuard<'_, Read> {
        self.read.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Block `n` for a sound that goes round as `game` says, waited for if it
    /// `waits`.
    fn block(&self, n: usize, game: Option<Turn>, waits: bool) -> Got {
        let mut read = self.lock();
        loop {
            match read.blocks.get(n) {
                Some(b) => {
                    let back = read.turn(game).and_then(|t| t.back);
                    let heard = back.map_or(b.len(), |b| b.saturating_sub(n * BLOCK));
                    return Got::Here(b.clone(), heard.min(b.len()));
                }
                None if read.whole => return Got::PastTheEnd,
                None if !waits => return Got::NotYet,
                None => read = self.more.wait(read).unwrap_or_else(PoisonError::into_inner),
            }
        }
    }

    fn put(&self, block: Vec<Frame>) {
        self.lock().blocks.push(block.into());
        self.more.notify_all();
    }

    /// No more comes, for `why` if it should have.
    fn end(&self, why: Option<&str>) {
        let mut read = self.lock();
        read.whole = true;
        let nothing = read.blocks.is_empty();
        drop(read);
        self.failed.store(nothing, Ordering::Release);
        self.more.notify_all();
        match why {
            Some(why) => tracing::warn!("{}: {why}", self.path.display()),
            None if nothing => tracing::warn!("{}: there is no sound in it", self.path.display()),
            None => {}
        }
    }
}

/// The reading thread: the file at `path` into `to`, until its end or until
/// nobody has it any more.
fn fill(to: &Weak<Recording>, path: &Path) {
    let mut block = Vec::with_capacity(BLOCK);
    let said = |turn| {
        if let Some(r) = to.upgrade() {
            r.lock().turn = turn;
        }
    };
    let result = read(path, said, |frame| {
        block.push(frame.map(|s| (s * 32768.0).round() as i16));
        if block.len() < BLOCK {
            return true;
        }
        let full = std::mem::replace(&mut block, Vec::with_capacity(BLOCK));
        to.upgrade().map(|r| r.put(full)).is_some()
    });
    if let Some(r) = to.upgrade() {
        if !block.is_empty() {
            r.put(block);
        }
        r.end(result.err().as_deref());
    }
}

/// The file at `path`: where it goes round to `turn`, then its frames at
/// 48 kHz, each to `each` until that has enough.
fn read(path: &Path, turn: impl FnOnce(Option<Turn>), mut each: impl FnMut([f32; 2]) -> bool) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hint = Hint::new();
    if let Some(ending) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ending);
    }
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let known = symphonia::default::get_probe().probe(&hint, stream, Default::default(), Default::default());
    let mut format = known.map_err(|e| format!("it is no sound file the port knows: {e}"))?;
    let track = format.default_track(TrackType::Audio).ok_or("there is no sound in it")?;
    let id = track.id;
    let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or("its sound is in no known form")?;
    let rate = params.sample_rate.ok_or("it does not say its rate")?;
    let decoder = symphonia::default::get_codecs().make_audio_decoder(params, &AudioDecoderOptions::default());
    let mut decoder = decoder.map_err(|e| e.to_string())?;
    turn(Turn::tagged(&mut *format, rate));
    let mut at_rate = AtRate::new(rate);
    let mut samples: Vec<f32> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            // A file cut short is played as far as it goes.
            Ok(None) | Err(Fault::ResetRequired | Fault::IoError(_)) => break,
            Err(e) => return Err(e.to_string()),
        };
        if packet.track_id != id {
            continue;
        }
        let sound = match decoder.decode(&packet) {
            Ok(sound) => sound,
            Err(Fault::DecodeError(_) | Fault::IoError(_)) => continue,
            Err(e) => return Err(e.to_string()),
        };
        let channels = sound.num_planes().max(1);
        sound.copy_to_vec_interleaved(&mut samples);
        for frame in samples.chunks_exact(channels) {
            let stereo = [frame[0], if channels > 1 { frame[1] } else { frame[0] }];
            if !at_rate.push(stereo, &mut each) {
                return Ok(());
            }
        }
    }
    at_rate.finish(&mut each);
    Ok(())
}

impl Turn {
    /// What the comments `LOOPSTART` and `LOOPLENGTH` (or `LOOPEND`) say, in
    /// samples of the file's: the custom of games that play Ogg files.
    fn tagged(format: &mut dyn FormatReader, rate: u32) -> Option<Turn> {
        let mut metadata = format.metadata();
        let tags = &metadata.skip_to_latest()?.media.tags;
        let said = |name: &str| {
            let tag = tags.iter().find(|t| t.raw.key.eq_ignore_ascii_case(name))?;
            match &tag.raw.value {
                RawValue::String(s) => s.trim().parse::<u64>().ok(),
                RawValue::UnsignedInt(n) => Some(*n),
                _ => None,
            }
        };
        let played = |n: u64| (n * u64::from(RATE) / u64::from(rate)) as usize;
        let from = said("LOOPSTART")?;
        let back = said("LOOPLENGTH").map(|n| from + n).or_else(|| said("LOOPEND"));
        Some(Turn { from: played(from), back: back.map(played) }).filter(|t| t.back.is_none_or(|b| b > t.from))
    }
}

/// Frames at a file's rate as frames at 48 kHz, the first as the first.
struct AtRate {
    resampler: Option<Resampler>,
    /// How many more only lead up to the first.
    lead: usize,
}

impl AtRate {
    fn new(rate: u32) -> AtRate {
        AtRate { resampler: (rate != RATE).then(|| Resampler::new(rate, RATE)), lead: TAPS / 2 }
    }

    fn push(&mut self, new: [f32; 2], each: &mut impl FnMut([f32; 2]) -> bool) -> bool {
        let Some(r) = &mut self.resampler else { return each(new) };
        if self.lead > 0 {
            self.lead -= 1;
            r.lead(new);
            return true;
        }
        r.push(new);
        std::iter::from_fn(|| r.next()).all(each)
    }

    /// The last frames, which the silence after them lets out.
    fn finish(mut self, each: &mut impl FnMut([f32; 2]) -> bool) {
        if self.resampler.is_some() {
            for _ in 0..TAPS / 2 {
                self.push([0.0; 2], each);
            }
        }
    }
}

/// A recording playing in place of a sound of the game's.
#[derive(Clone)]
pub(crate) struct Tape {
    recording: Arc<Recording>,
    /// The next frame.
    pub(crate) at: usize,
    pub(crate) running: bool,
    /// How the game's sound goes round; None for one that ends.
    game: Option<Turn>,
    /// The block being played, its number and how much of it is.
    block: Option<(Block, usize, usize)>,
}

impl Tape {
    pub(crate) fn new(recording: Arc<Recording>, game: Option<Turn>, at: usize, running: bool) -> Tape {
        Tape { recording, at, running, game, block: None }
    }

    /// Whether it is heard in the game's place: not when the file is no good.
    pub(crate) fn stands(&self) -> bool {
        !self.recording.failed()
    }

    /// The next frame, silence when there is none. One not read yet is
    /// waited for if it `waits`, else played when it is there.
    pub(crate) fn next(&mut self, waits: bool) -> [f32; 2] {
        // Twice at most: past the end, then from where it goes back to.
        for _ in 0..2 {
            if !self.running {
                break;
            }
            let n = self.at / BLOCK;
            if self.block.as_ref().is_none_or(|(_, k, _)| *k != n) {
                self.block = match self.recording.block(n, self.game, waits) {
                    Got::Here(b, heard) => Some((b, n, heard)),
                    Got::NotYet => break,
                    Got::PastTheEnd => None,
                };
            }
            let frame = self.block.as_ref().and_then(|(b, _, heard)| b[..*heard].get(self.at % BLOCK));
            if let Some(f) = frame {
                self.at += 1;
                return f.map(f32::from);
            }
            self.block = None;
            let round = self.recording.lock().round(self.game, self.at);
            self.running = round.is_some();
            self.at = round.unwrap_or(self.at);
        }
        [0.0; 2]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file of `frames` whose samples count them, with `comments`.
    fn counting(name: &str, frames: usize, comments: &[(&str, String)]) -> Arc<Recording> {
        let pcm: Vec<Frame> = (0..frames).map(|n| [(n % 30_000) as i16, (n / 30_000) as i16]).collect();
        let path = std::env::temp_dir().join(format!("piney-{name}-{}.flac", std::process::id()));
        std::fs::write(&path, crate::flac::encode(pcm.as_flattened(), 2, comments)).unwrap();
        let recording = Recording::open(&path);
        assert_eq!(recording.whole().0.len(), frames);
        std::fs::remove_file(&path).unwrap();
        recording
    }

    /// The frames the next `count` are.
    fn next(tape: &mut Tape, count: usize) -> Vec<usize> {
        let number = |f: [f32; 2]| f[1] as usize * 30_000 + f[0] as usize;
        (0..count).map(|_| number(tape.next(true))).collect()
    }

    fn turned(from: usize, back: usize) -> Vec<usize> {
        (back - 500..back).chain(from..from + 500).collect()
    }

    /// Where the file says, where the game's does if it is as long, else
    /// from the end to the start; one the game plays once ends.
    #[test]
    fn it_goes_round_where_it_should() {
        let tags = [("LOOPSTART", "40000".to_string()), ("LOOPLENGTH", "50000".to_string())];
        let game = Some(Turn { from: 20_000, back: Some(100_000) });
        let plays = |r: &Arc<Recording>, game, at| next(&mut Tape::new(r.clone(), game, at, true), 1000);

        let tagged = counting("tagged", 100_000, &tags);
        assert_eq!(plays(&tagged, game, 89_500), turned(40_000, 90_000));
        let ended = [("loopstart", "40000".to_string()), ("LoopEnd", "90000".to_string())];
        assert_eq!(plays(&counting("ended", 100_000, &ended), game, 89_500), turned(40_000, 90_000));

        // Half a second longer or shorter than the game's, and more than it.
        assert_eq!(plays(&counting("longer", 110_000, &[]), game, 99_500), turned(20_000, 100_000));
        assert_eq!(plays(&counting("shorter", 90_000, &[]), game, 89_500), turned(20_000, 90_000));
        assert_eq!(plays(&counting("other", 130_000, &[]), game, 129_500), turned(0, 130_000));
        // One exported and worked on, its tags lost.
        let worked_on = counting("worked-on", 100_000 + TAIL + 700, &[]);
        assert_eq!(plays(&worked_on, game, 99_500 + TAIL), turned(20_000 + TAIL, 100_000 + TAIL));

        let mut once = Tape::new(tagged, None, 99_500, true);
        let mut all: Vec<usize> = (99_500..100_000).collect();
        all.resize(1000, 0);
        assert_eq!(next(&mut once, 1000), all);
        assert!(!once.running);
    }

    /// Taken up past its end it is where going round would have brought it.
    #[test]
    fn taken_up_late() {
        let short = counting("short", 5000, &[]);
        let game = Some(Turn { from: 0, back: Some(100_000) });
        assert_eq!(next(&mut Tape::new(short.clone(), game, 12_345, true), 3), [2345, 2346, 2347]);
        assert_eq!(next(&mut Tape::new(short, None, 12_345, true), 3), [0; 3]);
    }

    /// What is no sound says so, and is silent for good.
    #[test]
    fn a_file_with_no_sound_in_it() {
        let path = std::env::temp_dir().join(format!("piney-none-{}.flac", std::process::id()));
        std::fs::write(&path, [b'x'; 5000]).unwrap();
        let recording = Recording::open(&path);
        assert_eq!(recording.whole(), (Vec::new(), None));
        std::fs::remove_file(&path).unwrap();
        while !recording.failed() {
            std::thread::yield_now();
        }
        let mut tape = Tape::new(recording, Some(Turn { from: 0, back: None }), 0, true);
        assert!(!tape.stands());
        assert_eq!(tape.next(true), [0.0; 2]);
        assert!(!tape.running);
    }

    /// At 44.1 kHz it lasts as long and sounds the same.
    #[test]
    fn at_a_rate_of_its_own() {
        let tone = |rate: f64, n: usize| (12_000.0 * (std::f64::consts::TAU * 440.0 * n as f64 / rate).sin()) as i16;
        let pcm: Vec<i16> = (0..44_100).flat_map(|n| [tone(44_100.0, n); 2]).collect();
        let path = std::env::temp_dir().join(format!("piney-rate-{}.wav", std::process::id()));
        crate::wav::write(&path, &pcm, 44_100, 2).unwrap();
        let (read, _) = Recording::open(&path).whole();
        std::fs::remove_file(&path).unwrap();
        assert!(read.len().abs_diff(48_000) < 3, "{}", read.len());
        let off = |n: usize| (i32::from(read[n][0]) - i32::from(tone(48_000.0, n))).abs();
        let most = (100..47_900).map(off).max().unwrap();
        assert!(most < 40, "{most}");
    }
}
