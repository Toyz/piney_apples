//! The game's sound, made the way the PlayStation 2 makes it
//! (`docs/engine/sound.md`). The EE decides what to play ([`driver`], [`se3d`]);
//! the IOP's MIDI sequencer ([`midi`], MODMIDI.IRX) plays the banks'
//! sequences into the hardware synthesizer ([`hsyn`], MODHSYN.IRX), which also
//! takes the sound effects and drives the SPU2's voices ([`spu`]), stepped on
//! SNDBASE.IRX's 4,167 us tick and mixed at 48 kHz; BGM.BIN's tracks and the
//! voice lines ([`seword`]) go to the sound-data input. [`Audio::open`] plays
//! through the default output (silence when none); [`Audio::headless`] renders.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

pub mod driver;
pub mod hsyn;
pub mod midi;
pub mod output;
pub mod reverb;
pub mod scene;
pub mod se3d;
#[rustfmt::skip]
pub mod setbl;
pub mod seword;
pub mod spu;
pub mod stream;
pub mod wav;

use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use piney_data::iso::Iso;
use piney_data::keyed::KeyedSync;
use piney_data::pcm::Pcm;
use piney_data::sound::{self, Bank, BankKey, BgmPcm, SndData, Tables, voice};

use crate::driver::{Command, Driver, VoiceCmd};
use crate::hsyn::Synth;
use crate::midi::Sequencer;
use crate::reverb::Reverb;
use crate::seword::Word;
use crate::spu::Spu;

pub use driver::{AreaMusic, BgmPlan, BgmWorld, SqContext, WATER_TOWN, bgm_plan, setup_context};
pub use piney_data::Error;
pub use se3d::{Listener, NoteSe};
pub type Result<T> = std::result::Result<T, Error>;

/// SNDBASE.IRX's hard timer: sceMidi_ATick and sceHSyn_ATick every
/// 4,167 us.
pub const TICK_US: u64 = 4167;
/// Where the banks' sample data sits in sound RAM: the common SE bank at
/// 0x5010 (`ccSndCommSeLoad`), a music bank after it at
/// `commseTbl[2] + 0x5020` (`ccSndSQLoad`).
pub const SE_SPU_ADDR: u32 = 0x5010;
pub const MUSIC_SPU_BASE: u32 = 0x5020;

/// Samples playing into the sound-data input.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Stream {
    pcm: Samples,
    pos: usize,
    looped: bool,
}

/// A stream's samples: a `BGM.BIN` track's, or a movie's or a cutscene's
/// the game queued; each built again from the disc on a save state's load.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
enum Samples {
    Track(KeyedSync<BgmPcm>),
    Queued(Pcm),
}

impl Samples {
    fn get(&self) -> &[i16] {
        match self {
            Samples::Track(t) => &t.0,
            Samples::Queued(q) => q.samples(),
        }
    }
}

/// What SEWORDS's channel 0 streams into core 0's sound-data input: a
/// `BGM.BIN` track or a voice line, never both - `wordPlay` and `bgmPlay`
/// refuse while the channel has a file open.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
enum Input {
    Bgm(Stream),
    Voice(Word),
}

/// Everything behind the output: the SPU2, the synthesizer's four ports,
/// the three sequencers and the EE driver, advanced sample by sample.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Engine {
    pub spu: Spu,
    pub synth: Synth,
    pub seq: [Sequencer; 3],
    pub driver: Driver,
    #[serde(with = "piney_data::keyed::fixed")]
    tables: &'static Tables,
    /// Port 0's messages from the EE, delivered at the next tick.
    port0: Vec<u8>,
    /// SNDBASE's `sqPlayFlag[]`: set by play, cleared by stop.
    play_flag: [bool; 3],
    /// SNDBASE's `gIsInPlay_port0..2`: each sequencer playing, as ATick
    /// saw it at the start of the last tick.
    in_play: [bool; 3],
    /// SNDBASE's `playtype` (`ccSndCmd3(0x300, t)`).
    play_type: i32,
    music: Option<KeyedSync<Bank>>,
    input: Option<Input>,
    clock: Ticker,
    pub ticks: u64,
}

/// SNDBASE's tick against the 48 kHz output: time towards the next tick,
/// in 1/48,000 us.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct Ticker(u64);

impl Ticker {
    /// One output sample on; whether a tick falls due before it.
    fn sample(&mut self) -> bool {
        const PERIOD: u64 = TICK_US * spu::RATE as u64;
        self.0 += 1_000_000;
        let due = self.0 >= PERIOD;
        if due {
            self.0 -= PERIOD;
        }
        due
    }
}

/// `ccSndCommSeLoad` (0x00182050): the common SE bank in sound RAM, and
/// synthesizer port 0 holding it at priority 0x40, 16 voices, volume 256.
fn se_port(se_bank: KeyedSync<Bank>) -> (Spu, Synth) {
    let mut spu = Spu::new();
    spu.ram.load(SE_SPU_ADDR, se_bank.clone());
    let mut synth = Synth::new();
    synth.load(0, se_bank, SE_SPU_ADDR);
    synth.set_attr(0, 0x1040);
    synth.set_volume(0, 256);
    (spu, synth)
}

impl Engine {
    fn new(se_bank: KeyedSync<Bank>, tables: &'static Tables) -> Engine {
        let (spu, synth) = se_port(se_bank);
        Engine {
            spu,
            synth,
            seq: [Sequencer::new(), Sequencer::new(), Sequencer::new()],
            driver: Driver::new(),
            tables,
            port0: Vec::new(),
            play_flag: [false; 3],
            in_play: [false; 3],
            play_type: 0,
            music: None,
            input: None,
            clock: Ticker::default(),
            ticks: 0,
        }
    }

