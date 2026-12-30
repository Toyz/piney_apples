//! What runs: one mode at a time, stepped once per game frame, as
//! `ccThMother` runs the demo, the desktop, the top page or the game.
//! The modes: the desktop ([`desktop`]), the top page ([`toppage`]), the
//! new game and what every scene shares ([`world`]), a scene of The World
//! ([`area`]) and its game over ([`gameover`]); the port's own launcher
//! ([`launcher`]), loose scenes ([`loose`]) and story start points ([`start`]).

pub mod area;
pub mod desktop;
pub mod gameover;
pub(crate) mod heard;
pub mod launcher;
pub mod loose;
mod rules_menus;
pub mod start;
pub mod toppage;
pub mod world;

use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::sound::voice::Choice;
use piney_input::{Buttons, Pad};
use piney_render::Assets;
use piney_render::{Blend, Cmd, DrawState, Frame, Prim, PrimKind, Rgba, TexRef, TexState, Vertex};

/// Whether voices play in English: `--voice` when given (`voice`, the
/// run's [`crate::session::SessionOptions`]), else the save's `voice`
/// (+0x842c, 1 for English, `VOICE_E/`), which the game's sound driver and
/// stream player read.
pub fn voice_english(save: &piney_data::save::SaveData, voice: Option<bool>) -> bool {
    voice.unwrap_or(save.u8(piney_data::save::offset::VOICE) != 0)
}

/// `--voice` where `volume`'s disc has a choice of voices; the Japanese ones
/// have the Japanese alone, and no `voice` in the save.
pub fn voice_given(volume: piney_data::volume::Volume, voice: Option<bool>) -> Option<bool> {
    volume.region().pick(voice, Some(false))
}

/// `SetDisplayOffset(screenX, screenY)` with a save's own (+0x841a,
/// +0x841c), as `ccSaveData::NewGame` and `LoadGame` call it.
pub fn display_offset(save: &piney_data::save::SaveData) -> Event {
    use piney_data::save::offset;
    Event::DisplayOffset { x: i32::from(save.i16(offset::SCREEN_X)), y: i32::from(save.i16(offset::SCREEN_Y)) }
}

/// What the sound driver reads of the save for a voice request.
pub fn voice_options(state: &piney_desktop::SaveState) -> Event {
    let Choice { english, parody, talk_num } = heard::voice_choice(state);
    Event::VoiceOptions { english, parody, talk_num }
}

/// `ccSndEvRequest(cmd, p0, p1, p2)` (0x0017de80), the event instruction
/// `sound`: 0 `ccSqPlay(p0)`; 2 `ccSqFade(p0, p1, p2, 3)` (to `p1` 256ths over
/// `p2` frames, then stop); 4 `ccSeOn(p0)`, or `ccSeOnNote(p0, p1 & 0xff)`
/// with `p1` not -1 (below 0 as 0); 7 `ccEvVoiceStop`; 8 `ccPortVolSet(p0,
/// p1)`; 10 the next `ccSndBgmCtrl` held; 1, 3, 5, 6, 9 nothing.
pub fn sound_request(cmd: i16, p0: i16, p1: i16, p2: i16) -> Option<Event> {
    match cmd {
        0 => Some(Event::SqPlay(i32::from(p0))),
        2 => Some(Event::SqFade { seq: i32::from(p0), volume: p1 as u16, time: i32::from(p2), mode: 3 }),
        4 if p1 == -1 => Some(Event::Se(i32::from(p0))),
        4 => usize::try_from(p0).ok().map(|n| Event::SeNote { n, note: (p1 as i8).max(0) }),
        7 => Some(Event::VoiceStop),
        8 => usize::try_from(p0).ok().map(|port| Event::PortVolume { port, volume: p1 as u16 }),
        10 => Some(Event::HoldBgm),
        _ => None,
    }
}

