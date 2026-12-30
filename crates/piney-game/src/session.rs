//! The game from power-on, as `ccThMother` runs it: the boot, then one mode
//! at a time (2 the title, 3 the desktop, 4 the top page, 5 and 6 The World,
//! 1 a reset), each asking for the next with `ccGame::ChangeRequest`. The
//! save and the event task are handed from mode to mode, as are `ccGame`'s
//! scene, `WORLD_MAN`'s area and `ccSystem`'s frame rate. The modes and their
//! overlays are in docs/engine/overview.md.

use std::path::PathBuf;
use std::sync::Arc;

use crate::host::movie::{Played, Playing};
use piney_data::archive::Archive;
use piney_data::save::{SaveData, offset};
use piney_demo::{Config, Demo, Request};
use piney_desktop::card::{FilesCard, MemoryCard, NoCard};
use piney_desktop::{InitText, SaveState};
use piney_event::vm::Vm;
use piney_input::Pad;
use piney_render::Frame;
use piney_world::carry::Carry;
use piney_world::{Arrival, World};

use crate::host::stream::StreamPlayer;
use crate::mode::area::AreaMode;
use crate::mode::desktop::{self, DesktopMode};
use crate::mode::toppage::TopPageMode;
use crate::mode::{Event, Mode, SceneTo};
use piney_data::store::Table;

mod console;
mod fly;
mod loading;
mod screen;
mod settings;
mod state;
mod title;
mod transition;

pub use console::{Command, commands};
#[cfg(test)]
use console::{ITEMS_SHOWN, items_answer};
pub use state::{SessionState, SessionView};
use title::Title;