    /// The driver's commands, in order; `voices` holds the file bytes read
    /// for each [`Command::Voice`] (see [`seword::read_len`]), `None` where
    /// the file is not on the disc.
    fn apply(&mut self, snd: &SndData, cmds: Vec<Command>, voices: Vec<Option<KeyedSync<voice::Line>>>) {
        let mut voices = voices.into_iter();
        for c in cmds {
            match c {
                Command::Voice(v) => self.word_play(&v, voices.next().flatten()),
                Command::VoiceStop => self.channel_stop(),
                Command::Msg(m) => self.port0.extend(m),
                Command::PortVolume(p, v) => self.synth.set_volume(p, v),
                Command::Master(v) => self.spu.master = (v, v),
                Command::Load(row) => self.load_music(snd, &row),
                // SNDBASE's allSoundOff (command 0x140, 0x2e5c): each port's
                // notes and voices off and its volume 0, then sqAllStop -
                // the music stops, not only the voices sounding now.
                Command::OutputMode(m) => self.synth.mono = m == 0,
                Command::Reverb(on) => {
                    if on {
                        self.spu.reverb = [Reverb::hall(), Reverb::hall()];
                    }
                    self.spu.reverb_on = on;
                }
                Command::AllSoundOff => {
                    for port in 0..4 {
                        self.synth.all_note_off(port, &mut self.spu);
                        self.synth.all_sound_off(port, &mut self.spu);
                        self.synth.set_volume(port, 0);
                    }
                    for (s, f) in self.seq.iter_mut().zip(&mut self.play_flag) {
                        s.stop();
                        *f = false;
                    }
                }
                Command::Seq(i) => self.set_seq(i),
                Command::Play(n) => {
                    self.seq[n].play();
                    self.play_flag[n] = true;
                }
                Command::Stop(n) => {
                    self.seq[n].stop();
                    self.play_flag[n] = false;
                }
                // SNDBASE only prints the context.
                Command::Area(_) => {}
                Command::PlayType(t) => self.play_type = t,
                Command::BgmChange => self.bgm_change(),
            }
        }
    }

    /// SNDBASE's `bgmChange` (0x7e4, command 0x130): with play type 0 or
    /// 1, sequencer 1 located to sequencer 0's position and played when 0
    /// plays and 1 does not, else sequencer 0 to 1's when only 1 plays;
    /// with play type 2, sequencer 1 from its start unless it plays. The
    /// play flag is set when the play switch takes.
    fn bgm_change(&mut self) {
        let [p0, p1, _] = self.in_play;
        let (from, to) = match self.play_type {
            0 | 1 if p0 && !p1 => (Some(0), 1),
            0 | 1 if !p0 && p1 => (Some(1), 0),
            2 if !p1 => (None, 1),
            _ => return,
        };
        let pos = from.map_or(0, |f: usize| self.seq[f].position);
        self.seq[to].set_location(pos);
        if self.seq[to].play_switch(true) {
            self.play_flag[to] = true;
        }
    }

    /// `wordPlay` (SEWORDS 0x2c74): refused while channel 0 has a file open
    /// (a line or a `BGM.BIN` track), or when the file cannot be opened or
    /// preloaded; else the line streams from the next sample, the input
    /// volume set from `vol` (`BgmStart`'s `BgmSetVolumeDirect`).
    fn word_play(&mut self, v: &VoiceCmd, data: Option<KeyedSync<voice::Line>>) {
        if self.input.is_some() {
            return;
        }
        let Some(w) = data.and_then(|d| Word::open(d, v.size)) else { return };
        self.spu.input_vol = ((v.vol >> 16) as u16, v.vol as u16);
        self.input = Some(Input::Voice(w));
    }

    /// `sewordCmd(0x120, 0)` (SEWORDS `bgmFunc`): `BgmStop`, `BgmClose`,
    /// `BgmQuit`, `BgmSetVolumeDirect(0, 0)` - whatever channel 0 streams.
    fn channel_stop(&mut self) {
        self.input = None;
        self.spu.input_vol = (0, 0);
    }

    /// Whether channel 0 is streaming a voice line.
    pub fn voice_playing(&self) -> bool {
        matches!(&self.input, Some(Input::Voice(w)) if !w.stopped())
    }

    /// `ccSndChangeData`'s load (`ccSQDataLoadCD`, SNDBASE 0x1e44, then the
    /// 0x9051-0x9053 port loads and `ccSetSq` for each sequence): every
    /// port silenced, the bank's samples streamed into sound RAM, ports 1-3
    /// given the bank (priority 0x10, 32 voices), sequence i loaded into
    /// sequencer i and located to its start.
    fn load_music(&mut self, snd: &SndData, row: &sound::SqLoad) {
        let Ok(bank) = KeyedSync::made_by(BankKey::Row(*row), |k| snd.bank(k)) else { return };
        for port in 0..4 {
            self.synth.reset_all_controllers(port);
            self.synth.all_note_off(port, &mut self.spu);
            self.synth.all_sound_off(port, &mut self.spu);
            self.synth.set_volume(port, 0);
        }
        // sqAllStop (SNDBASE 0x2db4).
        for (s, f) in self.seq.iter_mut().zip(&mut self.play_flag) {
            s.stop();
            *f = false;
        }
        let at = MUSIC_SPU_BASE + self.tables.commse[2];
        self.spu.ram.load(at, bank.clone());
        self.music = Some(bank);
    }

