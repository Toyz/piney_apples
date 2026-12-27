//! Everything behind the output, advanced sample by sample ([`Engine`]):
//! SNDBASE.IRX's commands and tick over the sequencers and the synthesizer,
//! SEWORDS.IRX's channel, and the backend that plays what they write.

use std::sync::Arc;

use piney_data::keyed::KeyedSync;
use piney_data::pcm::Pcm;
use piney_data::sound::{self, Bank, BankKey, BgmPcm, SndData, Tables, voice};
use piney_data::volume::Volume;

use crate::AudioBackend;
use crate::brought::{Brought, Order, Stage};
use crate::driver::{Command, Driver, VOICE_VOL, VoiceCmd};
use crate::hsyn::Synth;
use crate::midi::Sequencer;
use crate::own::{Own, Recordings, track_sum};
use crate::seword::Word;
use crate::share::Share;
use crate::{MUSIC_SPU_BASE, RATE, SE_SPU_ADDR, TICK_US};

/// Samples playing into the sound-data input.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Stream {
    pub(crate) pcm: Samples,
    pub(crate) pos: usize,
    pub(crate) looped: bool,
}

/// A stream's samples: a `BGM.BIN` track's, or a movie's or a cutscene's
/// the game queued; each built again from the disc on a save state's load.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) enum Samples {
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
pub(crate) enum Input {
    Bgm(Stream),
    Voice(Word),
}

/// Everything behind the output: the backend, the synthesizer's four ports,
/// the three sequencers and the EE driver, advanced sample by sample.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Engine<B> {
    /// The backend; first, as a save state holds it.
    pub spu: B,
    pub synth: Synth,
    pub seq: [Sequencer; 3],
    pub driver: Driver,
    #[serde(with = "piney_data::keyed::fixed")]
    tables: &'static Tables,
    /// Port 0's messages from the EE, delivered at the next tick.
    pub(crate) port0: Vec<u8>,
    /// SNDBASE's `sqPlayFlag[]`: set by play, cleared by stop.
    play_flag: [bool; 3],
    /// SNDBASE's `gIsInPlay_port0..2`: each sequencer playing, as ATick
    /// saw it at the start of the last tick.
    in_play: [bool; 3],
    /// SNDBASE's `playtype` (`ccSndCmd3(0x300, t)`).
    play_type: i32,
    music: Option<KeyedSync<Bank>>,
    pub(crate) input: Option<Input>,
    /// The player's own sounds in place of the game's; no save state's.
    #[serde(skip)]
    pub(crate) own: Own,
    /// Not the game's: the sounds of the mods' that stand for none of its.
    brought: Brought,
    /// How much of the voice lines and of the ambience the player wants;
    /// no save state's.
    #[serde(skip)]
    pub(crate) shares: Shares,
    /// Each sequencer's sequence is ambience ([`SndData::is_ambience`]).
    ambient: [bool; 3],
    clock: Ticker,
    pub ticks: u64,
}

/// A Root Town's [`crate::driver::SqContext::number`].
const TOWN: i32 = 2;

/// Not the game's, which has no volume for either.
#[derive(Clone, Copy, Default)]
pub(crate) struct Shares {
    pub(crate) voices: Share,
    pub(crate) ambience: Share,
}

impl Shares {
    /// Of a sequence, which is ambience or music.
    fn sequence(&self, ambient: bool) -> Share {
        if ambient { self.ambience } else { Share::ALL }
    }
}

/// SNDBASE's tick against the 48 kHz output: time towards the next tick,
/// in 1/48,000 us.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Ticker(u64);