/// What a mode asks of the rest of the game after a frame.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Event {
    /// `ccSeOn(n)`.
    Se(i32),
    /// Not the game's: the launcher's choice, the disc to start the game on
    /// (a `.disc` of a build).
    Boot(std::path::PathBuf),
    /// `ccSeOnNote(n, note)`.
    SeNote {
        n: usize,
        note: i8,
    },
    /// `ccSeOn3D(n, pos)` / `ccSeOn3DNote(n, pos, note)` heard from the
    /// active camera (`None`: no camera, full and centred).
    Se3d {
        n: usize,
        pos: [u32; 4],
        note: Option<i8>,
        ear: Option<piney_sound::se3d::Listener>,
    },
    /// A boss's `ccSeOn3DLoop(n, pos)`, its id kept by character `keeper`
    /// (Magus's grow).
    SeLoopOn {
        keeper: usize,
        n: usize,
        pos: [u32; 4],
        ear: Option<piney_sound::se3d::Listener>,
    },
    /// `ccSeOffLoop(n, id)` on `keeper`'s kept id unless it is -1;
    /// `forget` sets it -1 after.
    SeLoopOff {
        keeper: usize,
        n: usize,
        forget: bool,
    },
    /// `ccSndGameOver()`: the game over's fade of the music. `replaced` as
    /// in [`Event::GameInterrupt`].
    SoundGameOver {
        replaced: bool,
    },
    /// `tobjSeLoopStart`: a field's TOBJ hum started, silent.
    TobjSeLoopStart,
    /// `tobjSeLoop(pos, rate)`: the hum's pan and volume, heard from the
    /// active camera.
    TobjSeLoop {
        pos: [u32; 4],
        rate: u32,
        ear: piney_sound::se3d::Listener,
    },
    /// The desktop's music at start-up (`ccSndChangeData(&Wave[n], -1)`).
    DesktopBgm(usize),
    /// Change to music `n` of the jukebox (`Wave[n]`), fading the old out.
    Bgm(usize),
    /// `ccSoundFadeOut()`.
    SoundFadeOut,
    /// `ccBgmPlay(n)`: `VOICE/BGM.BIN` track `n` (the staff roll's 1).
    BgmStream(usize),
    /// `ccBgmStop()`.
    BgmStreamStop,
    /// `ccSndGateHack(n)` from the gate hack's menu: 0 the music out, 1
    /// back, 2 done (`crate::sound::Audio::gate_hack`).
    GateHackSound(i32),
    /// The riding Grunty's music: `ccPgBgmInit`, `ccPgBgmEnd(n)`,
    /// `pgRideFlag` (`crate::sound::Audio::pg_bgm`).
    PgBgm(piney_sound::PgBgm),
    /// `ccWordsPlay(sid, ch)`: a party member names the skill it uses
    /// (`char_type` its base's type, `char_id` its `charTbl` row, `type_bit`
    /// bit 0 of `ccGetSkillParam(sid)+0x2c`, `event_running` eventMng
    /// +0x78c).
    /// Raised by the fights' skill requests (`skill::Request::words`,
    /// `piney_world::combat::Show::Words`).
    SkillWords {
        event_running: bool,
        char_type: u32,
        char_id: i16,
        sid: i32,
        type_bit: bool,
    },
    /// `game.area` for the sound task (0 a town, 1 a field, 2 a dungeon).
    GameArea(i32),
    /// `ccSoundMain`'s scene sounds' inputs this frame
    /// (`piney_sound::scene`): the canals, the church, the breeder.
    SceneSound(piney_sound::scene::SceneInput),
    /// A movie stream to play before the next frame (`SimplePlayStream`).
    Movie(i32),
    /// `ccSystem::SetDisplayOffset(x, y)` (Adjust Screen, and the saves'
    /// `screenX` / `screenY` as a game starts or loads): the picture moved
    /// `x` video clocks across (5 a pixel) and `y` lines of the interlaced
    /// frame (a row of the 448) down.
    DisplayOffset {
        x: i32,
        y: i32,
    },
    /// `ccSaveData::SetSoundEnv`: the volumes, 0-256, and the output
    /// (0 mono, 1 stereo).
    Volumes {
        main: i32,
        se: i32,
        bgm: i32,
        output: i32,
    },
    /// `ccEvVoiceRequest(event, msg)`: a message window's voice line.
    Voice {
        event: i32,
        msg: i32,
    },
    /// `ccEvVoiceStop`: the line cut short.
    VoiceStop,
    /// `ccPad::SetActuater(pad 0, small, power, ms)`: the pad rumbles (a
    /// hit on Kite, the Vibration menus switched on).
    Actuate {
        small: bool,
        power: u8,
        ms: i32,
    },
    /// The Voiceover option (English), Parody Mode and `talkNum`, from the
    /// save ([`voice_options`]).
    VoiceOptions {
        english: bool,
        parody: bool,
        talk_num: [i8; 21],
    },
    /// `ccSndSQLoad(context)`: a mode's sequence bank.
    SqLoad(piney_sound::SqContext),
    /// Not the game's: what the mods want heard (docs/port/music.md).
    Brought(piney_sound::brought::Order),
    /// `ccSndBgmCtrl()`: the loaded bank's music for the area
    /// (`crate::sound::Audio::bgm_ctrl`).
    BgmCtrl(piney_sound::BgmWorld),
    /// `ccSnd.gameStart = 1`: the game's fades and the battle switch run.
    GameStart,
    /// `game.inBattle` not 0, which the sound task's `bgmChange` reads each
    /// frame (`crate::sound::Audio::set_battle`): the battle music in and
    /// out.
    InBattle(bool),
    /// `ccSqPlay`, `ccSqStop`, `ccSqFade`: the loaded bank's sequences.
    SqPlay(i32),
    SqStop(i32),
    SqFade {
        seq: i32,
        volume: u16,
        time: i32,
        mode: u8,
    },
    /// `ccSetMainVol`.
    MainVolume(i32),
    /// `ccPortVolSet(port, volume)` (the event instruction `sound 8`).
    PortVolume {
        port: usize,
        volume: u16,
    },
    /// The event instruction `sound 10`: the next `ccSndBgmCtrl` starts
    /// nothing (`ccSnd +0x138`).
    HoldBgm,
    /// `ccAllSoundOff`, first in each mode's setup.
    AllSoundOff,
    /// `ccSound::gameInterrupt`, at `ccGame::ChangeRequest`; `replaced`
    /// is the `ccGame::CheckSceneReplace()` it asks in area 15.
    GameInterrupt {
        replaced: bool,
    },
    /// `audioDecStart`: a PSS movie's sound, interleaved 48 kHz stereo.
    MovieAudio(piney_data::pcm::Pcm),
    /// `audioDecReset`: the movie's sound stopped (also a stream's).
    MovieAudioStop,
    /// A stream's samples, queued after the last ones (`CcspcmSetData`).
    StreamPcm(piney_data::pcm::Pcm),
    /// `ccSndStreamCtrl(num, sd, after)`: the loaded bank's music before an
    /// event's stream and after it (`piney_sound::stream::stream_ctrl`);
    /// `size` is the stream header's music bits.
    StreamMusic {
        num: usize,
        size: i32,
        after: bool,
        game: piney_sound::stream::StreamGame,
    },
    /// `ccSndStreamBGM`: a record of the stream's `strSndTbl` BGM table,
    /// at one of its notes of event 4.
    StreamBgm(piney_sound::stream::StrBgm),
    /// `ccGame::ChangeArea(area, town)`: the scene the next mode enters
    /// (Log in: area 0, a town, and `saveData.lastTown`).
    ChangeArea {
        area: i32,
        town: i32,
    },
    /// `ccGame::ChangeRequest(num, sf)`: another mode.
    ChangeMode {
        num: i32,
        sf: i32,
    },
    /// `ChangeRequest(6, 7)` in The World, whoever asked: `ccSetupGameCtrl`
    /// for the next scene, after the fade out over this one.
    ChangeScene(SceneTo),
}