    /// `ccSndCmd(0x9051 + i)`, `(0xa1 + i, 0x2010)`, `(0x40 + i)`: port
    /// `i + 1` gets the bank (priority 0x10, 32 voices), sequencer `i` the
    /// sequence (`ccSetSq`).
    fn set_seq(&mut self, i: usize) {
        let Some(bank) = self.music.clone() else { return };
        let at = MUSIC_SPU_BASE + self.tables.commse[2];
        self.synth.load(i + 1, bank.clone(), at);
        self.synth.set_attr(i + 1, 0x2010);
        if let Some(sq) = bank.sequence(i) {
            self.seq[i].load(sq, i);
        }
    }

    /// One SNDBASE tick (ATick, 0x3860): the EE's messages into port 0; a
    /// sequence of sequencer 0 or 1 that stopped by itself rewound
    /// (`resetSqData`); `sceMidi_ATick`, its stream buffer `p` feeding port
    /// `p + 1`; then `sceHSyn_ATick`.
    fn tick(&mut self) {
        if !self.port0.is_empty() {
            let m = std::mem::take(&mut self.port0);
            self.synth.input(0, &m);
        }
        for (f, s) in self.in_play.iter_mut().zip(&self.seq) {
            *f = s.playing();
        }
        for i in 0..2 {
            if self.play_flag[i] && !self.seq[i].playing() {
                self.seq[i].reset();
                self.play_flag[i] = false;
            }
        }
        for s in &mut self.seq {
            for (p, m) in s.tick() {
                self.synth.input(p + 1, &m);
            }
        }
        self.synth.tick(&mut self.spu);
        self.ticks += 1;
    }

    /// Fill `out` with interleaved 48 kHz stereo.
    pub fn render(&mut self, out: &mut [i16]) {
        for frame in out.as_chunks_mut::<2>().0 {
            if self.clock.sample() {
                self.tick();
            }
            let input = self.input_sample();
            let (l, r) = self.spu.sample(input);
            frame[0] = l;
            frame[1] = r;
        }
    }

    /// Channel 0's next sample. A stream that has ended closes the channel
    /// and sets the input volume to 0, as `loopEnd` does.
    fn input_sample(&mut self) -> (i16, i16) {
        let v = match &mut self.input {
            None => return (0, 0),
            Some(Input::Bgm(s)) if s.pos + 1 < s.pcm.get().len() => {
                let pcm = s.pcm.get();
                let v = (pcm[s.pos], pcm[s.pos + 1]);
                s.pos += 2;
                if s.pos + 1 >= pcm.len() && s.looped {
                    s.pos = 0;
                }
                Some(v)
            }
            Some(Input::Bgm(_)) => None,
            Some(Input::Voice(w)) => w.next_sample(),
        };
        v.unwrap_or_else(|| {
            self.channel_stop();
            (0, 0)
        })
    }
}

/// What the output plays: the game's engine and, over it, the port's own
/// sounds. While one of the port's own screens holds the game (the quit
/// prompt, [`Audio::hold`]), the engine is not rendered at all: its ticks,
/// voices, reverb and input stand on the sample they reached, and go on
/// from it when let go, as if never held.
pub struct Mixer {
    engine: Engine,
    /// How many of the port's screens hold the game now.
    holds: u32,
    /// The port's own sounds, made at the first hold and kept.
    aside: Option<Aside>,
    se_bank: KeyedSync<Bank>,
    /// The game's speed against the clock (the port's fast-forward).
    pace: Pace,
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

impl Mixer {
    fn new(se_bank: KeyedSync<Bank>, tables: &'static Tables) -> Mixer {
        Mixer {
            engine: Engine::new(se_bank.clone(), tables),
            holds: 0,
            aside: None,
            se_bank,
            pace: Pace::Normal,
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

    /// One more screen holding the game. The port's own sounds take the
    /// player's SE and main volumes and output mode as the game has them.
    fn hold(&mut self) {
        let d = &self.engine.driver;
        let (se, master) = (d.se_vol.clamp(0, 256) as u16, driver::master_volume(d.main_vol));
        let mono = self.engine.synth.mono;
        let aside = self.aside.get_or_insert_with(|| Aside::new(self.se_bank.clone()));
        aside.synth.set_volume(0, se);
        aside.synth.mono = mono;
        aside.spu.master = (master, master);
        self.holds += 1;
    }

    fn release(&mut self) {
        self.holds = self.holds.saturating_sub(1);
    }

    /// Whether the game's sound is held now.
    pub fn held(&self) -> bool {
        self.holds > 0
    }
}

/// The port's own sounds (the quit prompt's cursor and OK): the common SE
/// bank on a synthesizer and an SPU2 of their own, ticked on their own
/// clock, so they never take a voice, a tick or a sample of the game's.
/// Dry: the game's hall reverb is the game's.
struct Aside {
    spu: Spu,
    synth: Synth,
    port0: Vec<u8>,
    clock: Ticker,
}

impl Aside {
    fn new(se_bank: KeyedSync<Bank>) -> Aside {
        let (mut spu, synth) = se_port(se_bank);
        spu.reverb_on = false;
        Aside { spu, synth, port0: Vec::new(), clock: Ticker::default() }
    }

    /// Whether anything is still to be heard or delivered.
    fn sounding(&self) -> bool {
        !self.port0.is_empty() || self.synth.busy_voices() > 0 || self.spu.active_voices() > 0
    }

    /// Its sound added over `out`, saturating.
    fn mix(&mut self, out: &mut [i16]) {
        for frame in out.as_chunks_mut::<2>().0 {
            if self.clock.sample() {
                self.synth.input(0, &self.port0);
                self.port0.clear();
                self.synth.tick(&mut self.spu);
            }
            let (l, r) = self.spu.sample((0, 0));
            frame[0] = frame[0].saturating_add(l);
            frame[1] = frame[1].saturating_add(r);
        }
    }
}

/// A lock taken, a poisoned one as it is: a callback that panicked left
/// the engine whole between samples.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The locked mixer seen as the game's engine.
struct Locked<'a>(MutexGuard<'a, Mixer>);

impl Deref for Locked<'_> {
    type Target = Engine;
    fn deref(&self) -> &Engine {
        &self.0.engine
    }
}

impl DerefMut for Locked<'_> {
    fn deref_mut(&mut self) -> &mut Engine {
        &mut self.0.engine
    }
}