impl Ticker {
    /// One output sample on; whether a tick falls due before it.
    pub(crate) fn sample(&mut self) -> bool {
        const PERIOD: u64 = TICK_US * RATE as u64;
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
pub(crate) fn se_port<B: AudioBackend>(se_bank: KeyedSync<Bank>) -> (B, Synth) {
    let mut spu = B::default();
    spu.load(SE_SPU_ADDR, se_bank.clone());
    let mut synth = Synth::new();
    synth.load(0, se_bank, SE_SPU_ADDR);
    synth.set_attr(0, 0x1040);
    synth.set_volume(0, 256);
    (spu, synth)
}

impl<B: AudioBackend> Engine<B> {
    pub(crate) fn new(se_bank: KeyedSync<Bank>, tables: &'static Tables, volume: Volume) -> Engine<B> {
        let (spu, synth) = se_port(se_bank);
        Engine {
            spu,
            synth,
            seq: [Sequencer::new(), Sequencer::new(), Sequencer::new()],
            driver: Driver::new(volume),
            tables,
            port0: Vec::new(),
            play_flag: [false; 3],
            in_play: [false; 3],
            play_type: 0,
            music: None,
            input: None,
            own: Own::default(),
            brought: Brought::default(),
            shares: Shares::default(),
            ambient: [false; 3],
            clock: Ticker::default(),
            ticks: 0,
        }
    }

    /// The driver's commands, in order; `voices` holds the file bytes read
    /// for each [`Command::Voice`] (see [`seword::read_len`]), `None` where
    /// the file is not on the disc.
    pub(crate) fn apply(&mut self, snd: &SndData, cmds: Vec<Command>, voices: Vec<Option<KeyedSync<voice::Line>>>) {
        let mut voices = voices.into_iter();
        for c in cmds {
            match c {
                Command::Voice(v) => self.word_play(&v, voices.next().flatten()),
                Command::VoiceStop => self.channel_stop(),
                Command::Msg(m) => self.port0.extend(m),
                Command::PortVolume(p, v) => self.synth.set_volume(p, v),
                Command::Master(v) => self.spu.set_master(v),
                Command::Load(row) => self.load_music(snd, &row),
                // SNDBASE's allSoundOff (command 0x140, 0x2e5c): each port's
                // notes and voices off and its volume 0, then sqAllStop -
                // the music stops, not only the voices sounding now.
                Command::OutputMode(m) => self.synth.mono = m == 0,
                Command::Reverb(on) => self.spu.set_reverb(on),
                Command::AllSoundOff => {
                    for port in 0..4 {
                        self.synth.all_note_off(port, &mut self.spu);
                        self.synth.all_sound_off(port, &mut self.spu);
                        self.synth.set_volume(port, 0);
                    }
                    self.stop_all();
                    self.brought.all_off();
                }
                Command::Seq(i) => self.set_seq(snd, i),
                Command::Play(n) => {
                    self.seq[n].play();
                    self.play_flag[n] = true;
                    self.own.play(n, &self.seq[n]);
                }
                Command::Stop(n) => self.stop(n),
                // SNDBASE only prints the context.
                // A place's music is loaded next, if it has any.
                Command::Area(_) => self.brought = Brought::default(),
                Command::PlayType(t) => self.play_type = t,
                Command::BgmChange => self.bgm_change(),
            }
        }
    }

    fn stop(&mut self, n: usize) {
        self.seq[n].stop();
        self.play_flag[n] = false;
        self.own.stop(n);
    }

    fn stop_all(&mut self) {
        (0..self.seq.len()).for_each(|n| self.stop(n));
    }

    /// The player's own sounds in place of the game's, `None` for none: from
    /// here on, what plays taken up where it is.
    pub(crate) fn set_recordings(&mut self, from: Option<Arc<Recordings>>) {
        let same = match (self.own.from(), &from) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        if same {
            return;
        }
        self.brought.set(from.as_ref());
        self.own.set(from, &self.seq);
        let volume = self.spu.input_volume();
        match &self.input {
            Some(Input::Bgm(s)) => {
                if let Samples::Track(t) = &s.pcm {
                    self.own.stream(|| track_sum(t), volume, s.pos / 2, s.looped);
                }
            }
            Some(Input::Voice(w)) => self.own.stream(|| w.sum(), volume, w.taken(), false),
            None => {}
        }
    }

    /// What a mod has asked for ([`crate::brought`]).
    pub(crate) fn order(&mut self, order: Order) {
        self.brought.order(order, self.own.from());
    }

    /// The game's music as a mod's has to know it.
    fn stage(&self) -> Stage {
        let d = &self.driver;
        let plays = |n: usize| (self.seq[n].playing() && !self.ambient[n]).then(|| self.synth.volume(n + 1) as i32);
        let started = d.context == TOWN || matches!(d.play_type, 0 | 1);
        Stage {
            plays: [plays(0), plays(1)],
            battles: d.battle_bank && d.sq_num >= 2,
            has_music: d.sq_num > 0 && started,
            here: d.game_start,
            begun: d.bgm_started,
            fight: d.in_battle,
            riding: d.riding,
            music: d.bgm_vol,
            effects: d.se_vol,
            voices: self.shares.voices.of_sides(VOICE_VOL).0,
        }
    }

    /// As much of the voice lines and the ambience from now on, what plays
    /// too.
    pub(crate) fn set_shares(&mut self, to: Shares) {
        self.shares = to;
        self.driver.ambience = to.ambience;
        if let Some(Input::Voice(_)) = self.input {
            let volume = to.voices.of_sides(VOICE_VOL);
            self.spu.set_input_volume(volume.0, volume.1);
            self.own.stream_volume(volume);
        }
    }

    pub(crate) fn recordings(&self) -> Option<&Arc<Recordings>> {
        self.own.from()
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
        self.own.change(from, to, &self.seq[to]);
    }

    /// `wordPlay` (SEWORDS 0x2c74): refused while channel 0 has a file open
    /// (a line or a `BGM.BIN` track), or when the file cannot be opened or
    /// preloaded; else the line streams from the next sample, the input
    /// volume set from `vol` (`BgmStart`'s `BgmSetVolumeDirect`), as much of
    /// it as the player asked for.
    fn word_play(&mut self, v: &VoiceCmd, data: Option<KeyedSync<voice::Line>>) {
        if self.input.is_some() {
            return;
        }
        let Some(w) = data.and_then(|d| Word::open(d, v.size)) else { return };
        let volume = self.shares.voices.of_sides(v.vol);
        self.spu.set_input_volume(volume.0, volume.1);
        self.own.stream(|| w.sum(), volume, 0, false);
        self.input = Some(Input::Voice(w));
    }

    /// `sewordCmd(0x120, 0)` (SEWORDS `bgmFunc`): `BgmStop`, `BgmClose`,
    /// `BgmQuit`, `BgmSetVolumeDirect(0, 0)` - whatever channel 0 streams.
    fn channel_stop(&mut self) {
        self.own.stream_stop();
        self.channel_close();
    }

    fn channel_close(&mut self) {
        self.input = None;
        self.spu.set_input_volume(0, 0);
    }

    /// `wavPlay`'s track into channel 0 at `volume` a side, 0x7fff full;
    /// `sum` what it is known by, asked for if there are recordings.
    pub(crate) fn play_track(&mut self, track: KeyedSync<BgmPcm>, sum: Option<u32>, volume: u16, looped: bool) {
        self.spu.set_input_volume(volume, volume);
        self.own.stream_stop();
        if let Some(sum) = sum {
            self.own.stream(|| sum, (volume, volume), 0, looped);
        }
        self.input = Some(Input::Bgm(Stream { pcm: Samples::Track(track), pos: 0, looped }));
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
        self.stop_all();
        self.own.unload();
        self.brought = Brought::default();
        let at = MUSIC_SPU_BASE + self.tables.commse[2];
        self.spu.load(at, bank.clone());
        self.music = Some(bank);
    }

    /// `ccSndCmd(0x9051 + i)`, `(0xa1 + i, 0x2010)`, `(0x40 + i)`: port
    /// `i + 1` gets the bank (priority 0x10, 32 voices), sequencer `i` the
    /// sequence (`ccSetSq`).
    fn set_seq(&mut self, snd: &SndData, i: usize) {
        let Some(bank) = self.music.clone() else { return };
        let at = MUSIC_SPU_BASE + self.tables.commse[2];
        self.synth.load(i + 1, bank.clone(), at);
        self.synth.set_attr(i + 1, 0x2010);
        if let Some(sq) = bank.sequence(i) {
            self.seq[i].load(sq, i);
            self.ambient[i] = snd.is_ambience(sq);
            self.own.load(i, &self.seq[i]);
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
        self.brought.tick(&self.stage());
        self.synth.heard = std::array::from_fn(|port| match port.checked_sub(1) {
            Some(n) if self.own.stands_for(n) || self.brought.hushes(n) => Share::NONE,
            Some(n) => self.shares.sequence(self.ambient[n]),
            None => Share::ALL,
        });
        self.synth.tick(&mut self.spu);
        self.ticks += 1;
    }

    /// Fill `out` with interleaved 48 kHz stereo.
    pub fn render(&mut self, out: &mut [i16]) {
        for frame in out.as_chunks_mut::<2>().0 {
            if self.clock.sample() {
                self.tick();
            }
            let mut input = self.input_sample();
            if self.own.stands_for_the_input() {
                input = (0, 0);
            }
            let share = |n: usize| self.shares.sequence(self.ambient[n]);
            let volume = |n: usize| if self.brought.hushes(n) { 0 } else { share(n).of(self.synth.volume(n + 1)) };
            let own = self.own.sample(|n| volume(n) as f32);
            let brought = self.brought.sample(self.own.waits());
            let (l, r) = self.spu.sample(input, [own[0] + brought[0], own[1] + brought[1]]);
            frame[0] = l;
            frame[1] = r;
        }
    }

    /// Channel 0's next sample. A stream that has ended closes the channel
    /// and sets the input volume to 0, as `loopEnd` does; a recording in its
    /// place goes on to its own end.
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
            self.channel_close();
            (0, 0)
        })
    }
}