/// Where a change of scene in The World goes ([`Event::ChangeScene`]): the
/// three ways the game reaches `ccGame::ChangeScene` and its
/// `ChangeRequest(6, 7)` (INF main 0x00167380, 0x001671e0).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SceneTo {
    /// `ChangeArea` or `ChangeScene` made in the scene (a menu, a door or
    /// the stairs, Gate Out, the scripts' `change_area`): the scene it
    /// made, as the world holds it.
    Made(piney_world::area::Scene),
    /// `WORLD_MAN::SetGenerateCode(a, b, c)` (the Chaos Gate's warp, the
    /// console's `gate`): the area the three word ids make, its field or
    /// dungeon.
    Words([i32; 3]),
    /// The scripts' `scene` (`ccGame::ChangeScene`), after the `area`
    /// that made its story area.
    Story(crate::host::field_host::SceneChange),
}

impl std::fmt::Display for SceneTo {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            SceneTo::Made(s) => write!(f, "ChangeScene({}, {})", s.area, s.town),
            SceneTo::Words([a, b, c]) => write!(f, "to the area of words {a} {b} {c}"),
            SceneTo::Story(c) => write!(f, "the scripts' scene {:?}", c.scene),
        }
    }
}

pub trait Mode {
    /// One game frame: read the pad, move on, say what to draw.
    fn step(&mut self, pad: &Pad) -> Frame;