/// One of the port's own screens over the game ([`Audio::hold`]): while it
/// is kept the game's sound stands still and the output is silent but for
/// the screen's own sounds ([`Hold::se_on`]); dropped, the game's sound
/// goes on from the very sample it stopped at.
#[must_use = "the game's sound goes on as soon as the hold is dropped"]
#[derive(Clone)]
pub struct Hold {
    mixer: Arc<Mutex<Mixer>>,
    tables: &'static Tables,
}

impl Hold {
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

impl Drop for Hold {
    fn drop(&mut self) {
        lock(&self.mixer).release();
    }
}

/// The riding Grunty's calls on the music (`pgrider.cpp`): `ccPgBgmInit`
/// as the flute's call starts, `ccPgBgmEnd(n)` as the ride ends (0 back to
/// the field's music, 1 into a dungeon or out of the field), and
/// `pgRideFlag`, which keeps `bgmChange` from switching to the battle
/// music while riding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PgBgm {
    Init,
    End(i32),
    Riding(bool),
    /// From Mutation on, `ccPgBgmInit()` in a town (the Flag Race): the
    /// sequences out over 8 frames and the breeder's tune held off
    /// (`ccSnd +0x13a`).
    InitTown,
    /// The race's end: `ccSnd +0x13a` 0, then sequence 1 started silent
    /// and brought in to 256 over 30 frames (main 0x0017c1e0(1, 256, 30)).
    RaceEnd,
}

/// The sound system as the runtime uses it.
pub struct Audio {
    mixer: Arc<Mutex<Mixer>>,
    snd: SndData,
    tables: &'static Tables,
    iso: Option<PathBuf>,
    output: Option<output::Output>,
    /// Why there is no output, when there is none.
    pub silent_reason: Option<String>,
    /// The loop ids characters keep from `ccSeOn3DLoop`, by the keeper's
    /// character (Magus's grow, `ccBoss03` +0x5271c); absent is -1
    /// ([`Audio::kept_loop_on`]). The id is the driver's free slot.
    kept_loops: Mutex<BTreeMap<usize, i32>>,
}

impl Audio {
    /// From the banks alone, rendering only on request.
    pub fn from_snddata(snd: SndData) -> Result<Audio> {
        let tables = snd.tables();
        let se = KeyedSync::made_by(BankKey::Common, |k| snd.bank(k))?;
        let mut mixer = Mixer::new(se, tables);
        mixer.engine.driver.set_voice(piney_data::tables::voice::of(snd.volume()));
        mixer.engine.driver.volume = snd.volume();
        Ok(Audio {
            mixer: Arc::new(Mutex::new(mixer)),
            snd,
            tables,
            iso: None,
            output: None,
            silent_reason: None,
            kept_loops: Mutex::default(),
        })
    }

    /// Headless: reads `DATA/SNDDATA.BIN` from the disc image and renders
    /// only through [`Audio::render`].
    pub fn headless(iso_path: impl AsRef<Path>) -> Result<Audio> {
        let path = iso_path.as_ref().to_path_buf();
        let snd = SndData::read(&mut Iso::open(&path)?)?;
        let mut a = Audio::from_snddata(snd)?;
        a.iso = Some(path);
        a.silent_reason = Some("headless".into());
        Ok(a)
    }

    /// Plays through the default output device; with none (or one that
    /// will not open) it stays silent without failing.
    pub fn open(iso_path: impl AsRef<Path>) -> Result<Audio> {
        let mut a = Audio::headless(iso_path)?;
        match output::Output::open(a.mixer.clone()) {
            Ok(o) => {
                a.output = Some(o);
                a.silent_reason = None;
            }
            Err(e) => a.silent_reason = Some(e.to_string()),
        }
        Ok(a)
    }

    pub fn is_silent(&self) -> bool {
        self.output.is_none()
    }

    /// The output device's (rate, channels), when there is one.
    pub fn output_format(&self) -> Option<(u32, u16)> {
        self.output.as_ref().map(|o| (o.rate, o.channels))
    }