/// `ccGame::ChangeRequest` numbers.
mod request {
    pub const RESET: i32 = 1;
    pub const TITLE: i32 = 2;
    pub const DESKTOP: i32 = 3;
    pub const TOPPAGE: i32 = 4;
    pub const NEW_GAME: i32 = piney_world::area::NEW_GAME_MODE;
    pub const GAME_CTRL: i32 = piney_world::area::GAME_CTRL_MODE;
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
enum Stage {
    Title(Box<Title>),
    Desktop(Box<DesktopMode>),
    TopPage(Box<TopPageMode>),
    /// Mode 6: a Root Town, a field, a dungeon, a story map.
    Area(Box<AreaMode>),
    /// Only while changing over.
    Gone,
}

pub struct Session {
    env: ModeEnv,
    stage: Stage,
    events: Vec<Event>,
    /// A change asked for, and the frames left of the overlay's load
    /// before it happens.
    loading: Option<(i32, u32)>,
    /// `DESKTOP_FLG`: the desktop has run since power-on, so cancel skips
    /// the title's stream.
    desktop_run: bool,
    /// The last `ChangeArea(area, town)`: where The World is entered.
    area: Option<(i32, i32)>,
    /// Where the title's Load left `ccSaveSys` (`port`, `fileNum`): the
    /// card the field's Recorder starts on.
    card_position: (i32, i32),
    /// What outlives a scene ([`Carry`]: `ccGame`'s scene, `WORLD_MAN`
    /// with the area it keeps, the resident area file, the party,
    /// `StartPos`, `gtHackFlag`, the blur statics) between The World's
    /// scenes; the World holds it while one runs.
    carry: Carry,
    /// A change of scene asked for in The World, and the frames of
    /// `ccSetupGameCtrl`'s fade out drawn over the old scene since (its
    /// tasks still run under it).
    leaving: Option<u32>,
    /// A change asked by a mode that does not hold the scene, made on it
    /// when that mode leaves (with its save).
    pending: Option<SceneTo>,
    /// The last change refused (a town not ported), not to repeat it.
    refused: Option<piney_data::area::Go>,
    /// The picture on screen: the last frame of The World the layers
    /// flipped to, held through a change of scene's fade.
    shown: Option<Frame>,
    /// `ccLoadDisp`, put up as a scene's set-up loads its files, whether
    /// the set-up has reached that load (its event passes made) and whether
    /// the scene has started (`ccSnd.gameStart`).
    load_disp: Option<crate::host::loaddisp::LoadDisp>,
    at_load: bool,
    load_started: bool,
    /// The run's options (`--dvd`'s disc timing, when on, and `--voice`) ...
    options: SessionOptions,
    /// ... the vertical blanks the new scene waits for the files it reads
    /// anew (the carry's resident files hold the last set-up's), under the
    /// loading display (each frame takes its `frameRate`).
    hold: u32,
    /// The console's `god`: the party at full HP and SP every frame.
    god: bool,
    /// The console's `fly` and `solids`.
    flight: fly::Flight,
    /// The console's `items`: the volume's reference, built at the first.
    codex: Option<piney_codex::Codex>,
    /// Not the game's: the HUD's size ([`Mode::set_hud`]), handed to the
    /// field UI every frame.
    hud: crate::mode::Hud,
    /// Not the game's: the frame is The World's own, shown with its margins
    /// ([`crate::mode::Hud::margin`]); a held one's stays as it was.
    wide: bool,
    /// Not the game's: the rules' switches and settings ([`Mode::set_rules`]),
    /// handed to the stage's save state every frame.
    rules: piney_rules::Config,
    /// Not the game's: the player's controls ([`Mode::set_hands`]), kept in
    /// no state: what the rules have the buttons shown as is told of them
    /// each frame.
    hands: piney_rules::sign::Hands,
    /// Not the game's: what the rules have switched and set themselves, for
    /// the program to keep ([`Session::take_rule_lines`]).
    rule_lines: Vec<String>,
    /// Not the game's: how the rules want the frames drawn, and what they were
    /// asked of ([`piney_rules::hook::Draw`]).
    looks: piney_render::Looks,
    looks_asked: Option<settings::Asked>,
    /// Not the game's: the mods were read again since the last frame.
    replaced: bool,
    /// `ccSys+0x358`, which `ccSystem::Ctrl` (main 0x0010a6bc) adds one to
    /// every frame from power-on. A town's `ccInitRand` draws the walking
    /// PCs' generator that many times, so each arrival has its own PCs.
    sys_frames: u32,
    /// Not the game's: the logo movies a launcher played before this
    /// power-on, which the title's first boot then starts after.
    logos_played: i32,
    /// Not the game's: the options kept across the parts
    /// ([`crate::settings`]): the file, the options last seen in the
    /// save, and the stage they were seen in.
    settings_path: Option<PathBuf>,
    settings: Option<crate::settings::Settings>,
    settings_stage: u8,
    /// `game.pauseFlag` (`ccGame +0x7c`): the modes' last write, kept
    /// across them; `ccGame::Init` clears it at power-on and a soft reset.
    pause_flag: bool,
    /// `ccThMother`'s pause for an unplugged controller, while it runs
    /// ([`piney_demo::pause`]), `ccGame.fade` between pauses, and the
    /// frame the screen last showed in a playing mode, which it holds.
    pause: Option<piney_demo::pause::Pause>,
    game_fade: piney_desktop::draw::fade::ScFade,
    last_shown: Option<Frame>,
    /// `fontSys` and the volume's two pause texts, made at the first pause.
    pause_font: Option<(piney_desktop::draw::sprite::Sprite, [Vec<u8>; 2])>,
    /// Not the game's: what the rules' drawings are made with outside The
    /// World, read at the first.
    paper: Option<piney_fieldui::overlay::Paper>,
    /// Not the game's: whoever listens to what happens in play
    /// (piney-events), told at each frame's end.
    listeners: piney_events::Events,
}

/// Not the game's: what the player chose for the run, over the save
/// (`settings.toml` under the flags).
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SessionOptions {
    /// `--dvd SPEED` or `disc_speed`: the disc's time between areas.
    pub dvd: Option<crate::extra::dvd::Dvd>,
    /// `--voice en|jp`: the voice language over the save's Voiceover
    /// option, put into every save state the session holds.
    pub voice: Option<bool>,
}

/// What every mode is set up with, the running session's through its
/// changes of mode and save states: the disc, its archive and volume,
/// whether the event scripts run, the memory card's folder (none: no card)
/// and whether New Game's name entry runs (false keeps the default names).
#[derive(Clone)]
struct ModeEnv {
    iso: PathBuf,
    archive: Arc<Archive>,
    volume: piney_data::volume::Volume,
    scripts: bool,
    card: Option<PathBuf>,
    name_entry: bool,
}

impl ModeEnv {
    fn desktop(&self, state: SaveState, vm: Option<Vm>) -> Result<DesktopMode, String> {
        DesktopMode::enter(self.iso.clone(), self.archive.clone(), state, vm, self.card.clone(), self.name_entry)
    }

    fn top_page(&self, state: SaveState, vm: Option<Vm>) -> Result<TopPageMode, String> {
        TopPageMode::enter(&self.iso, self.archive.clone(), state, vm)
    }