    /// What the frames since the last call asked for, in order.
    fn take_events(&mut self) -> Vec<Event> {
        Vec::new()
    }

    /// The exact field projection, when available to the optional Deck renderer.
    fn motion_camera(&self) -> Option<glam::Mat4> {
        None
    }

    /// Present only for the ordinary field follow camera. No input is sampled.
    fn deck_follow_target(&self) -> Option<glam::Vec3> {
        None
    }

    /// Optional telemetry: player position for displacement only, number of
    /// display-enabled NPCs, nearest horizontal distance in world units.
    fn deck_nearby(&self) -> Option<([f32; 2], usize, Option<u32>)> {
        None
    }

    fn deck_movement(&self) -> Option<crate::town_bench::live::Movement> {
        None
    }

    /// An uninterrupted field scene eligible for render-only extra poses.
    fn gate_scene(&self) -> Option<crate::deck::Scene> {
        None
    }
    fn motion_scene(&self) -> Option<crate::deck::Scene> {
        self.motion_context().ok()
    }

    fn motion_context(&self) -> Result<crate::deck::Scene, &'static str> {
        Err("outside_area")
    }

    /// Vertical blanks per game frame (`ccSystem::frameRate`): 1 on the
    /// desktop, 2 in the field.
    fn frame_rate(&self) -> u32 {
        1
    }

    /// Files the frames name that are not in `DATA.BIN`: a stream's own
    /// archive while one plays.
    fn archive(&self) -> Option<Arc<Archive>> {
        None
    }

    /// For the window's title.
    fn title(&self) -> String;

    /// Not the game's: the HUD's size ([`Hud`]), each part toward its
    /// corner (`piney_fieldui::FieldUi::hud_scale`).
    fn set_hud(&mut self, _hud: Hud) {}

    /// Not the game's: the rules' switches and settings
    /// (docs/port/rules.md), handed to the game every frame.
    fn set_rules(&mut self, _config: &piney_rules::Config) {}

    /// Not the game's: the player's controls, for the rules that show a
    /// button as its key (docs/port/buttons.md).
    fn set_hands(&mut self, _hands: &piney_rules::sign::Hands) {}

    /// Not the game's: how the rules want its frames drawn (the `Draw`
    /// hook), for the GS ([`piney_render::Renderer::set_looks`]).
    fn looks(&self) -> piney_render::Looks {
        piney_render::Looks::default()
    }

    /// `ccSys.count` (+0x358) for this frame: the frames since power-on,
    /// which `ccSystem::Ctrl` (main 0x0010a6bc) counts once a frame for
    /// every mode, handed down by the session.
    fn set_sys_frames(&mut self, _frames: u32) {}

    /// The mode's set-up has returned to the mother task with
    /// `eventMng.enablePhase` at 4: it plays, and the mother pauses it for
    /// an unplugged controller ([`piney_demo::pause`]).
    fn in_play(&self) -> bool {
        false
    }

    /// What the frames since the last call last wrote to `game.pauseFlag`
    /// (`ccGame +0x7c`), which the session keeps across the modes.
    fn take_pause_write(&mut self) -> Option<bool> {
        None
    }

    /// Whether the scripts loaded GCMN.PRG (`overlay 3`) since the last
    /// call: the mode reset gcmn's data in its save state, and the session
    /// resets the carry's part of gcmn's bss ([`piney_world::Carry::load_gcmn`]).
    fn take_gcmn_load(&mut self) -> bool {
        false
    }

    /// A test hook by name (`--press F:NAME` for the ones that are not
    /// buttons: `gateout`, `gofield`): true when the mode took it.
    fn hook(&mut self, _name: &str) -> bool {
        false
    }

    /// A debug console line ([`crate::extra::console`]): the answer to show.
    fn console(&mut self, _line: &str) -> String {
        "no console commands here".into()
    }

    /// The game's events' hub (piney-events), for observers to attach
    /// to; None for a mode that raises none.
    fn listeners(&mut self) -> Option<&mut piney_events::Events> {
        None
    }

    /// The game's session: what a save state snapshots and restores
    /// ([`crate::extra::states`]), and what tests that replay a player's log read.
    fn session(&mut self) -> Option<&mut crate::session::Session> {
        None
    }

    /// `ccPad::actuaterSw`: the save's Vibration option (+0x8428), which
    /// the game sets it from at a load and a new game and with it in the
    /// Vibration menus; None without a save.
    fn vibration(&mut self) -> Option<bool> {
        None
    }

    /// Whether the mode plays something that ends by itself (a loose
    /// stream), so a `--shot` run with no `--frames` goes until [`finished`].
    ///
    /// [`finished`]: Mode::finished
    fn ends(&self) -> bool {
        false
    }

    /// The thing [`ends`] promised has played through once.
    ///
    /// [`ends`]: Mode::ends
    fn finished(&self) -> bool {
        false
    }

    /// A copy of the save the mode holds, for the port's quit prompt's OK
    /// and Cancel buttons; None where there is none.
    fn save_copy(&mut self) -> Option<piney_data::save::SaveData> {
        None
    }

    /// For `a_state_holds_no_disc_bytes`: the values the game keeps by
    /// value though they began as disc bytes (the save, begun as copies of
    /// `charTbl`'s rows; the message window's lines), as a state writes them.
    #[cfg(test)]
    fn by_value(&mut self) -> Vec<Vec<u8>> {
        Vec::new()
    }
}