    fn engine(&self) -> Locked<'_> {
        Locked(lock(&self.mixer))
    }

    /// The game's sound held still for one of the port's own screens (the
    /// quit prompt) until the [`Hold`] is dropped; its own sounds go
    /// through [`Hold::se_on`].
    pub fn hold(&self) -> Hold {
        lock(&self.mixer).hold();
        Hold { mixer: self.mixer.clone(), tables: self.tables }
    }

    /// Whether the game's sound is held now ([`Audio::hold`]).
    pub fn held(&self) -> bool {
        lock(&self.mixer).held()
    }

    /// The game's speed against the clock from now on ([`Pace`]).
    pub fn set_pace(&self, pace: Pace) {
        lock(&self.mixer).pace = pace;
    }

    fn run(&self, f: impl FnOnce(&mut Driver, &Tables, &mut Vec<Command>)) {
        let mut out = Vec::new();
        let mut e = self.engine();
        f(&mut e.driver, self.tables, &mut out);
        let mut voices = Vec::new();
        if out.iter().any(|c| matches!(c, Command::Voice(_))) {
            // Read the lines without holding the engine from the output.
            drop(e);
            for c in &out {
                if let Command::Voice(v) = c {
                    voices.push(self.read_voice(v));
                }
            }
            e = self.engine();
        }
        e.apply(&self.snd, out, voices);
    }

    /// What SEWORDS reads of a line: its file from `ofs` on, as far as the
    /// stream can go; `None` when the file is not on the disc.
    fn read_voice(&self, v: &VoiceCmd) -> Option<KeyedSync<voice::Line>> {
        let path = self.iso.as_ref()?;
        let key =
            voice::LineKey { path: v.file.to_string(), ofs: u64::try_from(v.ofs).ok()?, len: seword::read_len(v.size) };
        let read =
            |k: &voice::LineKey| voice::read_voice(&mut Iso::open(path)?, &k.path, k.ofs, k.len).map(voice::Line);
        KeyedSync::made_by(key, read).ok()
    }

    /// `ccSeOn(n)`: sound effect `n` of `seData`.
    pub fn se_on(&self, n: usize) {
        if let Some(se) = self.tables.se.get(n) {
            let mut e = self.engine();
            let m = e.driver.se_on(se);
            e.port0.extend(m);
        }
    }

    /// `ccSeOnNote(n, note)`: sound effect `n` at another note.
    pub fn se_on_note(&self, n: usize, note: i8) {
        if let Some(se) = self.tables.se.get(n) {
            let mut e = self.engine();
            let m = e.driver.se_note(se, note);
            e.port0.extend(m);
        }
    }

    /// `ccSeOn3D(n, pos)`, or `ccSeOn3DNote(n, pos, note)` with a `note`:
    /// sound effect `n` at `pos` in the world, heard from the active camera
    /// `cam` (`None` when the game has none: full velocity, centred) -
    /// quieter with distance, silent beyond the row's reach, panned by its
    /// direction from the view.
    pub fn se_on_3d(&self, n: usize, cam: Option<&Listener>, pos: &se3d::V4, note: Option<i8>) {
        if let Some(se) = self.tables.se.get(n) {
            let mut e = self.engine();
            let m = e.driver.se_3d(se, cam, pos, note);
            e.port0.extend(m);
        }
    }

    /// An animation note's sound ([`se3d::spc_note`], [`se3d::enemy_note`],
    /// [`se3d::pc_note`], [`se3d::inu_note`]) at the character's `pos`.
    pub fn note_se(&self, s: NoteSe, cam: Option<&Listener>, pos: &se3d::V4) {
        self.se_on_3d(s.code, cam, pos, s.note);
    }

    /// `ccSeOn3DLoop(n, pos)`: a looping sound effect at `pos`; its id for
    /// [`Audio::se_off_loop`], or -1 when out of reach or with the eight
    /// slots taken.
    pub fn se_on_3d_loop(&self, n: usize, cam: Option<&Listener>, pos: &se3d::V4) -> i32 {
        let Some(se) = self.tables.se.get(n) else { return -1 };
        let mut e = self.engine();
        let (id, m) = e.driver.se_3d_loop(se, cam, pos);
        e.port0.extend(m);
        id
    }

    /// `ccSeOffLoop(n, id)`: end loop `id` of sound effect `n`.
    pub fn se_off_loop(&self, n: usize, id: i32) {
        if let Some(se) = self.tables.se.get(n) {
            let mut e = self.engine();
            let m = e.driver.se_off_loop(se, id);
            e.port0.extend(m);
        }
    }

    /// `id = ccSeOn3DLoop(n, pos)` for character `keeper`, the id kept as
    /// its work keeps it (Magus's grow, SE 230, `ccBoss03` +0x5271c).
    pub fn kept_loop_on(&self, keeper: usize, n: usize, cam: Option<&Listener>, pos: &se3d::V4) {
        let id = self.se_on_3d_loop(n, cam, pos);
        lock(&self.kept_loops).insert(keeper, id);
    }

    /// `if (id != -1) ccSeOffLoop(n, id)` on `keeper`'s kept id, and with
    /// `forget` the id -1 after (the grow's end; the drain's 13 keeps it).
    pub fn kept_loop_off(&self, keeper: usize, n: usize, forget: bool) {
        let id = lock(&self.kept_loops).get(&keeper).copied().unwrap_or(-1);
        if id != -1 {
            self.se_off_loop(n, id);
        }
        if forget {
            lock(&self.kept_loops).remove(&keeper);
        }
    }

    /// `ccSoundMain`'s scene sounds for this frame ([`scene::scene_sound`]):
    /// Mac Anu's canals, area 15's church music, the breeder's tune.
    pub fn scene_sound(&self, s: &scene::SceneInput) {
        self.run(|d, t, out| scene::scene_sound(d, t, s, out));
    }

    /// `tobjSeLoopStart`: TOBJ's hum ([`se3d::TOBJ_SE`]) started silent in
    /// a loop slot, unless it plays.
    pub fn tobj_se_loop_start(&self) {
        if let Some(se) = self.tables.se.get(se3d::TOBJ_SE) {
            let mut e = self.engine();
            let m = e.driver.tobj_se_loop_start(se);
            e.port0.extend(m);
        }
    }

    /// `tobjSeLoop(pos, rate)`: the hum's pan and volume for TOBJ at `pos`
    /// with transparency `rate`, heard from `cam`.
    pub fn tobj_se_loop(&self, cam: &Listener, pos: &se3d::V4, rate: se3d::F) {
        if let Some(se) = self.tables.se.get(se3d::TOBJ_SE) {
            let mut e = self.engine();
            let m = e.driver.tobj_se_loop(se, cam, pos, rate);
            e.port0.extend(m);
        }
    }

    /// The jukebox: play `Wave[no]`, fading out what plays over the next
    /// 10 frames first (so [`Audio::frame`] must be running).
    pub fn bgm(&self, no: usize) {
        if let Some(w) = self.tables.wave.get(no).copied() {
            self.run(|d, t, out| d.change(t, w, out));
        }
    }

    /// The desktop starting with `saveData.dtBgm = no`: load and play at
    /// once, as `ccSetupDesktop` does.
    pub fn desktop_bgm(&self, no: usize) {
        if let Some(w) = self.tables.wave.get(no).copied() {
            self.run(|d, t, out| d.desktop(t, w, out));
        }
    }

    pub fn bgm_stop(&self) {
        self.run(|d, _, out| d.stop(out));
    }

    /// `ccSoundFadeOut()`: the music faded out over 8 frames and stopped.
    pub fn sound_fade_out(&self) {
        self.engine().driver.sound_fade_out();
    }

    /// `saveData.mainVol`, `seVol`, `bgmVol`, each 0..256.
    pub fn set_volumes(&self, main: i32, se: i32, bgm: i32) {
        self.run(|d, _, out| d.set_volumes(main, se, bgm, out));
    }

    /// `ccSetOutputMode(m)`: 0 mono, 1 stereo, on the next frame.
    pub fn set_output_mode(&self, m: i32) {
        self.run(|d, _, _| d.set_output_mode(m));
    }

    /// `ccSetMainVol(v)`: the master volume alone, 0..256, on the next frame.
    pub fn set_main_volume(&self, v: i32) {
        self.engine().driver.set_main_volume(v);
    }

    /// `ccSndSQLoad(n)`: load a mode's bank (the title's is
    /// [`SqContext::Title`], an area's what [`driver::setup_context`] says):
    /// all sound off, the bank, its sequences, the port volumes. Nothing
    /// plays until [`Audio::sq_play`] or [`Audio::bgm_ctrl`].
    pub fn sq_load(&self, ctx: SqContext) {
        self.run(|d, t, out| d.sq_load(t, ctx, out));
    }

    /// `ccSqPlay(n)`: sequence `n` of the loaded bank from its start, unless
    /// it is playing (0 is the title's music).
    pub fn sq_play(&self, n: i32) {
        if let Ok(n) = usize::try_from(n) {
            self.run(|d, _, out| d.sq_play(n, out));
        }
    }

    /// `ccSqStop(n)`.
    pub fn sq_stop(&self, n: i32) {
        if let Ok(n) = usize::try_from(n) {
            self.run(|d, _, out| d.sq_stop(n, out));
        }
    }

    /// `ccSqFade(n, volume, time, mode)`: sequence `n`'s port from where it
    /// is to `volume` 256ths of its table volume over `time` frames of
    /// [`Audio::frame`]; `mode` bit 1 stops the sequence at the end. On the
    /// title (`ccSceneFade`) the port is written every frame; once a mode
    /// has started the game (`ccFade`), every other frame.
    pub fn sq_fade(&self, n: i32, volume: u16, time: i32, mode: u8) {
        if let Ok(n) = usize::try_from(n) {
            self.engine().driver.sq_fade(n, volume, time, mode);
        }
    }

    /// `ccPortVolSet(port, vol)`: the SE port (0) takes the SE volume, the
    /// music ports `vol` scaled by the BGM volume.
    /// The synthesizer has ports 0-3; the game would write past them, the
    /// port ignores it.
    pub fn port_volume(&self, port: usize, vol: u16) {
        if port < 4 {
            self.run(|d, _, out| d.port_vol_set(port, vol, out));
        }
    }

    /// `ccAllSoundOff()`, which each mode's set-up calls first: fades 0 and
    /// 1 stopped, all sound off and the voice stopped on the next frame.
    pub fn all_sound_off(&self) {
        self.engine().driver.all_sound_off();
    }

    /// `ccSound::gameInterrupt()` from `ccGame::ChangeRequest`: until the
    /// next mode starts the game (the desktop does, through
    /// [`Audio::desktop_bgm`]), fades run as the title's do.
    pub fn game_interrupt(&self) {
        self.engine().driver.game_interrupt();
    }

    /// `ccSndGameOver()`: the music faded out over 20 frames.
    pub fn game_over(&self) {
        self.engine().driver.game_over();
    }

    /// `ccSndBgmCtrl()`: start the loaded bank's music as the game does once
    /// a mode's fade in has ended (see [`driver::bgm_plan`]).
    pub fn bgm_ctrl(&self, world: driver::BgmWorld) -> driver::BgmPlan {
        let mut plan = None;
        self.run(|d, _, out| plan = Some(d.bgm_ctrl(&world, out)));
        plan.expect("bgm_ctrl ran")
    }

    /// The event instruction `sound 10`: the next [`Audio::bgm_ctrl`] of the
    /// desktop, a field, a dungeon or an event bank starts nothing.
    pub fn hold_bgm(&self) {
        self.engine().driver.hold_bgm();
    }

    /// `ccSnd.gameStart = 1`, which `ccSetupGameCtrl` (0x001694ec, before
    /// its fade in), `ccSetupDesktop` and `ccSetupToppage` set: fades run as
    /// `ccFade` does, and `bgmChange` runs.
    pub fn game_start(&self) {
        self.engine().driver.game_start = true;
    }

    /// `game.inBattle` and `pgRideFlag == 1`, which the sound task's
    /// `bgmChange` reads every frame: a battle starting switches a field's
    /// or dungeon's music to its battle arrangement, its end switches back.
    pub fn set_battle(&self, in_battle: bool, riding: bool) {
        let mut e = self.engine();
        e.driver.in_battle = in_battle;
        e.driver.riding = riding;
    }

    /// `game.inBattle` alone ([`Audio::set_battle`]'s first half).
    pub fn set_in_battle(&self, in_battle: bool) {
        self.engine().driver.in_battle = in_battle;
    }

    /// `ccSndGateHack(n)`: the gate hack's menu silencing the music (0),
    /// bringing it back when cancelled (1), done (2)
    /// ([`driver::Driver::gate_hack`]).
    pub fn gate_hack(&self, n: i32) {
        self.engine().driver.gate_hack(n);
    }

    /// The riding Grunty's music ([`PgBgm`]).
    pub fn pg_bgm(&self, p: PgBgm) {
        match p {
            PgBgm::Init => self.engine().driver.pg_bgm_init(),
            PgBgm::End(n) => {
                // bgmWavCmd 0x120: channel 0's BGM.BIN track stopped.
                self.bgm_stream_stop();
                self.run(|d, _, out| d.pg_bgm_end(n, out));
            }
            PgBgm::Riding(on) => self.engine().driver.riding = on,
            PgBgm::InitTown => self.engine().driver.pg_bgm_init_town(),
            PgBgm::RaceEnd => self.run(|d, _, out| d.race_end(out)),
        }
    }

    /// Once per game frame: fades, option changes, a pending jukebox change.
    pub fn frame(&self) {
        self.run(|d, t, out| d.frame(t, out));
    }

    /// `saveData.voice` (+0x842c; true for English, `VOICE_E/`),
    /// `saveData.parodyFlag` (+0x842b) and `talkNum` by `charTbl` row
    /// (`ccSaveData` +0x220c, the extension's for 18-20), which
    /// [`Audio::voice`] reads.
    pub fn set_voice_options(&self, english: bool, parody: bool, talk_num: [i8; 21]) {
        let mut e = self.engine();
        e.driver.voice_english = english;
        e.driver.parody = parody;
        e.driver.talk_num = talk_num;
    }

    /// A message window opening: `ccEvVoiceRequest(event, msg)`. The line
    /// is sent on the next [`Audio::frame`] and plays unless channel 0 is
    /// still streaming (the previous line, if nothing stopped it). True
    /// when the event's table has a line for the message.
    pub fn voice(&self, event: i32, msg: i32) -> bool {
        let mut e = self.engine();
        if event == piney_data::sound::voice::FOOD_GROUP {
            // ccVoicePgFood's own request.
            return e.driver.food_voice_request(msg);
        }
        e.driver.voice_request(event, msg)
    }

    /// `ccEvVoiceStop()`: on the next [`Audio::frame`], stop channel 0 -
    /// the voice, or a `BGM.BIN` track.
    pub fn voice_stop(&self) {
        self.engine().driver.voice_stop();
    }

    /// `ccWordsPlay(sid, ch)`: a skill's name queued for the sound task
    /// ([`driver::Driver::words_play`]); -1 when refused.
    pub fn words_play(&self, event_running: bool, char_type: u32, char_id: i16, sid: i32, type_bit: bool) -> i32 {
        self.engine().driver.words_play(event_running, char_type, char_id, sid, type_bit)
    }

    /// `game.area` as the sound task reads it: the skill words play only in
    /// a field (1) or a dungeon (2).
    pub fn set_game_area(&self, area: i32) {
        let mut e = self.engine();
        e.driver.game_area = area;
        e.driver.in_world = true;
    }

    /// Whether a voice line is streaming now.
    pub fn voice_playing(&self) -> bool {
        self.engine().voice_playing()
    }

    /// `wavPlay` (0x0017e6e0): a `VOICE/BGM.BIN` track (0 the loop played
    /// in the Grunty race, 1 the staff roll) into the sound-data input, at
    /// `0x7fff * bgmVol >> 8`.
    pub fn bgm_stream(&self, track: usize) -> Result<()> {
        let looped = self.tables.bgm.get(track).is_some_and(|t| t.loops());
        let path = self.iso.as_ref().ok_or_else(|| Error::NotFound("the disc image".into()))?;
        let read = |&t: &usize| sound::read_bgm_track(&mut Iso::open(path)?, self.tables, t).map(BgmPcm);
        let pcm = Samples::Track(KeyedSync::made_by(track, read)?);
        let mut e = self.engine();
        let vol = ((0x7fff * e.driver.bgm_vol) >> 8) as u16;
        e.spu.input_vol = (vol, vol);
        // SEWORDS's bgmPlay would refuse while a line streams; nothing that
        // plays BGM.BIN is ported yet, so the track takes the channel.
        e.input = Some(Input::Bgm(Stream { pcm, pos: 0, looped }));
        Ok(())
    }

    /// Whether a `BGM.BIN` track holds channel 0 now.
    pub fn bgm_streaming(&self) -> bool {
        matches!(self.engine().input, Some(Input::Bgm(_)))
    }

    pub fn bgm_stream_stop(&self) {
        let mut e = self.engine();
        if matches!(e.input, Some(Input::Bgm(_))) {
            e.input = None;
        }
    }

    /// `audioDecStart` (demo.prg 0x0040d3e0): a PSS movie's sound
    /// (interleaved 48 kHz stereo) into the sound-data input at 0x7fff on
    /// both sides, not scaled by the BGM volume.
    pub fn movie_stream(&self, pcm: Pcm) {
        let mut e = self.engine();
        e.spu.input_vol = (0x7fff, 0x7fff);
        e.input = Some(Input::Bgm(Stream { pcm: Samples::Queued(pcm), pos: 0, looped: false }));
    }

    /// A STREAM cutscene's samples (`CcspcmSetData`, interleaved 48 kHz
    /// stereo), queued after what channel 0 already streams, at
    /// `CcspcmStartPlay`'s 0x7fff. A queue that ran dry has closed the
    /// channel; the next samples open it again.
    pub fn stream_pcm(&self, pcm: Pcm) {
        let mut e = self.engine();
        e.spu.input_vol = (0x7fff, 0x7fff);
        match &mut e.input {
            Some(Input::Bgm(Stream { pcm: Samples::Queued(q), looped: false, .. })) => q.append(pcm),
            _ => e.input = Some(Input::Bgm(Stream { pcm: Samples::Queued(pcm), pos: 0, looped: false })),
        }
    }

    /// `audioDecReset` (demo.prg 0x0040d460): the input's volume back to 0
    /// and the movie's sound gone.
    pub fn movie_stream_stop(&self) {
        let mut e = self.engine();
        e.spu.input_vol = (0, 0);
        if matches!(e.input, Some(Input::Bgm(_))) {
            e.input = None;
        }
    }

    /// Headless rendering: interleaved 48 kHz stereo, as the output plays
    /// it ([`Mixer::render`]).
    pub fn render(&self, out: &mut [i16]) {
        lock(&self.mixer).render(out);
    }

    /// The engine, for inspection.
    pub fn with_engine<R>(&self, f: impl FnOnce(&mut Engine) -> R) -> R {
        f(&mut self.engine())
    }

    pub fn tables(&self) -> &'static Tables {
        self.tables
    }

    pub fn snddata(&self) -> &SndData {
        &self.snd
    }

    /// The game's sound as a save state holds it: the engine at the sample
    /// it has reached, and the characters' kept loops. The port's own (a hold,
    /// its screens' sounds, the pace) stay the output's.
    pub fn snapshot(&self) -> AudioState {
        AudioState { engine: lock(&self.mixer).engine.clone(), kept_loops: lock(&self.kept_loops).clone() }
    }

    /// Whether `state` is the sound of this disc's volume.
    pub fn same_volume(&self, state: &AudioState) -> bool {
        state.engine.driver.volume == self.snd.volume()
    }

    /// The game's sound put back as `state` holds it: from the next sample
    /// on it is heard as it would have been from the snapshot. Refused for
    /// another volume's sound.
    pub fn restore(&self, state: AudioState) -> std::result::Result<(), OtherVolume> {
        if !self.same_volume(&state) {
            return Err(OtherVolume { state: state.engine.driver.volume, disc: self.snd.volume() });
        }
        *lock(&self.kept_loops) = state.kept_loops;
        lock(&self.mixer).engine = state.engine;
        Ok(())
    }
}