    fn area(&self, world: World, vm: Option<Vm>) -> Result<AreaMode, String> {
        AreaMode::enter(&self.iso, &self.archive, world, vm)
    }
}

/// Log in: TOPPAGE's `ChangeRequest(5, 8)` and `ChangeArea(0, lastTown)`
/// ([`piney_world::area::Scene::log_in`]), then `ccSetupNewGame` (main
/// 0x001687a0), its part in the state: `InitSpcParam` (a new game's kit while `newGameFlag` is 0),
/// `newGameFlag` = 1, `SetSpcBaseMsg`
/// ([`piney_fieldui::newgame::setup_new_game`]); GCMN.PRG loaded anew, so
/// the story maps' scrolls are 0 and the towns' signs the file's
/// ([`SaveState::load_gcmn`]), and its bss is zeroed: the party, the
/// stored conditions, `StartPos` ([`Carry::load_gcmn`]); `WORLD_MAN::Init` (its random area on
/// `game.server` as the `ChangeArea` set it, and `fieldrand` from
/// `ccSys.count`, `frames` at the request plus [`NEW_GAME_FRAMES`]);
/// `ccSPC::Initialise` and `ccParty::InitParty` ([`Carry::log_in`]).
pub(crate) fn log_in(iso: &std::path::Path, carry: &mut Carry, frames: u32) {
    carry.scene.log_in(&mut carry.state.save);
    carry.state.load_gcmn();
    carry.load_gcmn();
    let state = &mut carry.state;
    let done = crate::open_disc(iso).map_err(|e| e.to_string()).and_then(|mut disc| {
        let v = disc.volume().map_err(|e| e.to_string())?;
        piney_fieldui::newgame::setup_new_game(state, &mut disc).map_err(|e| e.to_string())?;
        let server = carry.scene.server;
        let tables = piney_data::area::AreaTables::of(v);
        let flag71 = piney_data::area::flag71(&state.save);
        let count = frames.wrapping_add(NEW_GAME_FRAMES);
        let (code, field_rand) = piney_data::area::world_man_init(tables, count, server, flag71);
        state.main.field_rand = field_rand;
        let code = code.ok_or("WORLD_MAN::Init: a word its tables lack")?;
        let flags = piney_data::area::AreaFlags::of(tables, &state.save);
        let world_man = carry.world_man.init(&code, tables, flags);
        carry.world_man = world_man;
        Ok(())
    });
    if let Err(e) = done {
        tracing::warn!("ccSetupNewGame: {e}");
    }
    carry.log_in();
}

/// `ccSetupNewGame`'s frames before `WORLD_MAN::Init` reads
/// `ccSys.count`: `ccBreathThread(2)`, then one in its wait for GCMN.PRG
/// (the loader starts after the first test; the port's load takes no
/// longer).
const NEW_GAME_FRAMES: u32 = 3;

/// What a mode asked of the session with `ccGame::ChangeRequest` (INF
/// main 0x001671e0): every change goes through
/// [`Session::change_request`].
#[derive(Clone, Debug, PartialEq)]
enum Change {
    /// `ChangeRequest(num)`: another mode, set up at once (from the title
    /// after `DESKTOP.PRG`'s load).
    Mode(i32),
    /// Mode 6's own `ChangeRequest(6, 7)`: The World's next scene, set up
    /// once the fade out over this one is drawn.
    Scene(SceneTo),
}

impl From<SceneTo> for Change {
    fn from(to: SceneTo) -> Self {
        Change::Scene(to)
    }
}

/// Frames between the title's `ChangeRequest` and the desktop's setup:
/// `ccThMother` loads `DESKTOP.PRG` from the disc meanwhile, with the
/// screen black and the sound task still stepping the title's music fade
/// (nine frames, three of them before the request). Not measured; long
/// enough for the fade to finish, as the disc's load is.
const LOAD_FRAMES: u32 = 8;

/// `ccAddPlayTime`'s limit: 0x0cdfe5c4 sixtieths, 999:59:59.
const PLAY_TIME_MAX: i32 = 0x0cdf_e5c4;

/// Where a session made from a save and an event task starts
/// ([`Session::resume`]).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub enum Resume {
    /// `ccSetupDesktop`.
    Desktop,
    /// `ccSetupToppage`: the top page and the board.
    Board,
    /// Log in's `ccSetupNewGame`, then mode 6.
    World(Box<InWorld>),
}

/// Mode 6 in `scene`: Mac Anu for area 0, else a field or dungeon of
/// `world_man`'s area, the party `spcs` (a new game's when None).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct InWorld {
    pub scene: piney_world::area::Scene,
    pub world_man: Option<piney_world::area::WorldMan>,
    pub spcs: Option<piney_world::chara::party::Spcs>,
}