/// Every texture of one file laid out on the screen, with a cursor the pad
/// moves: a check of the GS path and the pad before anything real runs.
#[derive(Clone)]
pub struct TestCard {
    file: String,
    /// (TEX_ object, CLT_ object, width, height).
    textures: Vec<(u32, u32, u32, u32)>,
    cursor: usize,
    frame: u32,
}

/// The cell each texture is shown in.
const CELL: f32 = 64.0;
const COLUMNS: usize = 8;

impl TestCard {
    pub fn new(assets: &mut Assets, file: &str) -> Option<Self> {
        let f = assets.file(file)?;
        let textures = f.textures.iter().map(|t| (t.object, t.clut, t.width(0), t.height(0))).collect();
        Some(TestCard { file: file.to_string(), textures, cursor: 0, frame: 0 })
    }
}

fn vertex(x: f32, y: f32, u: f32, v: f32, rgba: Rgba) -> Vertex {
    Vertex { x, y, z: 0, u, v, rgba }
}

impl Mode for TestCard {
    fn step(&mut self, pad: &Pad) -> Frame {
        self.frame += 1;
        let n = self.textures.len().max(1);
        let r = pad.repeat;
        if r.contains(Buttons::RIGHT) {
            self.cursor = (self.cursor + 1) % n;
        }
        if r.contains(Buttons::LEFT) {
            self.cursor = (self.cursor + n - 1) % n;
        }
        if r.contains(Buttons::DOWN) {
            self.cursor = (self.cursor + COLUMNS) % n;
        }
        if r.contains(Buttons::UP) {
            self.cursor = (self.cursor + n - COLUMNS % n) % n;
        }

        let mut frame = Frame::new();
        frame.clear = Rgba::new(0x10, 0x18, 0x30, 0);
        // A shaded backdrop: a Gouraud strip, untextured.
        let (w, h) = (f32::from(frame.width), f32::from(frame.height));
        frame.cmds.push(Cmd::Prim(Prim {
            kind: PrimKind::Strip,
            gouraud: true,
            state: DrawState::sprite(Blend::MIX, None),
            verts: vec![
                vertex(0.0, 0.0, 0.0, 0.0, Rgba::new(0x20, 0x30, 0x60, 0x80)),
                vertex(w, 0.0, 0.0, 0.0, Rgba::new(0x10, 0x10, 0x30, 0x80)),
                vertex(0.0, h, 0.0, 0.0, Rgba::new(0x00, 0x00, 0x10, 0x80)),
                vertex(w, h, 0.0, 0.0, Rgba::new(0x30, 0x10, 0x30, 0x80)),
            ],
        }));
        for (i, &(tex, clut, tw, th)) in self.textures.iter().enumerate() {
            let (col, row) = (i % COLUMNS, i / COLUMNS);
            let (x, y) = (16.0 + col as f32 * (CELL + 8.0), 16.0 + row as f32 * (CELL + 8.0));
            let scale = CELL / tw.max(th) as f32;
            let (dw, dh) = (tw as f32 * scale, th as f32 * scale);
            let t = TexState::modulate(TexRef::Ccs { file: self.file.clone(), texture: tex, clut });
            if i == self.cursor {
                // The cursor: a pulsing additive box behind the texture.
                let pulse = (0x40 as f32 + 0x3f as f32 * (self.frame as f32 * 0.1).sin()) as u8;
                frame.cmds.push(Cmd::Prim(Prim {
                    kind: PrimKind::Sprite,
                    gouraud: false,
                    state: DrawState::sprite(Blend::ADD, None),
                    verts: vec![
                        vertex(x - 4.0, y - 4.0, 0.0, 0.0, Rgba::NEUTRAL),
                        vertex(x + dw + 4.0, y + dh + 4.0, 0.0, 0.0, Rgba::new(0x80, 0x80, 0x40, pulse)),
                    ],
                }));
            }
            frame.cmds.push(Cmd::Prim(Prim {
                kind: PrimKind::Sprite,
                gouraud: false,
                state: DrawState::sprite(Blend::MIX, Some(t)),
                // Rows are stored bottom-up: the image's top is the last row.
                verts: vec![
                    vertex(x, y, 0.0, th as f32, Rgba::NEUTRAL),
                    vertex(x + dw, y + dh, tw as f32, 0.0, Rgba::NEUTRAL),
                ],
            }));
        }
        frame
    }