/// A state's sound refused: it is another volume's than the disc's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OtherVolume {
    pub state: piney_data::volume::Volume,
    pub disc: piney_data::volume::Volume,
}

impl std::fmt::Display for OtherVolume {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the sound of {}, not {}", self.state.title(), self.disc.title())
    }
}

impl std::error::Error for OtherVolume {}

/// The game's sound in a save state ([`Audio::snapshot`]).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct AudioState {
    engine: Engine,
    kept_loops: BTreeMap<usize, i32>,
}

impl AudioState {
    /// The engine as the state holds it, for inspection.
    pub fn engine_mut(&mut self) -> &mut Engine {
        &mut self.engine
    }

    /// The samples a movie or a cutscene queued for the sound-data input,
    /// and the place reached in them; None when it streams none.
    pub fn queued(&self) -> Option<(&Pcm, usize)> {
        match &self.engine.input {
            Some(Input::Bgm(Stream { pcm: Samples::Queued(q), pos, .. })) => Some((q, *pos)),
            _ => None,
        }
    }

    /// The place reached in what the sound-data input streams, for a check
    /// to move.
    pub fn stream_pos_mut(&mut self) -> Option<&mut usize> {
        match &mut self.engine.input {
            Some(Input::Bgm(Stream { pos, .. })) => Some(pos),
            _ => None,
        }
    }
}