impl Session {
    /// A session with no mode yet.
    fn bare(iso: PathBuf, archive: Arc<Archive>, scripts: bool, card: Option<PathBuf>, name_entry: bool) -> Self {
        let volume = crate::open_disc(&iso).and_then(|mut d| d.volume()).unwrap_or_default();
        let mut listeners = piney_events::Events::default();
        listeners.raise(piney_events::Event::VolumeStarted { volume });
        Session {
            env: ModeEnv { iso, archive, volume, scripts, card, name_entry },
            stage: Stage::Gone,
            events: Vec::new(),
            loading: None,
            desktop_run: false,
            area: None,
            card_position: (0, 0),
            carry: Carry::power_on(volume),
            leaving: None,
            pending: None,
            refused: None,
            shown: None,
            load_disp: None,
            at_load: false,
            load_started: false,
            options: SessionOptions { voice: crate::mode::voice_given(volume, None), ..Default::default() },
            hold: 0,
            god: false,
            flight: fly::Flight::default(),
            codex: None,
            hud: crate::mode::Hud::default(),
            wide: false,
            rules: piney_rules::Config::default(),
            hands: Default::default(),
            rule_lines: Vec::new(),
            looks: piney_render::Looks::default(),
            looks_asked: None,
            replaced: false,
            sys_frames: 0,
            logos_played: 0,
            settings_path: None,
            settings: None,
            settings_stage: u8::MAX,
            pause_flag: false,
            pause: None,
            game_fade: Default::default(),
            last_shown: None,
            pause_font: None,
            paper: None,
            listeners,
        }
    }

    /// An event the session's own code raises: into the frame being
    /// listened to, else held for the next.
    fn raise(&mut self, e: piney_events::Event) {
        if piney_events::listening() {
            piney_events::raise(e);
        } else {
            self.listeners.raise(e);
        }
    }

    /// `ccSetupGameCtrl`'s scene told: a new one entered, or another floor
    /// of the same dungeon (a room of it, nothing).
    fn tell_scene(&mut self, save: &SaveData) {
        use piney_events::{Event as E, Floor};
        use piney_world::area::kind;
        let s = self.scene();
        let floor = (s.area == kind::DUNGEON)
            .then(|| Floor { dungeon: s.dungeon.clamp(0, 255) as u8, floor: s.floor.clamp(0, 255) as u8 });
        let e = match floor {
            _ if s.changed() => E::Entered { place: self.place(save), floor },
            Some(floor) if s.floor != s.floor_prev => E::FloorChanged { floor },
            _ => return,
        };
        self.raise(e);
    }

    /// Where the scene is: a town; an area its words make, whose story
    /// area (or 0, a generated one) is the field's, on the story area's own
    /// server (`EVENTAREA_INFO.server`) or the scene's; else a story place
    /// of its own (a story map, an arena keeps the last area's `WORLD_MAN`).
    fn place(&self, save: &SaveData) -> piney_events::Place {
        use piney_events::Place;
        use piney_world::area::kind;
        let s = self.scene();
        let story = || Place::Story(s.field.clamp(0, i32::from(u16::MAX)) as u16);
        if s.area == kind::TOWN {
            return piney_data::world::Town::from_index(s.town).map_or_else(story, Place::Town);
        }
        let tables = piney_data::area::AreaTables::of(self.env.volume);
        let info = (s.field > 0).then(|| tables.event_area_info(s.field, piney_data::area::flag71(save))).flatten();
        let server = piney_data::world::Server::from_index(info.map_or(s.server, |i| i.server));
        let wm = self.world_man();
        match server {
            Some(server)
                if matches!(s.area, kind::FIELD | kind::DUNGEON)
                    && wm.event == s.field.max(0)
                    && wm.words.iter().all(|&w| w >= 0) =>
            {
                let story = u16::try_from(s.field).ok().filter(|&n| n > 0);
                Place::Area { server, words: wm.words, story }
            }
            _ => story(),
        }
    }

    /// The frame's events (those the session held, then `raised`) told to
    /// whoever listens, with the save the stage holds.
    fn tell(&mut self, raised: &[piney_events::Raised]) {
        let Session { listeners, stage, env: ModeEnv { volume, .. }, sys_frames, .. } = self;
        let stage: &Stage = stage;
        let save = move || match stage {
            Stage::Desktop(d) => d.save(),
            Stage::TopPage(t) => t.save(),
            Stage::Area(a) => Some(a.save()),
            Stage::Title(t) => Some(t.demo.save()),
            Stage::Gone => None,
        };
        let at = piney_events::Frame(u64::from(*sys_frames));
        listeners.tell(at, raised, || piney_events::View::new(*volume, save()));
    }

    /// Not the game's: whether a rule listens to what is raised in The
    /// World (docs/port/rules.md, the hooks the events make).
    fn rules_hear(&self) -> bool {
        let Stage::Area(a) = &self.stage else { return false };
        let rules = &a.world().state().rules;
        piney_rules::happened::HOOKS.into_iter().any(|k| rules.listening(k))
    }

    /// What was `raised` in a frame of The World told to the rules.
    fn tell_rules(&mut self, raised: &[piney_events::Raised]) {
        if let Stage::Area(a) = &mut self.stage {
            a.world_mut().rules_happened(raised);
        }
    }

    /// The save of the stage that holds one: the desktop's, the board's,
    /// The World's (not the title's, which Load replaces).
    fn save_mut(&mut self) -> Option<&mut SaveData> {
        match &mut self.stage {
            Stage::Desktop(d) => d.save_mut(),
            Stage::TopPage(t) => t.save_mut(),
            Stage::Area(a) => Some(a.save_mut()),
            Stage::Title(_) | Stage::Gone => None,
        }
    }