    fn title(&self) -> String {
        let t = self.textures.get(self.cursor);
        format!(
            "test card {} - texture {}/{}{}",
            self.file,
            self.cursor + 1,
            self.textures.len(),
            t.map(|t| format!(" ({}x{})", t.2, t.3)).unwrap_or_default()
        )
    }
}

/// Not the game's: the HUD drawn at `scale` of its size (0.5 to 1), and the
/// minimap at `minimap` of that (0.5 to 1), so it can be smaller than the
/// party's panels, on a picture `margin` columns wider at each side
/// (docs/port/widescreen.md). 1, 1 and 0 are the game's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hud {
    pub scale: f32,
    pub minimap: f32,
    pub margin: u16,
    /// Not the game's: the visibility distances' multiplier.
    pub draw_distance: f32,
}

impl Default for Hud {
    fn default() -> Hud {
        Hud { scale: 1.0, minimap: 1.0, margin: 0, draw_distance: 1.0 }
    }
}

#[cfg(test)]
mod sound_request_tests {
    use super::{Event, sound_request};

    /// The scripts' uses: a sound effect (`sound 4 74`), one at a note
    /// (`sound 4 160 58`), the SE port back to full (`sound 8 0 256`), the
    /// music held and faded, the voice stopped; 9 does nothing.
    #[test]
    fn the_scripts_sound_requests() {
        assert_eq!(sound_request(4, 74, -1, -1), Some(Event::Se(74)));
        assert_eq!(sound_request(4, 160, 58, 64), Some(Event::SeNote { n: 160, note: 58 }));
        assert_eq!(sound_request(4, 3, 200, -1), Some(Event::SeNote { n: 3, note: 0 }));
        assert_eq!(sound_request(8, 0, 256, -1), Some(Event::PortVolume { port: 0, volume: 256 }));
        assert_eq!(sound_request(10, -1, -1, -1), Some(Event::HoldBgm));
        assert_eq!(sound_request(2, 0, 0, 10), Some(Event::SqFade { seq: 0, volume: 0, time: 10, mode: 3 }));
        assert_eq!(sound_request(0, 2, -1, -1), Some(Event::SqPlay(2)));
        assert_eq!(sound_request(7, -1, -1, -1), Some(Event::VoiceStop));
        assert_eq!(sound_request(9, 1, -1, -1), None);
    }
}
