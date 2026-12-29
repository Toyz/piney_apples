//! The sound system as the runtime uses it ([`Audio`]), under the game's own
//! names for its calls, and its part of a save state ([`AudioState`]).

use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use piney_data::iso::Iso;
use piney_data::keyed::KeyedSync;
use piney_data::pcm::Pcm;
use piney_data::sound::{BankKey, BgmPcm, SndData, Tables, voice};
use piney_data::volume::Revision;

use crate::brought::Order;
use crate::driver::{self, Command, Driver, SqContext, VoiceCmd};
use crate::engine::{Engine, Input, Samples, Shares, Stream};
use crate::mixer::{Hold, Mixer, Pace, lock};
use crate::own::{Recordings, track_sum};
use crate::se3d::{self, Listener, NoteSe};
use crate::share::Share;
use crate::{AudioBackend, Error, Result, output, scene, seword, stream};

/// The locked mixer seen as the game's engine.
struct Locked<'a, B>(MutexGuard<'a, Mixer<B>>);

impl<B> Deref for Locked<'_, B> {
    type Target = Engine<B>;
    fn deref(&self) -> &Engine<B> {
        &self.0.engine
    }
}

impl<B> DerefMut for Locked<'_, B> {
    fn deref_mut(&mut self) -> &mut Engine<B> {
        &mut self.0.engine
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

/// The sound system as the runtime uses it, played by the backend `B`.
pub struct Audio<B> {
    mixer: Arc<Mutex<Mixer<B>>>,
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

impl<B: AudioBackend> Audio<B> {
    /// From the banks alone, rendering only on request.
    pub fn from_snddata(snd: SndData) -> Result<Audio<B>> {
        let tables = snd.tables();
        let se = KeyedSync::made_by(BankKey::Common, |k| snd.bank(k))?;
        let mixer = Mixer::new(se, tables, snd.volume());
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
    pub fn headless(iso_path: impl AsRef<Path>) -> Result<Audio<B>> {
        let path = iso_path.as_ref().to_path_buf();
        let snd = SndData::read(&mut Iso::open(&path)?)?;
        let mut a = Audio::from_snddata(snd)?;
        a.iso = Some(path);
        a.silent_reason = Some("headless".into());
        Ok(a)
    }

    /// Plays through the default output device; with none (or one that
    /// will not open) it stays silent without failing.
    pub fn open(iso_path: impl AsRef<Path>) -> Result<Audio<B>> {
        let mut a = Audio::<B>::headless(iso_path)?;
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

    fn engine(&self) -> Locked<'_, B> {
        Locked(lock(&self.mixer))
    }

    /// The game's sound held still for one of the port's own screens (the
    /// quit prompt) until the [`Hold`] is dropped; its own sounds go
    /// through [`Hold::se_on`].
    pub fn hold(&self) -> Hold<B> {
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

    /// Heard clearer than the PS2 plays it from now on, or as it does
    /// ([`AudioBackend::set_modern`]).
    pub fn set_modern(&self, on: bool) {
        lock(&self.mixer).set_modern(on);
    }

    /// How much of the voice lines and of the ambience (the wind, the rain, a
    /// town's water) the player wants from now on, which the game has no
    /// volumes for.
    pub fn set_shares(&self, voices: Share, ambience: Share) {
        lock(&self.mixer).engine.set_shares(Shares { voices, ambience });
    }

    /// A player's own sounds in place of the game's from now on, those that
    /// play now too; [`Recordings::default`] for none.
    pub fn set_recordings(&self, from: Arc<Recordings>) {
        lock(&self.mixer).engine.set_recordings(Some(from));
    }

    /// What a mod asks for of its own sounds: music for the place, and what is
    /// heard over the rest.
    pub fn order(&self, order: Order) {
        self.engine().order(order);
    }

    fn run<R>(&self, f: impl FnOnce(&mut Driver, &Tables, &mut Vec<Command>) -> R) -> R {
        let mut out = Vec::new();
        let mut e = self.engine();
        let r = f(&mut e.driver, self.tables, &mut out);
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
        r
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

    /// `ccSndStreamCtrl(num, sd, after)` on the loaded bank: see
    /// [`stream::stream_ctrl`].
    pub fn stream_music(&self, num: usize, size: i32, after: bool, game: stream::StreamGame) {
        let volume = self.snd.volume();
        self.run(|d, t, out| stream::stream_ctrl(d, t, volume, stream::StreamCue { num, size, after, game }, out));
    }

    /// `ccSndStreamBGM`: a record of the stream's BGM table (see
    /// [`stream::stream_bgm`]).
    pub fn stream_bgm(&self, rec: stream::StrBgm) {
        self.run(|d, _, out| stream::stream_bgm(d, rec, out));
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
    /// `replaced`: `ccGame::CheckSceneReplace()` ([`driver::Driver::game_interrupt`]).
    pub fn game_interrupt(&self, replaced: bool) {
        self.engine().driver.game_interrupt(replaced);
    }

    /// `ccSndGameOver()`: the music faded out over 20 frames.
    pub fn game_over(&self, replaced: bool) {
        self.engine().driver.game_over(replaced);
    }

    /// `ccSndBgmCtrl()`: start the loaded bank's music as the game does once
    /// a mode's fade in has ended (see [`driver::bgm_plan`]).
    pub fn bgm_ctrl(&self, world: driver::BgmWorld) -> driver::BgmPlan {
        self.run(|d, _, out| d.bgm_ctrl(&world, out))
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
    /// when the event's table has a line for the message, which then a mod's
    /// voice makes way for.
    pub fn voice(&self, event: i32, msg: i32) -> bool {
        let mut e = self.engine();
        if event == piney_data::sound::voice::FOOD_GROUP {
            // ccVoicePgFood's own request.
            return e.driver.food_voice_request(msg);
        }
        let asked = e.driver.voice_request(event, msg);
        if asked {
            e.order(Order::Quiet);
        }
        asked
    }

    /// `ccEvVoiceStop()`: on the next [`Audio::frame`], stop channel 0 -
    /// the voice, or a `BGM.BIN` track.
    pub fn voice_stop(&self) {
        let mut e = self.engine();
        e.driver.voice_stop();
        e.order(Order::Quiet);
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
    /// `0x7fff * bgmVol >> 8`; at 0x7fff whatever BGM's volume on Japan's
    /// Vols. 1 and 2 (INFJ main 0x0017aca0).
    pub fn bgm_stream(&self, track: usize) -> Result<()> {
        let looped = self.tables.bgm.get(track).is_some_and(|t| t.loops());
        let path = self.iso.as_ref().ok_or_else(|| Error::NotFound("the disc image".into()))?;
        let volume = self.snd.volume();
        let read = |&t: &usize| BgmPcm::read(&mut Iso::open(path)?, volume, t);
        let pcm = KeyedSync::made_by(track, read)?;
        // Summed while the mixer goes on: a track is 20 MB.
        let recordings = self.engine().recordings().is_some();
        let sum = recordings.then(|| track_sum(&pcm));
        let mut e = self.engine();
        let vol = if volume.revision() < Revision::Inf { 0x7fff } else { ((0x7fff * e.driver.bgm_vol) >> 8) as u16 };
        // SEWORDS's bgmPlay would refuse while a line streams; nothing that
        // plays BGM.BIN is ported yet, so the track takes the channel.
        e.play_track(pcm, sum, vol, looped);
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
            e.own.stream_stop();
        }
    }

    /// `audioDecStart` (demo.prg 0x0040d3e0): a PSS movie's sound
    /// (interleaved 48 kHz stereo) into the sound-data input at 0x7fff on
    /// both sides, not scaled by the BGM volume.
    pub fn movie_stream(&self, pcm: Pcm) {
        let mut e = self.engine();
        e.spu.set_input_volume(0x7fff, 0x7fff);
        e.own.stream_stop();
        e.input = Some(Input::Bgm(Stream { pcm: Samples::Queued(pcm), pos: 0, looped: false }));
    }

    /// A STREAM cutscene's samples (`CcspcmSetData`, interleaved 48 kHz
    /// stereo), queued after what channel 0 already streams, at
    /// `CcspcmStartPlay`'s 0x7fff. A queue that ran dry has closed the
    /// channel; the next samples open it again.
    pub fn stream_pcm(&self, pcm: Pcm) {
        let mut e = self.engine();
        e.spu.set_input_volume(0x7fff, 0x7fff);
        match &mut e.input {
            Some(Input::Bgm(Stream { pcm: Samples::Queued(q), looped: false, .. })) => q.append(pcm),
            _ => {
                e.own.stream_stop();
                e.input = Some(Input::Bgm(Stream { pcm: Samples::Queued(pcm), pos: 0, looped: false }));
            }
        }
    }

    /// `audioDecReset` (demo.prg 0x0040d460): the input's volume back to 0
    /// and the movie's sound gone.
    pub fn movie_stream_stop(&self) {
        let mut e = self.engine();
        e.spu.set_input_volume(0, 0);
        if matches!(e.input, Some(Input::Bgm(_))) {
            e.input = None;
            e.own.stream_stop();
        }
    }

    /// Headless rendering: interleaved 48 kHz stereo, as the output plays
    /// it ([`Mixer::render`]).
    pub fn render(&self, out: &mut [i16]) {
        lock(&self.mixer).render(out);
    }

    /// The engine, for inspection.
    pub fn with_engine<R>(&self, f: impl FnOnce(&mut Engine<B>) -> R) -> R {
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
    pub fn snapshot(&self) -> AudioState<B> {
        AudioState { engine: lock(&self.mixer).engine.clone(), kept_loops: lock(&self.kept_loops).clone() }
    }

    /// Whether `state` is the sound of this disc's volume.
    pub fn same_volume(&self, state: &AudioState<B>) -> bool {
        state.engine.driver.volume == self.snd.volume()
    }

    /// The game's sound put back as `state` holds it: from the next sample
    /// on it is heard as it would have been from the snapshot. Refused for
    /// another volume's sound.
    pub fn restore(&self, state: AudioState<B>) -> std::result::Result<(), OtherVolume> {
        if !self.same_volume(&state) {
            return Err(OtherVolume { state: state.engine.driver.volume, disc: self.snd.volume() });
        }
        *lock(&self.kept_loops) = state.kept_loops;
        lock(&self.mixer).restore(state.engine);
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
pub struct AudioState<B> {
    engine: Engine<B>,
    kept_loops: BTreeMap<usize, i32>,
}

impl<B> AudioState<B> {
    /// The engine as the state holds it, for inspection.
    pub fn engine_mut(&mut self) -> &mut Engine<B> {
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