    /// `ccAddPlayTime` (main 0x00167740), which `main` calls every frame
    /// of its loop: `saveData.playTime` plus the frame rate (vertical
    /// blanks a frame), held at 0x0cdfe5c4. `gameCntStop` holds it only
    /// inside a card write, which ends within its frame. The title's save
    /// is left: New Game resets the time (`ccResetPlayTime`) and Load
    /// replaces it.
    fn add_play_time(&mut self) {
        let rate = Mode::frame_rate(self) as i32;
        if let Some(s) = self.save_mut() {
            let t = s.play_time().wrapping_add(rate).min(PLAY_TIME_MAX);
            s.set_i32(offset::PLAY_TIME, t);
        }
        // `ccGame.gameCnt`, on the scene a field or dungeon holds until it
        // hands it over, else on the session's.
        match &mut self.stage {
            Stage::Area(a) => a.add_play_time(rate),
            _ => self.carry.scene.add_play_time(rate),
        }
    }

    /// `ccGame`'s scene: the World's while one runs, else the carry's.
    pub(crate) fn scene(&self) -> piney_world::area::Scene {
        match &self.stage {
            Stage::Area(a) => a.world().scene(),
            _ => self.carry.scene,
        }
    }

    /// `WORLD_MAN`: the World's while one runs, else the carry's.
    fn world_man(&self) -> piney_world::area::WorldMan {
        match &self.stage {
            Stage::Area(a) => *a.world().world_man(),
            _ => self.carry.world_man,
        }
    }

    /// The stage as a mode, but the title's (its demo is not one).
    fn stage_mode_mut(&mut self) -> Option<&mut dyn Mode> {
        match &mut self.stage {
            Stage::Desktop(d) => Some(d.as_mut()),
            Stage::TopPage(t) => Some(t.as_mut()),
            Stage::Area(a) => Some(a.as_mut()),
            Stage::Title(_) | Stage::Gone => None,
        }
    }

    /// The mother's playing test: the mode's set-up returned with
    /// `eventMng.enablePhase` 4 ([`Mode::in_play`]); never the title (no
    /// `ccEnableThEvent`), nor from a `ChangeRequest` (`ccDisableThEvent`).
    fn stage_playing(&self) -> bool {
        let playing = match &self.stage {
            Stage::Desktop(d) => d.in_play(),
            Stage::TopPage(t) => t.in_play(),
            Stage::Area(a) => a.in_play(),
            Stage::Title(_) | Stage::Gone => false,
        };
        playing && self.leaving.is_none() && self.loading.is_none()
    }
}

impl Session {
    /// The run's options ([`SessionOptions`]) for this session.
    pub fn with_options(mut self, options: SessionOptions) -> Self {
        self.options = SessionOptions { voice: crate::mode::voice_given(self.env.volume, options.voice), ..options };
        self
    }

    /// One frame of `ccThMother` and the mode, as [`Mode::step`] runs it
    /// with its events collected.
    fn frame(&mut self, pad: &Pad) -> Frame {
        self.ask_looks();
        self.sys_frames = self.sys_frames.wrapping_add(1);
        match &mut self.stage {
            Stage::Area(a) => {
                a.set_hud(self.hud);
                a.set_sys_frames(self.sys_frames);
            }
            Stage::Desktop(d) => d.set_sys_frames(self.sys_frames),
            _ => {}
        }
        // `ccLoadResourceFL` comes after the set-up's passes at phases 0
        // and 2 (`ccEnableThEvent(2)` waits at 0x00168f94), so a pass's
        // streams play before the load and its display.
        self.at_load |= match &self.stage {
            Stage::Area(a) => a.setup().passes_made(),
            _ => true,
        };
        // `--dvd`: the new scene's files still loading; only the loading
        // display runs.
        // The hold is in vertical blanks; a game frame takes `frameRate`.
        if self.hold > 0 && self.at_load {
            self.hold = self.hold.saturating_sub(Mode::frame_rate(self).max(1));
            let mut frame = Frame::new();
            if let Some(ld) = &mut self.load_disp
                && ld.frame(false)
            {
                ld.draw(&mut frame);
            }
            return frame;
        }
        if let Some((num, left)) = self.loading {
            if left > 0 {
                self.loading = Some((num, left - 1));
                return Frame::new();
            }
            self.loading = None;
            if let Err(e) = self.change_mode(num) {
                tracing::warn!("{e}");
            }
        }
        // ccThMother (priority 2) first: its pause holds the screen.
        if let Some(frame) = self.mother_pause(pad) {
            self.add_play_time();
            return frame;
        }
        let mut change = None;
        let frame = match &mut self.stage {
            Stage::Title(t) => 'title: {
                // `PlayOpeningStream` holds the title's task until the
                // stream ends, flashing over it.
                if let Some(p) = &mut t.stream {
                    if let (frame, true) = p.frame() {
                        t.demo.stream_tick(pad, frame);
                    }
                    match p.step(pad, &mut t.state.main.gens.rand, &mut self.events) {
                        Some(mut frame) => {
                            t.demo.stream_fade(&mut frame);
                            break 'title frame;
                        }
                        None => t.stream = None,
                    }
                }
                // `ccDecodeMpeg` holds the title's task until the movie ends.
                if let Some(p) = &mut t.movie {
                    match p.step(pad, t.demo.save()) {
                        Played::Showing(frame) => break 'title frame,
                        Played::Ended => {}
                        Played::Skipped => t.demo.movie_skipped(),
                    }
                    t.movie = None;
                    self.events.push(Event::MovieAudioStop);
                }
                let frame = t.demo.step(pad);
                for r in t.demo.take_requests() {
                    match r {
                        Request::Se(n) => self.events.push(Event::Se(n)),
                        Request::SqPlay(n) => self.events.push(Event::SqPlay(n)),
                        Request::SqStop(n) => self.events.push(Event::SqStop(n)),
                        Request::SqFade { seq, volume, time, mode } => {
                            self.events.push(Event::SqFade { seq, volume, time, mode })
                        }
                        Request::MainVolume(v) => self.events.push(Event::MainVolume(i32::from(v))),
                        Request::ChangeMode { num, .. } => change = Some(num),
                        // Option's system menu, as on the desktop.
                        Request::Menu(r) => self.events.extend(desktop::event(&r)),
                        // `LoadGame` ends with `SetSoundEnv`: the loaded
                        // save's volumes. CONVERT's `ConvGame` calls it.
                        Request::LoadGame | Request::ConvGame => {
                            // The options kept across the parts win over
                            // the loaded save's.
                            if let Some(s) = self.settings.filter(|_| self.settings_path.is_some()) {
                                s.apply(t.demo.save_mut(), self.env.volume);
                            }
                            let save = t.demo.save();
                            self.events.push(Event::Volumes {
                                main: i32::from(save.i16(offset::MAIN_VOL)),
                                se: i32::from(save.i16(offset::SE_VOL)),
                                bgm: i32::from(save.i16(offset::BGM_VOL)),
                                output: i32::from(save.i16(offset::OUTPUT)),
                            });
                            self.events.push(crate::mode::display_offset(save));
                        }
                        Request::Movie { path, audio } => {
                            match Playing::open(&self.env.iso, path, audio, &mut self.events) {
                                Ok(p) => t.movie = Some(p),
                                // Counted as played.
                                Err(e) => tracing::warn!("{e}"),
                            }
                        }
                        // `PlayOpeningStream`: the intro, stream 0. A
                        // stream that does not start counts as played.
                        Request::Stream { num, .. } => {
                            // The title's own copy of the save, the game's `rand()`.
                            let (save, rand) = (t.demo.save(), &mut t.state.main.gens.rand);
                            let voice = self.options.voice;
                            let started = usize::try_from(num).map_err(|_| format!("stream {num}")).and_then(|n| {
                                StreamPlayer::start(
                                    &self.env.iso,
                                    n,
                                    save,
                                    voice,
                                    rand,
                                    self.desktop_run,
                                    &mut self.events,
                                )
                            });
                            match started {
                                Ok(p) => t.stream = Some(p),
                                Err(e) => tracing::warn!("{e}"),
                            }
                        }
                        // `NewGame` is applied inside the title.
                        Request::MenuDisplay(_) => {}
                        other => tracing::debug!("title asks: {other:?}"),
                    }
                }
                frame
            }
            Stage::Desktop(d) => {
                let frame = d.step(pad);
                for e in d.take_events() {
                    match e {
                        Event::ChangeMode { num, .. } => change = Some(num),
                        e => self.events.push(e),
                    }
                }
                frame
            }
            Stage::Area(a) => {
                let frame = a.step(pad);
                a.world_mut().keep_well(self.god);
                let events = a.take_events();
                change = self.world_events(events);
                frame
            }
            Stage::TopPage(t) => {
                let frame = t.step(pad);
                // Log in asks for 5, the area, then 6 in one frame; the
                // last request is the one taken.
                for e in t.take_events() {
                    match e {
                        Event::ChangeMode { num, .. } => change = Some(num),
                        Event::ChangeArea { area, town } => self.area = Some((area, town)),
                        e => self.events.push(e),
                    }
                }
                frame
            }
            Stage::Gone => Frame::new(),
        };
        if let Some(on) = self.stage_mode_mut().and_then(|m| m.take_pause_write()) {
            self.pause_flag = on;
        }
        if self.stage_mode_mut().is_some_and(|m| m.take_gcmn_load()) {
            self.carry.load_gcmn();
        }
        self.add_play_time();
        if let Some(num) = change {
            self.change_request(Change::Mode(num));
        }
        // `ccSetupGameCtrl`'s fade out over the scene that asked for the
        // change, its tasks still running under it; then the next scene.
        // ChangeRequest(6, 7) calls ccLayer::OffFlipExcept (main
        // 0x00108830): every layer but the fade's stops flipping, and
        // AddAll sends each one's last list again, so the screen holds the
        // picture of the frame before the request (the tasks' new draws go
        // unseen: a door's ChangeBlock has already put Kite in the next
        // block, the church's nave).
        let mut frame = frame;
        self.rules_screen(&mut frame);
        if self.leaving.is_none() {
            self.wide = matches!(&self.stage, Stage::Area(a) if a.own_frame());
        }
        if let Some(k) = self.leaving {
            let held = self.shown.get_or_insert_with(|| frame.clone());
            frame = held.clone();
            let mut ctx = piney_desktop::draw::anm::Ctx::new(piney_desktop::draw::view::View::default());
            piney_desktop::draw::fade::draw_on(
                &mut ctx,
                piney_world::draw::FADE_LAYER,
                0,
                0x8000_0000,
                k,
                piney_world::FADE_FRAMES,
            );
            frame.cmds.extend(ctx.finish().cmds);
            if k + 1 < piney_world::FADE_FRAMES {
                self.leaving = Some(k + 1);
            } else {
                self.leaving = None;
                self.shown = None;
                if let Err(e) = self.change_scene() {
                    tracing::warn!("{e}");
                }
            }
        } else if matches!(self.stage, Stage::Area(_)) {
            self.shown = Some(frame.clone());
        } else {
            self.shown = None;
        }
        // ccLoadDispTh (priority 17) over the new scene, from the load.
        if let Some(ld) = self.load_disp.as_mut()
            && self.at_load
        {
            if ld.frame(self.load_started) {
                ld.draw(&mut frame);
            } else {
                self.load_disp = None;
            }
        }
        self.keep_settings();
        self.last_shown = self.stage_playing().then(|| frame.clone());
        frame
    }
}

impl Mode for Session {
    fn set_hud(&mut self, hud: crate::mode::Hud) {
        self.hud = hud;
    }

    fn set_rules(&mut self, config: &piney_rules::Config) {
        self.rules.clone_from(config);
    }

    fn set_hands(&mut self, hands: &piney_rules::sign::Hands) {
        self.hands.clone_from(hands);
    }

    fn looks(&self) -> piney_render::Looks {
        self.looks.clone()
    }

    fn session(&mut self) -> Option<&mut Session> {
        Some(self)
    }

    /// A frame, and what the game raised in it told to whoever listens and
    /// to the rules (nothing collected when no one does).
    fn step(&mut self, pad: &Pad) -> Frame {
        self.configure_states();
        let pad = &self.flown(pad);
        let listening = self.listeners.listen(self.rules_hear());
        let mut frame = self.frame(pad);
        self.flight_written(&mut frame);
        if self.wide {
            frame.widen(self.hud.margin);
        }
        let raised = listening.finish();
        self.tell(&raised);
        self.tell_rules(&raised);
        self.rules_set();
        frame
    }

    fn listeners(&mut self) -> Option<&mut piney_events::Events> {
        Some(&mut self.listeners)
    }

    fn hook(&mut self, name: &str) -> bool {
        match &mut self.stage {
            Stage::Area(a) => a.hook(name),
            _ => false,
        }
    }

    fn console(&mut self, line: &str) -> String {
        self.console_line(line)
    }

    fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    fn vibration(&mut self) -> Option<bool> {
        // The title's save is its demo's (the Option pages write it).
        if let Stage::Title(t) = &self.stage {
            return Some(t.demo.save().u8(offset::VIBRATION) != 0);
        }
        self.save_mut().map(|s| s.u8(offset::VIBRATION) != 0)
    }

    fn save_copy(&mut self) -> Option<SaveData> {
        if let Stage::Title(t) = &self.stage {
            return Some(t.demo.save().clone());
        }
        self.save_mut().map(|s| s.clone())
    }

    #[cfg(test)]
    fn by_value(&mut self) -> Vec<Vec<u8>> {
        let mut out: Vec<Vec<u8>> = self.save_copy().map(|s| s.record().to_vec()).into_iter().collect();
        if let Stage::Area(a) = &self.stage {
            out.extend(a.by_value());
        }
        out
    }

    fn motion_camera(&self) -> Option<glam::Mat4> {
        let Stage::Area(a) = &self.stage else { return None };
        Some(piney_world::draw::screen(&a.world().camera().world_screen))
    }

    fn deck_follow_target(&self) -> Option<glam::Vec3> {
        use piney_world::camera::{CamId, kind};
        let Stage::Area(a) = &self.stage else { return None };
        let camera = a.world().camera();
        let active = camera.list.active();
        if camera.list.id() != CamId::Field || active.kind != kind::FOLLOW || camera.puppet_show {
            return None;
        }
        let [x, y, z, _] = active.view.map(f32::from_bits);
        let target = glam::Vec3::new(x, y, z);
        target.is_finite().then_some(target)
    }

    fn deck_movement(&self) -> Option<crate::town_bench::live::Movement> {
        let Stage::Area(a) = &self.stage else { return None };
        let mut m = crate::town_bench::live::Movement::default();
        if let Some(npcs) = a.world().cast().npcs() {
            for (i, n) in npcs.iter().take(m.npcs.len()).enumerate() {
                if n.core().entry.disp_sw {
                    let [x, y, _, _] = n.core().ch.pos.map(f32::from_bits);
                    m.npcs[i] = Some([x, y]);
                }
            }
        }
        for (i, b) in a.ui().ctrl.chat.slots.iter().enumerate() {
            if b.cf > 0 {
                m.chat[i] = Some((b.who, b.scope[0], b.scope[1]));
            }
        }
        Some(m)
    }
    fn deck_nearby(&self) -> Option<([f32; 2], usize, Option<u32>)> {
        let Stage::Area(a) = &self.stage else { return None };
        let w = a.world();
        // The world is Z-up. Ground distance uses X and Y.
        let [x, y, _, _] = w.kite().pos().map(f32::from_bits);
        let mut count = 0;
        let mut closest = f32::INFINITY;
        if let Some(npcs) = w.cast().npcs() {
            for n in npcs.iter().filter(|n| n.core().entry.disp_sw) {
                let [nx, ny, _, _] = n.core().ch.pos.map(f32::from_bits);
                count += 1;
                closest = closest.min((nx - x).powi(2) + (ny - y).powi(2));
            }
        }
        Some(([x, y], count, closest.is_finite().then(|| closest.sqrt().round() as u32)))
    }

    // Gate pages animate the world while ordinary field interpolation is
    // suspended. Use a distinct scene key per page, including on return.
    fn gate_scene(&self) -> Option<crate::deck::Scene> {
        let Stage::Area(a) = &self.stage else { return None };
        if self.motion_context() != Err("menu") || a.scene_change().is_some() || self.archive().is_some() {
            return None;
        }
        let menu = a.ui().menu_type();
        if !matches!(menu, 28 | 57..=61) {
            return None;
        }
        let s = a.world().scene();
        if s.area != 0 {
            return None;
        }
        Some([-menu, s.server, s.town, s.field, s.dungeon, s.floor])
    }
    fn motion_context(&self) -> Result<crate::deck::Scene, &'static str> {
        if self.loading.is_some() {
            return Err("loading");
        }
        if self.leaving.is_some() {
            return Err("leaving");
        }
        let Stage::Area(a) = &self.stage else { return Err("outside_area") };
        if !self.stage_playing() {
            return Err("setup");
        }
        if self.pause.is_some() {
            return Err("pause");
        }
        if self.frame_rate() != 2 {
            return Err("native_rate");
        }
        if a.ui().menu_type() != -1 {
            return Err("menu");
        }
        if a.scene_change().is_some() {
            return Err("transition");
        }
        if self.archive().is_some() {
            return Err("stream");
        }
        let s = a.world().scene();
        Ok([s.area, s.server, s.town, s.field, s.dungeon, s.floor])
    }

    fn frame_rate(&self) -> u32 {
        match &self.stage {
            Stage::Title(t) => t.demo.frame_rate(),
            Stage::Desktop(d) => d.frame_rate(),
            Stage::TopPage(t) => t.frame_rate(),
            Stage::Area(a) => a.frame_rate(),
            Stage::Gone => 1,
        }
    }

    fn archive(&self) -> Option<Arc<Archive>> {
        match &self.stage {
            Stage::Title(t) => t.stream.as_ref().map(StreamPlayer::archive),
            Stage::Desktop(d) => d.archive(),
            Stage::TopPage(t) => t.archive(),
            Stage::Area(a) => a.archive(),
            Stage::Gone => None,
        }
    }

    fn title(&self) -> String {
        match &self.stage {
            Stage::Title(t) => match &t.stream {
                Some(p) => format!("title - {}", p.status()),
                None => format!("title - {}", t.demo.status()),
            },
            Stage::Desktop(d) => d.title(),
            Stage::TopPage(t) => t.title(),
            Stage::Area(a) => a.title(),
            Stage::Gone => String::new(),
        }
    }
}

#[cfg(test)]
mod tests;
