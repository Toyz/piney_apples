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
use piney_draw::Frame;
use piney_event::vm::Vm;
use piney_input::Pad;
use piney_world::carry::Carry;
use piney_world::{Arrival, World};

use crate::host::stream::StreamPlayer;
use crate::mode::area::AreaMode;
use crate::mode::desktop::{self, DesktopMode};
use crate::mode::toppage::TopPageMode;
use crate::mode::{Event, Mode, SceneTo};
use piney_data::store::Table;

/// `ccGame::ChangeRequest` numbers.
mod request {
    pub const RESET: i32 = 1;
    pub const TITLE: i32 = 2;
    pub const DESKTOP: i32 = 3;
    pub const TOPPAGE: i32 = 4;
    pub const NEW_GAME: i32 = piney_world::area::NEW_GAME_MODE;
    pub const GAME_CTRL: i32 = piney_world::area::GAME_CTRL_MODE;
}

/// The title, with the save and event task it will hand on.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Title {
    demo: Demo,
    state: SaveState,
    vm: Option<Vm>,
    /// A movie the title waits on.
    movie: Option<Playing>,
    /// The intro stream it waits on (`PlayOpeningStream`).
    stream: Option<StreamPlayer>,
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
    iso: PathBuf,
    archive: Arc<Archive>,
    scripts: bool,
    card: Option<PathBuf>,
    /// New Game's name entry runs (false keeps the default names).
    name_entry: bool,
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
    /// `--dvd`'s disc timing, when on ...
    dvd: Option<crate::extra::dvd::Dvd>,
    /// ... the vertical blanks the new scene waits for the files it reads
    /// anew (the carry's resident files hold the last set-up's), under the
    /// loading display (each frame takes its `frameRate`).
    hold: u32,
    /// The console's `god`: the party at full HP and SP every frame.
    god: bool,
    /// The console's `items`: the volume's reference, built at the first.
    codex: Option<piney_codex::Codex>,
    /// Not the game's: the HUD's size ([`Mode::set_hud`]), handed to the
    /// field UI every frame.
    hud: crate::mode::Hud,
    /// Not the game's: the rules' switches and settings ([`Mode::set_rules`]),
    /// handed to the stage's save state every frame.
    rules: piney_rules::Config,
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
    game_fade: piney_demo::fade::ScFade,
    last_shown: Option<Frame>,
    /// `fontSys` and the volume's two pause texts, made at the first pause.
    pause_font: Option<(piney_desktop::draw::sprite::Sprite, [Vec<u8>; 2])>,
    /// Not the game's: the disc's volume, and whoever listens to what
    /// happens in play (piney-events), told at each frame's end.
    volume: piney_data::volume::Volume,
    listeners: piney_events::Events,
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
        let crisis = state.save.u8(offset::CRISIS) != 0;
        let dungeon_flag = piney_world::area::dungeon_flag(tables, &state.save);
        let world_man = carry.world_man.init(&code, tables, crisis, dungeon_flag);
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
            iso,
            archive,
            scripts,
            card,
            name_entry,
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
            dvd: crate::extra::dvd::get(),
            hold: 0,
            god: false,
            codex: None,
            hud: crate::mode::Hud::default(),
            rules: piney_rules::Config::default(),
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
            volume,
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
        let tables = piney_data::area::AreaTables::of(self.volume);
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
    fn tell(&mut self, raised: &[piney_events::Event]) {
        let Session { listeners, stage, volume, sys_frames, .. } = self;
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

    /// Power on: the boot, then the title with its logos.
    #[cfg(test)]
    pub fn new(
        iso: PathBuf,
        archive: Arc<Archive>,
        scripts: bool,
        card: Option<PathBuf>,
        name_entry: bool,
    ) -> Result<Self, String> {
        Session::after_logos(iso, archive, scripts, card, name_entry, 0, None)
    }

    /// Power on after a launcher that played the first `played` of the
    /// logo movies (`piney_demo::names::LOGO_MOVIES`): the title's logos
    /// start at the next.
    pub fn after_logos(
        iso: PathBuf,
        archive: Arc<Archive>,
        scripts: bool,
        card: Option<PathBuf>,
        name_entry: bool,
        played: i32,
        settings: Option<PathBuf>,
    ) -> Result<Self, String> {
        let mut session = Session::bare(iso, archive, scripts, card, name_entry);
        session.logos_played = played;
        session.settings_path = settings;
        session.stage = session.boot_title(true)?;
        session.title_sound();
        if let Stage::Title(t) = &session.stage {
            session.events.push(crate::mode::display_offset(&t.state.save));
        }
        Ok(session)
    }

    /// Straight into The World on `state` (a new game's save) with the event
    /// task `vm`, in `scene`: the town (area 0) or a field of `world_man`'s
    /// area.
    pub fn in_world(
        iso: PathBuf,
        archive: Arc<Archive>,
        card: Option<PathBuf>,
        state: SaveState,
        vm: Option<Vm>,
        scene: piney_world::area::Scene,
        world_man: Option<piney_world::area::WorldMan>,
    ) -> Result<Self, String> {
        let mut session = Session::bare(iso, archive, false, card, false);
        session.resume_in(state, vm, Resume::World(Box::new(InWorld { scene, world_man, spcs: None })))?;
        Ok(session)
    }

    /// A game resumed on `state` with the event task `vm` (the story's start
    /// points, `crate::mode::start`): the desktop, the board or The World, the
    /// desktop counted as run since power-on.
    pub fn resume(
        iso: PathBuf,
        archive: Arc<Archive>,
        card: Option<PathBuf>,
        state: SaveState,
        vm: Vm,
        at: Resume,
    ) -> Result<Self, String> {
        let mut session = Session::bare(iso, archive, true, card, false);
        session.resume_in(state, Some(vm), at)?;
        Ok(session)
    }

    fn resume_in(&mut self, state: SaveState, vm: Option<Vm>, at: Resume) -> Result<(), String> {
        self.desktop_run = true;
        self.stage = match at {
            Resume::Desktop => self.enter_desktop(state, vm, piney_desktop::FRAME_RATE)?,
            Resume::Board => {
                Stage::TopPage(Box::new(TopPageMode::enter(&self.iso.clone(), self.archive.clone(), state, vm)?))
            }
            Resume::World(w) => {
                let InWorld { scene, world_man, spcs } = *w;
                self.carry.state = state;
                log_in(&self.iso, &mut self.carry, self.sys_frames);
                let state = self.carry.lend_state();
                self.area = Some((scene.area, scene.town));
                self.carry.scene = scene;
                if let Some(wm) = world_man {
                    self.carry.world_man = wm;
                }
                if let Some(spcs) = spcs {
                    self.carry.gcmn.spcs = spcs;
                }
                self.carry.gcmn.spcs.store_as_built(&state.save);
                self.world_stage(state, vm, false)?
            }
        };
        Ok(())
    }

    /// Mode 6 for the session's scene: Mac Anu for area 0, else a field or
    /// dungeon. `faded`: the scene before has drawn the fade out.
    fn world_stage(&mut self, state: SaveState, vm: Option<Vm>, faded: bool) -> Result<Stage, String> {
        self.put_up_load_disp();
        // What the set-up reads, timed as the disc would take (`--dvd`).
        piney_data::archive::record();
        let before = self.carry.resident.files.clone();
        let mut stage = self.enter_world(state, vm, faded);
        let files = piney_data::archive::recorded();
        // loadCheck: no card when the scene reads nothing the last did not,
        // as an event's `scene -2` setting the same town up again.
        if files.keys().all(|f| before.contains(f)) {
            self.load_disp = None;
        }
        if let Some(dvd) = self.dvd {
            self.hold = dvd.vblanks(&files, &before);
        }
        let resident = match &mut stage {
            Ok(Stage::Area(a)) => &mut a.world_mut().carry_mut().resident,
            _ => &mut self.carry.resident,
        };
        resident.files = files.into_keys().collect();
        stage
    }

    fn enter_world(&mut self, mut state: SaveState, vm: Option<Vm>, faded: bool) -> Result<Stage, String> {
        self.restock(&mut state);
        let mut disc = crate::open_disc(&self.iso).map_err(|e| format!("{}: {e}", self.iso.display()))?;
        let scene = self.carry.scene;
        let at = Arrival { frames: self.sys_frames, faded };
        // The World holds the carry while the scene runs (Session::scene
        // and world_man read it there); a power-on one stands in.
        let mut carry = std::mem::replace(&mut self.carry, Carry::power_on(self.volume));
        carry.state = state;
        let world = World::enter(&mut disc, self.archive.clone(), carry, at).map_err(|(e, carry)| {
            self.carry = *carry;
            format!("area {} town {} field {} dungeon {}: {e}", scene.area, scene.town, scene.field, scene.dungeon)
        })?;
        let mut a = AreaMode::enter(&self.iso, &self.archive.clone(), world, vm)?;
        a.set_card(self.card.as_deref(), self.card_position);
        self.tell_scene(a.save());
        Ok(Stage::Area(Box::new(a)))
    }

    /// `ccSetupGameCtrl`'s `SetSpcItemTown` and `SetTradeItemTown` for the
    /// scene being set up ([`piney_world::area::Scene::restock`]), drawing
    /// from the game's one `rand()` as the last mode left it.
    fn restock(&mut self, state: &mut SaveState) {
        match crate::open_disc(&self.iso).and_then(|mut d| d.volume()) {
            Ok(v) => {
                let scene = &self.carry.scene;
                scene.restock().apply(&mut state.save, v, scene.server, &mut state.main.gens.rand);
            }
            Err(e) => tracing::warn!("the restock: {e}"),
        }
    }

    /// `ccFileListLoad`'s `ccLoadDispInit` for the scene being set up
    /// ([`crate::host::loaddisp::kind`]): the gate hack's stream (`setupMode`)
    /// plays instead of any card.
    fn put_up_load_disp(&mut self) {
        use crate::host::loaddisp::{LoadDisp, kind};
        let no_field = self.carry.world_man.no_field();
        (self.at_load, self.load_started) = (false, false);
        self.load_disp = kind(&self.carry.scene, no_field, self.carry.setup_mode).map(|k| {
            let mut disc = crate::open_disc(&self.iso).ok();
            let v = disc.as_mut().and_then(|d| d.volume().ok()).unwrap_or(piney_data::volume::Volume::Inf);
            let tables = piney_data::area::AreaTables::of(v);
            let word = |id: i32| tables.word_by_id(id).map_or("", |w| w.text);
            let ids = self.carry.world_man.words;
            let words = ids.map(word);
            LoadDisp::new(k, &self.archive, v, &self.carry.scene, words)
        });
    }

    /// The change of scene once its fade out is drawn: the old mode 6 left,
    /// the next set up.
    fn change_scene(&mut self) -> Result<(), String> {
        let stage = std::mem::replace(&mut self.stage, Stage::Gone);
        // gcmn stays resident through mode 6: its menu lists go on.
        let (mut state, vm, globals) = match stage {
            Stage::Area(a) => {
                let globals = a.ui().globals();
                let (state, vm) = self.leave_area(*a);
                (state, vm, globals)
            }
            other => {
                self.stage = other;
                return Err("a change of scene outside The World".into());
            }
        };
        match self.pending.take() {
            Some(SceneTo::Words(words)) => {
                let server = self.carry.scene.server;
                match crate::mode::area::set_generate_code(&self.iso, words, server, &state.save) {
                    Ok((wm, go)) => {
                        crate::mode::area::sim_field_rand(&self.iso, Some(words), 0, server, &mut state);
                        self.carry.world_man = wm.keeping_own(&self.carry.world_man);
                        self.carry.scene.go(go, &mut state.save);
                    }
                    Err(e) => tracing::warn!("{e}"),
                }
            }
            Some(SceneTo::Story(c)) => self.story_scene(&c, &mut state),
            // The scene holds the change it made.
            Some(SceneTo::Made(_)) | None => {}
        }
        self.stage = self.world_stage(state, vm, true)?;
        if let Stage::Area(a) = &mut self.stage {
            a.ui_mut().set_globals(globals);
        }
        Ok(())
    }

    /// Mode 6 left ([`AreaMode::leave`]): the carry for the next scene,
    /// the save and the event task.
    fn leave_area(&mut self, a: AreaMode) -> (SaveState, Option<Vm>) {
        let (vm, carry) = a.leave();
        self.carry = carry;
        (self.carry.lend_state(), vm)
    }

    /// Mode 6 left for mode `num`: as [`Session::leave_area`] after
    /// `ChangeRequest(num)`'s `InitScene`
    /// ([`piney_world::area::Scene::change_request`]), so
    /// `WORLD_MAN::Quit` (INF main 0x0019c740) runs with `game.area` -1
    /// and frees every map it kept (0x0019cb90); and that mode's set-up
    /// frees the area file (`ccFileExistCheck` on its own list:
    /// ccSetupDesktop 0x00168474, ccSetupToppage 0x001686c4, the soft
    /// reset's on gcmn's 0x00167bdc).
    fn leave_for_mode(&mut self, a: AreaMode, num: i32) -> (SaveState, Option<Vm>) {
        let left = self.leave_area(a);
        self.carry.scene.change_request(num);
        self.carry.quit_maps();
        self.carry.resident = Default::default();
        left
    }

    /// The scripts' `area n` and `scene` (`c`) applied to the session's
    /// `WORLD_MAN` and scene.
    fn story_scene(&mut self, c: &crate::host::field_host::SceneChange, state: &mut SaveState) {
        // Instruction 118 `area n` (ccEvAreaCodeAdd): a story area past 13
        // is SimGenerateCode of its words on this server. Its `scene`
        // follows in the same frame and puts every task to sleep, so no
        // draw comes between.
        if let Some((n, _)) = c.area {
            let server = self.carry.scene.server;
            crate::mode::area::sim_field_rand(&self.iso, None, i32::from(n), server, state);
            let save = &mut state.save;
            match crate::mode::area::ev_area_world_man(&self.iso, i32::from(n), server, save) {
                // SimGenerateCode frees nothing: the scene's set-up runs
                // Quit.
                Ok(Some(wm)) => self.carry.world_man = wm.keeping_own(&self.carry.world_man),
                // 1-13 (and Quarantine's 126): no words; the same
                // WORLD_MAN takes the number (its fixed story map, model
                // and flags). For 1-13 WORLD_MAN::Quit runs first on the
                // scene as it is, unless in a town (INF main 0x001b0500).
                Ok(None) => {
                    match crate::mode::area::ev_area_number(&self.iso, i32::from(n), &self.carry.world_man, save) {
                        Ok(wm) => {
                            if (1..=13).contains(&n) && self.carry.scene.area != piney_world::area::kind::TOWN {
                                self.carry.quit_maps();
                            }
                            self.carry.world_man = wm;
                        }
                        Err(e) => tracing::warn!("{e}"),
                    }
                }
                Err(e) => tracing::warn!("{e}"),
            }
        }
        let go = piney_data::area::Go::ChangeScene(c.scene.map(i32::from));
        self.carry.scene.go(go, &mut state.save);
    }

    /// Whether the port has the scene `go` leads to: Mac Anu and Dun
    /// Loireag of the Root Towns, and the fields and dungeons.
    fn ported(go: piney_data::area::Go) -> bool {
        use piney_data::area::Go;
        match go {
            Go::ChangeArea(a, n) => a != piney_world::area::kind::TOWN || piney_world::town_ported(n),
            Go::ChangeScene([a, t, ..]) => a != piney_world::area::kind::TOWN || piney_world::town_ported(t),
        }
    }

    /// The options kept across the parts ([`crate::settings`]): in a new
    /// mode the kept ones put into its save (a mode's set-up may have made
    /// its own); else, when the save's differ from those last seen, a menu
    /// changed them, and the file takes them.
    fn keep_settings(&mut self) {
        use crate::settings::Settings;
        let Some(path) = self.settings_path.clone() else { return };
        let stage = match &self.stage {
            Stage::Title(_) => 0,
            Stage::Desktop(_) => 1,
            Stage::TopPage(_) => 2,
            Stage::Area(_) => 3,
            Stage::Gone => return,
        };
        let kept = self.settings;
        let fresh = stage != self.settings_stage;
        self.settings_stage = stage;
        let save = match &mut self.stage {
            Stage::Title(t) => Some(t.demo.save_mut()),
            _ => self.save_mut(),
        };
        let Some(save) = save else { return };
        let now = Settings::of(save);
        match kept {
            Some(k) if fresh && k != now => k.apply(save),
            Some(k) if k != now => {
                if let Err(e) = now.store(&path, Settings::save_keys()) {
                    tracing::warn!("{}: {e}", path.display());
                }
                self.settings = Some(now);
            }
            Some(_) => {}
            None => self.settings = Some(now),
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

    /// A debug console line ([`crate::extra::console`]).
    fn console_line(&mut self, line: &str) -> String {
        use piney_event::ScriptSave;
        let w: Vec<&str> = line.split_whitespace().collect();
        let num = |i: usize| w.get(i).and_then(|s| s.parse::<i32>().ok());
        let Some(&cmd) = w.first() else { return String::new() };
        if cmd == "help" {
            return [
                "item CAT ID [N]   an item to Kite (15 key items)",
                "items [TEXT]      the ids item takes: by name, by CAT ID, or a category 0-15 (no TEXT: the categories)",
                "core LETTER [N]   virus cores (A-Z)",
                "gold N            Kite's gold, plus N",
                "heal              the party at full HP/SP (field)",
                "god               the party kept at full HP/SP, the fallen got up (on / off)",
                "kill              every enemy here felled by Kite",
                "protect           every enemy's protect broken (Data Drain)",
                "gate A B C        the Chaos Gate's warp to the area of three keywords (or their ids) on this server",
                "town N            to a Root Town (0 Mac Anu, 1 Dun Loireag, 2 Carmina Gadelica, 3 Fort Ouph, 4 Lia Fail)",
                "infection N       the bracelet's infection (0-100)",
                "address ID        a member's address (call them: PERSONAL > Party)",
                "invite_party ID   a character into the party whatever the story says (a town: now, at the gate; a field: with the next area)",
                "exp N             N experience to each member in a field or dungeon (1000 a level)",
                "flag N [VALUE]    event N's flag (hex VALUE sets it)",
                "time              the play time",
                "where             where the game is",
            ]
            .join("\n");
        }
        if cmd == "where" {
            return Mode::title(self);
        }
        // A pad log's rules (the window writes them at power-on and as they
        // change), or the console's in a run with no window.
        if cmd == "rules" {
            return self.rules.describe();
        }
        if cmd == "rule" {
            return self.rules.apply_line(line).unwrap_or_else(|e| e);
        }
        if cmd == "gate" {
            return self.gate(w.get(1..).unwrap_or_default().join(" ").as_str());
        }
        if cmd == "items" {
            return self.items(w.get(1..).unwrap_or_default().join(" ").as_str());
        }
        if cmd == "heal" {
            return match &mut self.stage {
                Stage::Area(a) => format!("healed {}", a.heal_party()),
                _ => "heal works in a field or dungeon".into(),
            };
        }
        if cmd == "god" {
            self.god = !self.god;
            return format!("god mode {}", if self.god { "on" } else { "off" });
        }
        if cmd == "kill" {
            return match &mut self.stage {
                Stage::Area(a) => format!("{} felled", a.kill_enemies()),
                _ => "kill works in a field or dungeon".into(),
            };
        }
        if cmd == "town" {
            use piney_data::world::Town;
            let Some((n, town)) = num(1).and_then(|n| Some((n, Town::from_index(n)?))) else {
                return "town N (0 Mac Anu, 1 Dun Loireag, 2 Carmina Gadelica, 3 Fort Ouph, 4 Lia Fail)".into();
            };
            // As Gate Out's ChangeArea(0, town) goes: the scene's own
            // change, its event task disabled and its tasks asleep.
            let to = piney_world::area::kind::TOWN;
            match &mut self.stage {
                Stage::Area(a) => a.change_area(to, n),
                _ => return "town works in The World (a town, field or dungeon)".into(),
            }
            return format!("to {town:?}");
        }
        if cmd == "invite_party" {
            return self.invite_party(num(1));
        }
        if cmd == "exp" {
            return match (&mut self.stage, num(1).filter(|n| (1..=30000).contains(n))) {
                (Stage::Area(a), Some(n)) => format!("{n} exp to {} members", a.give_exp(n as i16)),
                (_, None) => "exp N (1-30000; 1000 a level)".into(),
                _ => "exp works in a field or dungeon".into(),
            };
        }
        if cmd == "protect" {
            return match &mut self.stage {
                Stage::Area(a) => format!("{} protects broken for 60 s", a.break_protects()),
                _ => "protect works in a field or dungeon".into(),
            };
        }
        let Some(save) = self.save_mut() else { return "no save here yet".into() };
        match cmd {
            "item" => match (num(1), num(2)) {
                (Some(cat), Some(id)) => {
                    let n = num(3).unwrap_or(1);
                    save.add_item(0, cat as i16, id as i16, n as i16);
                    format!("item {cat} {id} x{n} to Kite")
                }
                _ => "item CAT ID [N]".into(),
            },
            "core" => {
                let letter = w.get(1).and_then(|s| s.chars().next()).map(|c| c.to_ascii_uppercase());
                match letter.filter(char::is_ascii_uppercase) {
                    Some(c) => {
                        let n = num(2).unwrap_or(1);
                        save.add_item(0, 15, (c as u8 - b'A') as i16, n as i16);
                        format!("Virus Core {c} x{n}")
                    }
                    None => "core LETTER [N]".into(),
                }
            }
            "infection" => match num(1) {
                Some(n) => {
                    let v = n.clamp(0, 100) as i16;
                    save.set_i16(piney_battle::rules::exp::SAVE_EROSION, v);
                    format!("infection {v}%")
                }
                None => {
                    format!("infection {}% (infection N sets it)", save.i16(piney_battle::rules::exp::SAVE_EROSION))
                }
            },
            "gold" => match num(1) {
                Some(n) => {
                    let g = save.gold(0).saturating_add(n).clamp(0, 9_999_999);
                    save.set_gold(0, g);
                    format!("gold {g}")
                }
                None => "gold N".into(),
            },
            "flag" => match num(1).and_then(|n| usize::try_from(n).ok()).filter(|&n| n < 512) {
                Some(n) => {
                    if let Some(v) = w.get(2).and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok()) {
                        save.set_event_flag(n, v);
                    }
                    format!("event {n}: {:#x}", save.event_flag(n))
                }
                None => "flag N [VALUE]".into(),
            },
            "address" => match num(1).filter(|id| (1..18).contains(id)) {
                Some(id) => {
                    let w = save.member_word(offset::PARTY_MEMBER_FLAG) | (1 << id);
                    save.set_member_word(offset::PARTY_MEMBER_FLAG, w);
                    format!("member address {id}")
                }
                None => "address ID (1-17: 2 Orca, 15 BlackRose, 1 Mia, 10 Elk...)".into(),
            },
            "time" => {
                let t = save.play_time() / 60;
                format!("play time {}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
            }
            _ => format!("unknown: {cmd} (help)"),
        }
    }

    /// The console's `gate A B C`: the Chaos Gate's own warp
    /// (`WORLD_MAN::SetGenerateCode`, [`SceneTo::Words`]) to the area the
    /// three keywords make on the server the party is on, from anywhere in
    /// The World. A keyword may be two words; ids are taken too.
    fn gate(&mut self, text: &str) -> String {
        if !matches!(self.stage, Stage::Area(_)) {
            return "gate works in The World (a town, field or dungeon)".into();
        }
        let server = piney_data::world::Server::from_index(self.scene().server);
        let Some(codex) = self.codex() else { return "gate: no tables".into() };
        let Some(words) = codex.keywords.parse_address(text) else {
            return "gate A B C: three keywords, A B C in order (the launcher's Database lists them)".into();
        };
        let on = server.map_or_else(String::new, |s| format!(" on the {}", codex.server_name(s)));
        let said = format!("to {}{on}", codex.address(words));
        self.change_request(SceneTo::Words(words));
        said
    }

    /// The volume's reference, built the first time it is asked for.
    fn codex(&mut self) -> Option<&piney_codex::Codex> {
        if self.codex.is_none() {
            let v = crate::open_disc(&self.iso).and_then(|mut d| d.volume()).ok()?;
            self.codex = Some(piney_codex::Codex::of(v));
        }
        self.codex.as_ref()
    }

    /// The console's `items [TEXT]`: the volume's items `item CAT ID`
    /// takes ([`piney_codex`]), found by name or by `CAT ID`, or a whole
    /// category; with no text the sixteen categories.
    fn items(&mut self, query: &str) -> String {
        match self.codex() {
            Some(codex) => items_answer(codex, query),
            None => "items: no tables".into(),
        }
    }

    /// The console's `invite_party ID`: `charTbl` row `id` into the party
    /// whatever the story says, its address known too. In a Root Town it
    /// joins at once (`ccParty::AddMember`, a character the registry does
    /// not hold built at the Chaos Gate by `inviteSpc`); in a field or
    /// dungeon it is registered with a slot and comes with the next area.
    fn invite_party(&mut self, id: Option<i32>) -> String {
        use piney_event::ScriptSave;
        let Some(id) = id.filter(|id| (1..=20).contains(id)) else {
            return "invite_party ID (1-20: 2 Orca, 15 BlackRose, 1 Mia, 10 Elk...)".into();
        };
        if let Some(save) = self.save_mut() {
            let w = save.member_word(offset::PARTY_MEMBER_FLAG) | (1 << id);
            save.set_member_word(offset::PARTY_MEMBER_FLAG, w);
        }
        // ccParty::AddMember where the cast builds a newcomer (a town's
        // Chaos Gate); elsewhere registered for the next area's Reboot.
        let (party, slot, later) = match &mut self.stage {
            Stage::Area(a) => {
                let world = a.world_mut();
                let party = world.party();
                let (slot, later) = match party.contains(&id) {
                    true => (-2, false),
                    false => match world.party_add(id) {
                        s if s >= 0 => (s, false),
                        _ => (world.invite_next_area(id), true),
                    },
                };
                if let Ok(s) = usize::try_from(slot) {
                    a.set_menu_face(s, id);
                }
                (party, slot, later)
            }
            _ => return "invite_party works in The World (a town, field or dungeon)".into(),
        };
        match slot {
            -2 => format!("{id} is in the party already ({party:?})"),
            s if s < 0 => format!("no room for {id}: the party is {party:?} (PERSONAL > Party to remove one)"),
            s if later => format!("{id} in slot {s}: with the next area"),
            s => format!("{id} in slot {s}"),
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

    /// `ccGame::ChangeArea(area, n)` in the scene playing, as a menu
    /// makes it (for tests).
    #[cfg(test)]
    fn change_area_now(&mut self, area: i32, n: i32) {
        if let Stage::Area(a) = &mut self.stage {
            a.change_area(area, n);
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

    /// `ccGame::ChangeRequest` as the session takes it, the one way every
    /// change goes: its `gameInterrupt`; then another mode set up
    /// ([`Session::change_mode`]), or `ccSetupGameCtrl`'s fade out drawn
    /// over the scene (a replaced one's `ccSoundFadeOut`, MUT main
    /// 0x00168bb4) before the next is set up ([`Session::change_scene`]).
    /// A change of scene asked during one is dropped, as is a story scene
    /// in a Root Town the port does not have.
    fn change_request(&mut self, c: impl Into<Change>) {
        let to = match c.into() {
            Change::Mode(num) => {
                self.events.push(Event::GameInterrupt);
                if matches!(self.stage, Stage::Title(_)) && num == request::DESKTOP {
                    self.loading = Some((num, LOAD_FRAMES));
                } else if let Err(e) = self.change_mode(num) {
                    tracing::warn!("{e}");
                }
                return;
            }
            Change::Scene(to) => to,
        };
        if self.leaving.is_some() {
            return;
        }
        let replaced = match &to {
            SceneTo::Made(scene) => scene.changed(),
            // A gate's words always take a town's party out to a new area.
            SceneTo::Words(_) => true,
            SceneTo::Story(c) => {
                let go = piney_data::area::Go::ChangeScene(c.scene.map(i32::from));
                if !Self::ported(go) {
                    if self.refused != Some(go) {
                        tracing::warn!("{go:?}: not a Root Town the port has");
                        self.refused = Some(go);
                    }
                    return;
                }
                self.scene().replaced_by(go)
            }
        };
        self.pending = Some(to);
        self.leaving = Some(0);
        self.events.push(Event::GameInterrupt);
        if replaced {
            self.events.push(Event::SoundFadeOut);
        }
    }

    /// What The World's modes ask of the session: a change of scene, the
    /// mode a menu asks for; the rest goes on.
    fn world_events(&mut self, events: Vec<Event>) -> Option<i32> {
        let mut change = None;
        for e in events {
            if matches!(e, Event::GameStart) {
                self.load_started = true;
            }
            match e {
                Event::ChangeScene(to) => self.change_request(to),
                // The scripts' `scene` asks ChangeRequest(6, 7) as well: the
                // area's ChangeScene above.
                Event::ChangeMode { num: 6, .. } => {}
                // Log Out (4) and OPTION's Title Screen (1).
                Event::ChangeMode { num, .. } => change = Some(num),
                e => self.events.push(e),
            }
        }
        change
    }

    /// The boot and the title: a fresh save, the event task started, and
    /// `ccSetupDemo`'s title - with its logos on the first boot only.
    fn boot_title(&self, first_boot: bool) -> Result<Stage, String> {
        let mut disc = crate::open_disc(&self.iso).map_err(|e| format!("{}: {e}", self.iso.display()))?;
        let text = InitText::from_disc(&mut disc).map_err(|e| format!("ccSaveData::Init: {e}"))?;
        let mut state = SaveState::fresh_with(&text);
        // The options kept across the parts, over the new save's.
        if let Some(s) = self.settings_path.as_deref().and_then(crate::settings::Settings::load) {
            s.apply(&mut state.save);
        }
        // ccThMother's ccStartEvent writes the save with or without the
        // event task kept (`--no-events`).
        let vm = desktop::boot(&mut disc, &mut state)?;
        let vm = self.scripts.then_some(vm);
        // The card the desktop's Data screen saves to, for the boot's check
        // and the title's Load.
        let card: Box<dyn MemoryCard> = match &self.card {
            Some(dir) => Box::new(FilesCard::slot1(disc.volume().map_err(|e| e.to_string())?, dir.clone())),
            None => Box::new(NoCard),
        };
        let logos_played = if first_boot { self.logos_played } else { 0 };
        let config = Config { save: state.save.clone(), first_boot, card, logos_played, ..Config::default() };
        let demo = Demo::new(&mut disc, &self.archive.clone(), config).map_err(|e| format!("title: {e}"))?;
        Ok(Stage::Title(Box::new(Title { demo, state, vm, movie: None, stream: None })))
    }

    /// `ccSetupDemo`'s sound: everything off, then the title's bank.
    fn title_sound(&mut self) {
        self.events.push(Event::AllSoundOff);
        self.events.push(Event::SqLoad(piney_audio::SqContext::Title));
    }

    /// `ccSetupDesktop` on `state` and the event task, at `rate`, the frame
    /// rate the mode before left.
    fn enter_desktop(&self, state: SaveState, vm: Option<Vm>, rate: u32) -> Result<Stage, String> {
        let mut d =
            DesktopMode::enter(self.iso.clone(), self.archive.clone(), state, vm, self.card.clone(), self.name_entry)?;
        d.carry_frame_rate(rate);
        Ok(Stage::Desktop(Box::new(d)))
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

    /// `ccThMother`'s pause (main INF 0x00167d28; [`piney_demo::pause`]):
    /// on a frame it holds, the screen as last shown, `ccGame.fade` and the
    /// texts over it; None when the mode runs this frame.
    fn mother_pause(&mut self, pad: &Pad) -> Option<Frame> {
        use piney_demo::pause::{self, Pause};
        let plugged = !pad.unplugged;
        let push = pad.push.bits();
        let starts = pause::starts(self.stage_playing(), self.pause_flag, plugged);
        let f = match self.pause.as_mut() {
            Some(p) => p.frame(plugged, push),
            None if starts => {
                let texts = self.pause_font()?.1.clone();
                let (p, f) = Pause::begin(texts, std::mem::take(&mut self.game_fade), plugged, push);
                self.pause = Some(p);
                f
            }
            None => return None,
        };
        if self.pause.as_ref().is_some_and(Pause::over) {
            self.game_fade = self.pause.take().map(|p| p.fade).unwrap_or_default();
        }
        if f.tasks {
            return None;
        }
        // Set by every frame of a playing mode, so there before a pause.
        let mut frame = match &self.last_shown {
            Some(f) => f.clone(),
            None => Frame::new(),
        };
        let mut ctx = piney_desktop::draw::anm::Ctx::new(piney_desktop::draw::view::View::default());
        for (c0, c1, cnt, tcnt) in f.fades {
            let (cnt, tcnt) = (cnt.max(0) as u32, tcnt.max(0) as u32);
            piney_desktop::draw::fade::draw_older(&mut ctx, piney_world::draw::FADE_LAYER, c0, c1, cnt, tcnt);
        }
        frame.cmds.extend(ctx.finish().cmds);
        if let Some((font, _)) = self.pause_font.as_mut() {
            let mut ctx = piney_desktop::draw::anm::Ctx::new(piney_desktop::draw::view::View::default());
            pause::draw_texts(&mut ctx, font, &f.texts);
            frame.cmds.extend(ctx.finish().cmds);
        }
        Some(frame)
    }

    /// `fontSys` and the pause's texts, read once.
    fn pause_font(&mut self) -> Option<&(piney_desktop::draw::sprite::Sprite, [Vec<u8>; 2])> {
        if self.pause_font.is_none() {
            let volume = match crate::open_disc(&self.iso).and_then(|mut d| d.volume()) {
                Ok(v) => v,
                Err(e) => {
                    tracing::warn!("the pause: {e}");
                    return None;
                }
            };
            let font = match piney_demo::pause::font(&self.archive) {
                Ok(f) => f,
                Err(e) => {
                    tracing::warn!("the pause's font: {e}");
                    return None;
                }
            };
            let t = piney_data::tables::game::of(volume).pause_texts;
            self.pause_font = Some((font, [t[0].as_bytes().to_vec(), t[1].as_bytes().to_vec()]));
        }
        self.pause_font.as_ref()
    }

    /// Whether the port goes from the stage to mode `num`.
    fn goes_to(&self, num: i32) -> bool {
        use request::*;
        match (num, &self.stage) {
            (RESET | TITLE, _) => true,
            (DESKTOP, Stage::Title(_) | Stage::Desktop(_) | Stage::TopPage(_) | Stage::Area(_)) => true,
            (TOPPAGE, Stage::Desktop(_) | Stage::Area(_)) => true,
            (NEW_GAME | GAME_CTRL, Stage::TopPage(_)) => true,
            // The scripts' `scene` from the desktop.
            (NEW_GAME | GAME_CTRL, Stage::Desktop(d)) => d.scene_change().is_some(),
            _ => false,
        }
    }

    /// The stage left for mode `num`: the save and the event task it hands
    /// on, and what else the next mode reads of it.
    fn leave_stage(&mut self, stage: Stage, num: i32) -> Option<Left> {
        let left = |(state, vm)| Left { state, vm, scene: None, card_position: None };
        Some(match stage {
            Stage::Title(t) => {
                let Title { demo, mut state, vm, .. } = *t;
                // The title writes into its own copy of the save: New
                // Game's, or the one Load read from the card; and the
                // rules' states with it (a load's sidecar).
                state.save = demo.save().clone();
                state.rules = demo.rules().clone();
                // One `ccSaveSys` from boot: the Data screen starts where
                // the title's Load left it.
                Left { card_position: Some(demo.card_position()), ..left((state, vm)) }
            }
            Stage::Desktop(d) => {
                let scene = d.scene_change().cloned();
                Left { scene, ..left(d.leave()) }
            }
            Stage::TopPage(t) => left(t.leave()),
            Stage::Area(a) => left(self.leave_for_mode(*a, num)),
            Stage::Gone => return None,
        })
    }

    /// Mode `num` set up, as `ChangeRequest(num)` asked: the stage left
    /// ([`Session::leave_stage`]), the next one entered on what it handed
    /// on.
    fn change_mode(&mut self, num: i32) -> Result<(), String> {
        use request::*;
        if !self.goes_to(num) {
            tracing::warn!("mode {num} is not ported");
            return Ok(());
        }
        // `ccSystem`'s frame rate, which the next setup starts with.
        let rate = Mode::frame_rate(self);
        // The mode's own set-up loads its lists: none of The World's stays.
        self.carry.resident.files.clear();
        let stage = std::mem::replace(&mut self.stage, Stage::Gone);
        let from_title = matches!(stage, Stage::Title(_));
        let left = self.leave_stage(stage, num);
        self.stage = match (num, left) {
            (RESET | TITLE, held) => {
                // ccGame::Init (main 0x00167180) clears pauseFlag.
                self.pause_flag = false;
                // The soft reset is the mother task's (no new boot): the
                // C library's rand() runs on, and what else memory holds.
                self.carry.soft_reset();
                let mut stage = self.boot_title(false)?;
                self.title_sound();
                if let Stage::Title(t) = &mut stage {
                    if let Some(h) = &held {
                        t.state.carry_memory(&h.state);
                    }
                    self.events.push(crate::mode::display_offset(&t.state.save));
                }
                stage
            }
            (_, None) => return Err(format!("mode {num} from no stage")),
            // Log Out: The World's ChangeRequest(4, 7), back to its top
            // page; the field or dungeon is left behind.
            (TOPPAGE, Some(Left { state, vm, .. })) => {
                Stage::TopPage(Box::new(TopPageMode::enter(&self.iso.clone(), self.archive.clone(), state, vm)?))
            }
            (DESKTOP, Some(Left { state, vm, card_position: Some(position), .. })) => {
                let mut d = DesktopMode::enter(
                    self.iso.clone(),
                    self.archive.clone(),
                    state,
                    vm,
                    self.card.clone(),
                    self.name_entry,
                )?;
                self.card_position = position;
                d.set_card_position(position);
                self.desktop_run = true;
                Stage::Desktop(Box::new(d))
            }
            // From the board; the event scripts' `mode 3` from The World
            // (event 4 +0x02a2, from the dungeon) and from the desktop's
            // own setup (+0x02d8, which sets the desktop up again on the
            // same event task).
            (DESKTOP, Some(Left { state, vm, .. })) => self.enter_desktop(state, vm, rate)?,
            // The scripts' `scene` from the desktop (event 314's field 126
            // after its `mode 5`): ccSetupGameCtrl for that scene, on the
            // WORLD_MAN and party the last area left.
            (NEW_GAME | GAME_CTRL, Some(Left { mut state, vm, scene: Some(c), .. })) => {
                self.story_scene(&c, &mut state);
                self.area = Some((self.carry.scene.area, self.carry.scene.town));
                self.world_stage(state, vm, false)?
            }
            // Log in: `ccSetupNewGame` (GCMN.PRG), then `ccSetupGameCtrl`
            // in the area `ChangeArea` left (area 0, a Root Town).
            (NEW_GAME | GAME_CTRL, Some(Left { state, vm, .. })) => {
                self.carry.state = state;
                log_in(&self.iso, &mut self.carry, self.sys_frames);
                let state = self.carry.lend_state();
                match self.enter_world(state.clone(), vm, false) {
                    Ok(stage) => stage,
                    Err(e) => {
                        tracing::warn!("{e} (area {:?}); back to the desktop", self.area);
                        let d = DesktopMode::enter(
                            self.iso.clone(),
                            self.archive.clone(),
                            state,
                            None,
                            self.card.clone(),
                            self.name_entry,
                        )?;
                        Stage::Desktop(Box::new(d))
                    }
                }
            }
            (_, Some(_)) => return Err(format!("mode {num} is not ported")),
        };
        // Not the game's: the rules hear of the desktop set up.
        if let (DESKTOP, Stage::Desktop(d)) = (num, &mut self.stage) {
            let entered = piney_rules::hook::DesktopEntered { first: from_title };
            d.tell_rules(self.volume, &piney_rules::Hook::DesktopEntered(entered));
        }
        Ok(())
    }
}

/// A stage left for another mode ([`Session::leave_stage`]).
struct Left {
    state: SaveState,
    vm: Option<Vm>,
    /// The scripts' `scene` on the desktop, which The World follows.
    scene: Option<crate::host::field_host::SceneChange>,
    /// The title's `ccSaveSys`, for the desktop's Data screen.
    card_position: Option<(i32, i32)>,
}

impl Session {
    /// Not the game's: the rules' switches and settings into the book of
    /// every save state the stage holds (the title's two).
    fn configure_rules(&mut self) {
        let c = &self.rules;
        match &mut self.stage {
            Stage::Title(t) => {
                t.state.rules.configure(c);
                t.demo.rules_mut().configure(c);
            }
            Stage::Desktop(d) => d.rules_mut().into_iter().for_each(|b| b.configure(c)),
            Stage::TopPage(t) => t.rules_mut().into_iter().for_each(|b| b.configure(c)),
            Stage::Area(a) => a.world_mut().state_mut().rules.configure(c),
            Stage::Gone => {}
        }
        self.carry.state.rules.configure(c);
    }

    /// One frame of `ccThMother` and the mode, as [`Mode::step`] runs it
    /// with its events collected.
    fn frame(&mut self, pad: &Pad) -> Frame {
        self.configure_rules();
        self.sys_frames = self.sys_frames.wrapping_add(1);
        match &mut self.stage {
            Stage::Area(a) => {
                let ui = a.ui_mut();
                ui.hud_scale = self.hud.scale;
                ui.minimap_scale = self.hud.minimap;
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
                                s.apply(t.demo.save_mut());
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
                        Request::Movie { path, audio } => match Playing::open(&self.iso, path, audio, &mut self.events)
                        {
                            Ok(p) => t.movie = Some(p),
                            // Counted as played.
                            Err(e) => tracing::warn!("{e}"),
                        },
                        // `PlayOpeningStream`: the intro, stream 0. A
                        // stream that does not start counts as played.
                        Request::Stream { num, .. } => {
                            // The title's own copy of the save, the game's `rand()`.
                            let (save, rand) = (t.demo.save(), &mut t.state.main.gens.rand);
                            let started = usize::try_from(num).map_err(|_| format!("stream {num}")).and_then(|n| {
                                StreamPlayer::start(&self.iso, n, save, rand, self.desktop_run, &mut self.events)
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
                if self.god {
                    a.revive_party();
                    a.heal_party();
                }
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

/// The session as a save state holds it ([`Session::view`]): every
/// part the game's frames read or write, owned, so a copy plays on as the
/// session would have. The disc, the card's folder, whoever listens and
/// the port's own settings (the HUD's size, `--dvd`, `settings.toml`'s
/// place) are not the game's and stay the running session's. It is
/// written as its [`SessionView`].
#[derive(Clone, serde::Deserialize)]
pub struct SessionState {
    pub(crate) volume: piney_data::volume::Volume,
    scripts: bool,
    name_entry: bool,
    stage: Stage,
    events: Vec<Event>,
    loading: Option<(i32, u32)>,
    desktop_run: bool,
    area: Option<(i32, i32)>,
    card_position: (i32, i32),
    carry: Carry,
    leaving: Option<u32>,
    pending: Option<SceneTo>,
    refused: Option<piney_data::area::Go>,
    shown: Option<Frame>,
    load_disp: Option<crate::host::loaddisp::LoadDisp>,
    at_load: bool,
    load_started: bool,
    hold: u32,
    god: bool,
    sys_frames: u32,
    logos_played: i32,
    settings: Option<crate::settings::Settings>,
    settings_stage: u8,
    pause_flag: bool,
    pause: Option<piney_demo::pause::Pause>,
    game_fade: piney_demo::fade::ScFade,
    last_shown: Option<Frame>,
}

/// A [`SessionState`] borrowed, from the running session or a state: how
/// either is written. The rewind writes the running session through it, so
/// a state kept costs no copy of the game (worklog 652).
#[derive(serde::Serialize)]
pub struct SessionView<'a> {
    volume: piney_data::volume::Volume,
    scripts: bool,
    name_entry: bool,
    stage: &'a Stage,
    events: &'a Vec<Event>,
    loading: Option<(i32, u32)>,
    desktop_run: bool,
    area: Option<(i32, i32)>,
    card_position: (i32, i32),
    carry: &'a Carry,
    leaving: Option<u32>,
    pending: &'a Option<SceneTo>,
    refused: Option<piney_data::area::Go>,
    shown: &'a Option<Frame>,
    load_disp: &'a Option<crate::host::loaddisp::LoadDisp>,
    at_load: bool,
    load_started: bool,
    hold: u32,
    god: bool,
    sys_frames: u32,
    logos_played: i32,
    settings: Option<crate::settings::Settings>,
    settings_stage: u8,
    pause_flag: bool,
    pause: &'a Option<piney_demo::pause::Pause>,
    game_fade: &'a piney_demo::fade::ScFade,
    last_shown: &'a Option<Frame>,
}

impl SessionView<'_> {
    /// The state it borrows, owned.
    pub fn owned(&self) -> SessionState {
        SessionState {
            volume: self.volume,
            scripts: self.scripts,
            name_entry: self.name_entry,
            stage: self.stage.clone(),
            events: self.events.clone(),
            loading: self.loading,
            desktop_run: self.desktop_run,
            area: self.area,
            card_position: self.card_position,
            carry: self.carry.clone(),
            leaving: self.leaving,
            pending: self.pending.clone(),
            refused: self.refused,
            shown: self.shown.clone(),
            load_disp: self.load_disp.clone(),
            at_load: self.at_load,
            load_started: self.load_started,
            hold: self.hold,
            god: self.god,
            sys_frames: self.sys_frames,
            logos_played: self.logos_played,
            settings: self.settings,
            settings_stage: self.settings_stage,
            pause_flag: self.pause_flag,
            pause: self.pause.clone(),
            game_fade: self.game_fade.clone(),
            last_shown: self.last_shown.clone(),
        }
    }
}

impl serde::Serialize for SessionState {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.view().serialize(s)
    }
}

impl SessionState {
    /// The state borrowed, as a session's is ([`Session::view`]).
    pub fn view(&self) -> SessionView<'_> {
        let SessionState {
            volume,
            scripts,
            name_entry,
            stage,
            events,
            loading,
            desktop_run,
            area,
            card_position,
            carry,
            leaving,
            pending,
            refused,
            shown,
            load_disp,
            at_load,
            load_started,
            hold,
            god,
            sys_frames,
            logos_played,
            settings,
            settings_stage,
            pause_flag,
            pause,
            game_fade,
            last_shown,
        } = self;
        SessionView {
            volume: *volume,
            scripts: *scripts,
            name_entry: *name_entry,
            stage,
            events,
            loading: *loading,
            desktop_run: *desktop_run,
            area: *area,
            card_position: *card_position,
            carry,
            leaving: *leaving,
            pending,
            refused: *refused,
            shown,
            load_disp,
            at_load: *at_load,
            load_started: *load_started,
            hold: *hold,
            god: *god,
            sys_frames: *sys_frames,
            logos_played: *logos_played,
            settings: *settings,
            settings_stage: *settings_stage,
            pause_flag: *pause_flag,
            pause,
            game_fade,
            last_shown,
        }
    }
}

impl SessionState {
    /// The picture of the movie the title is playing, if it plays one.
    pub fn movie_frame(&self) -> Option<&Frame> {
        match &self.stage {
            Stage::Title(t) => t.movie.as_ref().map(Playing::frame),
            _ => None,
        }
    }

    /// For the save states' tests: the title's movie a frame nearer its
    /// next picture, or a frame further from it.
    #[cfg(test)]
    pub(crate) fn perturb_movie(&mut self) {
        if let Stage::Title(t) = &mut self.stage
            && let Some(m) = t.movie.as_mut()
        {
            m.at_mut().perturb();
        }
    }

    /// `ccSys.count`: the frames since power-on.
    #[cfg(test)]
    pub fn sys_frames(&self) -> u32 {
        self.sys_frames
    }

    /// For the save states' tests: the game's one `rand()` moved on a
    /// draw, where the scene holds it (The World's carry) or the session.
    #[cfg(test)]
    pub(crate) fn perturb_rand(&mut self) {
        let carry = match &mut self.stage {
            Stage::Area(a) => a.world_mut().carry_mut(),
            _ => &mut self.carry,
        };
        carry.state.main.gens.rand.rand();
    }

    /// For the save states' tests: `ccSys.count` a frame on.
    #[cfg(test)]
    pub(crate) fn perturb_count(&mut self) {
        self.sys_frames += 1;
    }

    /// For the save states' tests: one byte of the save the stage plays
    /// on changed.
    #[cfg(test)]
    pub(crate) fn perturb_save(&mut self) {
        let save = match &mut self.stage {
            Stage::Title(t) => Some(t.demo.save_mut()),
            Stage::Desktop(d) => d.save_mut(),
            Stage::TopPage(t) => t.save_mut(),
            Stage::Area(a) => Some(a.save_mut()),
            Stage::Gone => None,
        };
        if let Some(s) = save {
            let at = 0x100;
            s.set_u8(at, s.record()[at] ^ 1);
        }
    }

    /// For the save states' tests: Kite a step east, in a scene.
    #[cfg(test)]
    pub(crate) fn perturb_kite(&mut self) {
        let Stage::Area(a) = &mut self.stage else { return };
        let c = a.world_mut().combat_mut();
        if let Some(k) = c.kite {
            let x = &mut c.scene.chars[k].pos[0];
            *x = (f32::from_bits(*x) + 40.0).to_bits();
        }
    }
}

impl Session {
    /// A save state of the session as it stands between two frames,
    /// borrowed ([`SessionView::owned`] copies it). Every field is named
    /// here, so a new one is a choice: the game's state, or the port's
    /// (left out, as the listeners are).
    pub fn view(&self) -> SessionView<'_> {
        let Session {
            iso: _,
            archive: _,
            scripts,
            card: _,
            name_entry,
            stage,
            events,
            loading,
            desktop_run,
            area,
            card_position,
            carry,
            leaving,
            pending,
            refused,
            shown,
            load_disp,
            at_load,
            load_started,
            dvd: _,
            hold,
            god,
            codex: _,
            hud: _,
            rules: _,
            sys_frames,
            logos_played,
            settings_path: _,
            settings,
            settings_stage,
            pause_flag,
            pause,
            game_fade,
            last_shown,
            pause_font: _,
            volume,
            listeners: _,
        } = self;
        SessionView {
            volume: *volume,
            scripts: *scripts,
            name_entry: *name_entry,
            stage,
            events,
            loading: *loading,
            desktop_run: *desktop_run,
            area: *area,
            card_position: *card_position,
            carry,
            leaving: *leaving,
            pending,
            refused: *refused,
            shown,
            load_disp,
            at_load: *at_load,
            load_started: *load_started,
            hold: *hold,
            god: *god,
            sys_frames: *sys_frames,
            logos_played: *logos_played,
            settings: *settings,
            settings_stage: *settings_stage,
            pause_flag: *pause_flag,
            pause,
            game_fade,
            last_shown,
        }
    }

    /// The session put back as `state` holds it: the next frame is the one
    /// that followed the snapshot. Refused (nothing changed) for another
    /// volume's state.
    pub fn restore(&mut self, state: SessionState) -> Result<(), String> {
        if state.volume != self.volume {
            return Err(format!("a save state of {}, not {}", state.volume.title(), self.volume.title()));
        }
        let SessionState {
            volume: _,
            scripts,
            name_entry,
            stage,
            events,
            loading,
            desktop_run,
            area,
            card_position,
            carry,
            leaving,
            pending,
            refused,
            shown,
            load_disp,
            at_load,
            load_started,
            hold,
            god,
            sys_frames,
            logos_played,
            settings,
            settings_stage,
            pause_flag,
            pause,
            game_fade,
            last_shown,
        } = state;
        self.scripts = scripts;
        self.name_entry = name_entry;
        self.stage = stage;
        self.events = events;
        self.loading = loading;
        self.desktop_run = desktop_run;
        self.area = area;
        self.card_position = card_position;
        self.carry = carry;
        self.leaving = leaving;
        self.pending = pending;
        self.refused = refused;
        self.shown = shown;
        self.load_disp = load_disp;
        self.at_load = at_load;
        self.load_started = load_started;
        self.hold = hold;
        self.god = god;
        self.sys_frames = sys_frames;
        self.logos_played = logos_played;
        self.settings = settings;
        self.settings_stage = settings_stage;
        self.pause_flag = pause_flag;
        self.pause = pause;
        self.game_fade = game_fade;
        self.last_shown = last_shown;
        Ok(())
    }
}

impl Mode for Session {
    fn set_hud(&mut self, hud: crate::mode::Hud) {
        self.hud = hud;
    }

    fn set_rules(&mut self, config: &piney_rules::Config) {
        self.rules.clone_from(config);
    }

    fn session(&mut self) -> Option<&mut Session> {
        Some(self)
    }

    /// A frame, and what the game raised in it told to whoever listens
    /// (nothing collected when no one does).
    fn step(&mut self, pad: &Pad) -> Frame {
        let listening = self.listeners.listen();
        let frame = self.frame(pad);
        let raised = listening.finish();
        self.tell(&raised);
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

/// The most rows `items` lists at once.
const ITEMS_SHOWN: usize = 40;

/// `items`' answer: two columns, the console line and the item's name
/// and price, as `help`'s are drawn; a lone `CAT ID` with its comment.
fn items_answer(codex: &piney_codex::Codex, query: &str) -> String {
    use piney_codex::items::{Category, ItemId};
    let row = |i: &piney_codex::items::Item| {
        let line = i.id.console();
        format!("{line:<17} {} ({} GP)", i.name.ascii(), i.price)
    };
    if query.is_empty() {
        let mut out: Vec<String> = Category::ALL
            .iter()
            .map(|&c| format!("items {:<11} {} ({} rows)", c.number(), c.name(), codex.search("", Some(c)).count()))
            .collect();
        out.push("items TEXT  the items whose name has TEXT; item CAT ID [N] gives one".into());
        return out.join("\n");
    }
    let mut words = query.split_whitespace().map(|s| s.parse::<i32>().ok());
    let exact = match (words.next(), words.next(), words.next()) {
        (Some(Some(c)), Some(Some(id)), None) => Some((Category::from_number(c), u16::try_from(id).ok())),
        _ => None,
    };
    if let Some((cat, id)) = exact {
        let item = cat.zip(id).and_then(|(category, id)| codex.item(ItemId { category, id }));
        let Some(item) = item else { return format!("no item {query} in {}", codex.volume.title()) };
        let mut out = vec![row(item)];
        out.extend(item.comment.iter().map(|l| format!("  {}", l.ascii())));
        return out.join("\n");
    }
    let category = query.parse::<i32>().ok().and_then(Category::from_number);
    let found: Vec<&piney_codex::items::Item> = match category {
        Some(c) => codex.search("", Some(c)).collect(),
        None => codex.search(query, None).filter(|i| !i.name.is_empty()).collect(),
    };
    if found.is_empty() {
        return format!("no item named like {query} in {}", codex.volume.title());
    }
    let mut out: Vec<String> = found.iter().take(ITEMS_SHOWN).map(|i| row(i)).collect();
    if found.len() > ITEMS_SHOWN {
        out.push(format!("... {} more: a longer TEXT narrows it", found.len() - ITEMS_SHOWN));
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use piney_data::iso::Iso;
    use piney_demo::Phase;
    use piney_demo::opening::act;
    use piney_input::{Buttons, Raw};

    use super::*;

    /// The volume of the disc at `iso`: whose code its scenes run.
    pub(super) fn volume_of(iso: &std::path::Path) -> piney_data::volume::Volume {
        Iso::open(iso).and_then(|mut d| d.volume()).expect("the disc's volume")
    }

    /// The console's `items`: the categories, a search by name, a whole
    /// category, one row by `CAT ID`, and nothing found.
    #[test]
    fn items_lists_the_ids() {
        use piney_codex::items::{Category, Kind};
        let v = piney_data::volume::Volume::Inf;
        if !piney_data::store::work_tables(v).join("battle.bin").is_file() {
            return;
        }
        let c = piney_codex::Codex::of(v);
        let all = items_answer(&c, "");
        assert_eq!(all.lines().count(), 17, "{all}");
        assert!(all.lines().take(16).all(|l| l.contains("  ")), "two columns, as help's: {all}");
        let recovery = Category::Item(Kind::Recovery);
        let first = c.search("", Some(recovery)).find(|i| !i.name.is_empty()).unwrap();
        let name = first.name.plain();
        let found = items_answer(&c, &name[..name.len().min(5)].to_lowercase());
        assert!(found.lines().any(|l| l.starts_with(&first.id.console())), "{found}");
        let rows = c.search("", Some(recovery)).count();
        assert_eq!(items_answer(&c, "10").lines().count(), rows.min(ITEMS_SHOWN + 1));
        let one = items_answer(&c, &first.id.to_string());
        assert!(one.starts_with(&format!("{:<17} {}", first.id.console(), first.name.ascii())), "{one}");
        assert!(items_answer(&c, "no such thing at all").starts_with("no item"));
        assert!(items_answer(&c, "10 9999").starts_with("no item"));
    }

    /// A Root Town's cast, for the tests' looks into it.
    pub(crate) fn town_cast(w: &piney_world::world::World) -> &piney_world::town::cast::TownCast {
        w.cast().get().expect("a town's cast")
    }

    /// The area as its class, for the tests' looks into it.
    #[derive(Clone)]
    pub(crate) enum MapKind<'a> {
        Field(&'a piney_world::field::area::FieldArea),
        Dungeon(&'a piney_world::dungeon::DungeonArea),
        Story(&'a piney_world::story_map::StoryArea),
    }

    impl<'a> MapKind<'a> {
        pub(crate) fn story(&self) -> Option<&'a piney_world::story_map::StoryArea> {
            match self {
                MapKind::Story(m) => Some(m),
                _ => None,
            }
        }
    }

    /// [`MapKind`] of an area.
    pub(crate) trait KindOf {
        fn kind(&self) -> MapKind<'_>;
    }

    impl KindOf for dyn piney_world::area::AreaMap {
        fn kind(&self) -> MapKind<'_> {
            if let Some(d) = self.get() {
                return MapKind::Dungeon(d);
            }
            if let Some(m) = self.get() {
                return MapKind::Story(m);
            }
            MapKind::Field(self.get().expect("a field, a dungeon or a story map"))
        }
    }

    fn press(s: &mut Session, pad: &mut Pad, buttons: Buttons) -> Vec<Event> {
        pad.read(&Raw { buttons, ..Raw::default() });
        s.step(pad);
        s.take_events()
    }

    fn run(s: &mut Session, pad: &mut Pad, frames: std::ops::Range<u32>, presses: &[(u32, Buttons)]) {
        for f in frames {
            let buttons = presses.iter().filter(|p| p.0 == f).fold(Buttons::NONE, |b, p| b | p.1);
            press(s, pad, buttons);
        }
    }

    fn title(s: &Session) -> Option<&Title> {
        match &s.stage {
            Stage::Title(t) => Some(t),
            _ => None,
        }
    }

    /// From power-on to the title's menu, skipping the logo movies with
    /// START as a player would; each frame's events go to `each`.
    fn to_menu(s: &mut Session, pad: &mut Pad, mut each: impl FnMut(Vec<Event>)) {
        let mut n = 0;
        while !title(s).is_some_and(|t| matches!(t.demo.phase(), Phase::Title)) {
            let skip = title(s).is_some_and(|t| t.movie.is_some()) && n % 20 == 19;
            let events = press(s, pad, if skip { Buttons::START } else { Buttons::NONE });
            each(events);
            n += 1;
            assert!(n < 2000, "no menu: {}", Mode::title(s));
        }
    }

    /// NEWGAME from the menu (Up from DATALOAD, then OK), to the desktop's
    /// setup.
    fn new_game(s: &mut Session, pad: &mut Pad) {
        to_menu(s, pad, drop);
        // The menu's fade-in.
        run(s, pad, 0..40, &[(20, Buttons::UP), (30, Buttons::CROSS)]);
        let mut n = 0;
        while title(s).is_some() {
            press(s, pad, Buttons::NONE);
            n += 1;
            assert!(n < 200, "New Game does not leave the title: {}", Mode::title(s));
        }
    }

    /// Whether the desktop plays a stream.
    fn streaming(s: &Session) -> bool {
        matches!(&s.stage, Stage::Desktop(d) if d.streaming())
    }

    /// The press every 30 frames that gets a player through the desktop's
    /// setup: cancel and START skip a stream, Cross answers a line.
    fn setup_press(s: &Session, n: u32) -> Buttons {
        match n % 30 {
            29 if streaming(s) => Buttons::CIRCLE | Buttons::START,
            29 => Buttons::CROSS,
            _ => Buttons::NONE,
        }
    }

    /// Through the desktop's setup, skipping event 1's streams and pressing
    /// Cross for its lines; the frames it took.
    fn settle(s: &mut Session, pad: &mut Pad) -> u32 {
        let mut n = 0;
        while !matches!(&s.stage, Stage::Desktop(d) if d.playing()) {
            let buttons = setup_press(s, n);
            press(s, pad, buttons);
            n += 1;
            assert!(n < 3000, "the setup does not end: {}", Mode::title(s));
        }
        n
    }

    /// A formatted card with nothing on it: an empty directory of its own.
    fn empty_card() -> PathBuf {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("piney-card-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The slot the Old Worlds rule gave Helba's mail: the top port slot.
    fn helba_slot(s: &Session) -> u16 {
        let Stage::Desktop(d) = &s.stage else { panic!("not on the desktop") };
        let book = &d.desktop().expect("the desktop").state().rules;
        let slot = piney_rules::bundled::old_worlds::slot(book).expect("Helba's mail has a slot");
        assert_eq!(slot, 511, "the first port slot, 0.1.13's");
        slot
    }

    /// A session with an empty card in slot 1, so the boot's card check
    /// passes without a question.
    fn session(scripts: bool) -> Option<Session> {
        session_with(scripts, Some(empty_card()))
    }

    fn session_with(scripts: bool, card: Option<PathBuf>) -> Option<Session> {
        session_on("infection", scripts, card)
    }

    /// A session on the disc extracted as `work/<disc>/<disc>.iso`.
    fn session_on(disc: &str, scripts: bool, card: Option<PathBuf>) -> Option<Session> {
        let iso = crate::check_image(disc);
        if !iso.exists() {
            eprintln!("{disc}.iso not present; skipped");
            return None;
        }
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        Some(Session::new(iso, archive, scripts, card, false).unwrap())
    }

    /// One push of `b`, then a frame without it.
    fn tap(s: &mut Session, pad: &mut Pad, b: Buttons) {
        press(s, pad, b);
        press(s, pad, Buttons::NONE);
    }

    /// Frames until the title reaches `done`.
    fn until(s: &mut Session, pad: &mut Pad, max: u32, done: impl Fn(&Title) -> bool) {
        for _ in 0..max {
            if title(s).is_some_and(&done) {
                return;
            }
            press(s, pad, Buttons::NONE);
        }
        panic!("not reached in {max} frames: {}", Mode::title(s));
    }

    /// Power on, the title, New Game, the setup and the desktop with event
    /// 1's mail; START is one of the operations event 1 holds back until the
    /// first mails are read, so it does nothing.
    #[test]
    fn power_on_to_the_desktop() {
        let Some(mut s) = session(true) else { return };
        let mut pad = Pad::default();
        assert!(matches!(s.stage, Stage::Title(_)));
        new_game(&mut s, &mut pad);
        assert!(settle(&mut s, &mut pad) > 61);
        let Stage::Desktop(d) = &s.stage else { panic!("not on the desktop: {}", Mode::title(&s)) };
        assert!(d.title().starts_with("desktop - "), "{}", d.title());
        run(&mut s, &mut pad, 0..400, &[]);
        run(&mut s, &mut pad, 0..100, &[(0, Buttons::START)]);
        assert!(matches!(s.stage, Stage::Desktop(_)));
        // Event 1's mail in the order it came: Yasuhiko's, the port's from
        // Helba, CC Corporation's two. The mailer lists the newest first,
        // so Helba's shows straight below CC Corporation's.
        let helba = helba_slot(&s) as i16;
        let save = s.save_mut().expect("the desktop's save");
        let order: Vec<i16> =
            (0..piney_data::save::MAIL_SLOTS).map(|i| save.mail_order(i)).take_while(|&m| m >= 0).collect();
        assert_eq!(order, [4, helba, 5, 320]);
    }

    /// `ccThMother`'s pause on the desktop: no controller, and the screen
    /// holds under `ccGame.fade` and "P A U S E" (five cells); the
    /// controller back, the START line too; START, a last held frame, then
    /// the desktop runs again. With `pauseFlag` set nothing pauses.
    #[test]
    fn the_unplugged_pause() {
        let Some(mut s) = session(true) else { return };
        let mut pad = Pad::default();
        new_game(&mut s, &mut pad);
        settle(&mut s, &mut pad);
        run(&mut s, &mut pad, 0..10, &[]);
        assert!(s.stage_playing() && s.pause.is_none());
        let shown = s.last_shown.clone().expect("the desktop's last frame");
        let held = |f: &Frame, extra: usize| {
            f.cmds.len() == shown.cmds.len() + extra && f.cmds[..shown.cmds.len()] == shown.cmds[..]
        };
        let line = piney_data::tables::game::of(piney_data::volume::Volume::Inf).pause_texts[1];
        let start_cells = line.bytes().filter(|&b| (0x21..0x80).contains(&b)).count();
        pad.unplugged = true;
        for n in 0..30 {
            pad.read(&Raw::default());
            let f = s.step(&pad);
            assert!(s.pause.is_some() && held(&f, 1 + 5), "frame {n} not held");
        }
        pad.unplugged = false;
        pad.read(&Raw::default());
        let f = s.step(&pad);
        assert!(held(&f, 1 + 5 + start_cells), "the START line");
        pad.read(&Raw { buttons: Buttons::START, ..Raw::default() });
        let f = s.step(&pad);
        assert!(held(&f, 1 + 5 + start_cells), "START's frame still held");
        pad.read(&Raw::default());
        let f = s.step(&pad);
        assert!(s.pause.is_none() && !held(&f, 0), "the desktop again");
        assert!(s.game_fade.elm.iter().all(|e| e.status == 0), "the pause's fade deleted");
        s.pause_flag = true;
        pad.unplugged = true;
        run(&mut s, &mut pad, 0..5, &[]);
        assert!(s.pause.is_none(), "pauseFlag holds the pause off");
    }

    /// Mutation from power-on to its desktop: the title, New Game, the
    /// setup's events (name entry, the streams) and the desktop.
    #[test]
    fn mutation_power_on_to_the_desktop() {
        let Some(mut s) = session_on("mutation", true, Some(empty_card())) else { return };
        let mut pad = Pad::default();
        assert!(matches!(s.stage, Stage::Title(_)), "{}", Mode::title(&s));
        new_game(&mut s, &mut pad);
        settle(&mut s, &mut pad);
        let Stage::Desktop(d) = &s.stage else { panic!("not on the desktop: {}", Mode::title(&s)) };
        assert!(d.title().starts_with("desktop - "), "{}", d.title());
        run(&mut s, &mut pad, 0..400, &[]);
        assert!(matches!(s.stage, Stage::Desktop(_)), "{}", Mode::title(&s));
        // The port's mail from Helba is in the box, already read.
        let helba = helba_slot(&s) as usize;
        let save = s.save_mut().expect("the desktop's save");
        assert_eq!(save.mail(helba), 4, "Helba's mail read");
        assert!((0..piney_data::save::MAIL_SLOTS).any(|i| save.mail_order(i) == helba as i16), "in the order list");
    }

    /// Each disc from New Game through its setup (the name entry, the
    /// opening streams) to the desktop, every event routed as `main` routes
    /// it into a headless audio engine: the sound's level each second with
    /// the mode, and the events that asked for sound. A diagnostic:
    /// `cargo test --release -p piney-game volume_sound_survey -- --ignored
    /// --nocapture` (`PINEY_SURVEY_ONLY=outbreak` for one disc).
    #[test]
    #[ignore]
    fn volume_sound_survey() {
        let only = std::env::var("PINEY_SURVEY_ONLY").ok();
        for disc in piney_data::volume::Volume::ALL.map(piney_data::volume::Volume::dir) {
            if only.as_deref().is_some_and(|o| o != disc) {
                continue;
            }
            // PINEY_SURVEY_BUILD=DIR: the disc as a build keeps it.
            let iso = match std::env::var_os("PINEY_SURVEY_BUILD") {
                Some(dir) => PathBuf::from(dir).join(format!("{disc}.disc")),
                None => crate::check_image(disc),
            };
            let archive = Arc::new(Archive::new(Iso::open(&iso).unwrap().read_path("DATA/DATA.BIN").unwrap()).unwrap());
            let mut s = Session::new(iso.clone(), archive, true, Some(empty_card()), false).unwrap();
            let audio = piney_audio::Audio::headless(&iso).unwrap();
            let mut pad = Pad::default();
            new_game(&mut s, &mut pad);
            println!("== {disc}");
            let mut chunk = vec![0i16; 1600];
            let (mut sq, mut n) = (0f64, 0usize);
            let mut kinds: std::collections::BTreeMap<String, u32> = Default::default();
            for f in 0..5400u32 {
                // The streams play out; Cross answers a line.
                let buttons = if matches!(&s.stage, Stage::Desktop(d) if d.playing()) || streaming(&s) {
                    Buttons::NONE
                } else if f % 30 == 29 {
                    Buttons::CROSS
                } else {
                    Buttons::NONE
                };
                let events = press(&mut s, &mut pad, buttons);
                for e in &events {
                    let k = format!("{e:?}");
                    let k = k.split(['(', ' ', '{']).next().unwrap_or("").to_string();
                    *kinds.entry(k).or_default() += 1;
                }
                crate::handle(events, Some(&audio));
                audio.frame();
                audio.render(&mut chunk);
                sq += chunk.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>();
                n += chunk.len();
                if f % 60 == 59 {
                    let rms = (sq / n as f64).sqrt();
                    println!("{:4}s rms {rms:6.0}  {}", f / 60, Mode::title(&s));
                    (sq, n) = (0.0, 0);
                }
            }
            println!("events: {kinds:?}");
        }
    }

    /// New Game's name entry heard (the report: no sound from its keyboard
    /// nor from the confirm after). Every event through `main`'s routing into
    /// a headless engine: each press that asks for a sound (the dialog's 18,
    /// the keyboard's 6, 4 and 7) is heard over the 12 frames after it. The
    /// name entry runs in event 1's phase-0 pass, before `ccSetupDesktop`'s
    /// `ccAllSoundOff` zeroes the ports (0x0016847c).
    /// `PINEY_SURVEY_BUILD=DIR` plays a build's disc, `PINEY_SURVEY_CARD=DIR`
    /// a copy of a player's card, `PINEY_SURVEY_SKIP` skips the streams.
    #[test]
    fn the_name_entry_is_heard() {
        // PINEY_SURVEY_BUILD=DIR: the disc as a build keeps it.
        let iso = match std::env::var_os("PINEY_SURVEY_BUILD") {
            Some(dir) => PathBuf::from(dir).join("infection.disc"),
            None => crate::check_image("infection"),
        };
        if !iso.exists() {
            return;
        }
        let archive = Arc::new(Archive::new(Iso::open(&iso).unwrap().read_path("DATA/DATA.BIN").unwrap()).unwrap());
        // PINEY_SURVEY_CARD=DIR: a copy of a player's card instead of an
        // empty one.
        let card = std::env::var_os("PINEY_SURVEY_CARD").map_or_else(empty_card, PathBuf::from);
        let mut s = Session::new(iso.clone(), archive, true, Some(card), true).unwrap();
        let audio = piney_audio::Audio::headless(&iso).unwrap();
        let mut pad = Pad::default();
        // NEWGAME as `new_game` picks it, every event routed: the title's
        // `GameInterrupt` and the setup's `AllSoundOff` among them.
        to_menu(&mut s, &mut pad, |events| crate::handle(events, Some(&audio)));
        let mut k = 0u32;
        while title(&s).is_some() {
            let b = match k {
                20 => Buttons::UP,
                30 => Buttons::CROSS,
                _ => Buttons::NONE,
            };
            crate::handle(press(&mut s, &mut pad, b), Some(&audio));
            k += 1;
            assert!(k < 300, "New Game does not leave the title: {}", Mode::title(&s));
        }
        let level = |s: &mut Session, pad: &mut Pad, b: Buttons, frames: u32| {
            let mut chunk = vec![0i16; 1600];
            let mut sq = 0f64;
            let mut ses = Vec::new();
            for k in 0..frames {
                let events = press(s, pad, if k == 0 { b } else { Buttons::NONE });
                ses.extend(events.iter().filter_map(|e| if let Event::Se(n) = e { Some(*n) } else { None }));
                crate::handle(events, Some(&audio));
                audio.frame();
                audio.render(&mut chunk);
                sq += chunk.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>();
            }
            ((sq / f64::from(frames * 1600)).sqrt(), ses)
        };
        // The setup's streams and lines to the name entry.
        let mut chunk = vec![0i16; 1600];
        let mut n = 0u32;
        while !matches!(&s.stage, Stage::Desktop(d) if d.naming()) {
            // PINEY_SURVEY_SKIP unset: the streams play out, as a player
            // who watches them has it.
            let skip = std::env::var_os("PINEY_SURVEY_SKIP").is_some();
            let b = if streaming(&s) {
                if skip && n % 30 == 29 { Buttons::CIRCLE | Buttons::START } else { Buttons::NONE }
            } else if n % 30 == 29 {
                Buttons::CROSS
            } else {
                Buttons::NONE
            };
            let events = press(&mut s, &mut pad, b);
            crate::handle(events, Some(&audio));
            audio.frame();
            audio.render(&mut chunk);
            n += 1;
            assert!(n < 20000, "no name entry: {}", Mode::title(&s));
        }
        level(&mut s, &mut pad, Buttons::NONE, 60);
        let mut heard = Vec::new();
        let keys = [
            Buttons::CROSS,
            Buttons::CROSS,
            Buttons::RIGHT,
            Buttons::RIGHT,
            Buttons::DOWN,
            Buttons::CROSS,
            Buttons::CIRCLE,
            Buttons::LEFT,
            Buttons::CROSS,
        ];
        for b in keys {
            let (quiet, _) = level(&mut s, &mut pad, Buttons::NONE, 12);
            let (loud, ses) = level(&mut s, &mut pad, b, 12);
            eprintln!("{b:?}: {quiet:.0} -> {loud:.0}, se {ses:?}");
            heard.push((loud > 1000.0, ses));
        }
        for (k, (louder, ses)) in heard.iter().enumerate() {
            if !ses.is_empty() {
                assert!(louder, "press {k}: sound {ses:?} asked for, none heard");
            }
        }
    }

    /// The options kept across the parts: the file's go into the title's
    /// new save (the screen's place moving the picture at power-on), and a
    /// change a menu makes to the save goes into the file.
    #[test]
    fn options_kept_across_the_parts() {
        let iso = crate::check_image("infection");
        if !iso.exists() {
            return;
        }
        let archive = Arc::new(Archive::new(Iso::open(&iso).unwrap().read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let dir = std::env::current_exe().unwrap().parent().unwrap().join("settings-session");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.toml");
        std::fs::write(&path, "main_volume = 100\nvoice = 1\nscreen_x = -12\nscreen_y = 7\n").unwrap();
        let mut s = Session::after_logos(iso, archive, false, None, false, 0, Some(path.clone())).unwrap();
        assert!(s.take_events().contains(&Event::DisplayOffset { x: -12, y: 7 }));
        let mut pad = Pad::default();
        pad.read(&Raw::default());
        s.step(&pad);
        let Stage::Title(t) = &mut s.stage else { panic!("not the title") };
        assert_eq!(t.demo.save().i16(offset::MAIN_VOL), 100);
        assert_eq!(t.demo.save().u8(offset::VOICE), 1);
        // A menu's change, taken into the file on the next frame.
        t.demo.save_mut().set_i16(offset::MAIN_VOL, 180);
        s.step(&pad);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("main_volume = 180") && text.contains("voice = 1"), "{text}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The logo movies play one picture every two frames, silent; OPENING
    /// plays with its sound; START stops it once twelve pictures are
    /// decoded and the title goes on to its music.
    #[test]
    fn movies_play() {
        let Some(mut s) = session(false) else { return };
        let audio = piney_audio::Audio::headless(&s.iso).unwrap();
        let mut pad = Pad::default();
        let mut out = vec![0i16; 2 * 800];
        // The three logos, silent: 146, 180 and 151 pictures, two frames
        // each, up to OPENING's sound.
        let mut frames = 0;
        loop {
            let playing = |s: &Session| title(s).is_some_and(|t| t.movie.is_some());
            let before = playing(&s);
            pad.read(&Raw::default());
            let frame = s.step(&pad);
            let events = s.take_events();
            let opening = events.iter().any(|e| matches!(e, Event::MovieAudio(_)));
            crate::handle(events, Some(&audio));
            audio.frame();
            audio.render(&mut out);
            if opening {
                break;
            }
            // A frame the player drew: not the one that opened a movie nor
            // the one that found it ended.
            if before && playing(&s) {
                let u = frame.uploads.first().expect("a movie frame without its picture");
                assert_eq!((u.width, u.height), (640, 448));
                assert!(out.iter().all(|&x| x == 0), "a logo is not silent");
                frames += 1;
            }
            assert!(frames < 2000, "no opening: {}", Mode::title(&s));
        }
        assert_eq!(frames, 2 * (146 + 180 + 151));
        // OPENING, with its sound: silent for its first 2.57 s.
        let mut heard = 0;
        for f in 0..240 {
            press(&mut s, &mut pad, Buttons::NONE);
            audio.frame();
            audio.render(&mut out);
            heard += u32::from(f >= 160 && out.iter().any(|&x| x != 0));
        }
        assert!(heard > 75, "OPENING heard for {heard} of 80 frames");
        let events = press(&mut s, &mut pad, Buttons::START);
        assert!(title(&s).is_some_and(|t| t.movie.is_none()));
        assert!(events.contains(&Event::MovieAudioStop));
        // Then the intro, stream 0, drawn from its own files.
        until(&mut s, &mut pad, 200, |t| t.stream.is_some());
        assert!(Mode::archive(&s).is_some());
        let drawn = (0..200)
            .filter(|_| {
                pad.read(&Raw::default());
                let frame = s.step(&pad);
                s.take_events();
                !frame.cmds.is_empty()
            })
            .count();
        assert!(drawn > 150, "stream 0 drew {drawn} of 200 frames");
    }

    /// From power-on to the opening stream's first frame, the logo movies
    /// skipped with START.
    fn to_opening_stream(s: &mut Session, pad: &mut Pad) {
        let mut n = 0;
        while !title(s).is_some_and(|t| t.stream.is_some()) {
            let skip = title(s).is_some_and(|t| t.movie.is_some()) && n % 20 == 19;
            press(s, pad, if skip { Buttons::START } else { Buttons::NONE });
            n += 1;
            assert!(n < 3000, "no opening stream: {}", Mode::title(s));
        }
    }

    /// The opening stream's flashes, frame by frame: (the stream's frame,
    /// streaming, scFadeDef active) after each step, `cancel` pushed at
    /// step `at`.
    fn opening_flashes(cancel_at: Option<u32>) -> Option<Vec<(u32, bool, bool)>> {
        let mut s = session(false)?;
        let mut pad = Pad::default();
        to_opening_stream(&mut s, &mut pad);
        let cancel = Buttons(u32::from(title(&s).unwrap().demo.save().assign_pad_cancel()));
        let mut seen = Vec::new();
        for f in 0..700 {
            press(&mut s, &mut pad, if cancel_at == Some(f) { cancel } else { Buttons::NONE });
            let Some(t) = title(&s) else { break };
            let frame = t.stream.as_ref().map_or(0, |p| p.frame().0);
            seen.push((frame, t.stream.is_some(), t.demo.fade().active()));
            if t.stream.is_none() && !t.demo.fade().active() {
                break;
            }
        }
        Some(seen)
    }

    /// `PlayOpeningStream`'s flashes over the stream (`scFadeDef`). Played
    /// through, the check sees the stream's frame 390 (410 - 20): white
    /// comes in over its last 20 frames (391-410) and the menu comes out
    /// of it, 47 frames lit in all. A cancel push flashes white at once,
    /// for 50 frames; the stream ends and no end flash follows.
    #[test]
    fn the_opening_stream_flashes() {
        let Some(through) = opening_flashes(None) else { return };
        let first = through.iter().position(|x| x.2).expect("no end flash");
        assert_eq!(through[first].0, 391);
        assert!(through[first..first + 20].iter().all(|x| x.1), "the flash over the stream");
        assert!(through.iter().skip_while(|x| x.1).any(|x| x.2), "the menu out of white");
        assert_eq!(through.iter().filter(|x| x.2).count(), 47);
        let Some(cancelled) = opening_flashes(Some(100)) else { return };
        assert_eq!(cancelled.iter().position(|x| x.2), Some(100));
        assert_eq!(cancelled.iter().filter(|x| x.2).count(), 50, "the cancel's flash, and no other");
    }

    /// The title's music plays, and event 1's setup lines are voiced: the
    /// requests reach the sound driver and channel 0 streams a line.
    #[test]
    fn setup_lines_are_voiced() {
        let Some(mut s) = session(true) else { return };
        let audio = piney_audio::Audio::headless(&s.iso).unwrap();
        let mut pad = Pad::default();
        // One frame of 48 kHz stereo.
        let mut out = vec![0i16; 2 * 800];
        let mut frame = |events: Vec<Event>| {
            crate::handle(events, Some(&audio));
            audio.frame();
            audio.render(&mut out);
            out.iter().any(|&x| x != 0)
        };
        to_menu(&mut s, &mut pad, |e| {
            frame(e);
        });
        // The menu's music.
        let music = (0..60).filter(|_| frame(press(&mut s, &mut pad, Buttons::NONE))).count();
        assert!(music > 55, "title music for {music} of 60 frames");
        let (mut voiced, mut fade, mut off) = (0, None, None);
        // Event 1's streams play 120 frames each before they are skipped.
        let (mut streamed, mut stream_heard) = (0, 0);
        for f in 0..1200 {
            let buttons = match f {
                20 => Buttons::UP,
                30 => Buttons::CROSS,
                _ if streaming(&s) && streamed > 0 && streamed % 120 == 0 => Buttons::CIRCLE | Buttons::START,
                _ if streaming(&s) => Buttons::NONE,
                f if f > 100 => setup_press(&s, f),
                _ => Buttons::NONE,
            };
            let was_streaming = streaming(&s);
            let events = press(&mut s, &mut pad, buttons);
            if events.iter().any(|e| matches!(e, Event::SqFade { .. })) {
                fade = Some(f);
            }
            if fade.is_some() && off.is_none() && events.contains(&Event::AllSoundOff) {
                off = Some(f);
            }
            let heard = frame(events);
            if was_streaming && streaming(&s) {
                streamed += 1;
                stream_heard += u32::from(heard);
            }
            voiced += u32::from(audio.voice_playing());
        }
        assert!(streamed >= 200, "event 1's streams played {streamed} frames");
        assert!(stream_heard > 100, "their sound heard in {stream_heard} of {streamed} frames");
        assert!(voiced > 60, "voiced for {voiced} frames");
        // New Game's fade runs its nine frames before the desktop's
        // `ccAllSoundOff`.
        let (fade, off) = (fade.unwrap(), off.unwrap());
        assert!(off - fade >= 9, "the fade was cut after {} frames", off - fade);
    }

    /// A save on the card (slot 3, with its index record, as the Data
    /// screen writes them), loaded from the title's DATALOAD: the desktop
    /// starts on it, its Data screen at the slot the load used.
    #[test]
    fn load_from_the_card() {
        use piney_desktop::card::savesys::{INDEX_SIZE, LOAD_DONE, LOAD_QUESTION, LOAD_SELECT};
        if !piney_data::store::has_tables(piney_data::volume::Volume::Inf) {
            eprintln!("skipped: no tables");
            return;
        }
        let dir = empty_card();
        let mut card = FilesCard::slot1(piney_data::volume::Volume::Inf, &dir);
        assert!(card.make_dir(0));
        let mut data = SaveState::fresh().save.bytes().to_vec();
        data[0x8400..0x8404].copy_from_slice(&123_456i32.to_le_bytes());
        let sum = data.iter().fold(0u16, |s, &b| s.wrapping_add(u16::from(b)));
        let mut index = [0u8; INDEX_SIZE];
        let rec = &mut index[28 * 2..28 * 3];
        rec[0] = 1;
        rec[1] = 7;
        rec[4..8].copy_from_slice(b"Kite");
        rec[0x16..0x18].copy_from_slice(&sum.to_le_bytes());
        rec[0x18..0x1c].copy_from_slice(&123_456i32.to_le_bytes());
        assert!(card.write_slot(0, 2, &data) && card.write_index(0, &index));

        let Some(mut s) = session_with(false, Some(dir.clone())) else { return };
        let mut pad = Pad::default();
        to_menu(&mut s, &mut pad, drop);
        run(&mut s, &mut pad, 0..40, &[]);
        // The menu starts on DATALOAD. OK, then MEMORY CARD slot 1, the
        // third save, YES (the upper line; NO is chosen first), and OK on
        // "Data loaded."
        tap(&mut s, &mut pad, Buttons::CROSS);
        until(&mut s, &mut pad, 100, |t| t.demo.opening().dat_sw != 0);
        tap(&mut s, &mut pad, Buttons::CROSS);
        until(&mut s, &mut pad, 20, |t| t.demo.save_sys().result == LOAD_SELECT);
        tap(&mut s, &mut pad, Buttons::DOWN);
        tap(&mut s, &mut pad, Buttons::DOWN);
        tap(&mut s, &mut pad, Buttons::CROSS);
        until(&mut s, &mut pad, 20, |t| t.demo.save_sys().result == LOAD_QUESTION);
        tap(&mut s, &mut pad, Buttons::UP);
        tap(&mut s, &mut pad, Buttons::CROSS);
        until(&mut s, &mut pad, 20, |t| t.demo.save_sys().result == LOAD_DONE);
        tap(&mut s, &mut pad, Buttons::CROSS);
        let mut n = 0;
        while title(&s).is_some() {
            press(&mut s, &mut pad, Buttons::NONE);
            n += 1;
            assert!(n < 400, "Load does not leave the title: {}", Mode::title(&s));
        }
        let what = Mode::title(&s);
        let Stage::Desktop(d) = std::mem::replace(&mut s.stage, Stage::Gone) else {
            panic!("not on the desktop: {what}")
        };
        let (state, _) = d.leave();
        // The loaded play time, and the desktop's first frames counted on it.
        let t = state.save.play_time();
        assert!((123_456..123_456 + 60).contains(&t), "play time {t}");
        assert_eq!(&state.save.bytes()[..4], b"Kite");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The title's OPTION is the desktop's system menu: Vibrate set OFF
    /// there is in the save New Game hands to the desktop.
    #[test]
    fn title_option_carries_into_the_game() {
        use piney_data::save::offset::VIBRATION;
        let Some(mut s) = session(false) else { return };
        let mut pad = Pad::default();
        to_menu(&mut s, &mut pad, drop);
        run(&mut s, &mut pad, 0..40, &[]);
        // DATALOAD to OPTION, OK: the OPTION list; Vibrate, then OFF.
        tap(&mut s, &mut pad, Buttons::DOWN);
        tap(&mut s, &mut pad, Buttons::CROSS);
        until(&mut s, &mut pad, 100, |t| t.demo.menu().menu_type() == 1);
        until(&mut s, &mut pad, 40, |t| t.demo.opening().opt_act == 2);
        tap(&mut s, &mut pad, Buttons::DOWN);
        tap(&mut s, &mut pad, Buttons::CROSS);
        until(&mut s, &mut pad, 20, |t| t.demo.menu().menu_type() == 3);
        tap(&mut s, &mut pad, Buttons::DOWN);
        tap(&mut s, &mut pad, Buttons::CROSS);
        assert_eq!(title(&s).unwrap().demo.save().u8(VIBRATION), 0);
        // Back out twice, then up to NEWGAME and OK.
        tap(&mut s, &mut pad, Buttons::CIRCLE);
        until(&mut s, &mut pad, 20, |t| t.demo.menu().menu_type() == 1);
        tap(&mut s, &mut pad, Buttons::CIRCLE);
        until(&mut s, &mut pad, 200, |t| t.demo.opening().main_act == act::NEUTRAL);
        assert_eq!(title(&s).unwrap().demo.menu().menu_type(), -1);
        tap(&mut s, &mut pad, Buttons::UP);
        tap(&mut s, &mut pad, Buttons::UP);
        tap(&mut s, &mut pad, Buttons::CROSS);
        let mut n = 0;
        while title(&s).is_some() {
            press(&mut s, &mut pad, Buttons::NONE);
            n += 1;
            assert!(n < 200, "New Game does not leave the title: {}", Mode::title(&s));
        }
        let what = Mode::title(&s);
        let Stage::Desktop(d) = std::mem::replace(&mut s.stage, Stage::Gone) else {
            panic!("not on the desktop: {what}")
        };
        assert_eq!(d.leave().0.save.u8(VIBRATION), 0);
    }

    /// The desktop's THE WORLD icon opens the top page (mode 4); Log out goes
    /// back to the desktop; Log in enters The World in the save's last town,
    /// Mac Anu, where the D-pad walks Kite.
    #[test]
    fn the_world_top_page_and_into_mac_anu() {
        let Some(mut s) = session(false) else { return };
        let mut pad = Pad::default();
        new_game(&mut s, &mut pad);
        settle(&mut s, &mut pad);
        // The desktop's opening ends about 400 frames after it starts; up
        // from MAILER to THE WORLD, OK.
        let to_top_page = |s: &mut Session, pad: &mut Pad| {
            run(s, pad, 0..425, &[]);
            tap(s, pad, Buttons::UP);
            run(s, pad, 0..20, &[]);
            tap(s, pad, Buttons::CROSS);
            let mut n = 0;
            while !matches!(s.stage, Stage::TopPage(_)) {
                press(s, pad, Buttons::NONE);
                n += 1;
                assert!(n < 200, "no top page: {}", Mode::title(s));
            }
            // Past the log-in animation to the menu.
            run(s, pad, 0..3, &[]);
            tap(s, pad, Buttons::CIRCLE);
            run(s, pad, 0..10, &[]);
        };
        to_top_page(&mut s, &mut pad);
        assert!(Mode::title(&s).starts_with("top page"), "{}", Mode::title(&s));
        // Log out: down to QUIT, OK, the 31-frame fade.
        tap(&mut s, &mut pad, Buttons::DOWN);
        tap(&mut s, &mut pad, Buttons::DOWN);
        tap(&mut s, &mut pad, Buttons::CROSS);
        run(&mut s, &mut pad, 0..40, &[]);
        assert!(matches!(s.stage, Stage::Desktop(_)), "{}", Mode::title(&s));
        // Log in: OK on LOG IN; area 0 (a town) and the save's last town.
        settle(&mut s, &mut pad);
        to_top_page(&mut s, &mut pad);
        let town = match &s.stage {
            Stage::TopPage(_) => i32::from(SaveState::fresh().save.u8(offset::LAST_TOWN) as i8),
            _ => unreachable!(),
        };
        tap(&mut s, &mut pad, Buttons::CROSS);
        run(&mut s, &mut pad, 0..40, &[]);
        assert_eq!(s.area, Some((0, town)));
        // The World: Mac Anu, at 30 frames a second, the town drawn; the
        // set-up (and its fade in) not over, the mother's pause test waits.
        let Stage::Area(w) = &s.stage else { panic!("not in The World: {}", Mode::title(&s)) };
        assert_eq!(w.frame_rate(), 2);
        assert!(!s.stage_playing());
        let mut n = 0;
        while !Mode::title(&s).contains("play 100") {
            press(&mut s, &mut pad, Buttons::NONE);
            n += 1;
            assert!(n < 400, "no play: {}", Mode::title(&s));
        }
        pad.read(&Raw::default());
        assert!(!s.step(&pad).cmds.is_empty());
        // Up on the D-pad for two seconds: Kite walks off.
        let before = Mode::title(&s);
        for _ in 0..60 {
            pad.read(&Raw { buttons: Buttons::UP, ..Raw::default() });
            s.step(&pad);
            s.take_events();
        }
        let after = Mode::title(&s);
        let at = |t: &str| t.split("Kite at ").nth(1).map(str::to_string);
        assert_ne!(at(&before), at(&after), "{before} / {after}");
        // No controller: the town holds, Up or not, until START.
        pad.unplugged = true;
        for _ in 0..20 {
            pad.read(&Raw { buttons: Buttons::UP, ..Raw::default() });
            s.step(&pad);
        }
        assert!(s.pause.is_some());
        assert_eq!(at(&Mode::title(&s)), at(&after), "Kite moved in the pause");
        pad.unplugged = false;
        tap(&mut s, &mut pad, Buttons::START);
        press(&mut s, &mut pad, Buttons::NONE);
        assert!(s.pause.is_none(), "START ends the pause");
    }

    /// The desktop's Controller page reaches The World: START, Controller,
    /// down twice to B-1, OK (the save's `camType` 2), out of the menus;
    /// then THE WORLD, log in, and Mac Anu's camera is in scheme B-1 (R1/R2
    /// zoom, L1 resets, the right stick turns and tilts).
    #[test]
    fn the_desktop_controller_setting_reaches_the_world() {
        let Some(mut s) = session(false) else { return };
        let mut pad = Pad::default();
        new_game(&mut s, &mut pad);
        settle(&mut s, &mut pad);
        run(&mut s, &mut pad, 0..425, &[]);
        tap(&mut s, &mut pad, Buttons::START);
        run(&mut s, &mut pad, 0..14, &[]);
        tap(&mut s, &mut pad, Buttons::CROSS);
        run(&mut s, &mut pad, 0..30, &[]);
        for _ in 0..2 {
            tap(&mut s, &mut pad, Buttons::DOWN);
            run(&mut s, &mut pad, 0..3, &[]);
        }
        tap(&mut s, &mut pad, Buttons::CROSS);
        run(&mut s, &mut pad, 0..10, &[]);
        assert_eq!(s.save_mut().unwrap().u8(offset::CAM_TYPE), 2, "the save's camType");
        for _ in 0..2 {
            tap(&mut s, &mut pad, Buttons::CIRCLE);
            run(&mut s, &mut pad, 0..30, &[]);
        }
        tap(&mut s, &mut pad, Buttons::UP);
        run(&mut s, &mut pad, 0..20, &[]);
        tap(&mut s, &mut pad, Buttons::CROSS);
        let mut n = 0;
        while !matches!(s.stage, Stage::TopPage(_)) {
            press(&mut s, &mut pad, Buttons::NONE);
            n += 1;
            assert!(n < 200, "no top page: {}", Mode::title(&s));
        }
        run(&mut s, &mut pad, 0..3, &[]);
        tap(&mut s, &mut pad, Buttons::CIRCLE);
        run(&mut s, &mut pad, 0..10, &[]);
        tap(&mut s, &mut pad, Buttons::CROSS);
        run(&mut s, &mut pad, 0..40, &[]);
        let Stage::Area(w) = &s.stage else { panic!("not in The World: {}", Mode::title(&s)) };
        if !w.in_town() {
            panic!("not in The World: {}", Mode::title(&s))
        }
        assert_eq!(w.world().camera().scheme, piney_world::camera::Scheme::new(2));
    }

    /// Mutation without its events: New Game, the desktop, THE WORLD, log
    /// in to the save's town, play, and Kite walks.
    #[test]
    fn mutation_the_world_and_into_the_town() {
        let Some(mut s) = session_on("mutation", false, Some(empty_card())) else { return };
        let mut pad = Pad::default();
        new_game(&mut s, &mut pad);
        settle(&mut s, &mut pad);
        run(&mut s, &mut pad, 0..425, &[]);
        tap(&mut s, &mut pad, Buttons::UP);
        run(&mut s, &mut pad, 0..20, &[]);
        tap(&mut s, &mut pad, Buttons::CROSS);
        let mut n = 0;
        while !matches!(s.stage, Stage::TopPage(_)) {
            press(&mut s, &mut pad, Buttons::NONE);
            n += 1;
            assert!(n < 200, "no top page: {}", Mode::title(&s));
        }
        run(&mut s, &mut pad, 0..3, &[]);
        tap(&mut s, &mut pad, Buttons::CIRCLE);
        run(&mut s, &mut pad, 0..10, &[]);
        tap(&mut s, &mut pad, Buttons::CROSS);
        run(&mut s, &mut pad, 0..40, &[]);
        let Stage::Area(_) = &s.stage else { panic!("not in The World: {}", Mode::title(&s)) };
        let mut n = 0;
        while !Mode::title(&s).contains("play 100") {
            press(&mut s, &mut pad, Buttons::NONE);
            n += 1;
            assert!(n < 400, "no play: {}", Mode::title(&s));
        }
        let before = Mode::title(&s);
        for _ in 0..60 {
            pad.read(&Raw { buttons: Buttons::UP, ..Raw::default() });
            s.step(&pad);
            s.take_events();
        }
        let after = Mode::title(&s);
        let at = |t: &str| t.split("Kite at ").nth(1).map(str::to_string);
        assert_ne!(at(&before), at(&after), "{before} / {after}");
    }

    /// Without the events holding it back: START, down to Title Screen (the
    /// last of seven rows), OK, and YES to the two questions - a soft reset
    /// back to the title, whose logos it skips.
    #[test]
    fn title_screen_resets() {
        let Some(mut s) = session(false) else { return };
        let mut pad = Pad::default();
        new_game(&mut s, &mut pad);
        settle(&mut s, &mut pad);
        assert!(matches!(s.stage, Stage::Desktop(_)), "{}", Mode::title(&s));
        // The desktop's opening ends about 400 frames after it starts.
        run(&mut s, &mut pad, 0..425, &[]);
        let mut presses = vec![(0, Buttons::START)];
        presses.extend((0..6).map(|i| (20 + 10 * i, Buttons::DOWN)));
        // Each question starts on NO (`ResetMenu` selects 1): up to YES, OK.
        presses.extend([
            (100, Buttons::CROSS),
            (130, Buttons::UP),
            (150, Buttons::CROSS),
            (190, Buttons::UP),
            (210, Buttons::CROSS),
        ]);
        run(&mut s, &mut pad, 0..300, &presses);
        assert!(title(&s).is_some_and(|t| t.movie.is_none()), "{}", Mode::title(&s));
    }

    /// The story player on the desktop, a press every twelfth frame: the
    /// mail unread read (each opened from the list, then closed), then the
    /// headlines unread, then The World. OK is CROSS and cancel CIRCLE (the
    /// new game's buttons); the setup's windows take CROSS.
    fn desktop_player(d: &DesktopMode, f: u64) -> Raw {
        use piney_desktop::desktop::Icon;
        use piney_desktop::save::MailState;
        let press = |buttons| Raw { buttons, analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        if !f.is_multiple_of(12) {
            return press(Buttons::NONE);
        }
        let Some(desk) = d.desktop() else { return press(Buttons::CROSS) };
        // An event block playing: its windows take OK.
        if d.vm().is_some_and(|v| v.playing().is_some()) {
            return press(if f.is_multiple_of(24) { Buttons::CROSS } else { Buttons::NONE });
        }
        let save = desk.state();
        let mail_unread = |n: usize| matches!(save.mail(n), MailState::New | MailState::Unread);
        let news = desk.news();
        // PINEY_SURVEY_TRACE: the desktop's state every 120 frames.
        if std::env::var("PINEY_SURVEY_TRACE").is_ok() && f.is_multiple_of(120) {
            let m = desk.mailer();
            eprintln!(
                "desktop f{f}: events {:?} icon {} operate {:x} menu {} {} {} {} mode {:?} mail {} {:?} cursor {} unread {:?} news {} {:?}",
                d.vm().map(|v| (v.phase(), v.playing())),
                desk.selection(),
                save.operate,
                desk.menu().menu,
                desk.menu().menu_status,
                desk.menu().open_req,
                desk.menu().proccess,
                desk.mode(),
                m.mail_mode,
                m.reply_state(),
                m.mail_no,
                (0..512).filter(|&n| mail_unread(n)).collect::<Vec<_>>(),
                news.web_mode,
                news.list.iter().filter(|&&r| news.unread(r)).collect::<Vec<_>>()
            );
        }
        // The cursor to row `i` of a list, then OK.
        let to = |at: i32, i: usize| match at.cmp(&(i as i32)) {
            std::cmp::Ordering::Less => Buttons::DOWN,
            std::cmp::Ordering::Greater => Buttons::UP,
            std::cmp::Ordering::Equal => Buttons::CROSS,
        };
        press(match desk.mode() {
            Some(Icon::Mail) => {
                let m = desk.mailer();
                match m.mail_mode {
                    1 => m.list.iter().position(|&n| mail_unread(n)).map_or(Buttons::CIRCLE, |i| to(m.mail_no, i)),
                    2 => Buttons::CIRCLE,
                    // A mail with replies: OK through the text, the first
                    // reply, and YES (up from NO) to send it.
                    3 => match m.reply_state() {
                        (_, _, 14, _, 0) => Buttons::UP,
                        _ => Buttons::CROSS,
                    },
                    _ => Buttons::NONE,
                }
            }
            Some(Icon::News) => match news.web_mode {
                1 => news.list.iter().position(|&r| news.unread(r)).map_or(Buttons::CIRCLE, |i| to(news.list_no, i)),
                3 => Buttons::CIRCLE,
                _ => Buttons::NONE,
            },
            Some(_) => Buttons::CIRCLE,
            // Mail an event sends while the desktop is up
            // is listed only at its next opening (`AddAllList`): only the
            // listed inbox counts, or the pilot goes in and out for ever.
            None => {
                let target = if desk.mailer().list.iter().any(|&n| mail_unread(n)) {
                    Icon::Mail
                } else if news.list.iter().any(|&r| news.unread(r)) {
                    Icon::News
                } else {
                    Icon::World
                };
                match desk.selection() {
                    s if s == target as i32 => Buttons::CROSS,
                    0..=5 => Buttons::RIGHT,
                    _ => Buttons::NONE,
                }
            }
        })
    }

    /// The story player on The World's top page: Log in, a press every
    /// twelfth frame (the board left with cancel).
    fn top_page_player(t: &TopPageMode, f: u64) -> Raw {
        use piney_toppage::control::{CMD_BBS, CMD_LOGIN, CMD_QUIT, MODE_BBS, MODE_NORMAL};
        let press = |buttons| Raw { buttons, analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        // An event's stream over the board: cancel and START skip it; its
        // windows take OK.
        if t.streaming() {
            return press(if f.is_multiple_of(30) { Buttons::CIRCLE | Buttons::START } else { Buttons::NONE });
        }
        if t.event_playing() {
            return press(if f.is_multiple_of(24) { Buttons::CROSS } else { Buttons::NONE });
        }
        if !f.is_multiple_of(12) {
            return press(Buttons::NONE);
        }
        let Some(page) = t.page() else { return press(Buttons::CROSS) };
        let ctl = page.control();
        // Kite's own post waiting to be written (`bbs_post7`, event 10's)
        // or a post new on the board: the board (`bbs_read`). A mail unread,
        // or the story wanting only the desktop (event 208's news): Log out
        // to the desktop (the events' `mail_got`, `news_read`); else Log in.
        let save = &page.state().save;
        let wants = t.vm().map(|vm| story_wants(vm, save)).unwrap_or_default();
        let desk =
            wants.contains(&Want::Leave { desktop: true }) && wants.iter().all(|w| matches!(w, Want::Leave { .. }));
        let to_desktop = desk || (0..piney_data::save::MAIL_SLOTS).any(|n| matches!(save.mail(n), 1 | 2));
        // A command the events take over (`add_operate`, command + 6) is
        // passed by: its message would only come round again.
        let taken = |c: i32| page.state().operate & (1u64 << (c + piney_toppage::control::OPERATE_BASE[0])) != 0;
        let writing = piney_toppage::bbs::check_write_bbs(page.state()).0 >= 0;
        // New posts are read before leaving: a block may wait on them here
        // while another waits on the desktop (event 23's four posts, then
        // its mail).
        let want = if (writing || ctl.bbs_new) && !taken(CMD_BBS) {
            CMD_BBS
        } else if to_desktop && !taken(CMD_QUIT) {
            CMD_QUIT
        } else if taken(CMD_LOGIN) && !taken(CMD_QUIT) {
            // Log in and the board both taken (event 107's end): Quit.
            CMD_QUIT
        } else {
            CMD_LOGIN
        };
        let row = |at: i32, to: usize| match at {
            i if i as usize == to => Buttons::CROSS,
            i if (i as usize) < to => Buttons::DOWN,
            _ => Buttons::UP,
        };
        press(match ctl.mode {
            MODE_NORMAL if ctl.cmd < want => Buttons::DOWN,
            MODE_NORMAL if ctl.cmd > want => Buttons::UP,
            MODE_NORMAL => Buttons::CROSS,
            // The board: each thread with a new post, each new post opened
            // (read on closing), then out.
            MODE_BBS => {
                let b = &ctl.bbs;
                let fresh = |t: &piney_toppage::bbs::ThreadObj| t.msgs.iter().position(|m| m.read == 1);
                match b.draw_state {
                    0 => match b.threads.iter().position(|t| fresh(t).is_some()) {
                        Some(r) => row(b.thread_page.index, r),
                        None => Buttons::CIRCLE,
                    },
                    1 if b.msg_page.i_draw_state == 1 => Buttons::CIRCLE,
                    1 => match b.threads.get(b.thread_page.index.max(0) as usize).and_then(fresh) {
                        Some(r) => row(b.msg_page.index, r),
                        None => Buttons::CIRCLE,
                    },
                    // A post to write (state 7): OK types it out, OK posts it.
                    2 => Buttons::CROSS,
                    _ => Buttons::CIRCLE,
                }
            }
            _ => Buttons::NONE,
        })
    }

    /// The event 2 player of `world.rs`'s test: CROSS every 24 frames while
    /// a window waits, and the tutorial menus walked; in a field or dungeon,
    /// the same for the windows and the camera tutorial's prompts held (a
    /// scheme A player: L1 to turn, the right stick to zoom, R2 to reset).
    fn story_player(s: &Session, f: u64) -> Raw {
        story_player_with(s, f, &[], &Errands::default())
    }

    /// [`story_player`], passing by the town NPCs in `talked`.
    pub(super) fn story_player_with(
        s: &Session,
        f: u64,
        talked: &[piney_world::world::CharId],
        errands: &Errands,
    ) -> Raw {
        if let Stage::Area(w) = &s.stage
            && w.in_town()
            && !w.streaming()
            && let Some(raw) = gate_player(w, f, talked, errands)
        {
            return raw;
        }
        let (ui, calls) = match &s.stage {
            // An event's stream in a town, field or dungeon: cancel and
            // START skip it.
            Stage::Area(w) if w.in_town() && w.streaming() => {
                let buttons = if f.is_multiple_of(30) { Buttons::CIRCLE | Buttons::START } else { Buttons::NONE };
                return Raw { buttons, analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
            }
            Stage::Area(w) if w.in_town() => (w.ui(), w.calls()),
            Stage::Area(a) if !a.in_town() && a.streaming() => {
                let buttons = if f.is_multiple_of(30) { Buttons::CIRCLE | Buttons::START } else { Buttons::NONE };
                return Raw { buttons, analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
            }
            Stage::Area(a) if !a.in_town() => (a.ui(), a.calls()),
            Stage::Desktop(d) => return desktop_player(d, f),
            Stage::TopPage(t) => return top_page_player(t, f),
            _ => return Raw::default(),
        };
        let c = &ui.ctrl;
        let go_to = |row: i16| match c.list().select {
            s if s == row => Buttons::CROSS,
            s if s < row => Buttons::DOWN,
            _ => Buttons::UP,
        };
        let raw =
            |buttons: Buttons| Raw { buttons, analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        // The camera tutorial's prompt open: its input held.
        let last_open = calls.iter().rev().find_map(|(_, c)| {
            if c.starts_with("message_open") || c.starts_with("announce") || c.starts_with("info_lines") {
                Some(c.as_str())
            } else if c.starts_with("message_check") || c.starts_with("message_close") {
                Some("")
            } else {
                None
            }
        });
        match last_open {
            Some(c) if c.starts_with("message_open 3 55") || c.starts_with("message_open 3 7 ") => {
                return raw(Buttons::L1);
            }
            Some(c) if c.starts_with("message_open 3 56") || c.starts_with("message_open 3 9 ") => {
                return Raw { ry: 0, ..raw(Buttons::NONE) };
            }
            Some(c) if c.starts_with("message_open 3 57") || c.starts_with("message_open 3 11 ") => {
                return raw(if f.is_multiple_of(24) { Buttons::R2 } else { Buttons::NONE });
            }
            _ => {}
        }
        if !f.is_multiple_of(8) {
            return raw(Buttons::NONE);
        }
        match (ui.menu_type(), c.proccess) {
            (75, 1) => return raw(Buttons::TRIANGLE),
            (75, 2) => return raw(go_to(6)),
            (76, 2) => return raw(go_to(0)),
            (78, 4) => return raw(go_to(1)),
            (77..=79, _) => return raw(Buttons::CROSS),
            // Event 3's skill lesson: PERSONAL, Skills, the third page's
            // first skill (Repth), a party member.
            (80, 1) => return raw(Buttons::TRIANGLE),
            (80, 2) => return raw(go_to(0)),
            (81, 2) if c.list().page < 2 => return raw(Buttons::RIGHT),
            (81, 2) => return raw(go_to(0)),
            (82, 2) => return raw(Buttons::CROSS),
            // The chat lesson: CHAT, the first page's second row.
            (83, 1) => return raw(Buttons::SQUARE),
            (83, 20) => return raw(go_to(1)),
            // Event 4's treasure boxes (84, 85: the action button opens
            // the box) and the item they give (29); a box, a trapped box
            // and an idol opened (32, 33, 38 and its items' 67).
            (84 | 85 | 29 | 32 | 33 | 38 | 67, _) => return raw(Buttons::CROSS),
            (-1, _) => {}
            _ => return raw(Buttons::NONE),
        }
        let waiting = last_open.is_some_and(|c| !c.is_empty());
        // player_skill: the attack button until the goblin is down.
        let fighting = calls.iter().rev().find_map(|(_, c)| match c.as_str() {
            "player_skill" => Some(true),
            "player_skill done" => Some(false),
            _ => None,
        });
        if fighting == Some(true) {
            return raw(Buttons::CROSS);
        }
        raw(if waiting && f.is_multiple_of(24) { Buttons::CROSS } else { Buttons::NONE })
    }

    /// The story areas the events marked on the town's server
    /// (`gate_mark`: `gateListMark[server]`) that its Word List
    /// (`gateOrderList[server]`) holds, by their row in the list.
    fn marked_areas(w: &crate::mode::area::AreaMode) -> Vec<(usize, i16)> {
        use piney_fieldui::menus::gate::{GATE_LIST_MARK, GATE_ORDER_LIST};
        let save = &w.world().state().save;
        let server = w.server().clamp(0, 4) as usize;
        let marked = |a: i16| {
            let a = a as usize;
            save.i32(GATE_LIST_MARK + 20 * server + 4 * (a / 32)) as u32 & (1 << (a % 32)) != 0
        };
        (0..64)
            .map(|k| save.i16(GATE_ORDER_LIST + 128 * server + 2 * k))
            .filter(|&a| a >= 0)
            .enumerate()
            .filter(|&(_, a)| marked(a))
            .collect()
    }

    /// The row, in the gate's Towns list (`townMoveFlag`'s towns but this
    /// one), of a town on a server where the events marked a story area.
    fn marked_town(w: &crate::mode::area::AreaMode) -> Option<usize> {
        use piney_fieldui::menus::gate::{GATE_LIST_MARK, TOWN_MOVE_FLAG};
        let save = &w.world().state().save;
        let here = w.world().scene().town;
        let flag = i32::from(save.i16(TOWN_MOVE_FLAG));
        let towns: Vec<i32> = (0..5).filter(|&t| flag & (1 << t) != 0 && t != here).collect();
        let marked = |server: i32| (0..5).any(|k| save.i32(GATE_LIST_MARK + 20 * server as usize + 4 * k) != 0);
        // ChangeArea(0, t)'s server on this executable.
        let exe = w.world().scene().exe;
        towns.iter().position(|&t| {
            let s = piney_world::area::server_of_town(exe, t).expect("a town of 0 or more");
            s != w.server() && marked(s)
        })
    }

    /// What the volume's main story (or the side event [`Follow`] names)
    /// waits for next, read from its scripts: for every open event (its
    /// `event_done` preconditions met) not done or closed, the blocks not
    /// yet played whose status settings and conditions hold, walking the
    /// precondition settings in as the event walk does. A block that wants
    /// someone `not_in_party`, or an answer, is a refusal and wants
    /// nothing, and a member is wanted only where such a refusal names him.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(super) enum Want {
        Town(i32),
        /// A story area, by its words.
        Area(i16),
        /// That area's dungeon, by its index (a lake's 1 is below it).
        Dungeon(i16, i16),
        /// A block of that field's story map (area 15's church, 1), which
        /// its door swaps to.
        FieldBlock(i16, i16),
        /// Event point `num` of the dungeon the block is set in (field and
        /// dungeon; None when the block names none): event 311's points 1
        /// are each of four dungeons'.
        Point(i32, Option<(i16, i16)>),
        Party(i32),
        /// Kite alone: a block takes a wanted area off the gate's barred
        /// list (`del_area_code`) only with no one else in the party
        /// (`not_in_party -1`: event 204's area 15).
        Alone,
        /// The desktop or the top page (a block set on `game_status` 2 or
        /// 3): `desktop` for 2 (event 208's news).
        Leave {
            desktop: bool,
        },
        /// That field's foes all down: a block there waits on `no_active`
        /// after the event put a foe there (`entry 5`: side event 250's
        /// golden goblin, which runs).
        Clear(i16),
        /// Kite near event position `n` of the place: a block waits on
        /// `near_marker n` (side event 257's trader at point 1).
        Marker(i16),
        /// Kite with this member and no one else: a block refuses the gate
        /// while anyone else is along (`party_other`, event 21's Elk).
        Only(i32),
        /// This member and someone else along: the block that goes on
        /// wants `party_other` (event 313's BlackRose, whose block for a
        /// party of two is a refusal).
        Others(i32),
        /// An important item (category 15) Kite lacks, which a block waits
        /// on (`has_item`: event 22's cures); a story room's statue holds it.
        Item(i16),
    }

    thread_local! {
        /// The side event [`story_wants`] reads in place of the main story.
        static FOLLOWED: std::cell::Cell<Option<i32>> = const { std::cell::Cell::new(None) };
    }

    /// While held, the autopilot follows side event `n` alone (the side
    /// event surveys); the main story again once dropped.
    #[derive(Clone)]
    pub(super) struct Follow;

    impl Follow {
        pub(super) fn side(n: i32) -> Follow {
            FOLLOWED.set(Some(n));
            Follow
        }
    }

    impl Drop for Follow {
        fn drop(&mut self) {
            FOLLOWED.set(None);
        }
    }

    pub(super) fn story_wants(vm: &piney_event::vm::Vm, save: &piney_data::save::SaveData) -> Vec<Want> {
        use piney_event::ir::{Cond, Tag};
        let lib = vm.library();
        let base = 100 * (lib.volume.number() - 1);
        let done = |e: i16| save.event_flag(e.max(0) as usize) & (1 << 62) != 0;
        let status = |i: i16| i32::from(save.event_status(i.clamp(0, 79) as usize));
        let mut out = Vec::new();
        let events = FOLLOWED.get().map_or(base..base + 50, |n| n..n + 1);
        for n in events {
            let Some(script) = lib.script(n) else { continue };
            let flag = save.event_flag(n as usize);
            if flag & (3 << 62) != 0 {
                continue;
            }
            if !script.open.iter().all(|c| !matches!(*c, Cond::EventDone { event } if !done(event))) {
                continue;
            }
            // The members the event refuses to go on without (a block
            // that wants them `not_in_party` stops the player): the only
            // `in_party` wants. Other `in_party` blocks are lines for
            // whoever came along.
            let required: Vec<i16> = script
                .blocks
                .iter()
                .flat_map(|b| &b.conds)
                .filter_map(|c| match *c {
                    Cond::NotInParty { pc } => Some(pc),
                    _ => None,
                })
                .collect();
            // The members the event takes as a pair: its block for Kite and
            // `pc` alone unbars the way (event 21's `del_area_code`), so its
            // `party_other` blocks refuse. Elsewhere (event 313) the pair
            // is the refusal and `party_other` the way on.
            let pairs: Vec<i16> = script
                .blocks
                .iter()
                .filter(|b| b.ops.iter().any(|o| matches!(o, piney_event::ir::Op::DelAreaCode { .. })))
                .flat_map(|b| &b.conds)
                .filter_map(|c| match *c {
                    Cond::InPartyOf2 { pc } => Some(pc),
                    _ => None,
                })
                .collect();
            let mut scene = [-1i16; 6];
            let mut point = -1i32;
            let mut after = -1i16;
            let mut held = true;
            // The `game_status` (2 or 3) the block is set on, off The World.
            let mut away: Option<i16> = None;
            // The fields where the event put a foe (`entry 5`).
            let mut foes: Vec<i16> = Vec::new();
            for (b, block) in script.blocks.iter().enumerate() {
                for t in &block.tags {
                    match *t {
                        Tag::GameStatus { status } if status != 5 => {
                            (scene, point) = ([-1; 6], -1);
                            away = matches!(status, 2 | 3).then_some(status);
                        }
                        Tag::GameStatus { .. } => away = None,
                        Tag::Scene { area, town, field, dungeon, floor, block } => {
                            (scene, point, away) = ([area, town, field, dungeon, floor, block], -1, None)
                        }
                        Tag::InTown { town } => (scene, point, away) = ([0, town, -1, -1, -1, -1], -1, None),
                        Tag::InField { town, field } => (scene, point, away) = ([1, town, field, -1, -1, -1], -1, None),
                        Tag::InDungeon { town, field, dungeon } => {
                            (scene, point, away) = ([2, town, field, dungeon, -1, -1], -1, None)
                        }
                        Tag::BlockDone { num } => after = num,
                        Tag::InPoint { num } => point = i32::from(num),
                        Tag::Status { index, num, comp } => {
                            held = comp.test(status(index), i32::from(num)).unwrap_or(false)
                        }
                        Tag::StatusRange { index, lo, hi } => {
                            held = (i32::from(lo)..=i32::from(hi)).contains(&status(index))
                        }
                        _ => {}
                    }
                }
                if scene[0] == 1 && block.ops.iter().any(|o| matches!(o, piney_event::ir::Op::Entry { ty: 5, .. })) {
                    foes.push(scene[2]);
                }
                if b < 62 && flag & (1 << b) != 0 {
                    continue;
                }
                // A block that plays again each time is a side line: its
                // event point is not where the story goes next (event 115's
                // point 3, 113's point 2).
                let repeats = block.ops.iter().any(|o| matches!(o, piney_event::ir::Op::Repeatable {}));
                if !held || (after >= 0 && flag & (1 << (after & 63)) == 0) {
                    continue;
                }
                if let Some(pc) = block.conds.iter().find_map(|c| match *c {
                    Cond::PartyOther { pc } if pairs.contains(&pc) => Some(i32::from(pc)),
                    _ => None,
                }) {
                    out.push(Want::Only(pc));
                }
                let reachable = block.conds.iter().all(|c| match *c {
                    Cond::Status { index, num, comp } => comp.test(status(index), i32::from(num)).unwrap_or(false),
                    Cond::StatusRange { index, lo, hi } => (i32::from(lo)..=i32::from(hi)).contains(&status(index)),
                    Cond::EventDone { event } => done(event),
                    Cond::HasItem { pc, category, id, num, comp } => {
                        piney_event::vm::has_item(save, pc, category, id, num, comp)
                    }
                    Cond::NotInParty { .. } | Cond::Answer { .. } => false,
                    _ => true,
                });
                // A block that unbars an area only with Kite alone is no
                // refusal: it is the way there.
                let unbars = block.ops.iter().any(|o| matches!(o, piney_event::ir::Op::DelAreaCode { .. }));
                if unbars && block.conds.iter().any(|c| matches!(*c, Cond::NotInParty { pc: -1 })) {
                    out.push(Want::Alone);
                }
                // Short of nothing but an answer (event 313's "Are you
                // ready?"): the party its `in_party` and `party_other` ask
                // for, gathered before the question.
                let answered = block.conds.iter().all(|c| match *c {
                    Cond::Status { index, num, comp } => comp.test(status(index), i32::from(num)).unwrap_or(false),
                    Cond::StatusRange { index, lo, hi } => (i32::from(lo)..=i32::from(hi)).contains(&status(index)),
                    Cond::EventDone { event } => done(event),
                    Cond::NotInParty { .. } | Cond::HasItem { .. } => false,
                    _ => true,
                });
                if !reachable && answered {
                    for c in &block.conds {
                        match *c {
                            Cond::InParty { pc } if required.contains(&pc) => out.push(Want::Party(i32::from(pc))),
                            Cond::PartyOther { pc } if !pairs.contains(&pc) => out.push(Want::Others(i32::from(pc))),
                            _ => {}
                        }
                    }
                }
                if !reachable {
                    // Short of nothing but an important item: the way on.
                    let item = block.conds.iter().find_map(|c| match *c {
                        Cond::HasItem { pc: 0, category: 15, id, num, comp }
                            if !piney_event::vm::has_item(save, 0, 15, id, num, comp) =>
                        {
                            Some(id)
                        }
                        _ => None,
                    });
                    let rest = block.conds.iter().all(|c| match *c {
                        Cond::HasItem { .. } => true,
                        Cond::Status { index, num, comp } => comp.test(status(index), i32::from(num)).unwrap_or(false),
                        Cond::StatusRange { index, lo, hi } => (i32::from(lo)..=i32::from(hi)).contains(&status(index)),
                        Cond::EventDone { event } => done(event),
                        Cond::NotInParty { .. } | Cond::Answer { .. } => false,
                        _ => true,
                    });
                    if let Some(id) = item.filter(|_| rest) {
                        out.push(Want::Item(id));
                    }
                    continue;
                }
                if let Some(status) = away {
                    out.push(Want::Leave { desktop: status == 2 });
                }
                let clear = block.conds.iter().any(|c| matches!(c, Cond::NoActive {}));
                match scene {
                    [0, town, ..] if town >= 0 => out.push(Want::Town(i32::from(town))),
                    [1, _, field, .., block] if field >= 0 => {
                        out.push(Want::Area(field));
                        if block >= 0 {
                            out.push(Want::FieldBlock(field, block));
                        }
                        if clear && foes.contains(&field) {
                            out.push(Want::Clear(field));
                        }
                    }
                    [2, _, field, dungeon, ..] if field >= 0 => {
                        out.extend([Want::Area(field), Want::Dungeon(field, dungeon)])
                    }
                    _ => {}
                }
                let dungeon = match scene {
                    [2, _, field, dungeon, ..] if field >= 0 => Some((field, dungeon)),
                    _ => None,
                };
                if point >= 0 && !repeats {
                    out.push(Want::Point(point, dungeon));
                }
                for c in &block.conds {
                    match *c {
                        Cond::GateWords { area, .. } => out.push(Want::Area(area)),
                        Cond::InParty { pc } if required.contains(&pc) => out.push(Want::Party(i32::from(pc))),
                        Cond::InPoint { num } if !repeats => out.push(Want::Point(i32::from(num), dungeon)),
                        Cond::NearMarker { marker, bounds, comp }
                            if !repeats && comp.test(0, i32::from(bounds)) == Some(true) =>
                        {
                            out.push(Want::Marker(marker))
                        }
                        _ => {}
                    }
                }
            }
        }
        out
    }

    /// The row of `town` in the gate's Towns list (`townMoveFlag`'s towns
    /// but this one).
    fn town_row(w: &crate::mode::area::AreaMode, town: i32) -> Option<usize> {
        use piney_fieldui::menus::gate::TOWN_MOVE_FLAG;
        let save = &w.world().state().save;
        let here = w.world().scene().town;
        let flag = i32::from(save.i16(TOWN_MOVE_FLAG));
        // The gate's town 4 is town 5 while `eventStatus[51]` is set (from
        // Mutation on: `GtTownMenu`'s warp, Quarantine's event 301).
        let five = w.world().volume() != piney_data::volume::Volume::Inf && save.event_status(51) != 0;
        let lands = |t: i32| if t == 4 && five { 5 } else { t };
        (0..5).filter(|&t| flag & (1 << t) != 0 && t != here).position(|t| lands(t) == town)
    }

    /// The row of `area` in this server's Word List, or the town (by its
    /// row in the Towns list) on a server whose list has it.
    fn area_way(w: &crate::mode::area::AreaMode, area: i16) -> Option<GateGoal> {
        use piney_fieldui::menus::gate::{GATE_ORDER_LIST, TOWN_MOVE_FLAG};
        let save = &w.world().state().save;
        let list = |server: usize| -> Vec<i16> {
            (0..64).map(|k| save.i16(GATE_ORDER_LIST + 128 * server + 2 * k)).filter(|&a| a >= 0).collect()
        };
        let server = w.server().clamp(0, 4) as usize;
        if let Some(row) = list(server).iter().position(|&a| a == area) {
            return Some(GateGoal::Area(row));
        }
        let flag = i32::from(save.i16(TOWN_MOVE_FLAG));
        let exe = w.world().scene().exe;
        let town = (0..5).find(|&t| {
            let s = piney_world::area::server_of_town(exe, t).expect("a town of 0 or more");
            flag & (1 << t) != 0 && list(s as usize).contains(&area)
        })?;
        town_row(w, town).map(GateGoal::Town)
    }

    /// The member to call into the party: of those with an address who
    /// answer calls (`callable`'s bits) and are not in it, one who knows
    /// Rip Maen, else one with a recovery skill, else the first.
    fn companion(w: &crate::mode::area::AreaMode, party: &[i32], callable: u32) -> Option<i32> {
        let state = w.world().state();
        let items = &w.ui().texts().items;
        let skills = |pc: i32| (0..20).map(move |k| piney_fieldui::items::save_skill(state, pc as usize, k));
        let rank = |pc: i32| {
            if skills(pc).any(|x| x == 180) {
                0
            } else if skills(pc).any(|x| x >= 0 && items.skill(i32::from(x)).is_some_and(|p| p.kind & 0x40000 != 0)) {
                1
            } else {
                2
            }
        };
        (1..32).filter(|&pc| callable & (1 << pc) != 0 && !party.contains(&pc)).min_by_key(|&pc| rank(pc))
    }

    /// What the story autopilot goes to the Chaos Gate for.
    #[derive(Clone, Copy, Debug)]
    pub(super) enum GateGoal {
        /// The marked story area at this row of the Word List.
        Area(usize),
        /// The town at this row of the Towns list, whose server has one.
        Town(usize),
        /// Log out: a mail waits unread (the events' `mail_got` wants it
        /// read on the desktop), or a post on the board (`bbs_read`).
        LogOut,
        /// Speak to this one in the town, an event's target (`add_target`):
        /// an NPC or merchant, a party character (event 11's BlackRose) or
        /// the Chaos Gate (event 11's, type 13).
        Talk(piney_world::world::CharId),
        /// Walk to this marker of the town (`markerEvTbl`), which an
        /// event's `near_marker` waits for (event 13's 31).
        Marker(i16),
        /// Call this member into the party (PERSONAL, Party, Add).
        Invite(i32),
        /// Send the members away (PERSONAL, Party, Disband): the story
        /// wants Kite alone.
        Disband,
        /// Buy from this merchant (an NPC's code) what [`Buy`] asks for.
        Shop(i32),
        /// Sell to this merchant what [`Errands::sells`] lets go.
        Sell(i32),
    }

    /// An item the autopilot carries out of town: so many of it, bought
    /// at a shop of the town when Kite has fewer (the survey pilot's
    /// Speed Charms for golden goblins).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) struct Buy {
        pub(super) item: (i8, i16),
        pub(super) carry: i32,
    }

    /// What the autopilot's town walk is to do besides the story: buy
    /// ([`Buy`]: up to `carry`), sell (down to `carry` kept), and go to an
    /// area of its own first (a detour to grind in).
    #[derive(Clone, Copy, Debug, Default)]
    pub(super) struct Errands<'a> {
        pub(super) buys: &'a [Buy],
        pub(super) sells: &'a [Buy],
        pub(super) detour: Option<i16>,
    }

    /// The Buy menu's stock row of `item` at merchant `code` of this town:
    /// its list by the merchant's type (`BuyMenu`: 0x100 the equipment's,
    /// 0x800 the magic's, else the items') on this server.
    fn stock_row(w: &crate::mode::area::AreaMode, code: i32, (cat, id): (i8, i16)) -> Option<usize> {
        let world = w.world();
        let ty = town_cast(world).npcs().merchants().find(|m| m.core.code() == code)?.core.row.flags;
        let f = piney_data::tables::fieldui::of(world.volume());
        // `VenderMenu`'s three (0x100 the weapons, 0x400 the items, 0x800
        // the magic); the Recorder (0x1000) and the Elf (0x200) sell none.
        let lists = match ty {
            t if t & 0x100 != 0 => f.equip_shop,
            t if t & 0x800 != 0 => f.magic_shop,
            t if t & 0x400 != 0 => f.item_shop,
            _ => return None,
        };
        let stock = lists.get(w.server().clamp(0, 4) as usize)?;
        stock.iter().take_while(|&&c| c > 0).position(|&c| c == (i32::from(cat) << 16 | i32::from(id)))
    }

    /// The bag's page (`SetItemList`'s table) that holds category `cat`:
    /// -1 the usable items (10, 13), -2 the equipment (0-9), else that one.
    fn page_of(t: &piney_fieldui::items::ItemTables, cat: i8) -> i16 {
        let c = i32::from(cat);
        let lists = |f: i32| match f {
            -1 => c == 10 || c == 13,
            -2 => (0..10).contains(&c),
            f => c == f,
        };
        t.pages.iter().position(|&f| lists(f)).unwrap_or(0) as i16
    }

    /// How many of `buy` Kite still wants (none past 99 carried), as many
    /// as his gold pays for.
    fn short_of(w: &crate::mode::area::AreaMode, buy: &Buy) -> i32 {
        let state = w.world().state();
        let (cat, id) = buy.item;
        let have: i32 = (0..piney_fieldui::items::ITEMS)
            .map(|k| piney_fieldui::items::save_item(state, 0, k))
            .filter(|it| (it.cat, it.id) == (cat, id))
            .map(|it| i32::from(it.num))
            .sum();
        let price = w.ui().texts().items.item(i32::from(cat), i32::from(id)).map_or(0, |p| p.price).max(1);
        let gold = state.save.i32(piney_fieldui::menus::shop::GOLD);
        (buy.carry.min(99) - have).min(gold / price).max(0)
    }

    /// How many of `sell` Kite has over the `carry` he keeps.
    fn over(w: &crate::mode::area::AreaMode, sell: &Buy) -> i32 {
        let state = w.world().state();
        let have: i32 = (0..piney_fieldui::items::ITEMS)
            .map(|k| piney_fieldui::items::save_item(state, 0, k))
            .filter(|it| (it.cat, it.id) == sell.item)
            .map(|it| i32::from(it.num))
            .sum();
        (have - sell.carry).max(0)
    }

    /// A merchant of this town who buys (`VenderMenu`'s three: 0x100, 0x400,
    /// 0x800), when Kite has any of `sells` over what he keeps.
    fn sell_at(w: &crate::mode::area::AreaMode, sells: &[Buy]) -> Option<i32> {
        sells.iter().any(|b| over(w, b) > 0).then_some(())?;
        // The nearest of them to Kite.
        let world = w.world();
        let kite = world.kite().pos().map(f32::from_bits);
        let far = |code: i32| {
            world.char_place(piney_world::world::CharId::Npc(code)).map_or(f32::MAX, |(p, _)| {
                let p = p.map(f32::from_bits);
                (p[0] - kite[0]).hypot(p[1] - kite[1])
            })
        };
        town_cast(world)
            .npcs()
            .merchants()
            .filter(|m| m.core.row.flags & 0xd00 != 0)
            .map(|m| m.core.code())
            .min_by(|&a, &b| far(a).total_cmp(&far(b)))
    }

    /// The merchant of this town who sells the first of `buys` Kite is
    /// short of: its code.
    fn shop_for(w: &crate::mode::area::AreaMode, buys: &[Buy]) -> Option<i32> {
        let world = w.world();
        buys.iter().filter(|b| short_of(w, b) > 0).find_map(|b| {
            town_cast(world).npcs().merchants().map(|m| m.core.code()).find(|&c| stock_row(w, c, b.item).is_some())
        })
    }

    /// What the story autopilot goes for in a town, in order: an event's
    /// NPC to talk to, a mail or post unread (log out), another town, a
    /// member to call, an area's words, the marks. None with none.
    pub(super) fn gate_goal(
        w: &crate::mode::area::AreaMode,
        talked: &[piney_world::world::CharId],
        errands: &Errands,
    ) -> Option<GateGoal> {
        use piney_world::world::CharId;
        let (buys, detour) = (errands.buys, errands.detour);
        let save = &w.world().state().save;
        // A mail unread, or a post new on the board (posted, or written
        // for the player: 1, 7): the top page reads them. Not the posts
        // while the events hold the board (operate 7, event 108).
        let board = w.vm().is_none_or(|vm| vm.operate() & (1 << 7) == 0);
        let mail = (0..piney_data::save::MAIL_SLOTS).any(|n| matches!(save.mail(n), 1 | 2));
        let posts = board
            && (0..piney_data::save::BBS_THREADS)
                .any(|t| (0..piney_data::save::BBS_MESSAGES).any(|m| matches!(save.bbs(t, m), 1 | 7)));
        // An NPC of this town the events wait to be spoken to (`add_target`)
        // comes before the gate.
        let world = w.world();
        let talk = world.event_targets().iter().find_map(|&(ty, code)| {
            // 3 and 4 a PC, 8-12 a merchant (event 16's five), both town NPCs.
            let who = match ty {
                2 => CharId::Member(i32::from(code)),
                3 | 4 | 8..=12 => CharId::Npc(i32::from(code)),
                13 => CharId::Object(code),
                _ => return None,
            };
            (!talked.contains(&who) && world.char_place(who).is_some()).then_some(who)
        });
        // What the story waits for, in order: a talk here, another town,
        // a member it wants in the party (one with an address who answers
        // calls, while there is room), an area's words.
        let wants = w.vm().map_or_else(Vec::new, |vm| story_wants(vm, save));
        let here = w.world().scene().town;
        let party = world.party();
        let flags = save.i32(piney_data::save::offset::PARTY_MEMBER_FLAG) as u32;
        let calls = save.i32(piney_data::save::offset::PARTY_MEMBER_CALL) as u32;
        let alone = wants.contains(&Want::Alone);
        // The one member the story takes along, the others sent away.
        let only = wants.iter().find_map(|&x| match x {
            Want::Only(pc) => Some(pc),
            _ => None,
        });
        let others = only.is_some_and(|pc| party.iter().skip(1).any(|&m| m != -1 && m != pc));
        let closing = crate::mode::start::story(world.volume()).iter().any(|&n| {
            let x = save.event_flag(n as usize);
            x & 1 << 63 != 0 && x & 1 << 62 == 0
        });
        // A marker of this town the story waits at, unless Kite is there.
        let kite = world.kite().pos().map(f32::from_bits);
        let marker = wants.iter().find_map(|&x| match x {
            Want::Marker(m) => world
                .marker(m)
                .filter(|mk| (mk.pos[0] - kite[0]).hypot(mk.pos[1] - kite[1]) > 200.0)
                .map(|_| GateGoal::Marker(m)),
            _ => None,
        });
        // The party a question waits on (event 313's BlackRose and someone
        // else): gathered before the talk that asks it.
        let callable = |pc: i32| flags & calls & (1 << pc) != 0;
        let gather = wants.iter().find_map(|&x| match x {
            Want::Party(pc) if !alone && !party.contains(&pc) && party.contains(&-1) && callable(pc) => {
                Some(GateGoal::Invite(pc))
            }
            Want::Others(pc)
                if party.contains(&pc) && party.contains(&-1) && !party.iter().skip(1).any(|&m| m != -1 && m != pc) =>
            {
                companion(w, &party, flags & calls).map(GateGoal::Invite)
            }
            _ => None,
        });
        // What Kite is to carry out, bought here first.
        // A detour the pilot asks for (an area to grind in before a stretch
        // the story wants Kite alone for): the stock, the free slots filled,
        // then that area; no disband.
        let detour = detour.and_then(|a| {
            let fill = party.contains(&-1).then(|| companion(w, &party, flags & calls)).flatten();
            shop_for(w, buys).map(GateGoal::Shop).or(fill.map(GateGoal::Invite)).or_else(|| area_way(w, a))
        });
        let wanted =
            detour.or_else(|| {
                shop_for(w, buys)
                    .map(GateGoal::Shop)
                    .or_else(|| sell_at(w, errands.sells).map(GateGoal::Sell))
                    .or(marker)
                    .or_else(|| {
                        // Not while this town is wanted too (event 22's Mac Anu and
                        // Dun Loireag): the two would send Kite back and forth.
                        let here_wanted = wants.contains(&Want::Town(here));
                        wants.iter().find_map(|&x| match x {
                            Want::Town(t) if t != here && !here_wanted => town_row(w, t).map(GateGoal::Town),
                            _ => None,
                        })
                    })
                    .or(gather)
                    .or_else(|| (alone && party.iter().skip(1).any(|&m| m != -1)).then_some(GateGoal::Disband))
                    .or_else(|| others.then_some(GateGoal::Disband))
                    .or_else(|| {
                        wants.iter().find_map(|&x| match x {
                            Want::Party(pc)
                                if !alone
                                    && !party.contains(&pc)
                                    && party.contains(&-1)
                                    && flags & (1 << pc) != 0
                                    && calls & (1 << pc) != 0 =>
                            {
                                Some(GateGoal::Invite(pc))
                            }
                            _ => None,
                        })
                    })
                    .or_else(|| {
                        // Such a member, the party full (event 210's Piros, after
                        // 209's Balmung and Wiseman): the others sent away first.
                        let full = !party.contains(&-1);
                        let callable = |pc: i32| flags & calls & (1 << pc) != 0;
                        wants
                    .iter()
                    .any(|&x| matches!(x, Want::Party(pc) if !alone && full && !party.contains(&pc) && callable(pc)))
                    .then_some(GateGoal::Disband)
                    })
                    .or_else(|| {
                        // Going out: the free slots filled first, as a player
                        // would, with the members who answer calls, those who
                        // revive or heal first.
                        let out = wants.iter().any(|&x| matches!(x, Want::Area(a) if area_way(w, a).is_some()));
                        (out && !alone && only.is_none() && party.contains(&-1))
                            .then(|| companion(w, &party, flags & calls))
                            .flatten()
                            .map(GateGoal::Invite)
                    })
                    .or_else(|| {
                        wants.iter().find_map(|&x| match x {
                            Want::Area(a) => area_way(w, a),
                            _ => None,
                        })
                    })
            });
        // A mail comes before the story's wants (events wait on it); a
        // post only when the story wants nothing here (event 108 holds the
        // board on the top page, not in town).
        Some(match (talk, wanted, marked_areas(w).last(), marked_town(w)) {
            (Some(_), ..) if gather.is_some() => gather?,
            (Some(who), ..) => GateGoal::Talk(who),
            _ if mail => GateGoal::LogOut,
            (None, Some(g), ..) => g,
            _ if posts => GateGoal::LogOut,
            // The story goes on on the desktop or the top page (event 107's
            // Quit after its town).
            _ if wants.iter().any(|w| matches!(w, Want::Leave { .. })) => GateGoal::LogOut,
            // A story event closed (its `end_event`) turns done, and the
            // next one opens on it, only at the next mode's
            // `ccStartThEvent` (event 12 after 11, 14 after 13): out first.
            (None, None, ..) if closing => GateGoal::LogOut,
            (None, None, Some(&(row, _)), _) => GateGoal::Area(row),
            (None, None, None, Some(row)) => GateGoal::Town(row),
            (None, None, None, None) => return None,
        })
    }

    /// The story autopilot's way from a town: Kite walks to the Chaos Gate
    /// (gimmick 16) and speaks to it; the gate's menu (28), then Word List
    /// (59), the marked area's row and Warp, or else, with a mail unread,
    /// Log Out (11) and OK. None with neither, or while a window waits
    /// (the rest of [`story_player`] then).
    fn gate_player(
        w: &crate::mode::area::AreaMode,
        f: u64,
        talked: &[piney_world::world::CharId],
        errands: &Errands,
    ) -> Option<Raw> {
        use piney_world::world::CharId;
        let buys = errands.buys;
        let still =
            |buttons: Buttons| Raw { buttons, analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        let goal = gate_goal(w, talked, errands)?;
        let world = w.world();
        let ui = w.ui();
        let c = &ui.ctrl;
        let every = |n: u64, b: Buttons| still(if f.is_multiple_of(n) { b } else { Buttons::NONE });
        let go_to = |to: usize| match c.list().select {
            s if s as usize == to => Buttons::CROSS,
            s if (s as usize) < to => Buttons::DOWN,
            _ => Buttons::UP,
        };
        let go_to_item = |item: i16| {
            let l = c.list();
            match l.items.iter().take(l.y.max(0) as usize).position(|&it| it == item) {
                Some(r) => go_to(r),
                None => Buttons::NONE,
            }
        };
        match (ui.menu_type(), c.proccess, goal) {
            (28, 1, GateGoal::Area(_)) => return Some(every(8, go_to_item(59))),
            (28, 1, GateGoal::Town(_)) => return Some(every(8, go_to_item(61))),
            (61, 2, GateGoal::Town(row)) => return Some(every(8, go_to(row))),
            (61, 5, _) => return Some(every(8, go_to(0))),
            (0, 1, GateGoal::LogOut) => return Some(every(8, go_to_item(11))),
            (59, 2, GateGoal::Area(row)) => return Some(every(8, go_to(row))),
            (59, 4, _) => return Some(every(8, Buttons::CROSS)),
            (11, 1, _) => return Some(every(8, go_to(0))),
            // A walking PC's list opened on a passer-by, not on the one
            // the pilot went to (he stepped in as the command target as
            // OK went): back out.
            (22, ..) if !matches!(goal, GateGoal::Talk(who) if world.command_target_id() == Some(who)) => {
                return Some(every(8, Buttons::CIRCLE));
            }
            // A talk the events do not take (the NPC's own line): on.
            (22, _, GateGoal::Talk(..)) => return Some(every(8, Buttons::CROSS)),
            // The PC's line (`TalkMenu`): OK closes it, back to his list.
            (47, ..) => return Some(every(8, Buttons::CROSS)),
            // The shop: Buy (52), the item's row, the count up to what
            // Kite is short of, OK, and OK to the question; a refusal's
            // lines closed. Once nothing is short, back out.
            (24, 1, GateGoal::Shop(_)) => return Some(every(8, go_to_item(52))),
            (52, 1, GateGoal::Shop(code)) => {
                let row = buys.iter().filter(|b| short_of(w, b) > 0).find_map(|b| stock_row(w, code, b.item));
                return Some(every(8, row.map_or(Buttons::CIRCLE, go_to)));
            }
            (52, 2, GateGoal::Shop(code)) => {
                let want = buys
                    .iter()
                    .find(|b| short_of(w, b) > 0 && stock_row(w, code, b.item) == Some(c.list().select.max(0) as usize))
                    .map_or(0, |b| short_of(w, b));
                let b = match i32::from(c.wait_count) {
                    n if n < want => Buttons::UP,
                    n if n > want => Buttons::DOWN,
                    _ => Buttons::CROSS,
                };
                return Some(every(8, b));
            }
            (52, 4, GateGoal::Shop(_)) => return Some(every(8, go_to(0))),
            (52, 10..=12, _) => return Some(every(8, Buttons::CROSS)),
            (52, _, GateGoal::Shop(_)) => return Some(still(Buttons::NONE)),
            // The sale: Sell (51), the page and row of the first thing over
            // what Kite keeps, the count up to the surplus, OK, and Yes.
            // Once nothing is over, back out.
            (24, 1, GateGoal::Sell(_)) => return Some(every(8, go_to_item(51))),
            (51, 1, GateGoal::Sell(_)) => {
                let items = &ui.texts().items;
                let state = world.state();
                let Some(b) = errands.sells.iter().find(|b| over(w, b) > 0) else {
                    return Some(every(8, Buttons::CIRCLE));
                };
                let page = page_of(items, b.item.0);
                if c.list().page != page {
                    return Some(every(8, if c.list().page < page { Buttons::RIGHT } else { Buttons::LEFT }));
                }
                let list = piney_fieldui::items::item_list(items, state, 0, i32::from(page));
                let row = list.iter().position(|it| (it.cat, it.id) == b.item);
                return Some(every(8, row.map_or(Buttons::CIRCLE, go_to)));
            }
            (51, 2, GateGoal::Sell(_)) => {
                let items = &ui.texts().items;
                let page = i32::from(c.list().page);
                let list = piney_fieldui::items::item_list(items, world.state(), 0, page);
                let it = list.get(c.list().select.max(0) as usize).copied();
                let want = it
                    .and_then(|it| errands.sells.iter().find(|b| b.item == (it.cat, it.id)))
                    .map_or(0, |b| over(w, b));
                let b = match i32::from(c.wait_count) {
                    _ if want == 0 => Buttons::CIRCLE,
                    n if n < want => Buttons::UP,
                    n if n > want => Buttons::DOWN,
                    _ => Buttons::CROSS,
                };
                return Some(every(8, b));
            }
            (51, 4, GateGoal::Sell(_)) => return Some(every(8, go_to(0))),
            (51, _, GateGoal::Sell(_)) => return Some(still(Buttons::NONE)),
            // A shop's or a breeder's own menu, opened by a talk, or the
            // Sell page with nothing left over: back out.
            (23..=27 | 44..=46 | 51 | 52, ..) => return Some(every(8, Buttons::CIRCLE)),
            // The call: PERSONAL, Party, Add, the member's face, OK, and
            // the greeting closed.
            (0, 1, GateGoal::Invite(_)) => return Some(every(8, go_to_item(9))),
            (9, 1, GateGoal::Invite(_)) => return Some(every(8, go_to_item(68))),
            (68, 2, GateGoal::Invite(pc)) if i32::from(c.face_num) == pc => return Some(every(8, Buttons::CROSS)),
            (68, 2, GateGoal::Invite(_)) => return Some(every(8, Buttons::DOWN)),
            (68, 5, _) => return Some(every(8, Buttons::CROSS)),
            (68, p, _) if p >= 20 => return Some(every(24, Buttons::CROSS)),
            // The disband: PERSONAL, Party, Disband, Yes, and each
            // member's goodbye closed.
            (0, 1, GateGoal::Disband) => return Some(every(8, go_to_item(9))),
            (9, 1, GateGoal::Disband) => return Some(every(8, go_to_item(70))),
            (70, 1, _) => return Some(every(8, go_to(0))),
            (70, p, _) if p >= 10 => return Some(every(24, Buttons::CROSS)),
            // A protected area's hack: each slot's cores up to the count
            // its protect row asks, the next slot, and OK.
            // An event's lines over the hack (event 18's lesson on the
            // cores after `virus_core`): OK through them.
            (62, ..) if w.vm().is_some_and(|v| v.playing().is_some()) => return Some(every(24, Buttons::CROSS)),
            (62, ..) => {
                let Some(h) = c.hack.as_deref() else { return Some(still(Buttons::NONE)) };
                let need = |k: usize| h.protect[2 * k + 1];
                let b = if (0..4).all(|k| h.set_num[k] == need(k)) {
                    Buttons::CROSS
                } else if h.set_num[h.select as usize & 3] < need(h.select as usize & 3) {
                    Buttons::UP
                } else {
                    Buttons::LEFT
                };
                return Some(every(8, b));
            }
            (-1, ..) => {}
            _ => return None,
        }
        let waiting = w.calls().iter().rev().find_map(|(_, c)| {
            if c.starts_with("message_open") || c.starts_with("announce") || c.starts_with("info_lines") {
                Some(true)
            } else if c.starts_with("message_check") || c.starts_with("message_close") {
                Some(false)
            } else {
                None
            }
        });
        if waiting == Some(true) {
            return None;
        }
        if let GateGoal::LogOut | GateGoal::Invite(_) | GateGoal::Disband = goal {
            return Some(every(30, Buttons::TRIANGLE));
        }
        let who = match goal {
            GateGoal::Talk(who) => who,
            GateGoal::Shop(code) => CharId::Npc(code),
            _ => CharId::Object(piney_world::event::gate::GIMMICK),
        };
        let g = match goal {
            GateGoal::Marker(m) => world.marker(m)?.pos,
            _ => {
                if world.command_target_id() == Some(who) {
                    return Some(every(24, Buttons::CROSS));
                }
                world.char_place(who)?.0.map(f32::from_bits)
            }
        };
        let p = world.kite().pos().map(f32::from_bits);
        // Beside the NPC with the Chaos Gate the target (the SEARCH events'
        // NPC stands at its dummy, `DMY_gate`, and the gate comes first):
        // the stick let go and pushed again, which steps the target on
        // (`ccSelectTarget` mode 2, the stick's power rising past 64).
        let beside = (g[0] - p[0]).hypot(g[1] - p[1]) < 400.0;
        let gate = world.command_target_id() == Some(CharId::Object(piney_world::event::gate::GIMMICK));
        if matches!(goal, GateGoal::Talk(..)) && !matches!(who, CharId::Object(_)) && beside && gate && f % 16 < 8 {
            return Some(still(Buttons::NONE));
        }
        let cam_z = f32::from_bits(world.camera().list.rot()[2]);
        Some(stick_toward(cam_z, (g[0] - p[0]).atan2(-(g[1] - p[1]))))
    }

    /// A new game's Log in played through event 2 into story area 14's
    /// field, then `frames` more frames there: the session and the frames
    /// it took to reach the field. None without the disc.
    fn story_to_field(frames: u64) -> Option<(Session, u64)> {
        story_to_field_with(frames, |_| {})
    }

    /// [`story_to_field`], `each` seeing the session after every frame in
    /// the field.
    fn story_to_field_with(frames: u64, mut each: impl FnMut(&Session)) -> Option<(Session, u64)> {
        let iso = crate::check_image("infection");
        if !iso.exists() {
            eprintln!("infection.iso not present; skipped");
            return None;
        }
        let mut s = first_log_in(iso);
        let mut pad = Pad::default();
        let mut f = 0u64;
        while !matches!(s.stage, Stage::Area(ref t) if !t.in_town()) {
            f += 1;
            let raw = story_player(&s, f);
            pad.read(&raw);
            s.step(&pad);
            s.take_events();
            assert!(f < 20_000, "no field: {}", Mode::title(&s));
        }
        let arrived = f;
        for _ in 0..frames {
            f += 1;
            let raw = story_player(&s, f);
            pad.read(&raw);
            s.step(&pad);
            s.take_events();
            each(&s);
        }
        Some((s, arrived))
    }

    /// A new game's first Log in, as the story helpers start it.
    fn first_log_in(iso: PathBuf) -> Session {
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let (mut state, vm) = crate::mode::world::new_game_events(&mut disc).unwrap();
        let scene = piney_world::area::Scene::first_log_in(volume_of(&iso), &mut state.save);
        Session::in_world(iso, archive, None, state, Some(vm), scene, None).unwrap()
    }

    /// Prints what event 3 asked in the field: `cargo test --release -p
    /// piney-game event_3_log -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn event_3_log() {
        let Some((s, arrived)) = story_to_field(4000) else { return };
        let Stage::Area(a) = &s.stage else { panic!("left the field: {}", Mode::title(&s)) };
        println!("the field from frame {arrived}; {}", Mode::title(&s));
        for (fr, c) in a.calls() {
            println!("{fr:5} {c}");
        }
    }

    /// The session stepped by [`story_player`] until the area's call log
    /// has a call starting with `until`, then `more` frames; each frame's
    /// raw pad with the session's frame number.
    fn story_until(s: &mut Session, f: &mut u64, until: &str, more: u64, log: &mut Vec<(u64, Raw)>) {
        let mut pad = Pad::default();
        let seen = |s: &Session| match &s.stage {
            Stage::Area(a) if !a.in_town() => a.calls().iter().any(|(_, c)| c.starts_with(until)),
            _ => false,
        };
        let mut left = None;
        while left != Some(0) {
            *f += 1;
            let raw = story_player(s, *f);
            log.push((*f, raw));
            pad.read(&raw);
            s.step(&pad);
            s.take_events();
            left = match left {
                None if seen(s) => Some(more),
                Some(n) => Some(n - 1),
                l => l,
            };
            assert!(*f < 30_000, "no {until}: {}", Mode::title(s));
        }
    }

    /// Prints the battle's state through event 3: `cargo test --release -p
    /// piney-game event_3_battle_log -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn event_3_battle_log() {
        let mut n = 0u32;
        let r = story_to_field_with(4500, |s| {
            let Stage::Area(a) = &s.stage else { return };
            let w = a.world();
            let c = w.combat();
            n += 1;
            if !n.is_multiple_of(50) || c.kite.is_none() {
                return;
            }
            let pos = |i: usize| c.scene.chars[i].pos.map(f32::from_bits);
            let k = c.kite.unwrap_or(0);
            let ens: Vec<String> = c
                .ctrl
                .list(piney_battle::enemy::entry::Kind::Enemy)
                .iter()
                .map(|&e| {
                    format!(
                        "{e}:{:?} hp{} act{}",
                        pos(e),
                        c.scene.chars[e].hp,
                        c.foes[e].as_ref().map_or(-1, |x| x.act_num)
                    )
                })
                .collect();
            let mcs: Vec<String> = c
                .ctrl
                .list(piney_battle::enemy::entry::Kind::Circle)
                .iter()
                .map(|&e| format!("{e}:{:?}", pos(e)))
                .collect();
            println!(
                "{} kite {:?} act {} hp {}/{} lv{} exp{} skill {}/{} runs {} listed {} target {:?} enemies {:?} circles {:?} inBattle {}",
                Mode::title(s),
                pos(k),
                c.scene.chars[k].spc_char.act_num,
                c.scene.chars[k].hp,
                c.scene.chars[k].max_hp,
                c.scene.chars[k].level(),
                c.scene.chars[k].spc().map_or(0, |p| p.base.exp),
                c.scene.chars[k].skill_id,
                c.scene.chars[k].skill_status,
                c.skills.borrow().runs.len(),
                c.scene.listed(k),
                w.command_target(),
                ens,
                mcs,
                c.battle.in_battle
            );
        });
        let (s, _) = r.unwrap();
        let Stage::Area(a) = &s.stage else { return };
        if a.in_town() {
            return;
        }
        for (fr, c) in a.calls().iter().filter(|(f, _)| *f > 2000) {
            println!("{fr:5} {c}");
        }
    }

    /// Event 3's map lesson (TEACH-F lines 20-25, docs/engine/map.md):
    /// `map_on` gives the map back after the camera lesson's `menu_ban`, and
    /// by Orca's "You see the Red Down Arrow on it?" it is drawn at full
    /// alpha with the dungeon entrance and its red arrow (FP_DUNGEON, then
    /// the arrow's cell at u 81, v 65); "OK, wait a sec." ends in
    /// `show_map`, which puts the magic portals on the map
    /// (`WORLD::ShowMap`: mapFlag).
    #[test]
    fn event_3_shows_the_map() {
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "message_open 3 21 ", 30, &mut log);
        let Stage::Area(a) = &s.stage else { panic!("left the field: {}", Mode::title(&s)) };
        if a.in_town() {
            panic!("left the field: {}", Mode::title(&s))
        }
        let st = a.map_state();
        assert_eq!(st.alpha, 1f32.to_bits(), "the map faded in");
        let cells: Vec<(i32, i32)> = st
            .last
            .iter()
            .filter_map(|o| match o {
                piney_world::map::sprite::Out::Send(s) => Some(s),
                _ => None,
            })
            .flat_map(|s| s.packets.iter().map(|p| (p.wu, p.wv)))
            .collect();
        assert!(cells.contains(&(96 << 4, 12 << 4)), "the entrance on the map: {cells:?}");
        assert!(cells.contains(&(1296, 1040)), "its red arrow");
        let flag = |s: &Session| match &s.stage {
            Stage::Area(a) if !a.in_town() => match a.world().area().kind() {
                MapKind::Field(fa) => fa.map.as_ref().is_some_and(|m| m.map_flag),
                _ => false,
            },
            _ => false,
        };
        assert!(!flag(&s), "no portals before the Fairy's Orb");
        story_until(&mut s, &mut f, "show_map", 1, &mut log);
        assert!(flag(&s), "show_map set WORLD's mapFlag");
    }

    /// The map is away while a battle is on (`WORLD::Draw` skips
    /// `DrawMiniMap` under `ccGame.inBattle`): walking to event 3's east
    /// portal and fighting its goblins, no fight frame draws the map, and
    /// the walk before it does.
    #[test]
    fn the_map_is_away_in_a_fight() {
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        let (mut fight, mut walk) = ((0, 0), (0, 0));
        walk_to_east_portal(&mut s, 1500, true, |s| {
            let Stage::Area(a) = &s.stage else { return };
            if a.in_town() {
                return;
            }
            let drawn = usize::from(!a.map_state().last.is_empty());
            let n = if a.world().combat().battle.in_battle != 0 { &mut fight } else { &mut walk };
            *n = (n.0 + 1, n.1 + drawn);
        });
        assert!(fight.0 > 0, "no fight");
        assert_eq!(fight.1, 0, "the map in {} of {} fight frames", fight.1, fight.0);
        assert!(walk.1 > 0, "the map never drawn on the walk ({} frames)", walk.0);
    }

    /// The presses [`event_3_shows_the_map`]'s player makes up to Orca's
    /// "You see the Red Down Arrow on it?", as `--press` wants them (its
    /// frames count from 0) with the frame count for `--frames`:
    /// `cargo test --release -p piney-game event_3_map_presses -- --ignored
    /// --nocapture`.
    #[test]
    #[ignore]
    fn event_3_map_presses() {
        let iso = crate::check_image("infection");
        if !iso.exists() {
            return;
        }
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let (mut state, vm) = crate::mode::world::new_game_events(&mut disc).unwrap();
        let scene = piney_world::area::Scene::first_log_in(volume_of(&iso), &mut state.save);
        let mut s = Session::in_world(iso, archive, None, state, Some(vm), scene, None).unwrap();
        let mut f = 0;
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "message_open 3 21 ", 40, &mut log);
        let mut out = Vec::new();
        for (fr, raw) in &log {
            for (b, name) in [
                (Buttons::CROSS, "cross"),
                (Buttons::TRIANGLE, "triangle"),
                (Buttons::UP, "up"),
                (Buttons::DOWN, "down"),
                (Buttons::L1, "l1"),
                (Buttons::R2, "r2"),
            ] {
                if raw.buttons.contains(b) {
                    out.push(format!("{}:{name}", fr - 1));
                }
            }
            if raw.ry == 0 {
                out.push(format!("{}:rup", fr - 1));
            }
        }
        println!("--frames {f} --press {}", out.join(","));
    }

    /// The left stick pushed so that Kite, whose camera looks along
    /// `cam_z`, walks toward heading `h` (radians, 0 facing -y): the raw
    /// of 64 directions whose pad direction comes nearest what
    /// `ControlMove` turns into `h` (`h = cam_z - (pi + dircL)`).
    fn stick_toward(cam_z: f32, h: f32) -> Raw {
        use std::f32::consts::PI;
        let want = (cam_z - PI - h).rem_euclid(2.0 * PI);
        let mut best = (f32::MAX, Raw::default());
        for k in 0..64 {
            let a = k as f32 * PI / 32.0;
            let (lx, ly) = ((128.0 + 127.0 * a.cos()) as u8, (128.0 + 127.0 * a.sin()) as u8);
            let raw = Raw { analog: true, lx, ly, rx: 128, ry: 128, ..Raw::default() };
            let mut p = Pad::default();
            p.read(&raw);
            let d = (p.dirc_l.rem_euclid(2.0 * PI) - want).abs();
            let d = d.min(2.0 * PI - d);
            if d < best.0 {
                best = (d, raw);
            }
        }
        best.1
    }

    /// Through event 3 (its goblin, the skill and chat lessons), then on
    /// to another of its magic portals: [`walk_to_east_portal`]. None
    /// without the disc.
    fn event_3_then_portal(frames: u64, each: impl FnMut(&Session)) -> Option<Session> {
        let (mut s, mut f) = story_to_field(0)?;
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        walk_to_east_portal(&mut s, frames, std::env::var("PINEY_ATTACK").is_ok(), each);
        Some(s)
    }

    /// Kite walked toward event 3's magic portal east of the start
    /// (28600, 24600) until its goblins are out or he is 2500 from it,
    /// then left standing (with `attack`, the attack button pushed every
    /// eighth frame while the goblins are out); `frames` frames, `each`
    /// seeing the session after every one.
    fn walk_to_east_portal(s: &mut Session, frames: u64, attack: bool, mut each: impl FnMut(&Session)) {
        walk_to_east_portal_frames(s, frames, attack, |s, _| each(s));
    }

    /// [`walk_to_east_portal`], `each` seeing each frame drawn too.
    fn walk_to_east_portal_frames(s: &mut Session, frames: u64, attack: bool, mut each: impl FnMut(&Session, &Frame)) {
        let mut pad = Pad::default();
        for i in 0..frames {
            let Some(raw) = east_portal_pad(s, i, attack) else { break };
            pad.read(&raw);
            let frame = s.step(&pad);
            s.take_events();
            each(s, &frame);
        }
    }

    /// The pad [`walk_to_east_portal`] gives on its `i`th frame; None out
    /// of the area.
    fn east_portal_pad(s: &Session, i: u64, attack: bool) -> Option<Raw> {
        let goal = [28600.0f32, 24600.0];
        let Stage::Area(a) = &s.stage else { return None };
        let w = a.world();
        let c = w.combat();
        let k = c.kite.unwrap();
        let p = c.scene.chars[k].pos.map(f32::from_bits);
        let (dx, dy) = (goal[0] - p[0], goal[1] - p[1]);
        let enemies = c.enemies();
        let foe = enemies.iter().copied().find(|&e| c.scene.chars[e].hp > 0);
        let cam_z = f32::from_bits(w.camera().list.rot()[2]);
        let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        Some(match foe {
            // Up to the goblin, then the attack button.
            Some(e) if attack => {
                let q = c.scene.chars[e].pos.map(f32::from_bits);
                let (ex, ey) = (q[0] - p[0], q[1] - p[1]);
                if ex * ex + ey * ey > 180.0 * 180.0 {
                    stick_toward(cam_z, ex.atan2(-ey))
                } else if i.is_multiple_of(8) {
                    Raw { buttons: Buttons::CROSS, ..still }
                } else {
                    still
                }
            }
            _ if !enemies.is_empty() || dx * dx + dy * dy < 2500.0 * 2500.0 => still,
            _ => stick_toward(cam_z, dx.atan2(-dy)),
        })
    }

    /// A save state in a battle: after event 3's lessons, Kite walked to
    /// the east portal's goblins and attacking until the battle is on; a
    /// snapshot there plays the fight on frame for frame after a restore,
    /// and one with `rand()` a draw on does not.
    #[test]
    fn a_battle_restores() {
        use crate::extra::states::tests as st;
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        let fighting = |s: &Session| matches!(&s.stage, Stage::Area(a) if a.world().combat().battle.in_battle != 0);
        for _ in 0..150 {
            if fighting(&s) {
                break;
            }
            walk_to_east_portal(&mut s, 10, true, |_| {});
        }
        assert!(fighting(&s), "no battle on: {}", Mode::title(&s));
        let iso = crate::check_image("infection");
        let mut run = st::Run::new(Box::new(s), None);
        let fresh = || {
            st::Run::new(
                Box::new(crate::mode::start::session(iso.clone(), st::archive_of(&iso), None, 3).unwrap()),
                None,
            )
        };
        st::round_trip("battle", &mut run, &st::walker, (30, 240), st::RAND, &st::Fresh { iso: &iso, make: &fresh });
    }

    /// A rewind in a battle: a new game's first Log in played (every
    /// frame's pad kept) through event 3's lessons to the east portal's
    /// goblins until the battle is on, then those pads played again from
    /// power-on as the window plays them, the sound hearing every frame's
    /// events and the rewind keeping its states; in the fight, the rewind
    /// held back 300 frames and let go plays on as a load of that point.
    #[test]
    fn a_battle_rewinds() {
        use crate::extra::rewind::tests as rt;
        use crate::extra::states::tests as st;
        let Some((iso, archive)) = st::disc() else { return };
        let pads = pads_to_a_battle(&iso);
        let reached = pads.len() as u64;
        let audio = piney_audio::Audio::headless(&iso).unwrap();
        let mut run = st::Run::new(Box::new(first_log_in(iso.clone())), Some(audio));
        let mut ring = crate::extra::rewind::Ring::default();
        let config = rt::defaults();
        let player = |f: u64| pads.get(f as usize).copied().unwrap_or_else(|| st::walker(f));
        let frames = (reached + 30, 240);
        let to = rt::rewound("battle", &mut run, &mut ring, &config, &player, frames, st::RAND, (&iso, &archive));
        assert!(to > reached, "the rewind went back to frame {to}, before the battle at {reached}");
    }

    /// The pads from power-on that log in, play event 3's lessons and walk
    /// Kite out to his first battle, to its first frame.
    fn pads_to_a_battle(iso: &std::path::Path) -> Vec<Raw> {
        let mut s = first_log_in(iso.to_path_buf());
        let mut pads = Vec::new();
        let mut pad = Pad::default();
        let mut step = |s: &mut Session, raw: Raw| {
            pads.push(raw);
            pad.read(&raw);
            s.step(&pad);
            s.take_events();
        };
        let fighting = |s: &Session| matches!(&s.stage, Stage::Area(a) if a.world().combat().battle.in_battle != 0);
        let called = |s: &Session| match &s.stage {
            Stage::Area(a) if !a.in_town() => a.calls().iter().any(|(_, c)| c.starts_with("menu_ban false")),
            _ => false,
        };
        let mut f = 0u64;
        while !called(&s) {
            f += 1;
            assert!(f < 30_000, "no lessons: {}", Mode::title(&s));
            let raw = story_player(&s, f);
            step(&mut s, raw);
        }
        for _ in 0..60 {
            f += 1;
            let raw = story_player(&s, f);
            step(&mut s, raw);
        }
        let mut i = 0;
        while !fighting(&s) {
            assert!(i < 1500, "no battle on: {}", Mode::title(&s));
            let raw = east_portal_pad(&s, i % 10, true).expect("the field");
            step(&mut s, raw);
            i += 1;
        }
        pads
    }

    /// What the ring costs the process from the first battle on: ten
    /// minutes of the walker's pads, the rewind on and off
    /// ([`crate::extra::rewind::tests::memory`]): `cargo test -p piney-game
    /// battle_ring_memory -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn battle_ring_memory() {
        use crate::extra::states::tests as st;
        let Some((iso, _)) = st::disc() else { return };
        let pads = pads_to_a_battle(&iso);
        let start = || {
            let audio = piney_audio::Audio::headless(&iso).unwrap();
            let mut run = st::Run::new(Box::new(first_log_in(iso.clone())), Some(audio));
            for raw in &pads {
                let _ = run.frame(raw);
            }
            run
        };
        crate::extra::rewind::tests::memory("battle", &start, &st::walker);
    }

    /// Kite walked up to `near` of event 3's east portal (28600, 24600)
    /// and left standing there, facing it; `frames` frames, `each` seeing
    /// the session and the frame drawn after every one.
    fn walk_near_east_portal(s: &mut Session, frames: u64, near: f32, mut each: impl FnMut(&Session, &Frame)) {
        let mut pad = Pad::default();
        let goal = [28600.0f32, 24600.0];
        for i in 0..frames {
            let raw = {
                let Stage::Area(a) = &s.stage else { break };
                if a.in_town() {
                    break;
                }
                let w = a.world();
                let c = w.combat();
                let k = c.kite.unwrap();
                let p = c.scene.chars[k].pos.map(f32::from_bits);
                let (dx, dy) = (goal[0] - p[0], goal[1] - p[1]);
                let cam_z = f32::from_bits(w.camera().list.rot()[2]);
                let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
                if dx * dx + dy * dy < near * near {
                    still
                } else if i.is_multiple_of(40) && i > 0 {
                    // The camera reset: behind him as he heads for it.
                    Raw { buttons: Buttons::R2, ..stick_toward(cam_z, dx.atan2(-dy)) }
                } else {
                    stick_toward(cam_z, dx.atan2(-dy))
                }
            };
            pad.read(&raw);
            let frame = s.step(&pad);
            s.take_events();
            each(s, &frame);
        }
    }

    /// A skill used in a fight names itself: after event 3, in the battle at
    /// the east portal, Kite uses Repth on a member through PERSONAL, Skills
    /// and TARGET; `ccWordsPlay(sid, Kite)` reaches the session as
    /// `Event::SkillWords` (base type 5, `charTbl` row 0, the skill's id and
    /// type bit, outside an event), and `skillVoicePlay` has Kite's line.
    #[test]
    fn a_skill_in_a_fight_names_itself() {
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        // The Voiceover option set to Japanese mid-game, as OPTION's Voice
        // page leaves it: the next skill word reads it.
        {
            let Stage::Area(a) = &mut s.stage else { panic!("left the area") };
            a.world_mut().state_mut().save.set_u8(offset::VOICE, 0);
        }
        let mut pad = Pad::default();
        let goal = [28600.0f32, 24600.0];
        let mut words = Vec::new();
        let mut options_with_words = None;
        let mut fought = false;
        // The frame the target is confirmed, and the one the words come in.
        let (mut ok_at, mut words_at) = (None, None);
        for i in 0..3000u64 {
            let raw = {
                let Stage::Area(a) = &s.stage else { panic!("left the area") };
                let w = a.world();
                let c = w.combat();
                let ui = a.ui();
                let m = &ui.ctrl;
                let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
                let press = |b: Buttons| if i.is_multiple_of(8) { Raw { buttons: b, ..still } } else { still };
                let go_to = |row: usize| match m.list().select.max(0) as usize {
                    s if s == row => Buttons::CROSS,
                    s if s < row => Buttons::DOWN,
                    _ => Buttons::UP,
                };
                fought |= c.battle.in_battle != 0;
                if ui.menu_type() == 65 && i.is_multiple_of(8) {
                    ok_at = Some(i);
                }
                match ui.menu_type() {
                    -1 if fought && words.is_empty() => press(Buttons::TRIANGLE),
                    -1 => {
                        let k = c.kite.unwrap();
                        let p = c.scene.chars[k].pos.map(f32::from_bits);
                        let (dx, dy) = (goal[0] - p[0], goal[1] - p[1]);
                        let cam_z = f32::from_bits(w.camera().list.rot()[2]);
                        if dx * dx + dy * dy < 1500.0 * 1500.0 { still } else { stick_toward(cam_z, dx.atan2(-dy)) }
                    }
                    0..=2 => press(go_to(m.list().items.iter().position(|&x| x == 4).unwrap_or(0))),
                    4 if m.list().page < 2 => press(Buttons::RIGHT),
                    4 => press(go_to(0)),
                    65 => press(Buttons::CROSS),
                    _ => still,
                }
            };
            pad.read(&raw);
            s.step(&pad);
            let events = s.take_events();
            if words_at.is_none() && events.iter().any(|e| matches!(e, Event::SkillWords { .. })) {
                words_at = Some(i);
            }
            if options_with_words.is_none() && events.iter().any(|e| matches!(e, Event::SkillWords { .. })) {
                options_with_words =
                    Some(events.iter().any(|e| matches!(e, Event::VoiceOptions { english: false, .. })));
            }
            words.extend(events.into_iter().filter(|e| matches!(e, Event::SkillWords { .. })));
            if !words.is_empty() && i > 0 && fought {
                break;
            }
        }
        assert!(fought, "the battle mode came on");
        // The menu task (34) asks before the party's (48) and the skills'
        // (82) tasks run: the words come out in the confirming frame.
        assert_eq!(words_at, ok_at, "the words in the frame the target was confirmed");
        // skillVoicePlay reads saveData.voice as it plays: the options go
        // with the words.
        assert_eq!(options_with_words, Some(true), "the Japanese option with the skill's words");
        let Some(&Event::SkillWords { event_running, char_type, char_id, sid, type_bit }) = words.first() else {
            panic!("no SkillWords: {}", Mode::title(&s));
        };
        let Stage::Area(a) = &s.stage else { panic!() };
        let t = &a.world().combat().data.t;
        assert!(!event_running, "outside an event");
        assert!(char_type & 5 != 0 && char_id == 0, "Kite: type {char_type:#x}, row {char_id}");
        assert!(sid >= 6, "a skill, not a normal attack: {sid}");
        assert_eq!(type_bit, t.skill(sid).unwrap().ty & 1 != 0, "the skill's type bit");
        // The sound task plays it: ccWordsPlay's queue, then skillVoicePlay
        // sends Kite's line for the skill.
        let mut d = piney_audio::driver::Driver::new();
        assert_eq!(d.words_play(event_running, char_type, char_id, sid, type_bit), 0);
        let mut out = Vec::new();
        d.skill_voice_play(&mut out);
        assert!(
            out.iter().any(|c| matches!(c, piney_audio::driver::Command::Voice(_))),
            "a voice line for skill {sid}: {out:?}"
        );
    }

    /// Data Drain in a fight: after event 3, Kite (given Data Drain) walks
    /// to the east portal; once the battle is on the goblin's protect is
    /// broken, and PERSONAL, Skills, the Data Drain page, the goblin: menu
    /// 66 runs its frames, the area's rules answer (the infection rises, the
    /// goblin leaves the command lists, its drop), the windows are closed,
    /// and the drop is handed out through 67 and 29.
    fn drain_in_a_fight(demo: bool, each: impl FnMut(&mut Session, u64, &Frame)) -> Option<Session> {
        drain_with(demo, |_| Some(4), each)
    }

    /// [`drain_in_a_fight`] with PERSONAL's row as `plan` answers it when
    /// the goblin is near: `None` waits, 4 is Skills (the drain), 5 Items
    /// (the scrolls' page, category 11: its first on the target offered).
    fn drain_with(
        demo: bool,
        plan: impl Fn(&Session) -> Option<i16>,
        mut each: impl FnMut(&mut Session, u64, &Frame),
    ) -> Option<Session> {
        let (mut s, mut f) = story_to_field(0)?;
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        {
            let Stage::Area(a) = &mut s.stage else { panic!("left the area") };
            if a.in_town() {
                panic!("left the area")
            }
            // The fight as it goes from the game's rand() at 1, whatever
            // the set-up drew before.
            a.world_mut().state_mut().main.gens.rand = piney_data::rand::Rand(1);
            let save = &mut a.world_mut().state_mut().save;
            let free = (0..20).find(|&k| save.i16(piney_fieldui::items::SKILL_LIST + 2 * k) < 0).unwrap();
            save.set_i16(piney_fieldui::items::SKILL_LIST + 2 * free, 2);
            // The bracelet (the Data Drain page), and its movie.
            save.set_u8(offset::PLCOL, 1);
            save.set_u8(piney_fieldui::menus::drain::DRAIN_DEMO, u8::from(demo));
        }
        let erosion0 = {
            let Stage::Area(a) = &s.stage else { panic!() };
            if a.in_town() {
                panic!()
            }
            a.world().state().save.i16(piney_fieldui::menus::drain::EROSION)
        };
        let mut pad = Pad::default();
        let goal = [28600.0f32, 24600.0];
        let (mut fought, mut drained, mut handed) = (false, false, false);
        for i in 0..4000u64 {
            let row = plan(&s);
            let raw = {
                let Stage::Area(a) = &mut s.stage else { panic!("left the area") };
                if a.in_town() {
                    panic!("left the area")
                }
                let in_battle = a.world().combat().battle.in_battle != 0;
                if in_battle {
                    // The goblin's protect broken, as enough hits would.
                    let c = a.world_mut().combat_mut();
                    for &e in &c.enemies() {
                        if let Some(fs) = c.scene.param_mut(e) {
                            fs.pp_count = 5;
                        }
                    }
                }
                fought |= in_battle;
                let w = a.world();
                let c = w.combat();
                let ui = a.ui();
                let m = &ui.ctrl;
                drained |= m.menu == 66;
                handed |= drained && m.menu == 29;
                let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
                let press = |b: Buttons| if i.is_multiple_of(8) { Raw { buttons: b, ..still } } else { still };
                let go_to = |row: usize| match m.list().select.max(0) as usize {
                    s if s == row => Buttons::CROSS,
                    s if s < row => Buttons::DOWN,
                    _ => Buttons::UP,
                };
                let k = c.kite.unwrap();
                let p = c.scene.chars[k].pos.map(f32::from_bits);
                // In the fight, the nearest enemy is where to go.
                let near = c.enemies().into_iter().map(|e| c.scene.chars[e].pos.map(f32::from_bits)).min_by(|a, b| {
                    let d = |q: [f32; 4]| (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2);
                    d(*a).total_cmp(&d(*b))
                });
                let (to, reach) = match near {
                    Some(q) if fought => ([q[0], q[1]], 120.0f32),
                    _ => (goal, 1500.0),
                };
                let (dx, dy) = (to[0] - p[0], to[1] - p[1]);
                let close = dx * dx + dy * dy < reach * reach;
                match ui.menu_type() {
                    -1 if handed => break,
                    -1 if fought && !drained && close && row.is_some() => press(Buttons::TRIANGLE),
                    -1 => {
                        let cam_z = f32::from_bits(w.camera().list.rot()[2]);
                        if close { still } else { stick_toward(cam_z, dx.atan2(-dy)) }
                    }
                    0..=2 => press(go_to(m.list().items.iter().position(|&x| Some(x) == row).unwrap_or(0))),
                    4 if m.list().page < 5 => press(Buttons::RIGHT),
                    // Items: the scrolls' page (category 11), its first.
                    5 if piney_fieldui::items::item_list(&ui.texts().items, w.state(), 0, i32::from(m.list().page))
                        [0]
                    .cat != 11 =>
                    {
                        press(Buttons::RIGHT)
                    }
                    4 => press(go_to(0)),
                    // The target, the windows, the item's.
                    _ => press(Buttons::CROSS),
                }
            };
            pad.read(&raw);
            let frame = s.step(&pad);
            s.take_events();
            each(&mut s, i, &frame);
        }
        assert!(fought, "the battle mode came on");
        assert!(drained, "menu 66 never ran: {}", Mode::title(&s));
        let Stage::Area(a) = &s.stage else { panic!() };
        if a.in_town() {
            panic!()
        }
        let calls: Vec<&str> = a.calls().iter().map(|(_, c)| c.as_str()).collect();
        assert!(calls.iter().any(|c| c.starts_with("data_drain 2")), "the rules did not run: {calls:?}");
        let erosion = a.world().state().save.i16(piney_fieldui::menus::drain::EROSION);
        assert_ne!(erosion, erosion0, "the infection did not move");
        assert!(handed, "the drop was not handed out: {}", Mode::title(&s));
        Some(s)
    }

    /// A hit on Kite rumbles the pad: in event 3's field, `EntryAffect(1,
    /// 20)` on him from the goblin nearest (as its attack lands) makes his
    /// `Influence` call `DamageActuate`, and the mode asks for
    /// `SetActuater(pad 0, 1, DamActuTbl[1], 100)`: 128 for 10 to 99.
    #[test]
    fn a_hit_on_kite_rumbles() {
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        s.take_events();
        {
            let Stage::Area(a) = &mut s.stage else { panic!("left the area") };
            if a.in_town() {
                panic!("left the area")
            }
            let c = a.world().combat();
            let k = c.kite.unwrap();
            let by = c.enemies().first().copied();
            a.world_mut().entry_affect(k, by, 1, [20, 0, 0]);
        }
        let mut pad = Pad::default();
        pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
        s.step(&pad);
        let rumble: Vec<Event> = s.take_events().into_iter().filter(|e| matches!(e, Event::Actuate { .. })).collect();
        assert!(matches!(rumble.as_slice(), [Event::Actuate { small: true, power: 128, ms: 100 }]), "{rumble:?}");
    }

    /// The console's `town N`: from event 3's field to Dun Loireag through
    /// the fade and the town's set-up; a number past the five is refused.
    #[test]
    fn the_console_goes_to_a_town() {
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        assert_eq!(
            s.console("town 7"),
            "town N (0 Mac Anu, 1 Dun Loireag, 2 Carmina Gadelica, 3 Fort Ouph, 4 Lia Fail)"
        );
        assert_eq!(s.console("town 1"), "to DunLoireag");
        let mut pad = Pad::default();
        for _ in 0..600 {
            if matches!(&s.stage, Stage::Area(t) if t.in_town()) {
                break;
            }
            pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
            s.step(&pad);
            s.take_events();
        }
        let Stage::Area(w) = &s.stage else { panic!("not in a town: {}", Mode::title(&s)) };
        assert_eq!(w.world().scene().town, 1, "{}", Mode::title(&s));
    }

    /// The console's `town N` as the sound hears it: from event 3's field to
    /// Dun Loireag, then on to Mac Anu, the session's own sound events
    /// driving a headless audio engine as `main` routes them; each town's
    /// music is heard (`--nocapture` prints the levels).
    #[test]
    fn town_jumps_keep_the_music() {
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let iso = crate::check_image("infection");
        let audio = piney_audio::Audio::headless(&iso).unwrap();
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        let feed = |a: &piney_audio::Audio, events: Vec<Event>| {
            for e in events {
                match e {
                    Event::SqLoad(ctx) => a.sq_load(ctx),
                    Event::BgmCtrl(w) => {
                        a.bgm_ctrl(w);
                    }
                    Event::GameStart => a.game_start(),
                    Event::GameInterrupt => a.game_interrupt(),
                    Event::AllSoundOff => a.all_sound_off(),
                    Event::SceneSound(sc) => a.scene_sound(&sc),
                    Event::GameArea(n) => a.set_game_area(n),
                    Event::InBattle(on) => a.set_in_battle(on),
                    Event::SqPlay(n) => a.sq_play(n),
                    Event::SqStop(n) => a.sq_stop(n),
                    Event::SqFade { seq, volume, time, mode } => a.sq_fade(seq, volume, time, mode),
                    Event::PortVolume { port, volume } => a.port_volume(port, volume),
                    Event::MainVolume(v) => a.set_main_volume(v),
                    Event::Volumes { main, se, bgm, output } => {
                        a.set_volumes(main, se, bgm);
                        a.set_output_mode(output);
                    }
                    Event::HoldBgm => a.hold_bgm(),
                    _ => {}
                }
            }
        };
        let mut pad = Pad::default();
        let mut chunk = vec![0i16; 1600];
        // Every way between Infection's towns: from the field, to the town
        // it is in, to each other one, and a second jump before the first
        // arrival is over (a negative wait: frames before the next).
        let jumps: [(i32, i32); 9] =
            [(1, 600), (1, 600), (0, 600), (2, 600), (2, 600), (1, 600), (0, -20), (2, 600), (0, 600)];
        for (to, wait) in jumps {
            eprintln!("-- {}", s.console(&format!("town {to}")));
            if wait < 0 {
                for _ in 0..-wait {
                    pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
                    s.step(&pad);
                    feed(&audio, s.take_events());
                    audio.frame();
                    audio.render(&mut chunk);
                }
                continue;
            }
            let mut sq = 0f64;
            let mut n = 0usize;
            for k in 0..600u32 {
                pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
                s.step(&pad);
                feed(&audio, s.take_events());
                audio.frame();
                audio.render(&mut chunk);
                if k >= 300 {
                    sq += chunk.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>();
                    n += chunk.len();
                }
            }
            let rms = (sq / n as f64).sqrt();
            let playing = audio.with_engine(|e| e.seq.iter().map(|q| q.playing()).collect::<Vec<_>>());
            let ports = audio.with_engine(|e| e.driver.port_vol);
            eprintln!("   {}: rms {rms:.0}, playing {playing:?}, ports {ports:?}", Mode::title(&s));
            assert!(rms > 100.0, "silent in {}", Mode::title(&s));
        }
    }

    /// Issue #32. Each arrival in a town draws its own walking PCs: the
    /// set-up's `ccInitRand` draws the generator `ccSys+0x358` times, the
    /// frames since power-on. Mac Anu twice (the console's `town`, a visit
    /// to Dun Loireag between) has two different crowds.
    #[test]
    fn each_arrival_in_town_has_its_own_pcs() {
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        let mut pad = Pad::default();
        let mut crowd = |s: &mut Session, to: i32| {
            s.console(&format!("town {to}"));
            for _ in 0..200 {
                pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
                s.step(&pad);
                s.take_events();
            }
            let Stage::Area(w) = &s.stage else { panic!("not in a town: {}", Mode::title(s)) };
            town_cast(w.world()).npcs().walkers().map(|p| p.core.row.row).collect::<Vec<_>>()
        };
        let first = crowd(&mut s, 0);
        crowd(&mut s, 1);
        let again = crowd(&mut s, 0);
        assert!(!first.is_empty() && first.len() == again.len(), "{first:?} {again:?}");
        assert_ne!(first, again, "the same PCs on both arrivals");
    }

    /// The console's `invite_party`: in event 3's field BlackRose (15) is
    /// given the party's free slot and comes with the next area (the
    /// console's `town 0`), where she is built; there Mia (1) joins at
    /// once, at the Chaos Gate; each takes its slot's menu face; a member
    /// already in the party, or a party full, is refused.
    #[test]
    fn the_console_invites() {
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        assert_eq!(s.console("invite_party 15"), "15 in slot 2: with the next area");
        let Stage::Area(a) = &s.stage else { panic!("left the field") };
        assert_eq!(a.ui().ctrl.face_tex[2], 15, "BlackRose's menu face");
        assert_eq!(s.console("invite_party 2"), "2 is in the party already ([0, 2, 15])");
        s.console("town 0");
        let mut pad = Pad::default();
        for _ in 0..900 {
            if matches!(&s.stage, Stage::Area(w) if w.in_town() && matches!(w.world().phase(), piney_world::Phase::Play(n) if n > 30))
            {
                break;
            }
            pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
            s.step(&pad);
            s.take_events();
        }
        let Stage::Area(w) = &s.stage else { panic!("not in Mac Anu: {}", Mode::title(&s)) };
        assert_eq!(w.world().party(), [0, 2, 15]);
        assert!(w.world().combat().member_rec(15).is_some(), "BlackRose built in the town");
        assert_eq!(
            s.console("invite_party 1"),
            "no room for 1: the party is [0, 2, 15] (PERSONAL > Party to remove one)"
        );
        let Stage::Area(w) = &mut s.stage else { unreachable!() };
        w.world_mut().party_remove(2);
        assert_eq!(s.console("invite_party 1"), "1 in slot 1");
        let Stage::Area(w) = &s.stage else { unreachable!() };
        assert_eq!(w.world().party(), [0, 1, 15]);
        assert_eq!(w.ui().ctrl.face_tex[1], 1, "Mia's menu face, not Orca's");
        assert!(w.world().combat().member_rec(1).is_some(), "Mia built at the gate");
    }

    /// The console's god-mode commands in event 3's field: `protect` breaks
    /// each enemy's protect as a hit does (the marks come up), `kill` fells
    /// them all, `god` keeps Kite's HP
    /// full and `infection` sets the bracelet's infection, clamped to 100.
    #[test]
    fn the_console_cheats() {
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        // To the goblins' ground, as drain_in_a_fight walks, till the fight.
        let mut pad = Pad::default();
        let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        let mut foes = 0;
        for _ in 0..2000 {
            let raw = {
                let Stage::Area(a) = &s.stage else { panic!("left the area") };
                let w = a.world();
                let c = w.combat();
                foes = c.enemies().into_iter().filter(|&e| !c.dead(e)).count();
                if c.battle.in_battle != 0 && foes > 0 {
                    break;
                }
                let p = c.scene.chars[c.kite.unwrap()].pos.map(f32::from_bits);
                let (dx, dy) = (28600.0 - p[0], 24600.0 - p[1]);
                if dx * dx + dy * dy < 1500.0 * 1500.0 {
                    still
                } else {
                    stick_toward(f32::from_bits(w.camera().list.rot()[2]), dx.atan2(-dy))
                }
            };
            pad.read(&raw);
            s.step(&pad);
        }
        assert!(foes > 0, "no fight");
        assert_eq!(s.console("protect"), format!("{foes} protects broken for 60 s"));
        // The break as a hit raises it: the protect marks over the foes
        // (`SetProtect`) on the next frame.
        pad.read(&still);
        s.step(&pad);
        {
            let Stage::Area(a) = &s.stage else { panic!("left the area") };
            if a.in_town() {
                panic!("left the area")
            }
            let marks = a.ui().ctrl.protect_cnt.iter().filter(|&&n| n > 0).count();
            assert_eq!(marks, foes, "the protect marks");
        }
        assert_eq!(s.console("kill"), format!("{foes} felled"));
        assert_eq!(s.console("god"), "god mode on");
        {
            let Stage::Area(a) = &mut s.stage else { panic!("left the area") };
            let c = a.world_mut().combat_mut();
            let ch = &mut c.scene.chars[c.kite.unwrap()];
            ch.hp = 1;
        }
        pad.read(&still);
        for _ in 0..30 {
            s.step(&pad);
        }
        {
            let Stage::Area(a) = &s.stage else { panic!("left the area") };
            if a.in_town() {
                panic!("left the area")
            }
            let c = a.world().combat();
            assert!(c.enemies().into_iter().all(|e| c.dead(e)), "an enemy still stands");
            let ch = &c.scene.chars[c.kite.unwrap()];
            assert_eq!(ch.hp, ch.max_hp);
        }
        assert_eq!(s.console("infection 150"), "infection 100%");
        assert_eq!(s.save_mut().unwrap().i16(piney_battle::rules::exp::SAVE_EROSION), 100);
    }

    /// A member's item use reaches the world: in a field Orca, holding
    /// recovery row 0 and told by CHAT to cast its skill (150, Repth) on
    /// Kite, has his AI ask `ccUseItemRequest(Orca, Kite, 10 << 16, 0)` (as
    /// its `UseItem` does), which the battle makes at the call: the item
    /// is spent and its heal skill (150) heals Kite.
    #[test]
    fn a_member_uses_an_item() {
        let Some((mut s, _)) = ride::in_field_on("infection", 25) else { return };
        let mut pad = Pad::default();
        let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        let (mut ordered, mut healed) = (false, None);
        for _ in 0..600 {
            pad.read(&still);
            s.step(&pad);
            s.take_events();
            let Stage::Area(a) = &mut s.stage else { continue };
            if !ordered && matches!(a.world().phase(), piney_world::Phase::Play(n) if n > 90) {
                let save = &mut a.world_mut().state_mut().save;
                let at = piney_data::save::by_id::item_list(2);
                save.set_i16(at, 0);
                save.set_u8(at + 2, 10);
                save.set_u8(at + 3, 1);
                let c = a.world_mut().combat_mut();
                let (Some(k), Some(o)) = (c.kite, c.party.members[1]) else { panic!("no Orca in the party") };
                let ch = &mut c.scene.chars[k];
                ch.hp = ch.max_hp / 4;
                a.world_mut().chat_cmd(o, 5, Some(k), 150);
                ordered = true;
            }
            let c = a.world().combat();
            let (Some(k), true) = (c.kite, ordered) else { continue };
            let left = a.world().state().save.u8(piney_data::save::by_id::item_list(2) + 3);
            if left == 0 && c.scene.chars[k].hp > c.scene.chars[k].max_hp / 4 {
                healed = Some(c.scene.chars[k].hp);
                break;
            }
        }
        assert!(healed.is_some(), "Orca's item skill (heal, 150) never healed Kite");
    }

    /// After [`drain_in_a_fight`] the goblin is its drained form: an enemy
    /// whose row is `ccGetDrainId` of a row fought before.
    #[test]
    fn data_drain_leaves_the_drained_form() {
        let mut seen = std::collections::BTreeSet::new();
        let mut last = Vec::new();
        let Some(s) = drain_in_a_fight(false, |s, _, _| {
            if let Stage::Area(a) = &s.stage
                && !a.in_town()
            {
                let c = a.world().combat();
                last = c.enemies().iter().filter_map(|&e| c.foes.get(e)?.as_ref().map(|f| (e, f.ent.id))).collect();
                seen.extend(last.iter().map(|x| x.1));
            }
        }) else {
            return;
        };
        let Stage::Area(a) = &s.stage else { panic!() };
        let t = &a.world().combat().data.t;
        let forms: Vec<i32> = seen.iter().map(|&id| piney_battle::enemy::ai::drain_id(t, id)).collect();
        eprintln!("rows seen {seen:?}, their drained forms {forms:?}, at the end {last:?}");
        assert!(last.iter().any(|x| forms.contains(&x.1)), "no drained form: {last:?}");
    }

    /// A goblin drained with its attack down: the drain's
    /// `clearConditionEnemy` deletes its condition's effect as it leaves
    /// the command lists. Nothing of it runs after, so no
    /// `DispConditionEffect` would end the effect later.
    #[test]
    fn a_drained_foe_keeps_no_condition_effect() {
        let (mut worn, mut gone) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
        let Some(s) = drain_in_a_fight(false, |s, _, _| {
            let Stage::Area(a) = &mut s.stage else { return };
            let c = a.world_mut().combat_mut();
            if c.battle.in_battle == 0 {
                return;
            }
            let listed = c.enemies();
            for &e in &listed {
                let p = c.scene.param_mut(e).unwrap();
                let (temp, time) = (&mut p.temp, &mut p.time);
                if time[0] == 0 {
                    temp[0] = -10;
                    time[0] = 7200;
                }
                if c.condition_effect(e).is_some() {
                    worn.insert(e);
                }
            }
            gone.extend(worn.iter().copied().filter(|e| !listed.contains(e)));
        }) else {
            return;
        };
        let Stage::Area(a) = &s.stage else { panic!() };
        if a.in_town() {
            panic!()
        }
        let c = a.world().combat();
        assert!(!gone.is_empty(), "no foe wore its effect and left the lists: worn {worn:?}");
        for &e in &gone {
            assert_eq!(c.condition_effect(e), None, "foe {e}'s effect outlived its drain");
        }
    }

    /// Issue #5: a foe paralysed as skill 157 leaves it (900 frames,
    /// `conditionNum` 1) wears effect 1, the sparks: two generators of row
    /// 198 that never end by themselves. Drained, its `clearConditionEnemy`
    /// deletes them; once the drop is handed out none may follow it.
    #[test]
    fn a_drained_paralysed_foe_keeps_no_sparks() {
        use piney_battle::param::cond;
        let (mut worn, mut gone) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
        let Some(s) = drain_in_a_fight(false, |s, _, _| {
            let Stage::Area(a) = &mut s.stage else { return };
            if a.in_town() {
                return;
            }
            let c = a.world_mut().combat_mut();
            if c.battle.in_battle == 0 {
                return;
            }
            let listed = c.enemies();
            for &e in &listed {
                let ch = &mut c.scene.chars[e];
                // Kept up for the drain: the members' blows fall on it.
                if ch.cond[cond::DEAD] == 0 {
                    ch.hp = 9999;
                }
                if ch.cond[cond::PARALYSIS] == 0 && !worn.contains(&e) {
                    ch.cond.v[cond::PARALYSIS] = 900;
                    ch.condition_num = 1;
                }
                if c.condition_effect(e) == Some(1) {
                    worn.insert(e);
                }
            }
            gone.extend(worn.iter().copied().filter(|e| !listed.contains(e)));
        }) else {
            return;
        };
        let Stage::Area(a) = &s.stage else { panic!() };
        if a.in_town() {
            panic!()
        }
        assert!(!gone.is_empty(), "no foe wore the sparks and left the lists: worn {worn:?}");
        for &e in &gone {
            assert_eq!(a.world().combat().condition_effect(e), None, "foe {e}'s effect outlived its drain");
        }
        let left: Vec<u32> = a.world().fx().census().char_generators;
        assert!(left.iter().all(|&g| !gone.contains(&(g as usize))), "sparks on drained foes {gone:?}: {left:?}");
    }

    /// Issue #5 with the reporter's scroll: The Hanged Man (`itemTblD` row
    /// 37, skill 157) used on the goblin from PERSONAL's Items, then the
    /// drain once it holds. No generator may follow the drained foe (the
    /// sparks, row 198, `killFlag` 1); the drain file's animations over it
    /// (`effAfterDrain` 12-14, `effProtect` 19-24) end with their clips,
    /// as a field's `ccEffectCtrl` finds them in `effectTbl`.
    #[test]
    fn a_foe_paralysed_by_the_hanged_man_and_drained_leaves_nothing() {
        use piney_battle::param::cond;
        let paralysed = |s: &Session| match &s.stage {
            Stage::Area(a) if !a.in_town() => {
                let c = a.world().combat();
                c.enemies().iter().any(|&e| c.scene.chars[e].cond[cond::PARALYSIS] != 0)
            }
            _ => false,
        };
        let given = std::cell::Cell::new(false);
        let plan = |s: &Session| {
            if paralysed(s) { Some(4) } else { given.get().then_some(5) }
        };
        let (mut held, mut gone) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
        let Some(mut s) = drain_with(false, plan, |s, _, _| {
            let Stage::Area(a) = &mut s.stage else { return };
            if a.in_town() {
                return;
            }
            if !given.get() {
                // Kite's first item: The Hanged Man (category 11), nine
                // of them should one be resisted.
                let save = &mut a.world_mut().state_mut().save;
                save.set_i16(offset::ITEM_LIST, 37);
                save.set_u8(offset::ITEM_LIST + 2, 11);
                save.set_u8(offset::ITEM_LIST + 3, 9);
                given.set(true);
            }
            let c = a.world_mut().combat_mut();
            if c.battle.in_battle == 0 {
                return;
            }
            let listed = c.enemies();
            for &e in &listed {
                let ch = &mut c.scene.chars[e];
                // Kept up for the drain: the members' blows fall on it.
                if ch.cond[cond::DEAD] == 0 {
                    ch.hp = 9999;
                }
                if ch.cond[cond::PARALYSIS] != 0 && c.condition_effect(e) == Some(1) {
                    held.insert(e);
                }
            }
            gone.extend(held.iter().copied().filter(|e| !listed.contains(e)));
        }) else {
            return;
        };
        assert!(!gone.is_empty(), "no foe the scroll paralysed left the lists: held {held:?}");
        let drain_clips = |e: &i16| (12..=14).contains(e) || (19..=24).contains(e);
        let mut pad = Pad::default();
        let mut left = Vec::new();
        for _ in 0..120 {
            run(&mut s, &mut pad, 0..1, &[]);
            let Stage::Area(a) = &s.stage else { panic!("left the area") };
            let census = a.world().fx().census();
            let sparks: Vec<u32> =
                census.char_generators.iter().copied().filter(|&g| gone.contains(&(g as usize))).collect();
            assert!(sparks.is_empty(), "sparks on drained foes {gone:?}: {sparks:?}");
            left = census.effects.into_iter().filter(drain_clips).collect();
        }
        assert!(left.is_empty(), "the drain's clips still running 120 frames on: {left:?}");
    }

    /// Issue #5 to the fight's end: The Hanged Man used on the goblin, the
    /// drain with its movie, the drained form felled. Once the battle mode
    /// is off nothing the scroll, the paralysis or the drain started is
    /// left: no generator follows a character, no effect a target, and no
    /// condition effect is held.
    #[test]
    fn a_scroll_paralysed_foe_drained_leaves_nothing_after_the_fight() {
        use piney_battle::param::cond;
        let paralysed = |s: &Session| match &s.stage {
            Stage::Area(a) if !a.in_town() => {
                let c = a.world().combat();
                c.enemies().iter().any(|&e| c.scene.chars[e].cond[cond::PARALYSIS] != 0)
            }
            _ => false,
        };
        let given = std::cell::Cell::new(false);
        let worn = std::cell::Cell::new(false);
        let drained = std::cell::Cell::new(false);
        let plan = |s: &Session| {
            if paralysed(s) { Some(4) } else { given.get().then_some(5) }
        };
        let Some(mut s) = drain_with(true, plan, |s, _, _| {
            let Stage::Area(a) = &mut s.stage else { return };
            if a.in_town() {
                return;
            }
            if !given.get() {
                let save = &mut a.world_mut().state_mut().save;
                save.set_i16(offset::ITEM_LIST, 37);
                save.set_u8(offset::ITEM_LIST + 2, 11);
                save.set_u8(offset::ITEM_LIST + 3, 9);
                given.set(true);
            }
            drained.set(drained.get() || a.ui().ctrl.menu == 66);
            let c = a.world_mut().combat_mut();
            for e in c.enemies() {
                // Kept up until the drain: the members' blows fall on it.
                let ch = &mut c.scene.chars[e];
                if ch.cond[cond::DEAD] == 0 && !drained.get() {
                    ch.hp = 9999;
                }
                worn.set(worn.get() || c.condition_effect(e) == Some(1));
            }
        }) else {
            return;
        };
        assert!(worn.get(), "no foe wore the paralysis");
        let mut pad = Pad::default();
        let mut over = None;
        for f in 0..3000 {
            run(&mut s, &mut pad, 0..1, &[]);
            let Stage::Area(a) = &mut s.stage else { panic!("left the area") };
            let c = a.world_mut().combat_mut();
            // The drained form falls to the next blow.
            for e in c.enemies() {
                if c.scene.chars[e].cond[cond::DEAD] == 0 {
                    c.scene.chars[e].hp = 1;
                }
            }
            if c.battle.in_battle == 0 && f > 10 {
                over = Some(f);
            }
            if over.is_some_and(|o| f > o + 120) {
                break;
            }
        }
        assert!(over.is_some(), "the fight never ended");
        let Stage::Area(a) = &s.stage else { panic!() };
        let census = a.world().fx().census();
        let c = a.world().combat();
        assert_eq!(census.char_generators, Vec::<u32>::new(), "generators on characters");
        let aimed: Vec<_> = census.effect_targets.iter().filter(|e| e.1.is_some()).collect();
        assert!(aimed.is_empty(), "effects on characters: {aimed:?}");
        let held: Vec<usize> = (0..c.scene.chars.len()).filter(|&k| c.condition_effect(k).is_some()).collect();
        assert!(held.is_empty(), "condition effects held: {held:?}");
    }

    /// Issue #10: an attack scroll (`itemTblD` row 0, skill 193, type
    /// 0xc106) used on the goblin from PERSONAL's Items by a Kite with no
    /// `targetChar`. `_ccSkillRequest`
    /// (stype 2) aims Kite at it (gcmn 0x00572b80), so his `AnimCtrl` casts
    /// it as act 17 (type 0x100), held where he stands (`restraintSW`,
    /// `stopFlag`), until the act ends.
    #[test]
    fn a_scroll_on_a_foe_is_cast_by_kite() {
        use piney_battle::chara::spc_flag::{RESTRAINT, STOP};
        use piney_battle::param::cond;
        // 0 the scroll to give, 1 to use, 2 watched, 3 the drain the
        // helper ends on.
        let stage = std::cell::Cell::new(0);
        let (mut used, mut acts, mut held, mut landed) = (None, Vec::new(), false, false);
        let plan = |_: &Session| match stage.get() {
            1 => Some(5),
            3 => Some(4),
            _ => None,
        };
        let Some(_) = drain_with(false, plan, |s, i, _| {
            let Stage::Area(a) = &mut s.stage else { return };
            if a.in_town() {
                return;
            }
            if stage.get() == 0 {
                let save = &mut a.world_mut().state_mut().save;
                save.set_i16(offset::ITEM_LIST, 0);
                save.set_u8(offset::ITEM_LIST + 2, 11);
                save.set_u8(offset::ITEM_LIST + 3, 1);
                stage.set(1);
            }
            let c = a.world_mut().combat_mut();
            for e in c.enemies() {
                let ch = &mut c.scene.chars[e];
                landed |= used.is_some() && ch.hp < 9999;
                if ch.cond[cond::DEAD] == 0 {
                    ch.hp = 9999;
                }
            }
            let Some(k) = c.kite else { return };
            // The use: the scroll's skill (193) asked for, which the
            // party's and the skills' tasks take up in the menu's frame, or
            // the cast it starts (act 17).
            let ch = &c.scene.chars[k];
            if used.is_none() && (ch.skill_id == 193 || ch.spc_char.act_num == 17) {
                used = Some(i);
                stage.set(2);
            }
            // Until then no aim of his own, as when his last target fell
            // (`SetTargetDist` drops it) or none has struck him yet.
            if stage.get() == 1 {
                c.scene.chars[k].target_char = None;
            }
            let ch = &c.scene.chars[k];
            let Some(u) = used else { return };
            if i < u + 240 {
                acts.push((ch.skill_id, ch.spc_char.act_num));
                let f = ch.spc_char.flags;
                held |= ch.spc_char.act_num == 17 && f & RESTRAINT != 0 && f & STOP != 0;
            } else {
                stage.set(3);
            }
        }) else {
            return;
        };
        let u = used.expect("the scroll was never used");
        assert!(landed, "the spell never hurt the goblin");
        let cast = acts.iter().position(|&(_, a)| a == 17);
        assert!(cast.is_some(), "Kite never cast it (from frame {u}): {acts:?}");
        assert!(held, "Kite not held through the cast");
        assert!(acts.iter().skip(cast.unwrap_or(0)).any(|&(_, a)| a != 17), "the cast never ended: {acts:?}");
    }

    /// The goblin's drained form after [`drain_in_a_fight`] takes a blow:
    /// `EntryAffect(1, 20)` from Kite lowers its HP.
    #[test]
    fn a_drained_form_can_be_hurt() {
        let Some(mut s) = drain_in_a_fight(false, |_, _, _| {}) else { return };
        let (form, hp0) = {
            let Stage::Area(a) = &mut s.stage else { panic!() };
            let c = a.world().combat();
            let k = c.kite.unwrap();
            let form = c.enemies().into_iter().find(|&e| c.scene.chars[e].hp > 0).expect("no drained form");
            let hp0 = c.scene.chars[form].hp;
            a.world_mut().entry_affect(form, Some(k), 1, [20, 0, 0]);
            (form, hp0)
        };
        let mut pad = Pad::default();
        run(&mut s, &mut pad, 0..30, &[]);
        let Stage::Area(a) = &s.stage else { panic!() };
        if a.in_town() {
            panic!()
        }
        let c = a.world().combat();
        let ch = &c.scene.chars[form];
        eprintln!("drained form {form}: row {:?} hp {hp0} -> {}", ch.id(), ch.hp);
        assert!(ch.hp < hp0, "the drained form took no damage: {hp0} -> {}", ch.hp);
    }

    /// The goblin's drained form after [`drain_in_a_fight`] (row 129, 50
    /// HP, no Exdefense), fought with the attack button: after its grace
    /// (`dead` 1 for 60 frames) it is a target and falls.
    #[test]
    fn a_drained_form_falls_to_kites_blows() {
        let Some(mut s) = drain_in_a_fight(false, |_, _, _| {}) else { return };
        let mut pad = Pad::default();
        let mut last = String::new();
        let mut fell = None;
        for i in 0..6000u64 {
            let raw = {
                let Stage::Area(a) = &s.stage else { panic!("left the area") };
                let w = a.world();
                let c = w.combat();
                let k = c.kite.unwrap();
                let Some(form) = c.enemies().into_iter().find(|&e| c.scene.chars[e].hp > 0) else {
                    fell = Some(i);
                    break;
                };
                let ch = &c.scene.chars[form];
                let st = format!(
                    "form {form} row {} hp {} dead {} hold {} aff {} {:?} listed {} kite target {:?}",
                    ch.id(),
                    ch.hp,
                    ch.cond[piney_battle::param::cond::DEAD],
                    ch.cond[piney_battle::param::cond::HOLD],
                    ch.affect.ty,
                    ch.affect.param,
                    c.scene.listed(form),
                    c.scene.chars[k].target_char,
                );
                last = st;
                let p = c.scene.chars[k].pos.map(f32::from_bits);
                let q = ch.pos.map(f32::from_bits);
                let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
                if (q[0] - p[0]).hypot(q[1] - p[1]) > 150.0 {
                    stick_toward(f32::from_bits(w.camera().list.rot()[2]), (q[0] - p[0]).atan2(-(q[1] - p[1])))
                } else if i.is_multiple_of(8) {
                    Raw { buttons: Buttons::CROSS, ..still }
                } else {
                    still
                }
            };
            pad.read(&raw);
            s.step(&pad);
            s.take_events();
        }
        assert!(fell.is_some(), "the drained form still stands: {last}");
    }

    /// [`drain_in_a_fight`] with `drainDemo` off: no movie.
    #[test]
    fn data_drain_in_a_fight() {
        let Some(s) = drain_in_a_fight(false, |_, _, _| {}) else { return };
        let Stage::Area(a) = &s.stage else { panic!() };
        if a.in_town() {
            panic!()
        }
        let calls: Vec<&str> = a.calls().iter().map(|(_, c)| c.as_str()).collect();
        assert!(!calls.iter().any(|c| c.starts_with("drain_movie")), "a movie with drainDemo off: {calls:?}");
    }

    /// The same with `drainDemo` on: the goblin's movie (stream 109, a
    /// small enemy's) plays over the field, the menu waits for its end,
    /// then the rules and the drop as before.
    #[test]
    fn data_drain_movie_in_a_fight() {
        let mut movie_frames = 0;
        let Some(s) = drain_in_a_fight(true, |s, _, _| {
            if let Stage::Area(a) = &s.stage
                && !a.in_town()
                && a.ui().ctrl.menu == 66
                && Mode::archive(s).is_some()
            {
                movie_frames += 1;
            }
        }) else {
            return;
        };
        let Stage::Area(a) = &s.stage else { panic!() };
        if a.in_town() {
            panic!()
        }
        let calls: Vec<&str> = a.calls().iter().map(|(_, c)| c.as_str()).collect();
        assert!(calls.contains(&"drain_movie 109"), "no movie: {calls:?}");
        let enemy: Vec<&&str> = calls.iter().filter(|c| c.starts_with("drain_enemy")).collect();
        assert!(enemy.iter().any(|c| c.ends_with("true")), "no enemy drawn into it: {enemy:?}");
        assert!(movie_frames > 60, "the movie played {movie_frames} frames");
    }

    /// Pictures of the drain movie: `PINEY_SHOTS=DIR cargo test --release
    /// -p piney-game drain_movie_shots -- --ignored --nocapture` (default
    /// `/mnt/data/claude/scratch/drainmovie`).
    #[test]
    #[ignore]
    fn drain_movie_shots() {
        let dir = std::env::var("PINEY_SHOTS").unwrap_or_else(|_| "/mnt/data/claude/scratch/drainmovie".into());
        std::fs::create_dir_all(&dir).unwrap();
        let mut gs: Option<piney_gs::Gs> = None;
        let mut n = 0u32;
        drain_in_a_fight(true, |s, _, frame| {
            let Stage::Area(a) = &s.stage else { return };
            if a.ui().ctrl.menu != 66 || Mode::archive(s).is_none() {
                return;
            }
            n += 1;
            if n % 40 != 1 {
                return;
            }
            let g = gs.get_or_insert_with(|| piney_gs::Gs::headless(piney_gs::Assets::new(s.archive.clone())).unwrap());
            g.set_overlay(Mode::archive(s));
            g.render(frame);
            let (w, h) = g.target_size();
            let path = format!("{dir}/movie-{n:03}.png");
            std::fs::write(&path, piney_data::png::encode(w, h, &g.read_back())).unwrap();
            println!("{path}");
        });
        assert!(n > 0, "no movie frames");
    }
    /// Event 3 plays its fights (TEACH-F, eventTblM103): the portal south
    /// of the start opens on a goblin the event holds; `player_skill` has
    /// the player's X attack it until it is down (Kite's hits land: its HP
    /// falls from 50 to 0 over several blows); Kite's experience rises; the
    /// skill lesson's menus (80 PERSONAL, 81 Skills, 82 the member) and the
    /// chat lesson's (83) open and close; the event ends with
    /// `menu_ban false`. Then, walking east, the next portal's goblin comes
    /// out and Orca, following, targets it and kills it.
    #[test]
    fn event_3_plays_its_fights() {
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let mut pad = Pad::default();
        let mut hps: Vec<i16> = Vec::new();
        let mut hit_in_skill = 0;
        let mut menus: Vec<i32> = Vec::new();
        let mut exp0 = None;
        let mut end = None;
        let mut sounds = 0;
        while end.is_none_or(|e| f < e) {
            f += 1;
            let raw = story_player(&s, f);
            pad.read(&raw);
            s.step(&pad);
            sounds += s.take_events().iter().filter(|e| matches!(e, Event::Se3d { .. })).count();
            let Stage::Area(a) = &s.stage else { panic!("left the field: {}", Mode::title(&s)) };
            let c = a.world().combat();
            let Some(k) = c.kite else { continue };
            exp0.get_or_insert(c.scene.chars[k].spc().map_or(0, |p| p.base.exp));
            if let Some(&e) = c.enemies().first() {
                let hp = c.scene.chars[e].hp;
                if hps.last() != Some(&hp) {
                    let skill = a.calls().iter().rev().find_map(|(_, c)| match c.as_str() {
                        "player_skill" => Some(true),
                        "player_skill done" => Some(false),
                        _ => None,
                    });
                    if !hps.is_empty() && skill == Some(true) {
                        hit_in_skill += 1;
                    }
                    hps.push(hp);
                }
            }
            let m = a.ui().menu_type();
            if m >= 0 && menus.last() != Some(&m) {
                menus.push(m);
            }
            if end.is_none() && a.calls().iter().any(|(_, c)| c == "menu_ban false") {
                end = Some(f + 30);
            }
            assert!(f < 30_000, "event 3 did not end: {}", Mode::title(&s));
        }
        assert_eq!(hps.first(), Some(&50), "the goblin came out whole: {hps:?}");
        assert_eq!(hps.last(), Some(&0), "and went down: {hps:?}");
        assert!(hps.windows(2).all(|w| w[1] < w[0]), "only falling: {hps:?}");
        assert!(hit_in_skill >= 3, "Kite's blows during player_skill: {hps:?}");
        for want in 80..=83 {
            assert!(menus.contains(&want), "menu {want} opened: {menus:?}");
        }
        let Stage::Area(a) = &s.stage else { unreachable!() };
        let calls: Vec<&str> = a.calls().iter().map(|(_, c)| c.as_str()).collect();
        for want in ["player_skill done", "open_menu 80", "open_menu 83", "hold None"] {
            assert!(calls.contains(&want), "{want}: {calls:?}");
        }
        let c = a.world().combat();
        let k = c.kite.unwrap();
        let exp = c.scene.chars[k].spc().map_or(0, |p| p.base.exp);
        assert!(exp > exp0.unwrap(), "Kite gained experience: {exp0:?} -> {exp}");
        assert!(c.enemies().is_empty(), "the goblin gone");
        assert!(sounds > 0, "the fight's positioned sounds (the portal, the blows, the steps)");
        // The goblin's ccEnemyDustCtrl: dust at its feet as it ran.
        println!("dust rings {}", c.dust_rings);
        assert!(c.dust_rings > 0, "the goblin raised no dust");

        // On to the east portal: Orca fights.
        let mut goblin = None;
        let mut orca_on_it = false;
        let mut kite_on_it = false;
        let mut killed = false;
        let mut fought = false;
        walk_to_east_portal(&mut s, 600, true, |s| {
            let Stage::Area(a) = &s.stage else { return };
            if a.in_town() {
                return;
            }
            let c = a.world().combat();
            fought |= c.battle.in_battle == 1;
            if let Some(&e) = c.enemies().first() {
                goblin.get_or_insert(e);
                let orca = c.members.iter().find(|m| Some(m.1) != c.kite).map(|m| m.1).unwrap();
                orca_on_it |= c.scene.chars[orca].target_char == Some(e);
                let k = c.kite.unwrap();
                kite_on_it |= c.scene.chars[k].skill_id == 1 && c.scene.chars[k].target_char == Some(e);
                killed |= c.scene.chars[e].hp == 0;
            }
        });
        assert!(goblin.is_some(), "the east portal's goblin came out");
        assert!(fought, "ccThGameCtrl's inBattle went to 1");
        assert!(orca_on_it, "Orca targeted it");
        assert!(kite_on_it, "the attack button sent Kite's normal attack at it");
        assert!(killed, "and it went down");
    }

    /// Kite walked from where he stands into the field's dungeon: to the
    /// entrance's middle (`FieldArea::dungeon_pos`), then on west down its
    /// steps onto the doorway's floor, the two triangles of the entrance's
    /// hit with attribute 0x20686f6f (bit 0x80000) 652-1182 west of the
    /// middle and 302 south to 290 north of it, z -465.5, where
    /// `ccPlayer::CollisionTest` calls `WORLD_MAN::Enter`. Until the scene is
    /// the dungeon's; `each` sees the session and the frame count after
    /// every frame. The frames it took.
    fn walk_into_dungeon(s: &mut Session, mut each: impl FnMut(&Session, u64, &Frame)) -> u64 {
        let mut pad = Pad::default();
        let mut n = 0u64;
        let mut down = false;
        loop {
            n += 1;
            assert!(n < 5_000, "never reached the dungeon: {}", Mode::title(s));
            let raw = {
                let Stage::Area(a) = &s.stage else { break };
                let w = a.world();
                if w.scene().area == 2 {
                    break;
                }
                let MapKind::Field(fa) = w.area().kind() else { break };
                let mid = fa.dungeon_pos().unwrap().map(f32::from_bits);
                let p = w.kite().pos().map(f32::from_bits);
                let (dx, dy) = (mid[0] - p[0], mid[1] - p[1]);
                down |= dx * dx + dy * dy < 300.0 * 300.0;
                // Past the middle: toward the doorway's floor.
                let (dx, dy) = if down { (mid[0] - 1000.0 - p[0], mid[1] - p[1]) } else { (dx, dy) };
                let cam_z = f32::from_bits(w.camera().list.rot()[2]);
                stick_toward(cam_z, dx.atan2(-dy))
            };
            pad.read(&raw);
            let frame = s.step(&pad);
            s.take_events();
            each(s, n, &frame);
        }
        n
    }

    /// Event 4's way through its dungeon (`D0001`): floor 0's room 0 north
    /// to the large room 1, west into the dead end (room 2) and back, east
    /// to room 3 (the trap room: its portal and goblins), north to room 4
    /// and down its stairs; floor 1's room 0 north to room 1 and on to the
    /// statue room 4, then back to room 1.
    const EVENT_4_LEGS: [Leg; 10] = [
        Leg::Door(1),
        Leg::Door(2),
        Leg::Door(1),
        Leg::Door(3),
        Leg::Portal,
        Leg::Door(4),
        Leg::Stairs,
        Leg::Door(1),
        Leg::Door(4),
        Leg::Door(1),
    ];

    /// [`EVENT_4_LEGS`] as a player takes them: the dead end's treasure
    /// box opened on the way (menu 32), and the statue room's Gott statue
    /// (menu 38) before the way back.
    const STORY_4_LEGS: [Leg; 12] = [
        Leg::Door(1),
        Leg::Door(2),
        Leg::Open,
        Leg::Door(1),
        Leg::Door(3),
        Leg::Portal,
        Leg::Door(4),
        Leg::Stairs,
        Leg::Door(1),
        Leg::Door(4),
        Leg::Open,
        Leg::Door(1),
    ];

    /// A stretch of event 4's way through its dungeon.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Leg {
        /// Through the door of Kite's room to room `n` of the floor.
        Door(usize),
        /// Onto the stairs of Kite's room.
        Stairs,
        /// Up to the room's magic portal, then at its goblins (the attack
        /// button) until the portal and the goblins are gone.
        Portal,
        /// Up to the room's closed treasure box or idol, the action button
        /// on it (its menu played by [`story_player`]) until it is open.
        Open,
    }

    /// The point Kite heads for on a door or stairs leg in `d`, standing
    /// at `kite`: for a door, his room's centre (`stage` 0, round the
    /// large rooms' pillars), a point 900 inside the doorway (1: the door
    /// cells from his room to the next, `realmap[level]`), then 1500
    /// beyond it (2); for the stairs, the nearest point of his room (a
    /// 150-unit grid) whose ground has bit 0x80000 and leads no room on
    /// (`GotoNextRoom`'s stairs).
    fn leg_goal(d: &piney_world::dungeon::DungeonArea, kite: [f32; 4], leg: Leg, stage: u8) -> Option<[f32; 2]> {
        use piney_data::dungeon::{EAST, NO_ROOM, NORTH, SOUTH, WEST};
        let fl = d.floors.get(d.level)?;
        let cell = |v: f32| (v / 750.0) as i32;
        let at = |x: i32, y: i32| fl.map.cells().get((x * 80 + y) as usize).copied();
        let here = at(cell(kite[0]), cell(kite[1]))?.here;
        match leg {
            // The centre only when a wall stands between him and the
            // doorway (the wall segments at his waist, 95 up).
            Leg::Door(_) if stage == 0 => {
                let inner = leg_goal(d, kite, leg, 1)?;
                let at = |x: f32, y: f32| [x.to_bits(), y.to_bits(), (kite[2] + 95.0).to_bits(), 1f32.to_bits()];
                let clear =
                    d.core.hits.clone().line(at(kite[0], kite[1]), at(inner[0], inner[1]), 0x4000_0001, 1).is_none();
                if clear {
                    return Some(inner);
                }
                let slot = fl.rooms.get(usize::from(here))?;
                Some([f32::from_bits(slot.pos[0]), f32::from_bits(slot.pos[1])])
            }
            Leg::Door(to) => {
                let mut sum = [0.0f32; 2];
                let mut n = 0.0;
                let mut dir = 0;
                for x in 0..80 {
                    for y in 0..80 {
                        let c = at(x, y)?;
                        if c.here == here && usize::from(c.next) == to && c.door != 0 {
                            sum[0] += x as f32 * 750.0 + 375.0;
                            sum[1] += y as f32 * 750.0 + 375.0;
                            n += 1.0;
                            dir = c.door;
                        }
                    }
                }
                if n == 0.0 {
                    return None;
                }
                let (dx, dy) = match dir {
                    NORTH => (0.0, -1.0),
                    SOUTH => (0.0, 1.0),
                    WEST => (-1.0, 0.0),
                    EAST => (1.0, 0.0),
                    _ => (0.0, 0.0),
                };
                let k = if stage >= 2 { 1500.0 } else { -900.0 };
                Some([sum[0] / n + dx * k, sum[1] / n + dy * k])
            }
            Leg::Stairs => {
                let mut hits = d.core.hits.clone();
                let mut best: Option<(f32, [f32; 2])> = None;
                for x in 0..80 {
                    for y in 0..80 {
                        let c = at(x, y)?;
                        if c.here != here || c.next != NO_ROOM {
                            continue;
                        }
                        for i in 0..5 {
                            for j in 0..5 {
                                let p = [
                                    x as f32 * 750.0 + 75.0 + 150.0 * i as f32,
                                    y as f32 * 750.0 + 75.0 + 150.0 * j as f32,
                                ];
                                let q = [p[0].to_bits(), p[1].to_bits(), kite[2].to_bits(), 1f32.to_bits()];
                                hits.land(q, 0x2000_0001);
                                if hits.num == 0 || hits.nearest.att & 0x8_0000 == 0 {
                                    continue;
                                }
                                let dd = (p[0] - kite[0]).powi(2) + (p[1] - kite[1]).powi(2);
                                if best.is_none_or(|b| dd < b.0) {
                                    best = Some((dd, p));
                                }
                            }
                        }
                    }
                }
                best.map(|b| b.1)
            }
            Leg::Portal | Leg::Open => None,
        }
    }

    /// Event 4 in its dungeon: [`story_player`] while the event holds Kite
    /// (its `menu_ban`, a menu open), else `legs` walked in turn - a door
    /// or stairs leg over once the scene's floor or block changes, the
    /// portal's once it and its goblins are gone - until the session leaves
    /// the areas or `frames` frames. `each` sees the session after every
    /// frame. The legs done.
    fn play_dungeon(
        s: &mut Session,
        f: &mut u64,
        legs: &[Leg],
        frames: u64,
        mut each: impl FnMut(&Session, &Frame),
    ) -> usize {
        play_dungeon_events(s, f, legs, frames, |s, frame, _| each(s, frame))
    }

    thread_local! {
        /// [`play_dungeon`] lets a stream play out rather than skip it.
        static WATCH_STREAMS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// [`play_dungeon`], `each` also seeing the frame's events.
    fn play_dungeon_events(
        s: &mut Session,
        f: &mut u64,
        legs: &[Leg],
        frames: u64,
        mut each: impl FnMut(&Session, &Frame, &[Event]),
    ) -> usize {
        let mut pad = Pad::default();
        let mut leg = 0;
        let mut stage = 0u8;
        let mut room = None;
        let mut goal: Option<[f32; 2]> = None;
        let mut fought = false;
        for _ in 0..frames {
            *f += 1;
            let watch =
                WATCH_STREAMS.with(|w| w.get()) && matches!(&s.stage, Stage::Area(a) if !a.in_town() && a.streaming());
            let raw = {
                let Stage::Area(a) = &s.stage else { break };
                let w = a.world();
                let sc = w.scene();
                if room.is_some_and(|r| r != (sc.floor, sc.block)) {
                    leg += 1;
                    stage = 0;
                    goal = None;
                }
                room = Some((sc.floor, sc.block));
                let banned = a.calls().iter().rev().find_map(|(_, c)| match c.as_str() {
                    "menu_ban true" => Some(true),
                    "menu_ban false" => Some(false),
                    _ => None,
                });
                let playing = matches!(w.phase(), piney_world::Phase::Play(n) if n > 12);
                let c = w.combat();
                match (legs.get(leg), c.kite, w.area().kind()) {
                    (Some(&l), Some(k), MapKind::Dungeon(d))
                        if playing && banned != Some(true) && a.ui().menu_type() == -1 =>
                    {
                        let p = c.scene.chars[k].pos.map(f32::from_bits);
                        let cam_z = f32::from_bits(w.camera().list.rot()[2]);
                        let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
                        let toward = |q: [f32; 2]| stick_toward(cam_z, (q[0] - p[0]).atan2(-(q[1] - p[1])));
                        if l == Leg::Portal {
                            // The portals of this room (the dungeon's others are
                            // on the list too, switched off).
                            let circles: Vec<usize> = c
                                .ctrl
                                .list(piney_battle::enemy::entry::Kind::Circle)
                                .into_iter()
                                .filter(|&m| c.ctrl.entry_obj(m).is_some_and(|o| o.obj_flag))
                                .collect();
                            let foe = c.enemies().into_iter().find(|&e| c.scene.chars[e].hp > 0);
                            fought |= !circles.is_empty() || foe.is_some();
                            match (foe, circles.first()) {
                                (Some(e), _) => {
                                    let q = c.scene.chars[e].pos.map(f32::from_bits);
                                    if (q[0] - p[0]).hypot(q[1] - p[1]) > 180.0 {
                                        toward([q[0], q[1]])
                                    } else if f.is_multiple_of(8) {
                                        Raw { buttons: Buttons::CROSS, ..still }
                                    } else {
                                        still
                                    }
                                }
                                (None, Some(&m)) => {
                                    let q = c.scene.chars[m].pos.map(f32::from_bits);
                                    if (q[0] - p[0]).hypot(q[1] - p[1]) > 1500.0 { toward([q[0], q[1]]) } else { still }
                                }
                                (None, None) => {
                                    if fought && c.enemies().is_empty() {
                                        leg += 1;
                                    }
                                    still
                                }
                            }
                        } else if l == Leg::Open {
                            // The room's boxes and idols still shut (on the
                            // command lists); none: open.
                            let shut = c.ctrl.list(piney_battle::enemy::entry::Kind::Gimmick).into_iter().find(|&g| {
                                c.ctrl.entry_obj(g).is_some_and(|o| {
                                    o.obj_flag && o.act_num == 0 && (o.gim_id <= 5 || (38..=44).contains(&o.gim_id))
                                }) && c.scene.listed(g)
                            });
                            // The entry control not yet in this room: wait.
                            let set_up = (c.ctrl.floor, c.ctrl.block) == (sc.floor, sc.block);
                            match shut {
                                None if !set_up => still,
                                Some(g) => {
                                    let q = c.scene.chars[g].pos.map(f32::from_bits);
                                    // The statue stands on a base: in reach,
                                    // targeted, short of it.
                                    let d = (q[0] - p[0]).hypot(q[1] - p[1]);
                                    let aimed = w.command_target() == Some(g);
                                    if !(d < 220.0 || aimed && d < 500.0) {
                                        toward([q[0], q[1]])
                                    } else if aimed && f.is_multiple_of(8) {
                                        Raw { buttons: Buttons::CROSS, ..still }
                                    } else if aimed {
                                        still
                                    } else {
                                        toward([q[0], q[1]])
                                    }
                                }
                                None => {
                                    leg += 1;
                                    still
                                }
                            }
                        } else if d.here(c.scene.chars[k].pos) != usize::try_from(sc.block).ok() {
                            // The scene has moved on (a door or the stairs
                            // taken, the fade out running): nothing.
                            goal = None;
                            still
                        } else {
                            if goal.is_none() {
                                goal = leg_goal(d, p, l, stage);
                            }
                            match goal {
                                // Onto the stairs' slope: on until the scene changes.
                                Some(q) if l == Leg::Stairs => toward(q),
                                Some(q) if (q[0] - p[0]).hypot(q[1] - p[1]) > 200.0 => toward(q),
                                Some(_) if stage < 2 => {
                                    stage += 1;
                                    goal = leg_goal(d, p, l, stage);
                                    goal.map_or(still, toward)
                                }
                                _ => still,
                            }
                        }
                    }
                    _ => story_player(s, *f),
                }
            };
            let raw =
                if watch { Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() } } else { raw };
            pad.read(&raw);
            let frame = s.step(&pad);
            let events = s.take_events();
            each(s, &frame, &events);
        }
        leg
    }

    /// Event 4 (TEACH-D) plays through in the field's dungeon `D0001`, each
    /// block in its own room (the points from `WORLD_MAN::SetEventData`):
    /// the treasure boxes (menus 84, 85, `remove_trap`), stream 3, the dead
    /// end, the magic portal whose goblin falls and opens the doors
    /// (`MoveDoor`), the statue room, and floor 1's `mode 3` back to the
    /// desktop.
    #[test]
    fn event_4_plays_in_the_dungeon() {
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        walk_into_dungeon(&mut s, |_, _, _| {});
        let mut rooms: Vec<(i32, i32)> = Vec::new();
        // Each call the dungeon's areas made, with the room it was made in.
        let mut calls: Vec<((i32, i32), String)> = Vec::new();
        let (mut seen, mut mode) = (0, 0usize);
        let mut hps: Vec<i16> = Vec::new();
        let (mut orca_on_it, mut kite_on_it) = (false, false);
        // Room 3's doors: shut while the portal stood, open after.
        let (mut shut, mut opened) = (false, false);
        let done = play_dungeon(&mut s, &mut f, &EVENT_4_LEGS, 9000, |s, _| {
            let Stage::Area(a) = &s.stage else { return };
            let w = a.world();
            let sc = w.scene();
            if sc.area != 2 {
                return;
            }
            let room = (sc.floor, sc.block);
            if rooms.last() != Some(&room) {
                rooms.push(room);
            }
            let here = &**a as *const AreaMode as usize;
            if here != mode || a.calls().len() < seen {
                (mode, seen) = (here, 0);
            }
            calls.extend(a.calls()[seen..].iter().map(|c| (room, c.1.clone())));
            seen = a.calls().len();
            let c = w.combat();
            if let Some(&e) = c.enemies().first() {
                let hp = c.scene.chars[e].hp;
                if hps.last() != Some(&hp) {
                    hps.push(hp);
                }
                let orca = c.members.iter().find(|m| Some(m.1) != c.kite).map(|m| m.1);
                orca_on_it |= orca.is_some_and(|o| c.scene.chars[o].target_char == Some(e));
                let k = c.kite.unwrap();
                kite_on_it |= c.scene.chars[k].skill_id == 1 && c.scene.chars[k].target_char == Some(e);
            }
            if room == (0, 3)
                && let MapKind::Dungeon(d) = w.area().kind()
            {
                // This room's portal (the dungeon's others are kept on the
                // list, switched off).
                let circle = c
                    .ctrl
                    .list(piney_battle::enemy::entry::Kind::Circle)
                    .into_iter()
                    .any(|m| c.ctrl.entry_obj(m).is_some_and(|o| o.obj_flag));
                shut |= circle && !d.doors.is_empty() && !d.door.door_flag && !d.door.still_open;
                opened |= shut && !circle && d.door.door_flag;
            }
        });
        assert_eq!(done, EVENT_4_LEGS.len(), "the legs walked: {rooms:?}");
        assert_eq!(
            rooms,
            [(0, 0), (0, 1), (0, 2), (0, 1), (0, 3), (0, 4), (1, 0), (1, 1), (1, 4), (1, 1)],
            "the rooms, in order"
        );
        // Each block's calls, only in its event point's room.
        let rooms_of = |want: &str| -> Vec<(i32, i32)> {
            let mut r: Vec<(i32, i32)> = calls.iter().filter(|c| c.1.starts_with(want)).map(|c| c.0).collect();
            r.dedup();
            r
        };
        for (want, room) in [
            ("message_open 4 0 ", (0, 0)),
            ("open_menu 84", (0, 0)),
            ("remove_trap", (0, 0)),
            ("open_menu 85", (0, 0)),
            ("stream 3", (0, 1)),
            ("stream done", (0, 1)),
            ("message_open 4 21 ", (0, 2)),
            ("entry_mc 0 130 100 1", (0, 3)),
            ("gimmick OpenDoor", (0, 3)),
            ("gimmick CloseDoor", (0, 3)),
            ("message_open 4 4 ", (0, 3)),
            ("message_open 4 7 ", (0, 3)),
            ("message_open 4 8 ", (1, 4)),
            ("message_open 4 12 ", (1, 4)),
            ("fade 1 128", (1, 1)),
        ] {
            assert_eq!(rooms_of(want), [room], "{want}: {calls:?}");
        }
        // Block 1 (talking to Orca) was not asked for.
        assert!(rooms_of("message_open 4 13 ").is_empty(), "{calls:?}");
        assert_eq!(hps.first(), Some(&50), "the goblin came out whole: {hps:?}");
        assert_eq!(hps.last(), Some(&0), "and went down: {hps:?}");
        assert!(hps.len() >= 2, "hits landed: {hps:?}");
        assert!(orca_on_it, "Orca took the goblin on");
        assert!(kite_on_it, "Kite's normal attack went at it");
        assert!(shut, "room 3's doors shut while its portal stood");
        assert!(opened, "and opened once it and its goblin were gone");
        // Block 8's `mode 3` (ChangeRequest(3, 7)): the desktop, where
        // block 9 plays at its phase 2.
        assert!(matches!(s.stage, Stage::Desktop(_)), "mode 3: {}", Mode::title(&s));
    }

    /// After event 3, Kite walked to the field's dungeon entrance and on
    /// in ([`walk_into_dungeon`]); then up to `$PINEY_FRAMES` frames of
    /// [`play_dungeon`] (event 4, TEACH-D) and `$PINEY_AFTER` frames on the
    /// desktop. Prints each room, the party and the foes every
    /// `$PINEY_EVERY` frames and every event call: `cargo test --release
    /// -p piney-game event_4_log -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn event_4_log() {
        let frames: u64 = std::env::var("PINEY_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(3000);
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        let n = walk_into_dungeon(&mut s, |s, n, _| {
            let Stage::Area(a) = &s.stage else { return };
            if a.in_town() {
                return;
            }
            let w = a.world();
            let MapKind::Field(fa) = w.area().kind() else { return };
            if n.is_multiple_of(100) {
                let c = w.combat();
                let k = c.kite.unwrap();
                println!(
                    "{n}: kite {:?} hits {} att {:#x} act {} listed {}",
                    w.kite().pos().map(f32::from_bits),
                    fa.core.hits.num,
                    fa.core.hits.nearest.att,
                    c.scene.chars[k].spc_char.act_num,
                    c.scene.listed(k)
                );
            }
        });
        println!("{n}: {}", Mode::title(&s));
        let mut k = 0u64;
        let mut last = None;
        let mut seen = 0;
        let done = play_dungeon(&mut s, &mut f, &EVENT_4_LEGS, frames, |s, _| {
            k += 1;
            let Stage::Area(a) = &s.stage else { return };
            if a.in_town() {
                return;
            }
            let sc = a.world().scene();
            if last != Some((sc.floor, sc.block)) {
                last = Some((sc.floor, sc.block));
                println!("{k}: room {}/{} {}", sc.floor, sc.block, Mode::title(s));
            }
            if a.calls().len() < seen {
                seen = 0;
            }
            for (fr, c) in &a.calls()[seen..] {
                println!("  {k} ({fr}) {c}");
            }
            seen = a.calls().len();
            let every: u64 = std::env::var("PINEY_EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(250);
            if !k.is_multiple_of(every) {
                return;
            }
            let c = a.world().combat();
            let d = |i: usize| {
                let ch = &c.scene.chars[i];
                let p = ch.pos.map(|v| f32::from_bits(v) as i32);
                format!(
                    "{i}@({},{},{}) hp{} act{} sk{} tg{:?}",
                    p[0], p[1], p[2], ch.hp, ch.spc_char.act_num, ch.skill_id, ch.target_char
                )
            };
            let party: Vec<String> = c.members.iter().map(|m| d(m.1)).collect();
            let foes: Vec<String> = c.enemies().into_iter().map(d).collect();
            let circles: Vec<String> =
                c.ctrl.list(piney_battle::enemy::entry::Kind::Circle).into_iter().map(d).collect();
            let last_call = a.calls().last().map(|c| c.1.clone()).unwrap_or_default();
            println!(
                "{k}: {} party {party:?} foes {foes:?} circles {circles:?} inBattle {} menu {} last {last_call}",
                Mode::title(s),
                c.battle.in_battle,
                a.ui().menu_type()
            );
        });
        println!("legs done {done}: {}", Mode::title(&s));
        // After the dungeon: the desktop, where block 9 plays.
        let mut pad = Pad::default();
        for i in 0..std::env::var("PINEY_AFTER").ok().and_then(|v| v.parse().ok()).unwrap_or(0u64) {
            if matches!(s.stage, Stage::Area(ref t) if !t.in_town()) {
                break;
            }
            f += 1;
            let raw = story_player(&s, f);
            pad.read(&raw);
            s.step(&pad);
            s.take_events();
            if i.is_multiple_of(200) {
                println!("after {i}: {}", Mode::title(&s));
            }
        }
        if let Stage::Area(a) = &s.stage
            && !a.in_town()
        {
            for (fr, c) in a.calls() {
                println!("{fr:5} {c}");
            }
        }
    }

    /// Prints the fight at event 3's east portal after the lessons.
    #[test]
    #[ignore]
    fn portal_fight_log() {
        let mut n = 0u32;
        let r = event_3_then_portal(1500, |s| {
            let Stage::Area(a) = &s.stage else { return };
            if a.in_town() {
                return;
            }
            let c = a.world().combat();
            n += 1;
            if !n.is_multiple_of(10) || n > 500 {
                return;
            }
            let d = |i: usize| {
                let ch = &c.scene.chars[i];
                let p = ch.pos.map(|v| f32::from_bits(v) as i32);
                format!(
                    "{i}@({},{}) hp{} act{} sk{}/{} tg{:?}",
                    p[0], p[1], ch.hp, ch.spc_char.act_num, ch.skill_id, ch.skill_status, ch.target_char
                )
            };
            let party: Vec<String> = c.members.iter().map(|m| d(m.1)).collect();
            let foes: Vec<String> = c
                .enemies()
                .into_iter()
                .map(|e| {
                    format!(
                        "{} fact{} posP {:?} listed {} ty {:#x}",
                        d(e),
                        c.foes[e].as_ref().map_or(-1, |x| x.act_num),
                        c.scene.chars[e].pos_p.map(|v| f32::from_bits(v) as i32),
                        c.scene.listed(e),
                        c.scene.chars[e].ty()
                    )
                })
                .collect();
            // The portals: act, its count, the clip's end, switched on.
            let circles: Vec<String> = c
                .ctrl
                .list(piney_battle::enemy::entry::Kind::Circle)
                .into_iter()
                .filter_map(|m| {
                    let o = c.ctrl.entry_obj(m)?;
                    Some(format!(
                        "{m}:act{}/{} anm{} on{} drawn{:?}",
                        o.act_num,
                        o.act_cnt,
                        o.anm_flag,
                        o.obj_flag,
                        c.cast.get(m).map(|a| a.drawn)
                    ))
                })
                .collect();
            println!(
                "{n}: circles {circles:?} party {party:?} foes {foes:?} inBattle {} kdirc {} target {:?} fix {} plAttack {}",
                c.battle.in_battle,
                f32::from_bits(c.kite_ref().map_or(0, |k| k.spc.dirc[2])),
                a.world().command_target(),
                a.world().targeting().fix,
                a.ui().ctrl.pl_attack
            );
        });
        assert!(r.is_some());
    }

    /// Event 3's east portal from the frame it opens (act 1) until 40
    /// frames after the entry control deletes it, a shot into
    /// `$PINEY_SHOTS` every `$PINEY_EVERY` frames (default 5), each named
    /// for its frame and the portal's act, with the portal's act, count,
    /// transparency and the battle state printed:
    /// `PINEY_SHOTS=DIR cargo test --release -p piney-game portal_shots --
    /// --ignored --nocapture`.
    #[test]
    #[ignore]
    fn portal_shots() {
        let Ok(dir) = std::env::var("PINEY_SHOTS") else { return };
        let every: u64 = std::env::var("PINEY_EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(5);
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let iso = crate::check_image("infection");
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let mut gs = piney_gs::Gs::headless(piney_gs::Assets::new(archive)).unwrap();
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        let mut watched: Option<usize> = None;
        let (mut n, mut gone) = (0u64, None::<u64>);
        // `$PINEY_NEAR`: how close Kite walks to the portal (default 2500,
        // where the walk stops; nearer, the camera behind him looks at it).
        let near: f32 = std::env::var("PINEY_NEAR").ok().and_then(|v| v.parse().ok()).unwrap_or(2500.0);
        walk_near_east_portal(&mut s, 700, near, |s, frame| {
            n += 1;
            let Stage::Area(a) = &s.stage else { return };
            if a.in_town() {
                return;
            }
            let c = a.world().combat();
            let circles = c.ctrl.list(piney_battle::enemy::entry::Kind::Circle);
            if watched.is_none() {
                watched = circles.iter().copied().find(|&m| c.ctrl.entry_obj(m).is_some_and(|o| o.act_num >= 1));
            }
            let Some(w) = watched else { return };
            let state = c.ctrl.entry_obj(w).filter(|_| circles.contains(&w)).map(|o| {
                let alpha = c.cast.get(w).map_or(0.0, |x| f32::from_bits(x.alpha));
                (o.act_num, o.act_cnt, f32::from_bits(o.set_transparency), alpha)
            });
            if state.is_none() && gone.is_none() {
                gone = Some(n);
            }
            if gone.is_some_and(|g| n > g + 40) {
                return;
            }
            let at = |i: usize| c.scene.chars[i].pos.map(|v| f32::from_bits(v) as i32);
            let cam = a.world().camera().list.active().pos.map(|v| f32::from_bits(v) as i32);
            let info = format!(
                "frame {n}: portal {state:?} at {:?} drawn {:?} play {:?} kite {:?} cam {:?} foes {} inBattle {}",
                at(w),
                c.cast.get(w).map(|x| x.drawn),
                c.cast.get(w).map(|x| (x.ch.play.anim, x.ch.play.time >> 8, x.ch.play.posed >> 8)),
                at(c.kite.unwrap()),
                cam,
                c.enemies().iter().filter(|&&e| c.scene.chars[e].hp > 0).count(),
                c.battle.in_battle
            );
            if n.is_multiple_of(every) {
                gs.set_overlay(Mode::archive(s));
                gs.render(frame);
                let (tw, th) = gs.target_size();
                let act = state.map_or(9, |x| x.0);
                let path = format!("{dir}/portal_{n:04}_act{act}.png");
                std::fs::write(&path, piney_data::png::encode(tw, th, &gs.read_back())).unwrap();
                println!("{path}: {info}");
            } else {
                println!("{info}");
            }
        });
    }

    /// Pictures of event 3's fight: the story player of [`story_player`]
    /// from Log in, each frame drawn by the GS; at each mark (a call's start
    /// in the area's log, then some frames) the frame buffer goes to
    /// `$PINEY_SHOTS/<name>.png`. `PINEY_SHOTS=DIR cargo test --release -p
    /// piney-game event_3_shots -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn event_3_shots() {
        let Ok(dir) = std::env::var("PINEY_SHOTS") else { return };
        let iso = crate::check_image("infection");
        if !iso.exists() {
            return;
        }
        let marks: Vec<(String, u64, String)> = std::env::var("PINEY_MARKS")
            .unwrap_or_else(|_| {
                "pc Command { pc: 0,60,portal;hold Some,30,goblins;player_skill,40,attack;player_skill,70,combo;\
                 player_skill done,2,down;open_menu 80,80,skills;open_menu 83,90,chat;menu_ban false,120,after"
                    .into()
            })
            .split(';')
            .filter_map(|m| {
                let mut it = m.split(',');
                Some((it.next()?.trim().to_string(), it.next()?.trim().parse().ok()?, it.next()?.trim().to_string()))
            })
            .collect();
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let (mut state, vm) = crate::mode::world::new_game_events(&mut disc).unwrap();
        let scene = piney_world::area::Scene::first_log_in(volume_of(&iso), &mut state.save);
        let mut s = Session::in_world(iso, archive.clone(), None, state, Some(vm), scene, None).unwrap();
        let mut gs = piney_gs::Gs::headless(piney_gs::Assets::new(archive)).unwrap();
        let mut pad = Pad::default();
        let mut due: Vec<Option<u64>> = vec![None; marks.len()];
        let mut done = vec![false; marks.len()];
        let mut f = 0u64;
        while done.iter().any(|d| !d) && f < 12_000 {
            f += 1;
            let raw = story_player(&s, f);
            pad.read(&raw);
            let frame = s.step(&pad);
            s.take_events();
            gs.set_overlay(Mode::archive(&s));
            gs.render(&frame);
            let Stage::Area(a) = &s.stage else { continue };
            for (k, (call, after, name)) in marks.iter().enumerate() {
                if done[k] {
                    continue;
                }
                if due[k].is_none() && a.calls().iter().any(|(_, c)| c.starts_with(call.as_str())) {
                    due[k] = Some(f + after);
                }
                if due[k] == Some(f) {
                    let (w, h) = gs.target_size();
                    let path = format!("{dir}/{name}.png");
                    std::fs::write(&path, piney_data::png::encode(w, h, &gs.read_back())).unwrap();
                    println!("{path}: {}", Mode::title(&s));
                    done[k] = true;
                }
            }
        }
    }

    /// Pictures of the fight at event 3's east portal after the lessons,
    /// each frame drawn by the GS: `approach` (Kite walking up, Orca on the
    /// goblin), `target` (the goblin the command target, its window and
    /// bar), `hit` (Kite's first blow landing), `orca` (Orca's blow),
    /// `skills` (a second run: the PERSONAL menu's Skills opened with the
    /// goblin targeted). `PINEY_SHOTS=DIR cargo test --release -p
    /// piney-game portal_fight_shots -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn portal_fight_shots() {
        let Ok(dir) = std::env::var("PINEY_SHOTS") else { return };
        for skills in [false, true] {
            let Some((mut s, mut f)) = story_to_field(0) else { return };
            let mut log = Vec::new();
            story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
            let iso = crate::check_image("infection");
            let archive = Arc::new(Archive::new(Iso::open(&iso).unwrap().read_path("DATA/DATA.BIN").unwrap()).unwrap());
            let mut gs = piney_gs::Gs::headless(piney_gs::Assets::new(archive)).unwrap();
            let mut pad = Pad::default();
            let goal = [28600.0f32, 24600.0];
            let mut taken: Vec<&str> = Vec::new();
            let mut due: Vec<(u64, &'static str)> = Vec::new();
            let mut opened = None;
            for i in 0..900u64 {
                let (raw, marks) = {
                    let Stage::Area(a) = &s.stage else { break };
                    let w = a.world();
                    let c = w.combat();
                    let k = c.kite.unwrap();
                    let p = c.scene.chars[k].pos.map(f32::from_bits);
                    let cam_z = f32::from_bits(w.camera().list.rot()[2]);
                    let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
                    let foe = c.enemies().into_iter().find(|&e| c.scene.chars[e].hp > 0);
                    let targeted = foe.is_some() && w.command_target() == foe;
                    let mut marks: Vec<(u64, &'static str)> = Vec::new();
                    if let Some(e) = foe {
                        if !taken.contains(&"approach") {
                            marks.push((40, "approach"));
                        }
                        if targeted && !taken.contains(&"target") {
                            marks.push((2, "target"));
                        }
                        if c.scene.chars[e].hp < 50 && !taken.contains(&"hit") {
                            marks.push((1, "hit"));
                        }
                        let orca = c.members.iter().find(|m| Some(m.1) != c.kite).map(|m| m.1).unwrap();
                        if c.scene.chars[orca].spc_char.act_num == 15 && !taken.contains(&"orca") {
                            marks.push((6, "orca"));
                        }
                    }
                    let menu = a.ui().menu_type();
                    let raw = match foe {
                        // PERSONAL (SystemMenu, menu 1 in this field): its
                        // first row, Skills.
                        _ if skills && opened.is_some() => match (menu, a.ui().ctrl.proccess) {
                            (1, 1) if i.is_multiple_of(8) => Raw { buttons: Buttons::CROSS, ..still },
                            _ => still,
                        },
                        Some(_) if skills && targeted => {
                            opened = Some(i);
                            Raw { buttons: Buttons::TRIANGLE, ..still }
                        }
                        Some(e) => {
                            let q = c.scene.chars[e].pos.map(f32::from_bits);
                            let (ex, ey) = (q[0] - p[0], q[1] - p[1]);
                            if ex * ex + ey * ey > 180.0 * 180.0 {
                                stick_toward(cam_z, ex.atan2(-ey))
                            } else if !skills && i.is_multiple_of(8) {
                                Raw { buttons: Buttons::CROSS, ..still }
                            } else {
                                still
                            }
                        }
                        None => {
                            let (dx, dy) = (goal[0] - p[0], goal[1] - p[1]);
                            if dx * dx + dy * dy < 2500.0 * 2500.0 { still } else { stick_toward(cam_z, dx.atan2(-dy)) }
                        }
                    };
                    if skills && opened.is_some() && menu >= 0 && menu != 1 && !taken.contains(&"skills") {
                        marks.push((10, "skills"));
                    }
                    (raw, marks)
                };
                for (after, name) in marks {
                    if !skills || name == "skills" {
                        taken.push(name);
                        due.push((i + after, name));
                    } else {
                        taken.push(name);
                    }
                }
                pad.read(&raw);
                let frame = s.step(&pad);
                s.take_events();
                gs.set_overlay(Mode::archive(&s));
                gs.render(&frame);
                for &(at, name) in due.iter().filter(|d| d.0 == i) {
                    let (w, h) = gs.target_size();
                    let path = format!("{dir}/{name}.png");
                    std::fs::write(&path, piney_data::png::encode(w, h, &gs.read_back())).unwrap();
                    println!("{path}: {} ({at})", Mode::title(&s));
                }
            }
        }
    }

    /// After event 3, at the east portal: the goblin targeted, PERSONAL,
    /// Skills, the first skill (Saber Dance) on it; prints Kite's act and
    /// skill and the goblin's HP: `cargo test --release -p piney-game
    /// art_on_a_goblin_log -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn art_on_a_goblin_log() {
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        let mut pad = Pad::default();
        let goal = [28600.0f32, 24600.0];
        let mut opened = false;
        for i in 0..900u64 {
            let raw = {
                let Stage::Area(a) = &s.stage else { break };
                if a.in_town() {
                    break;
                }
                let w = a.world();
                let c = w.combat();
                let k = c.kite.unwrap();
                let p = c.scene.chars[k].pos.map(f32::from_bits);
                let cam_z = f32::from_bits(w.camera().list.rot()[2]);
                let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
                let foe = c.enemies().into_iter().find(|&e| c.scene.chars[e].hp > 0);
                let menu = a.ui().menu_type();
                if i.is_multiple_of(4) && (opened || foe.is_some()) {
                    let ch = &c.scene.chars[k];
                    println!(
                        "{i}: menu {menu}/{} kite act {} skill {}/{} sp {} target {:?} foe {:?}",
                        a.ui().ctrl.proccess,
                        ch.spc_char.act_num,
                        ch.skill_id,
                        ch.skill_status,
                        ch.sp,
                        w.command_target(),
                        foe.map(|e| c.scene.chars[e].hp)
                    );
                }
                match foe {
                    _ if opened => {
                        if menu >= 0 && i.is_multiple_of(8) {
                            Raw { buttons: Buttons::CROSS, ..still }
                        } else {
                            still
                        }
                    }
                    Some(e) if w.command_target() == Some(e) => {
                        opened = true;
                        Raw { buttons: Buttons::TRIANGLE, ..still }
                    }
                    Some(e) => {
                        let q = c.scene.chars[e].pos.map(f32::from_bits);
                        stick_toward(cam_z, (q[0] - p[0]).atan2(-(q[1] - p[1])))
                    }
                    None => {
                        let (dx, dy) = (goal[0] - p[0], goal[1] - p[1]);
                        if dx * dx + dy * dy < 2500.0 * 2500.0 { still } else { stick_toward(cam_z, dx.atan2(-dy)) }
                    }
                }
            };
            pad.read(&raw);
            s.step(&pad);
            s.take_events();
        }
    }

    /// After event 3 at the east portal: as soon as the goblin is out,
    /// Kite's SP filled and an attack spell (`PINEY_SID`, default
    /// 197, a Tornado) requested on it as the Skills menu would; prints the
    /// run and the goblin's HP: `cargo test --release -p piney-game
    /// spell_on_a_goblin_log -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn spell_on_a_goblin_log() {
        let sid: i32 = std::env::var("PINEY_SID").ok().and_then(|v| v.parse().ok()).unwrap_or(197);
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        let mut pad = Pad::default();
        let goal = [28600.0f32, 24600.0];
        let mut cast = false;
        let shots = std::env::var("PINEY_SHOTS").ok();
        let mut gs = shots.as_ref().map(|_| {
            let iso = crate::check_image("infection");
            let archive = Arc::new(Archive::new(Iso::open(&iso).unwrap().read_path("DATA/DATA.BIN").unwrap()).unwrap());
            piney_gs::Gs::headless(piney_gs::Assets::new(archive)).unwrap()
        });
        let mut shot_at: Option<u64> = None;
        for i in 0..700u64 {
            let raw = {
                let Stage::Area(a) = &mut s.stage else { break };
                let foe = {
                    let c = a.world().combat();
                    c.enemies().into_iter().find(|&e| c.scene.chars[e].hp > 0)
                };
                if !cast && let Some(e) = foe {
                    let w = a.world_mut();
                    w.set_player_sp(200);
                    w.player_skill_request(Some(e), sid);
                    cast = true;
                }
                let w = a.world();
                let c = w.combat();
                let k = c.kite.unwrap();
                if cast && shot_at.is_none() && c.skills.borrow().runs.iter().any(|r| r.id == sid && r.count >= 40) {
                    shot_at = Some(i);
                }
                if cast && i.is_multiple_of(3) {
                    let runs: Vec<String> = c
                        .skills
                        .borrow()
                        .runs
                        .iter()
                        .map(|r| format!("{}:{} c{} st{} lv{}", r.key, r.id, r.count, r.status, r.level))
                        .collect();
                    println!(
                        "{i}: kite act {} skill {}/{} runs {runs:?} foe {:?}",
                        c.scene.chars[k].spc_char.act_num,
                        c.scene.chars[k].skill_id,
                        c.scene.chars[k].skill_status,
                        foe.map(|e| c.scene.chars[e].hp)
                    );
                }
                let p = c.scene.chars[k].pos.map(f32::from_bits);
                let cam_z = f32::from_bits(w.camera().list.rot()[2]);
                let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
                match foe {
                    _ if cast => still,
                    Some(e) => {
                        let q = c.scene.chars[e].pos.map(f32::from_bits);
                        let (ex, ey) = (q[0] - p[0], q[1] - p[1]);
                        if ex * ex + ey * ey > 400.0 * 400.0 { stick_toward(cam_z, ex.atan2(-ey)) } else { still }
                    }
                    None => {
                        let (dx, dy) = (goal[0] - p[0], goal[1] - p[1]);
                        if dx * dx + dy * dy < 2500.0 * 2500.0 { still } else { stick_toward(cam_z, dx.atan2(-dy)) }
                    }
                }
            };
            pad.read(&raw);
            let frame = s.step(&pad);
            s.take_events();
            if let (Some(gs), Some(dir)) = (gs.as_mut(), shots.as_ref()) {
                gs.render(&frame);
                if shot_at == Some(i) {
                    let (w, h) = gs.target_size();
                    let path = format!("{dir}/spell_{sid}.png");
                    std::fs::write(&path, piney_data::png::encode(w, h, &gs.read_back())).unwrap();
                    println!("{path}");
                }
            }
        }
    }

    /// An attack spell lands through the effects: after event 3, as the
    /// east portal's goblin comes out, Kite casts Tornado (197) on it as
    /// the Skills menu would; its element system (piney-effect's
    /// `TornadoSystem`, run from `ccThSkill`) sets level 1 at its first
    /// frame, releases Kite, and from frame 35 its `ccSkillDamage` calls
    /// take the goblin's HP down while Orca's own attack is not running.
    /// Its blast in the camera's view breaks the screen up
    /// (`SetNoizBs(20)` on the field UI's noise).
    #[test]
    fn a_spell_lands_through_the_effects() {
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        let mut pad = Pad::default();
        let goal = [28600.0f32, 24600.0];
        let mut cast = None;
        let mut level = 0;
        let mut spell_hits = 0;
        let mut last_hp = None;
        let mut noise = 0;
        for _ in 0..500u64 {
            let raw = {
                let Stage::Area(a) = &mut s.stage else { break };
                if a.in_town() {
                    break;
                }
                noise = noise.max(a.ui().ctrl.noiz.bs);
                let foe = {
                    let c = a.world().combat();
                    c.enemies().into_iter().find(|&e| c.scene.chars[e].hp > 0)
                };
                // Cast from near enough that the blast is in the camera's
                // reach (checkCameraShakeRange: within 2000 of the eye).
                let near = foe.is_some_and(|e| {
                    let c = a.world().combat();
                    let (k, t) = (c.scene.chars[c.kite.unwrap()].pos, c.scene.chars[e].pos);
                    let d = |i: usize| f32::from_bits(k[i]) - f32::from_bits(t[i]);
                    d(0) * d(0) + d(1) * d(1) < 1200.0 * 1200.0
                });
                if cast.is_none()
                    && near
                    && let Some(e) = foe
                {
                    let w = a.world_mut();
                    w.set_player_sp(200);
                    w.player_skill_request(Some(e), 197);
                    cast = Some(e);
                }
                let w = a.world();
                let c = w.combat();
                if let Some(e) = cast {
                    let run = c.skills.borrow().runs.iter().find(|r| r.id == 197).map(|r| (r.count, r.level));
                    let orca = c.members.iter().find(|m| Some(m.1) != c.kite).map(|m| m.1).unwrap();
                    let hp = c.scene.chars[e].hp;
                    if let Some((count, lv)) = run {
                        level = level.max(lv);
                        if last_hp.is_some_and(|h| hp < h) && count >= 35 && c.scene.chars[orca].skill_id != 1 {
                            spell_hits += 1;
                        }
                    }
                    last_hp = Some(hp);
                }
                let k = c.kite.unwrap();
                let p = c.scene.chars[k].pos.map(f32::from_bits);
                // Toward the portal, then toward the goblin once it is out.
                let goal = foe.map_or(goal, |e| {
                    let t = c.scene.chars[e].pos.map(f32::from_bits);
                    [t[0], t[1]]
                });
                let (dx, dy) = (goal[0] - p[0], goal[1] - p[1]);
                let stop = if foe.is_some() { 1000.0 } else { 2500.0 };
                if cast.is_some() || dx * dx + dy * dy < stop * stop {
                    Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() }
                } else {
                    stick_toward(f32::from_bits(w.camera().list.rot()[2]), dx.atan2(-dy))
                }
            };
            pad.read(&raw);
            s.step(&pad);
            s.take_events();
        }
        assert!(cast.is_some(), "the goblin came out");
        assert_eq!(level, 1, "TornadoSystem set the spell's level");
        assert!(spell_hits >= 1, "the tornado's blows took HP");
        // SetNoizBs(20) by the effects (80) after the menu task (34) has
        // drawn this frame's noise: 20 at the frame's end.
        assert_eq!(noise, 20, "the blast's screen noise");
    }

    /// Event 3's field: Kite walked up to its goblin and, within 300, cast
    /// Flame Dance (art 9, fire) on it, then left standing; 500 frames,
    /// `each` seeing the session and the frame drawn after every one.
    /// Whether he reached the goblin; None without the disc.
    fn flame_dance(mut each: impl FnMut(&Session, &Frame)) -> Option<bool> {
        let (mut s, mut f) = story_to_field(0)?;
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        let mut pad = Pad::default();
        let goal = [28600.0f32, 24600.0];
        let mut cast = None;
        for _ in 0..500u64 {
            let raw = {
                let Stage::Area(a) = &mut s.stage else { break };
                if a.in_town() {
                    break;
                }
                let foe = {
                    let c = a.world().combat();
                    c.enemies().into_iter().find(|&e| c.scene.chars[e].hp > 0)
                };
                let near = foe.is_some_and(|e| {
                    let c = a.world().combat();
                    let (k, t) = (c.scene.chars[c.kite.unwrap()].pos, c.scene.chars[e].pos);
                    let d = |i: usize| f32::from_bits(k[i]) - f32::from_bits(t[i]);
                    d(0) * d(0) + d(1) * d(1) < 300.0 * 300.0
                });
                if cast.is_none()
                    && near
                    && let Some(e) = foe
                {
                    let w = a.world_mut();
                    w.set_player_sp(200);
                    w.player_skill_request(Some(e), 9);
                    cast = Some(e);
                }
                let w = a.world();
                let c = w.combat();
                let p = c.scene.chars[c.kite.unwrap()].pos.map(f32::from_bits);
                let goal = foe.map_or(goal, |e| {
                    let t = c.scene.chars[e].pos.map(f32::from_bits);
                    [t[0], t[1]]
                });
                let (dx, dy) = (goal[0] - p[0], goal[1] - p[1]);
                let stop = if foe.is_some() { 250.0 } else { 2500.0 };
                if cast.is_some() || dx * dx + dy * dy < stop * stop {
                    Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() }
                } else {
                    stick_toward(f32::from_bits(w.camera().list.rot()[2]), dx.atan2(-dy))
                }
            };
            pad.read(&raw);
            let frame = s.step(&pad);
            s.take_events();
            each(&s, &frame);
        }
        Some(cast.is_some())
    }

    /// A skill from the menus in a fight on Mutation (reported from play:
    /// the Skills menu never let go, and the skill did nothing): field 27,
    /// Kite walked to the monster portal; in the fight PERSONAL, Skills, the
    /// first skill (Staccatto, 8), the target. The skill runs its own
    /// animation (`ANM_ctu0ski4`, `_ccSkillRequest`'s `ccAnm`): its notes
    /// hit the monster, its end ends the skill, and the menu shuts.
    #[test]
    fn mutation_skill_from_the_menus() {
        use piney_battle::enemy::entry::Kind;
        let iso = crate::check_image("mutation");
        if !iso.exists() {
            return;
        }
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let mut s = super::area15::start(&iso, &archive, Some(27));
        let mut pad = Pad::default();
        let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        let mut asked = None::<u64>;
        let (mut hp0, mut hp_low, mut shut) = (None::<i32>, i32::MAX, None::<u64>);
        for i in 0..3000u64 {
            let raw = {
                let Stage::Area(a) = &s.stage else {
                    pad.read(&still);
                    s.step(&pad);
                    continue;
                };
                let w = a.world();
                let c = w.combat();
                let Some(k) = c.kite else {
                    pad.read(&still);
                    s.step(&pad);
                    continue;
                };
                let ui = a.ui();
                let m = &ui.ctrl;
                let alive: Vec<usize> = c.enemies().into_iter().filter(|&e| !c.dead(e)).collect();
                // The monsters' HP together: the skill's target is the
                // command target, whichever monster that is.
                if !alive.is_empty() {
                    let hp: i32 = c.enemies().into_iter().map(|e| i32::from(c.scene.chars[e].hp.max(0))).sum();
                    if asked.is_some() {
                        hp_low = hp_low.min(hp);
                    } else {
                        hp0 = Some(hp);
                    }
                }
                if asked.is_some() && shut.is_none() && ui.menu_type() == -1 {
                    shut = Some(i);
                }
                if shut.is_some_and(|f| i > f + 30) {
                    break;
                }
                let press = |b: Buttons| if i.is_multiple_of(8) { Raw { buttons: b, ..still } } else { still };
                let go_to = |row: usize| match m.list().select.max(0) as usize {
                    s if s == row => Buttons::CROSS,
                    s if s < row => Buttons::DOWN,
                    _ => Buttons::UP,
                };
                let p = c.scene.chars[k].pos.map(f32::from_bits);
                let list = if alive.is_empty() { c.ctrl.list(Kind::Circle) } else { alive };
                let target = list.iter().map(|&e| c.scene.chars[e].pos.map(f32::from_bits)).min_by(|a, b| {
                    let d = |q: [f32; 4]| (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2);
                    d(*a).total_cmp(&d(*b))
                });
                let close = target.is_some_and(|q| (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2) < 350.0 * 350.0);
                match ui.menu_type() {
                    -1 if asked.is_some() => still,
                    -1 if c.battle.in_battle != 0 && close => press(Buttons::TRIANGLE),
                    -1 if !close => {
                        let q = target.unwrap_or(p);
                        stick_toward(f32::from_bits(w.camera().list.rot()[2]), (q[0] - p[0]).atan2(-(q[1] - p[1])))
                    }
                    -1 => still,
                    0..=2 if asked.is_none() => press(go_to(m.list().items.iter().position(|&x| x == 4).unwrap_or(0))),
                    4 if asked.is_none() => press(go_to(0)),
                    // The target: OK until the skill is asked for.
                    65 if asked.is_none() => {
                        if i.is_multiple_of(8) && c.scene.chars[k].skill_id == 8 {
                            asked = Some(i);
                        }
                        press(Buttons::CROSS)
                    }
                    _ => still,
                }
            };
            pad.read(&raw);
            s.step(&pad);
            s.take_events();
        }
        let asked = asked.unwrap_or_else(|| panic!("no skill asked for: {}", Mode::title(&s)));
        let shut = shut.expect("the menu never shut after the skill");
        assert!(shut - asked < 400, "the skill held the menu {} frames", shut - asked);
        let hp0 = hp0.expect("no monster");
        assert!(hp_low < hp0, "Staccatto did no damage: {hp0} -> {hp_low}");
    }

    /// Kite's Flame Dance lights his blades: `StartArmsEffect` turns his
    /// `armsEffectSW` on and starts `particleEffectTbl[42]`'s generators
    /// between his weapon points, which run while the switch holds;
    /// `SetArmsEffectColor` turns both trails red (type 4) as he swings.
    #[test]
    fn flame_dance_lights_his_blades() {
        let (mut sw, mut gens, mut red) = (0, 0, 0);
        let cast = flame_dance(|s, _| {
            let Stage::Area(a) = &s.stage else { return };
            gens = gens.max(a.world().fx().census().weapon_generators);
            let c = a.world().combat();
            let k = c.kite.unwrap();
            sw = sw.max(c.scene.chars[k].spc_char.arms_effect_sw);
            if let Some(arms) = c.cast.get(k).and_then(|x| x.weapon.as_ref()) {
                red = red.max(arms.strips.iter().filter(|(st, _)| st[0].rgba[..3] == [0xf0, 0, 0]).count());
            }
        });
        let Some(cast) = cast else { return };
        assert!(cast, "Kite reached the goblin");
        assert_eq!(sw, 1, "armsEffectSW on");
        // Two blades: particleEffectTbl[42]'s generators on each.
        assert!(gens >= 2, "the blades' generators: {gens}");
        assert_eq!(red, 2, "both trails red");
    }

    /// Pictures of the Flame Dance: every eighth frame while his blades'
    /// generators run (`flame-N.png`), at most 8.
    /// `PINEY_SHOTS=DIR cargo test --release -p piney-game flame_dance_shots
    /// -- --ignored --nocapture` (default `/mnt/data/claude/scratch/weapon/shots`).
    #[test]
    #[ignore]
    fn flame_dance_shots() {
        let dir = std::env::var("PINEY_SHOTS").unwrap_or_else(|_| "/mnt/data/claude/scratch/weapon/shots".into());
        std::fs::create_dir_all(&dir).unwrap();
        let mut gs: Option<piney_gs::Gs> = None;
        let (mut n, mut lit) = (0, 0);
        flame_dance(|s, frame| {
            let Stage::Area(a) = &s.stage else { return };
            if a.in_town() {
                return;
            }
            if a.world().fx().census().weapon_generators == 0 || n >= 8 {
                return;
            }
            lit += 1;
            if lit % 8 != 1 {
                return;
            }
            let gs = gs.get_or_insert_with(|| {
                let iso = crate::check_image("infection");
                let mut disc = Iso::open(&iso).unwrap();
                let data = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
                piney_gs::Gs::headless(piney_gs::Assets::new(Mode::archive(s).unwrap_or(data))).unwrap()
            });
            gs.set_overlay(Mode::archive(s));
            gs.render(frame);
            let (w, h) = gs.target_size();
            let path = format!("{dir}/flame-{n}.png");
            std::fs::write(&path, piney_data::png::encode(w, h, &gs.read_back())).unwrap();
            println!("{path}");
            n += 1;
        });
    }

    /// A heal shows its light: Kite casts Repth (150) on himself in event
    /// 3's field; his `effSkillStart` puts up the controller -12, and
    /// `ccSkillRecovery`'s `effHealSkill` effect 130 (and the controller
    /// -19 of the rising lights). Before, both were dropped on the way to
    /// the effects.
    #[test]
    fn a_heal_shows_its_light() {
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        let mut pad = Pad::default();
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..200u32 {
            let Stage::Area(a) = &mut s.stage else { break };
            if i == 10 {
                let w = a.world_mut();
                let k = w.combat().kite;
                w.set_player_sp(200);
                w.player_skill_request(k, 150);
            }
            seen.extend(a.world_mut().fx_mut().census().effects);
            pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
            s.step(&pad);
            s.take_events();
        }
        assert!(seen.contains(&130) && seen.contains(&-19), "the heal's effects: {seen:?}");
        // ccPlayer::AnimCtrl's effSkillStart(this, 150, 0, 0) as he casts:
        // the controller -12 (its sparks, rings and circle).
        assert!(seen.contains(&-12), "the skill's start: {seen:?}");
    }

    /// A poisoned Kite shows it: his frame's `DispConditionEffect` picks
    /// condition 0 (poison: the green tint and its particles) and makes
    /// the effect; cured, the number goes back to -1 and the effect ends.
    #[test]
    fn a_poisoned_kite_shows_it() {
        let Some((mut s, mut f)) = story_to_field(0) else { return };
        let mut log = Vec::new();
        story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
        let mut pad = Pad::default();
        let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        let mut nums = Vec::new();
        let mut particles = (0, 0);
        for i in 0..90u32 {
            let Stage::Area(a) = &mut s.stage else { break };
            if a.in_town() {
                break;
            }
            let c = a.world_mut().combat_mut();
            let k = c.kite.unwrap();
            if i == 5 {
                c.scene.chars[k].cond[piney_battle::param::cond::POISON] = 5400;
            }
            if i == 60 {
                c.scene.chars[k].cond[piney_battle::param::cond::POISON] = 0;
            }
            nums.push(c.scene.chars[k].condition_num);
            let n = a.world_mut().fx_mut().census().particles;
            if i < 5 {
                particles.0 = particles.0.max(n);
            } else if i < 60 {
                particles.1 = particles.1.max(n);
            }
            pad.read(&still);
            s.step(&pad);
            s.take_events();
        }
        assert!(nums[10..60].iter().all(|&n| n == 0), "poison shown: {nums:?}");
        assert_eq!(nums[89], -1, "cured: {nums:?}");
        assert!(particles.1 > particles.0, "the poison's particles: {particles:?}");
    }

    /// Pictures of event 4 in the dungeon, as [`event_3_shots`] takes
    /// them: event 3 played out, the walk into the dungeon and
    /// [`play_dungeon`]'s legs, every frame drawn by the GS; at each mark (a
    /// call's start in the area's log, or `fight` the goblin's first hit,
    /// `down` its fall, `open` room 3's doors opening, then some frames) the
    /// frame buffer goes to `$PINEY_SHOTS/<name>.png`. `PINEY_SHOTS=DIR
    /// cargo test --release -p piney-game event_4_shots -- --ignored
    /// --nocapture`.
    #[test]
    #[ignore]
    fn event_4_shots() {
        let Ok(dir) = std::env::var("PINEY_SHOTS") else { return };
        let iso = crate::check_image("infection");
        if !iso.exists() {
            return;
        }
        let marks: Vec<(String, u64, String)> = std::env::var("PINEY_MARKS")
            .unwrap_or_else(|_| {
                "message_open 4 0,30,arrival;message_open 4 14,30,box_lesson;open_menu 84,40,box_menu;\
                 remove_trap,10,trap;stream 3,90,stream;gimmick CloseDoor,30,doors_closing;\
                 message_open 4 6,30,portal_lesson;fight,4,fight;fight,40,fight2;down,10,goblin_down;\
                 open,30,doors_open;message_open 4 9,30,statue;fade 1 128,1,end"
                    .into()
            })
            .split(';')
            .filter_map(|m| {
                let mut it = m.split(',');
                Some((it.next()?.trim().to_string(), it.next()?.trim().parse().ok()?, it.next()?.trim().to_string()))
            })
            .collect();
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let (mut state, vm) = crate::mode::world::new_game_events(&mut disc).unwrap();
        let scene = piney_world::area::Scene::first_log_in(volume_of(&iso), &mut state.save);
        let mut s = Session::in_world(iso, archive.clone(), None, state, Some(vm), scene, None).unwrap();
        let mut gs = piney_gs::Gs::headless(piney_gs::Assets::new(archive)).unwrap();
        let mut pad = Pad::default();
        let mut f = 0u64;
        // Event 3 to its end.
        let mut left: Option<u64> = None;
        while left != Some(0) {
            f += 1;
            let raw = story_player(&s, f);
            pad.read(&raw);
            let frame = s.step(&pad);
            s.take_events();
            gs.set_overlay(Mode::archive(&s));
            gs.render(&frame);
            let ended =
                matches!(&s.stage, Stage::Area(a) if !a.in_town() && a.calls().iter().any(|c| c.1 == "menu_ban false"));
            left = match left {
                None if ended => Some(60),
                Some(n) => Some(n - 1),
                l => l,
            };
            assert!(f < 30_000, "event 3 did not end");
        }
        walk_into_dungeon(&mut s, |s, _, frame| {
            gs.set_overlay(Mode::archive(s));
            gs.render(frame);
        });
        let mut due: Vec<Option<u64>> = vec![None; marks.len()];
        let mut done = vec![false; marks.len()];
        let (mut n, mut shut) = (0u64, false);
        play_dungeon(&mut s, &mut f, &EVENT_4_LEGS, 8000, |s, frame| {
            n += 1;
            gs.set_overlay(Mode::archive(s));
            gs.render(frame);
            let Stage::Area(a) = &s.stage else { return };
            let w = a.world();
            let c = w.combat();
            let foe = c.enemies().first().map(|&e| c.scene.chars[e].hp);
            let room3 = (w.scene().floor, w.scene().block) == (0, 3);
            let (doors_open, circles) = match w.area().kind() {
                MapKind::Dungeon(d) => (d.door.door_flag, c.ctrl.list(piney_battle::enemy::entry::Kind::Circle).len()),
                _ => (false, 0),
            };
            shut |= room3 && circles > 0 && !doors_open;
            for (k, (call, after, name)) in marks.iter().enumerate() {
                if done[k] {
                    continue;
                }
                let fired = match call.as_str() {
                    "fight" => foe.is_some_and(|hp| hp < 50 && hp > 0),
                    "down" => foe == Some(0),
                    "open" => room3 && shut && circles == 0 && doors_open,
                    c if c.starts_with("room ") => c == format!("room {} {}", w.scene().floor, w.scene().block),
                    c => a.calls().iter().any(|(_, x)| x.starts_with(c)),
                };
                if due[k].is_none() && fired {
                    due[k] = Some(n + after);
                }
                if due[k] == Some(n) {
                    let (w, h) = gs.target_size();
                    let path = format!("{dir}/{name}.png");
                    std::fs::write(&path, piney_data::png::encode(w, h, &gs.read_back())).unwrap();
                    println!("{path}: {}", Mode::title(s));
                    done[k] = true;
                }
            }
        });
    }

    /// The presses a player makes through event 3 up to a moment of its
    /// fight, as `--press` wants them, with `--frames`: `PINEY_UNTIL` (a
    /// call's start, default `player_skill`) and `PINEY_MORE` frames after
    /// it (default 60). `cargo test --release -p piney-game
    /// event_3_fight_presses -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn event_3_fight_presses() {
        let iso = crate::check_image("infection");
        if !iso.exists() {
            return;
        }
        let until = std::env::var("PINEY_UNTIL").unwrap_or_else(|_| "player_skill".into());
        let more = std::env::var("PINEY_MORE").ok().and_then(|v| v.parse().ok()).unwrap_or(60);
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let (mut state, vm) = crate::mode::world::new_game_events(&mut disc).unwrap();
        let scene = piney_world::area::Scene::first_log_in(volume_of(&iso), &mut state.save);
        let mut s = Session::in_world(iso, archive, None, state, Some(vm), scene, None).unwrap();
        let mut f = 0;
        let mut log = Vec::new();
        story_until(&mut s, &mut f, &until, more, &mut log);
        let mut out = Vec::new();
        for (fr, raw) in &log {
            for (b, name) in [
                (Buttons::CROSS, "cross"),
                (Buttons::TRIANGLE, "triangle"),
                (Buttons::SQUARE, "square"),
                (Buttons::UP, "up"),
                (Buttons::DOWN, "down"),
                (Buttons::RIGHT, "right"),
                (Buttons::L1, "l1"),
                (Buttons::R2, "r2"),
            ] {
                if raw.buttons.contains(b) {
                    out.push(format!("{}:{name}", fr - 1));
                }
            }
            if raw.ry == 0 {
                out.push(format!("{}:rup", fr - 1));
            }
        }
        println!("--frames {f} --press {}", out.join(","));
    }

    /// Event 2's `scene` takes the party into story area 14's field: Orca
    /// comes too (party slot 1, beside Kite as `ccGetStartPositions` puts
    /// him), event 2 wakes to its `end_event` and is done by the set-up's
    /// `ccStartThEvent`, and event 3 (TEACH-F) opens there - its passes at
    /// phases 0 and 2, then Orca's camera lesson.
    /// Equipment the menu writes into the save for a member standing in the
    /// field stays there: the member's record is not written back over it,
    /// and the member's stats take the new piece at once.
    #[test]
    fn a_members_new_equipment_stays() {
        use piney_battle::param::SpcParam;
        let Some((mut s, _)) = story_to_field(700) else { return };
        let Stage::Area(a) = &mut s.stage else { panic!("left the field: {}", Mode::title(&s)) };
        let before = SpcParam::from_save(&a.world().state().save, 2);
        let mut p = before;
        // A body piece Orca does not wear (a real row of the body table).
        p.equipment[1] = if before.equipment[1] == 3 { 4 } else { 3 };
        p.store(a.save_mut(), 2);
        let pad = Pad::default();
        for _ in 0..3 {
            s.step(&pad);
        }
        let Stage::Area(a) = &s.stage else { panic!() };
        let after = SpcParam::from_save(&a.world().state().save, 2);
        assert_eq!(after.equipment, p.equipment, "the save's equipment was written over");
        // CalcReal took the piece: the equipment's sum changed.
        let c = a.world().combat();
        let orca = c.who(2).expect("Orca built");
        let tune = c.scene.chars[orca].spc().unwrap().tune;
        assert_ne!(tune, before.tune, "Orca's stats did not take the new piece");
        // Kite's own record the same way.
        let Stage::Area(a) = &mut s.stage else { panic!() };
        let mut k = SpcParam::from_save(&a.world().state().save, 0);
        let body = if k.equipment[1] == 3 { 4 } else { 3 };
        k.equipment[1] = body;
        k.store(a.save_mut(), 0);
        s.step(&pad);
        let Stage::Area(a) = &mut s.stage else { panic!() };
        if a.in_town() {
            panic!()
        }
        assert_eq!(SpcParam::from_save(&a.world().state().save, 0).equipment[1], body);
        // A blade of another file: ChangeEquip's ChangeWeapon hangs it on
        // his hands.
        let t = &a.world().combat().data.t;
        let (now, _) = piney_world::chara::body::weapon_of(t, &a.world().state().save, 0).expect("Kite's blades");
        let (i, other) = (0..64)
            .find_map(|i| {
                let n = String::from_utf8(t.job_weapon(0, i)?.ccsname.clone()).ok()?;
                (!n.is_empty() && n != now).then_some((i, n))
            })
            .expect("another blade");
        k.equipment[4] = i as i16;
        k.store(a.save_mut(), 0);
        a.world_mut().change_equip(0, 0);
        let c = a.world().combat();
        let kite = c.cast.get(c.who(0).expect("Kite built")).expect("Kite drawn");
        let hung: Vec<&str> = kite.ch.body.attached.iter().filter_map(|x| x.file.ccs.object_name(x.model)).collect();
        for side in ["r", "l"] {
            assert!(hung.contains(&format!("MDL_{other}{side}").as_str()), "{other} not in his hands: {hung:?}");
        }
    }

    /// Issue #34. A lake (field type 4: story area 33) is entered from the
    /// town straight into its first dungeon, which is its field:
    /// `ccPlayer::ccPlayer` has Kite arrive there (act 13, the gate-in), and
    /// the triangle opens the field's PERSONAL (menu 1, Gate Out its last
    /// row), as the lakes' dungeon types (8, 9) choose it.
    #[test]
    fn a_lake_entered_from_town_is_its_field() {
        let iso = crate::check_image("infection");
        if !iso.exists() {
            return;
        }
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let mut state = crate::mode::world::new_game_state(&mut disc).unwrap();
        let wm = crate::mode::area::story_world_man(&mut disc, 33, false).unwrap();
        assert_eq!(wm.field_type, 4, "area 33 is a lake");
        let mut scene = piney_world::area::Scene::first_log_in(volume_of(&iso), &mut state.save);
        scene.change_scene(2, scene.town, 33, 0, 0, 0, &mut state.save);
        assert_eq!(scene.area_prev, 0, "from the town");
        // The town before stored the party as built (`ccStoreSpcCondition`
        // as it is left); the dungeon's set-up restores it.
        let mut carry = Carry { scene, world_man: wm, ..Carry::with_state(volume_of(&iso), state) };
        carry.gcmn.spcs.store_as_built(&carry.state.save);
        let mut a = AreaMode::enter(
            &iso,
            &archive,
            piney_world::World::enter(&mut Iso::open(&iso).unwrap(), archive.clone(), carry, Arrival::default())
                .map_err(|(e, _)| e)
                .unwrap(),
            None,
        )
        .unwrap();
        let mut pad = Pad::default();
        let kite_act = |a: &AreaMode| {
            let c = a.world().combat();
            c.kite.map(|k| c.scene.chars[k].spc_char.act_num)
        };
        let mut arrived = false;
        for _ in 0..600 {
            arrived |= kite_act(&a) == Some(piney_battle::party::kite::act::ARRIVE);
            if arrived && matches!(a.world().phase(), piney_world::Phase::Play(n) if n > 120) {
                break;
            }
            a.step(&pad);
        }
        assert!(arrived, "Kite did not arrive (act 13)");
        let mut opened = None;
        for f in 0..120u32 {
            let b = if f.is_multiple_of(30) { Buttons::TRIANGLE } else { Buttons::NONE };
            pad.read(&Raw { buttons: b, analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
            a.step(&pad);
            if a.ui().menu_type() != -1 {
                opened = Some(a.ui().menu_type());
                break;
            }
        }
        assert_eq!(opened, Some(1), "the lake's PERSONAL is the field's");
        let l = a.ui().ctrl.list();
        let rows: Vec<i16> = l.items.iter().take(l.y.max(0) as usize).copied().collect();
        assert_eq!(rows.last(), Some(&10), "Gate Out is its last row: {rows:?}");
    }

    /// A lake (field type 4, story area 33) has two dungeons, and
    /// `WORLD_MAN::Quit` keeps only the one the party is in on the way
    /// between them (`dungeon[dungeonPrev]` freed, INF main 0x0019cb3c):
    /// the lake's stairs down make the second, of its own type
    /// (`dungeonType[1]`, not a lake), and the way back up makes the lake
    /// anew, the party arriving at its stairs (`GO(2)`,
    /// `DungeonArea::come_back`) and its portals and gimmicks placed again
    /// (`entryFlag[1]` cleared by the stairs down).
    #[test]
    fn a_lake_is_made_anew_on_the_way_back() {
        let iso = crate::check_image("infection");
        if !iso.exists() {
            return;
        }
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let mut state = crate::mode::world::new_game_state(&mut disc).unwrap();
        let wm = crate::mode::area::story_world_man(&mut disc, 33, false).unwrap();
        assert_eq!(wm.field_type, 4, "area 33 is a lake");
        let mut scene = piney_world::area::Scene::first_log_in(volume_of(&iso), &mut state.save);
        scene.change_scene(1, scene.town, 33, -1, -1, -1, &mut state.save);
        scene.change_area(2, 0, &mut state.save);
        // Each visit plays a few frames, past the entry control's set-up:
        // the portals and gimmicks then in the lake (dungeon 0).
        let visit = |carry| {
            let mut a = AreaMode::enter(
                &iso,
                &archive,
                piney_world::World::enter(&mut Iso::open(&iso).unwrap(), archive.clone(), carry, Arrival::default())
                    .map_err(|(e, _)| e)
                    .unwrap(),
                None,
            )
            .unwrap();
            let pad = Pad::default();
            for _ in 0..400 {
                if matches!(a.world().phase(), piney_world::Phase::Play(n) if n > 2) {
                    break;
                }
                a.step(&pad);
            }
            let e = a.world().map_entries();
            let placed = (e.dungeon_circles.len(), e.gims.len());
            let (_, carry) = a.leave();
            let k = &carry.maps.dungeons;
            let lakes: Vec<Option<bool>> =
                k.iter().map(|d| d.as_ref().map(|d| piney_data::dungeon::is_lake(d.dtype))).collect();
            let back = k[0].as_ref().map(|d| (d.position, d.floors[0].start[1]));
            (carry, lakes, back, placed)
        };
        // The lake; then down its stairs into the second dungeon.
        let carry = Carry { scene, world_man: wm, ..Carry::with_state(volume_of(&iso), state) };
        let (mut carry, lakes, _, first) = visit(carry);
        assert_eq!(lakes, [Some(true), None, None]);
        assert!(first.0 + first.1 > 0, "nothing placed in the lake: {first:?}");
        assert_eq!(carry.world_man.entry_flag, [true, false, false], "EntryGimmick's flag for the lake");
        // The lake's stairs down clear its entryFlag (WORLD_MAN::Enter).
        carry.world_man.entry_flag[0] = false;
        carry.scene.change_scene(2, -2, -2, 1, 0, 0, &mut carry.state.save);
        let (mut carry, lakes, _, _) = visit(carry);
        assert_eq!(lakes, [None, Some(false), None], "the lake freed, the second dungeon made");
        // Back up to the lake's room left (lastRoom 0 here): the lake made
        // again, the second freed, its portals and gimmicks placed again.
        carry.scene.change_scene(2, -2, -2, 0, 0, 0, &mut carry.state.save);
        let (_, lakes, back, again) = visit(carry);
        assert_eq!(lakes, [Some(true), None, None]);
        let (pos, stairs) = back.unwrap();
        assert_eq!(pos, stairs, "at the lake's stairs down");
        assert_eq!(again, first, "the lake's portals and gimmicks again");
    }

    #[test]
    fn event_3_opens_in_the_field() {
        let Some((s, _)) = story_to_field(700) else { return };
        let Stage::Area(a) = &s.stage else { panic!("left the field: {}", Mode::title(&s)) };
        if a.in_town() {
            panic!("left the field: {}", Mode::title(&s))
        }
        let w = a.world();
        assert_eq!((w.scene().area, w.scene().field), (1, 14));
        assert_eq!(w.party(), [0, 2, -1]);
        let orca = w.char_pos(2, 2).expect("Orca in the field");
        let kite = w.kite().pos();
        // Placed at StartPos[1] (Kite's start + (200, 100)); Kite's own
        // place is where he arrived.
        let d = |i: usize| f32::from_bits(orca[i]) - f32::from_bits(kite[i]);
        assert!((d(0) - 200.0).abs() < 1.0 && (d(1) - 100.0).abs() < 1.0, "Orca at {:?}", orca.map(f32::from_bits));
        let st = &w.state().save;
        use piney_event::state::{DONE, ScriptSave as _};
        assert_ne!(st.flags(2) & DONE, 0, "event 2 done");
        let calls: Vec<&str> = a.calls().iter().map(|(_, c)| c.as_str()).collect();
        for msg in 2..=6 {
            let want = format!("message_open 3 {msg} ");
            assert!(calls.iter().any(|c| c.starts_with(&want)), "Orca's line {msg}: {calls:?}");
        }
    }

    /// `--mode story:4` played as a player plays it ([`STORY_4_LEGS`]): the
    /// tutorial's boxes (the trapped one disarmed by Orca's Fortune Wire,
    /// EntryAffect 12's untrapped twin), the dead end's box, floor 1's
    /// minimap, the Gott statue's three items; the save's items and counts
    /// (`itemBoxCount` 3 up, `itemIdolCount` 1 up); `mode 3` to the desktop;
    /// no host call left at its default.
    #[test]
    fn story_4_plays_through() {
        use piney_data::save::offset;
        let Some(mut s) = story_session(4) else { return };
        let _ = piney_event::host::take_unported();
        let count = |s: &Session, cat: i32, id: i32| -> Option<(i32, i16, i16)> {
            let Stage::Area(a) = &s.stage else { return None };
            if a.in_town() {
                return None;
            }
            let save = &a.world().state().save;
            Some((
                piney_battle::rules::item::get_item_num(save, 0, cat, id),
                save.i16(offset::ITEM_BOX_COUNT),
                save.i16(offset::ITEM_IDOL_COUNT),
            ))
        };
        let before = [count(&s, 10, 5).unwrap(), count(&s, 11, 0x38).unwrap(), count(&s, 0, 1).unwrap()];
        let mut after = before;
        let mut f = 0u64;
        let (mut seen, mut mode) = (0, 0usize);
        let mut rooms: Vec<(i32, i32)> = Vec::new();
        let mut calls: Vec<((i32, i32), String)> = Vec::new();
        // The first room's boxes: (row, param[2], position) as seen.
        let mut boxes: Vec<(i32, i32, [i32; 2])> = Vec::new();
        let mut hp_at_trap: Vec<i16> = Vec::new();
        let mut minimap_f1 = false;
        let mut idol_open = false;
        let legs = play_dungeon(&mut s, &mut f, &STORY_4_LEGS, 12000, |s, _| {
            let Stage::Area(a) = &s.stage else { return };
            if a.in_town() {
                return;
            }
            let w = a.world();
            let sc = w.scene();
            if sc.area != 2 {
                return;
            }
            let room = (sc.floor, sc.block);
            if rooms.last() != Some(&room) {
                rooms.push(room);
            }
            let here = &**a as *const AreaMode as usize;
            if here != mode || a.calls().len() < seen {
                (mode, seen) = (here, 0);
            }
            calls.extend(a.calls()[seen..].iter().map(|c| (room, c.1.clone())));
            seen = a.calls().len();
            let c = w.combat();
            let gims: Vec<(i32, i32, [i32; 2], i32)> = c
                .ctrl
                .list(piney_battle::enemy::entry::Kind::Gimmick)
                .into_iter()
                .filter_map(|g| {
                    let o = c.ctrl.entry_obj(g)?;
                    let p = c.scene.chars[g].pos.map(|v| f32::from_bits(v) as i32);
                    o.obj_flag.then_some((o.gim_id, o.ent.param[2], [p[0], p[1]], o.act_num))
                })
                .collect();
            if room == (0, 0) {
                for g in gims.iter().filter(|g| g.0 <= 1) {
                    if !boxes.iter().any(|b| (b.0, b.1, b.2) == (g.0, g.1, g.2)) {
                        boxes.push((g.0, g.1, g.2));
                    }
                }
                // From the Fortune Wire to the box opened.
                let wired = calls.iter().any(|c| c.1 == "remove_trap");
                let opened = calls.iter().any(|c| c.1.starts_with("open_menu 85"));
                if wired || opened {
                    hp_at_trap.push(c.kite.map_or(0, |k| c.scene.chars[k].hp));
                }
            }
            if room == (1, 4) {
                idol_open |= gims.iter().any(|g| (38..=44).contains(&g.0) && g.3 >= 1 && g.1 == 0);
            }
            if sc.floor == 1 && !a.map_state().last.is_empty() && f32::from_bits(a.map_state().alpha) > 0.0 {
                minimap_f1 = true;
            }
            if let Some(n) = count(s, 10, 5) {
                after = [n, count(s, 11, 0x38).unwrap(), count(s, 0, 1).unwrap()];
            }
        });
        assert_eq!(legs, STORY_4_LEGS.len(), "the legs walked: {rooms:?}");
        assert_eq!(
            rooms,
            [(0, 0), (0, 1), (0, 2), (0, 1), (0, 3), (0, 4), (1, 0), (1, 1), (1, 4), (1, 1)],
            "the rooms, in order"
        );
        let rooms_of = |want: &str| -> Vec<(i32, i32)> {
            let mut r: Vec<(i32, i32)> = calls.iter().filter(|c| c.1.starts_with(want)).map(|c| c.0).collect();
            r.dedup();
            r
        };
        for (want, room) in [
            ("message_open 4 0 ", (0, 0)),
            ("open_menu 84", (0, 0)),
            ("remove_trap", (0, 0)),
            ("open_menu 85", (0, 0)),
            ("stream 3", (0, 1)),
            ("message_open 4 21 ", (0, 2)),
            ("entry_mc 0 130 100 1", (0, 3)),
            ("gimmick OpenDoor", (0, 3)),
            ("gimmick CloseDoor", (0, 3)),
            ("message_open 4 7 ", (0, 3)),
            ("message_open 4 8 ", (1, 4)),
            ("message_open 4 12 ", (1, 4)),
            ("fade 1 128", (1, 1)),
        ] {
            assert_eq!(rooms_of(want), [room], "{want}: {calls:?}");
        }
        // The tutorial's boxes: the plain one and the trapped one (trap
        // 0), then the trapped one's untrapped twin in its place.
        let trapped = boxes.iter().find(|b| b.0 == 1).copied();
        assert!(boxes.iter().any(|b| b.0 == 0 && b.1 != 3), "the plain box: {boxes:?}");
        let Some(trapped) = trapped else { panic!("no trapped box: {boxes:?}") };
        assert_eq!(trapped.1, 0, "its trap: {boxes:?}");
        assert!(boxes.iter().any(|b| b.0 == 0 && b.1 == 3 && b.2 == trapped.2), "the disarmed twin: {boxes:?}");
        // Orca's Fortune Wire: the trap does not go off on Kite.
        assert!(!hp_at_trap.is_empty() && hp_at_trap.iter().all(|&h| h == hp_at_trap[0]), "Kite's HP: {hp_at_trap:?}");
        assert!(minimap_f1, "floor 1's minimap");
        assert!(idol_open, "the Gott statue opened");
        // The Resurrect, the dead end's item, the idol's own (0:1).
        assert_eq!(after[0].0, before[0].0 + 1, "the Resurrect: {before:?} -> {after:?}");
        assert_eq!(after[1].0, before[1].0 + 1, "the dead end's box: {before:?} -> {after:?}");
        assert!(after[2].0 > before[2].0, "the idol's item: {before:?} -> {after:?}");
        assert_eq!(after[0].1, before[0].1 + 3, "itemBoxCount");
        assert_eq!(after[0].2, before[0].2 + 1, "itemIdolCount");
        assert!(matches!(s.stage, Stage::Desktop(_)), "mode 3: {}", Mode::title(&s));
        assert_eq!(piney_event::host::take_unported(), Vec::<&str>::new(), "host defaults");
    }

    /// Event 4's end as the sound hears it: from block 8's `mode 3` in
    /// room (1, 1) through the desktop set-up's streams 4-6 (Skeith), every
    /// sound event printed with its frame (`--nocapture`), the streams let
    /// play.
    #[test]
    #[ignore]
    fn story_4_end_sound_log() {
        let Some(mut s) = story_session(4) else { return };
        WATCH_STREAMS.with(|w| w.set(true));
        let mut f = 0u64;
        let show = |f: u64, events: &[Event]| {
            for e in events {
                let d = format!("{e:?}");
                if !["StreamPcm", "SceneSound", "InBattle", "Se3d", "MovieAudio("].iter().any(|p| d.starts_with(p)) {
                    eprintln!("{f:5} {}", d.chars().take(160).collect::<String>());
                }
            }
        };
        let mut logging = false;
        play_dungeon_events(&mut s, &mut f, &STORY_4_LEGS, 20000, |s, _, events| {
            let Stage::Area(a) = &s.stage else { return };
            if a.in_town() {
                return;
            }
            logging |= a.world().scene().floor == 1 && a.calls().iter().any(|c| c.1.starts_with("fade 1 128"));
            if logging {
                show(0, events);
            }
        });
        eprintln!("-- left the area: {}", Mode::title(&s));
        let mut pad = Pad::default();
        for k in 1..=3000u64 {
            let streaming = match &s.stage {
                Stage::Desktop(d) => d.streaming(),
                _ => false,
            };
            let raw = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
            let raw = if streaming || k % 8 != 0 { raw } else { Raw { buttons: Buttons::CROSS, ..raw } };
            pad.read(&raw);
            s.step(&pad);
            let events = s.take_events();
            if k == 1 || k % 500 == 0 {
                eprintln!("-- {k}: {} streaming {streaming}", Mode::title(&s));
            }
            show(k, &events);
        }
    }

    /// `--mode story:4` to the end of block 4 in the first room (its boxes
    /// opened, Kite free), then a treasure box of `row` holding item 10:1
    /// with trap 0 put 250 east of Kite (`World::put_box`), and a
    /// Fortune Wire in the bag. The session, the frame count and the box.
    fn story_4_with_box(row: i32) -> Option<(Session, u64, usize)> {
        use piney_event::state::ScriptSave as _;
        let (mut s, f) = story_4_first_room()?;
        let Stage::Area(a) = &mut s.stage else { return None };
        if a.in_town() {
            return None;
        }
        let w = a.world_mut();
        let k = w.combat().kite?;
        let mut pos = w.combat().scene.chars[k].pos;
        pos[0] = (f32::from_bits(pos[0]) + 250.0).to_bits();
        let b = w.put_box(row, pos, 0, 0xa_0001, 0)?;
        if piney_battle::rules::item::get_item_num(&w.state().save, 0, 13, 0) == 0 {
            w.state_mut().save.add_item(0, 13, 0, 1);
        }
        Some((s, f, b))
    }

    /// `--mode story:4` to the end of block 4 in the first room: its boxes
    /// opened, Kite free for 30 frames. The session and the frame count.
    fn story_4_first_room() -> Option<(Session, u64)> {
        let mut s = story_session(4)?;
        let mut pad = Pad::default();
        let mut f = 0u64;
        let mut free = 0;
        while free < 30 {
            f += 1;
            assert!(f < 3000, "block 4 did not end: {}", Mode::title(&s));
            let raw = story_player(&s, f);
            pad.read(&raw);
            s.step(&pad);
            s.take_events();
            let Stage::Area(a) = &s.stage else { panic!("left the area") };
            if a.in_town() {
                panic!("left the area")
            }
            let done = a.calls().iter().any(|c| c.1.starts_with("open_menu 85"))
                && a.calls().last().is_some_and(|c| c.1 == "play_pass_done")
                && a.ui().menu_type() == -1;
            free = if done { free + 1 } else { 0 };
        }
        Some((s, f))
    }

    /// The dungeon's side of the events' `item_add` and `room` in story 4's
    /// first room (the ones S108 and S111 use with Sanjuro and Natsume):
    /// `item_add` for a member the area built (Orca) goes to him through
    /// `AddSpcItem`, one not built (Sanjuro) is declined; `room 0 B`
    /// builds room B, stands the leader 200 in front of its first way in
    /// (w 1.0) and changes the scene to it, as a door does.
    #[test]
    fn story_4_item_add_and_room() {
        use piney_battle::rules::item::get_item_num;
        use piney_event::host::Host;
        let Some((mut s, _)) = story_4_first_room() else { return };
        let Stage::Area(a) = &mut s.stage else { panic!("not in the area") };
        if a.in_town() {
            panic!("not in the area")
        }
        let save = a.world().state().save.clone();
        let job = save.i16(offset::SPC_PARAM + offset::SPC_PARAM_SIZE * 2 + 0xd8);
        let cat = (job + 1).rem_euclid(6);
        let (orca, sanjuro) = a.with_host(|h| (h.add_spc_item(2, cat, 3, 1), h.add_spc_item(4, cat, 3, 1)));
        assert!(orca && !sanjuro);
        let now = &a.world().state().save;
        assert_eq!(get_item_num(now, 2, i32::from(cat), 3), get_item_num(&save, 2, i32::from(cat), 3) + 1);
        let MapKind::Dungeon(d) = a.world().area().kind() else { panic!("not a dungeon") };
        // The last room of the floor (room 1 plays the story's stream 3 as
        // it is entered).
        let rooms = &d.floors[0].rooms;
        let block = (2..rooms.len()).rev().find(|&i| rooms[i].made).unwrap();
        a.with_host(|h| h.room(0, block as i16));
        let MapKind::Dungeon(d) = a.world().area().kind() else { panic!("not a dungeon") };
        assert_eq!((d.level, d.room_at, d.room_enter), (0, Some((0, block)), true));
        assert_eq!(d.position[3], piney_world::ee::ONE);
        let at = d.position;
        assert_eq!(a.world().scene().block, block as i32);
        assert_eq!(a.ui().ctrl.map_status, 3);
        // The next scene: the leader where RoomSelect put him.
        let mut pad = Pad::default();
        let mut left = false;
        for f in 0..600 {
            pad.read(&Raw::default());
            s.step(&pad);
            s.take_events();
            let Stage::Area(a) = &s.stage else { continue };
            if a.in_town() {
                continue;
            }
            let playing = matches!(a.world().phase(), piney_world::Phase::Play(_));
            left |= !playing;
            if left && playing {
                assert_eq!(a.world().scene().block, block as i32);
                let p = a.world().kite().pos();
                assert_eq!((p[0], p[1]), (at[0], at[1]), "frame {f}");
                return;
            }
        }
        panic!("room {block} never came up");
    }

    /// The following camera along the first room's walls: after block 4,
    /// Kite pushed north, east, south and west (`$PINEY_WALK` frames each,
    /// default 150) into the walls and along them; a shot into
    /// `$PINEY_SHOTS` every 15 frames, and every frame the line from his
    /// head to the camera tested against the walls (the camera's own
    /// `ccHitCheckLM` mask) and the camera's height over the floor:
    /// `cargo test --release -p piney-game story_4_wall_shots -- --ignored
    /// --nocapture`.
    #[test]
    #[ignore]
    fn story_4_wall_shots() {
        let Ok(dir) = std::env::var("PINEY_SHOTS") else { return };
        let walk: u64 = std::env::var("PINEY_WALK").ok().and_then(|v| v.parse().ok()).unwrap_or(150);
        let Some((mut s, _)) = story_4_first_room() else { return };
        let iso = crate::check_image("infection");
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let mut gs = piney_gs::Gs::headless(piney_gs::Assets::new(archive)).unwrap();
        let mut pad = Pad::default();
        let mut behind = 0;
        let q = std::f32::consts::FRAC_PI_2;
        for (k, h) in [0.0f32, q, 2.0 * q, -q].into_iter().enumerate() {
            for n in 0..walk {
                let raw = {
                    let Stage::Area(a) = &s.stage else { panic!("left the area") };
                    if a.in_town() {
                        panic!("left the area")
                    }
                    let cam_z = f32::from_bits(a.world().camera().list.rot()[2]);
                    stick_toward(cam_z, h)
                };
                pad.read(&raw);
                let frame = s.step(&pad);
                s.take_events();
                gs.set_overlay(Mode::archive(&s));
                gs.render(&frame);
                let Stage::Area(a) = &s.stage else { panic!("left the area") };
                if a.in_town() {
                    panic!("left the area")
                }
                let w = a.world();
                let MapKind::Dungeon(d) = w.area().kind() else { panic!("not in the dungeon") };
                let c = w.combat();
                let kp = c.scene.chars[c.kite.unwrap()].pos;
                let cam = w.camera().list.active().pos;
                let mut head = kp;
                head[2] = (f32::from_bits(kp[2]) + 140.0).to_bits();
                let mut hits = d.core.hits.clone();
                let cut = hits.line(head, cam, piney_world::hit::CAMERA_MASK, 0).is_some();
                behind += usize::from(cut);
                if n % 15 == 0 || cut {
                    let (kf, cf) = (kp.map(f32::from_bits), cam.map(f32::from_bits));
                    let info = format!(
                        "kite ({:.0},{:.0},{:.0}) cam ({:.0},{:.0},{:.0}) wall between {cut}",
                        kf[0], kf[1], kf[2], cf[0], cf[1], cf[2]
                    );
                    if n % 15 == 0 {
                        let (tw, th) = gs.target_size();
                        let path = format!("{dir}/wall{k}_{n:03}.png");
                        std::fs::write(&path, piney_data::png::encode(tw, th, &gs.read_back())).unwrap();
                        println!("{path}: {info}");
                    } else {
                        println!("frame {k}/{n}: {info}");
                    }
                }
            }
        }
        println!("frames with a wall between Kite's head and the camera: {behind}");
    }

    /// What a player's pad does at a treasure box `b` in the first room:
    /// walks up until it is the target; with `wire`, PERSONAL, Items, the
    /// Fortune Wire and the box in the target menu, the item's window
    /// closed; then the action button on the box; each menu it opens (32,
    /// 33, 29) taken with the OK button.
    fn at_box(s: &Session, f: u64, b: usize, wire: bool) -> Raw {
        let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        let Stage::Area(a) = &s.stage else { return still };
        if a.in_town() {
            return still;
        }
        let (ui, w) = (a.ui(), a.world());
        let c = &ui.ctrl;
        let press = |b: Buttons| if f.is_multiple_of(8) { Raw { buttons: b, ..still } } else { still };
        let go_to = |row: usize| match c.list().select.max(0) as usize {
            s if s == row => Buttons::CROSS,
            s if s < row => Buttons::DOWN,
            _ => Buttons::UP,
        };
        if c.item.is_some() {
            return press(Buttons::CROSS);
        }
        match ui.menu_type() {
            -1 => {}
            2 => return press(go_to(c.list().items.iter().position(|&m| m == 5).unwrap_or(0))),
            5 => {
                let list = piney_fieldui::items::item_list(&ui.texts().items, w.state(), 0, i32::from(c.list().page));
                let row = list.iter().position(|it| it.cat == 13 && it.id == 0);
                return press(row.map_or(Buttons::RIGHT, go_to));
            }
            _ => return press(Buttons::CROSS),
        }
        let cm = w.combat();
        let Some(k) = cm.kite else { return still };
        let p = cm.scene.chars[k].pos.map(f32::from_bits);
        let q = cm.scene.chars[b].pos.map(f32::from_bits);
        if w.command_target() != Some(b) {
            let cam_z = f32::from_bits(w.camera().list.rot()[2]);
            return stick_toward(cam_z, (q[0] - p[0]).atan2(-(q[1] - p[1])));
        }
        press(if wire { Buttons::TRIANGLE } else { Buttons::CROSS })
    }

    /// The Fortune Wire used on a booby-trapped box as a player uses it:
    /// PERSONAL, Items, the wire, the box in the target menu
    /// (`ccUseItemRequest`, item 13:0: sound 228, `effRemoveTrap`, "Disarmed
    /// trap." until the button, `EntryAffect(box, 12)`); the box gives way
    /// to its untrapped twin (`param[2]` 3) where it stood, and Kite, who
    /// then opens that with the action button (menu 32), is not hurt: the
    /// wire used up, the box's item in the bag, `itemBoxCount` one up.
    #[test]
    fn the_fortune_wire_disarms_a_trapped_box() {
        use piney_data::save::offset;
        let Some((mut s, mut f, b)) = story_4_with_box(1) else { return };
        let (wires, got, boxes, hp) = {
            let Stage::Area(a) = &s.stage else { panic!() };
            if a.in_town() {
                panic!()
            }
            let w = a.world();
            let save = &w.state().save;
            let k = w.combat().kite.unwrap();
            (
                piney_battle::rules::item::get_item_num(save, 0, 13, 0),
                piney_battle::rules::item::get_item_num(save, 0, 10, 1),
                save.i16(offset::ITEM_BOX_COUNT),
                w.combat().scene.chars[k].hp,
            )
        };
        let spot = {
            let Stage::Area(a) = &s.stage else { panic!() };
            if a.in_town() {
                panic!()
            }
            a.world().combat().scene.chars[b].pos
        };
        let mut pad = Pad::default();
        let (mut twin, mut hps, mut opened) = (None, Vec::new(), false);
        for _ in 0..3000 {
            f += 1;
            let target = twin.unwrap_or(b);
            let raw = at_box(&s, f, target, twin.is_none());
            pad.read(&raw);
            s.step(&pad);
            s.take_events();
            let Stage::Area(a) = &s.stage else { panic!("left the area") };
            if a.in_town() {
                panic!("left the area")
            }
            let c = a.world().combat();
            hps.push(c.scene.chars[c.kite.unwrap()].hp);
            if twin.is_none() {
                twin = c.ctrl.list(piney_battle::enemy::entry::Kind::Gimmick).into_iter().find(|&g| {
                    c.ctrl.entry_obj(g).is_some_and(|o| o.gim_id == 0 && o.ent.param[2] == 3)
                        && c.scene.chars[g].pos == spot
                });
            }
            let save = &a.world().state().save;
            if piney_battle::rules::item::get_item_num(save, 0, 10, 1) > got && a.ui().menu_type() == -1 {
                opened = true;
                break;
            }
        }
        let Stage::Area(a) = &s.stage else { panic!() };
        if a.in_town() {
            panic!()
        }
        let calls: Vec<&str> = a.calls().iter().map(|c| c.1.as_str()).collect();
        assert!(calls.contains(&"use_item 0xd0000"), "the wire used: {calls:?}");
        assert!(!calls.iter().any(|c| c.starts_with("item step not carried out")), "{calls:?}");
        assert!(twin.is_some(), "the untrapped twin in the box's place");
        assert!(opened, "the twin opened, its item got");
        assert!(hps.iter().all(|&h| h == hp), "Kite's HP: {hp} then {hps:?}");
        let save = &a.world().state().save;
        assert_eq!(piney_battle::rules::item::get_item_num(save, 0, 13, 0), wires - 1, "the wire used up");
        assert_eq!(save.i16(offset::ITEM_BOX_COUNT), boxes + 1, "itemBoxCount");
    }

    /// A booby-trapped box opened as it is (the action button: menu 33):
    /// trap 0 goes off on Kite (`invokeTrap`: skill 1's damage), "Set off
    /// trap!" with the explosion's line until the button, then the box's
    /// item into the bag.
    #[test]
    fn a_trapped_box_opened_as_it_is_goes_off() {
        use piney_data::save::offset;
        let Some((mut s, mut f, b)) = story_4_with_box(1) else { return };
        let (got, boxes, hp) = {
            let Stage::Area(a) = &s.stage else { panic!() };
            if a.in_town() {
                panic!()
            }
            let w = a.world();
            let save = &w.state().save;
            let k = w.combat().kite.unwrap();
            (
                piney_battle::rules::item::get_item_num(save, 0, 10, 1),
                save.i16(offset::ITEM_BOX_COUNT),
                w.combat().scene.chars[k].hp,
            )
        };
        let mut pad = Pad::default();
        let (mut menus, mut low, mut opened) = (Vec::new(), hp, false);
        for _ in 0..3000 {
            f += 1;
            let raw = at_box(&s, f, b, false);
            pad.read(&raw);
            s.step(&pad);
            s.take_events();
            let Stage::Area(a) = &s.stage else { panic!("left the area") };
            if a.in_town() {
                panic!("left the area")
            }
            let c = a.world().combat();
            let k = c.kite.unwrap();
            // The trap's number over Kite, once (#44: it came up twice).
            let lost = i32::from(low.min(hp)) - i32::from(c.scene.chars[k].hp);
            if lost > 0 && low == hp {
                let new = a.world().fx().census().new_fly_fonts;
                let over: Vec<_> = new.iter().filter(|f| f.0 as usize == k).map(|f| f.1.clone()).collect();
                let digits: Vec<u8> = lost.to_string().bytes().map(|c| c - b'0' + 0x21).collect();
                assert_eq!(over, [digits], "the trap's number over Kite");
            }
            low = low.min(c.scene.chars[k].hp);
            // 88: a menu changing to the next.
            let m = a.ui().menu_type();
            if m != -1 && m != 88 && menus.last() != Some(&m) {
                menus.push(m);
            }
            if piney_battle::rules::item::get_item_num(&a.world().state().save, 0, 10, 1) > got && m == -1 {
                opened = true;
                break;
            }
        }
        assert!(opened, "the box's item got: menus {menus:?}");
        assert_eq!(menus, [33, 29], "the trapped box's menu, then the item's");
        assert!(low < hp, "the trap went off on Kite: {hp} -> {low}");
        let Stage::Area(a) = &s.stage else { panic!() };
        if a.in_town() {
            panic!()
        }
        assert_eq!(a.world().state().save.i16(offset::ITEM_BOX_COUNT), boxes + 1, "itemBoxCount");
    }

    /// What came of the action button pressed at trapped box `b` until its
    /// item was got: the menus opened, Kite's lowest HP against his first,
    /// the Fortune Wires before and after, whether the wire was used.
    struct Opened {
        menus: Vec<i32>,
        hurt: bool,
        wires: (i32, i32),
        used: bool,
    }

    /// Fortune Wire at hand (piney-rules' `fortune_wire`) on, with or
    /// without a wire in the bag, and the action button alone at a trapped
    /// box (row 1, trap 0), pressed until its item comes.
    fn open_with_rule(wire: bool) -> Option<Opened> {
        use crate::mode::Mode as _;
        use piney_event::state::ScriptSave as _;
        let (mut s, mut f, b) = story_4_with_box(1)?;
        let mut c = piney_rules::Config::default();
        c.apply_line("rule fortune_wire on").unwrap();
        s.set_rules(&c);
        let (wires, got, hp) = {
            let Stage::Area(a) = &mut s.stage else { panic!() };
            let w = a.world_mut();
            if !wire {
                let n = piney_battle::rules::item::get_item_num(&w.state().save, 0, 13, 0);
                w.state_mut().save.del_item(0, 13, 0, n as i16);
            }
            let save = &w.state().save;
            let k = w.combat().kite.unwrap();
            (
                piney_battle::rules::item::get_item_num(save, 0, 13, 0),
                piney_battle::rules::item::get_item_num(save, 0, 10, 1),
                w.combat().scene.chars[k].hp,
            )
        };
        let spot = {
            let Stage::Area(a) = &s.stage else { panic!() };
            a.world().combat().scene.chars[b].pos
        };
        let mut pad = Pad::default();
        let (mut menus, mut low, mut twin) = (Vec::new(), hp, None);
        for _ in 0..4000 {
            f += 1;
            let raw = at_box(&s, f, twin.unwrap_or(b), false);
            pad.read(&raw);
            s.step(&pad);
            s.take_events();
            let Stage::Area(a) = &s.stage else { panic!("left the area") };
            if a.in_town() {
                panic!("left the area")
            }
            let c = a.world().combat();
            low = low.min(c.scene.chars[c.kite.unwrap()].hp);
            if twin.is_none() {
                twin = c.ctrl.list(piney_battle::enemy::entry::Kind::Gimmick).into_iter().find(|&g| {
                    c.ctrl.entry_obj(g).is_some_and(|o| o.gim_id == 0 && o.ent.param[2] == 3)
                        && c.scene.chars[g].pos == spot
                });
            }
            let m = a.ui().menu_type();
            if m != -1 && m != 88 && menus.last() != Some(&m) {
                menus.push(m);
            }
            if piney_battle::rules::item::get_item_num(&a.world().state().save, 0, 10, 1) > got && m == -1 {
                let calls: Vec<&str> = a.calls().iter().map(|c| c.1.as_str()).collect();
                let left = piney_battle::rules::item::get_item_num(&a.world().state().save, 0, 13, 0);
                return Some(Opened {
                    menus,
                    hurt: low < hp,
                    wires: (wires, left),
                    used: calls.contains(&"use_item 0xd0000"),
                });
            }
        }
        panic!("the box's item never came: menus {menus:?}")
    }

    /// The rule on and a wire in the bag: the action button on the trapped
    /// box opens 33, whose handler gives way to the wire's use (its
    /// window, one gone), so its trap never touches Kite; the untrapped
    /// twin opens with the next press (32, the danger list), then 29.
    #[test]
    fn the_rule_uses_a_fortune_wire_on_a_trapped_box() {
        let Some(o) = open_with_rule(true) else { return };
        assert!(o.used, "the wire used");
        assert!(!o.hurt, "the trap never went off");
        assert_eq!(o.wires.1, o.wires.0 - 1, "one wire gone");
        assert_eq!(o.menus, [33, 32, 29]);
    }

    /// The rule on and no wire: the box opens as the game opens it (33,
    /// then 29) and its trap goes off.
    #[test]
    fn the_rule_without_a_wire_opens_the_box_as_it_is() {
        let Some(o) = open_with_rule(false) else { return };
        assert!(!o.used, "no wire to use");
        assert_eq!(o.menus, [33, 29]);
        assert!(o.hurt, "the trap went off");
    }

    /// `--mode story:4` played by [`play_dungeon`]'s legs: prints every
    /// event call with its room, then the host defaults that ran:
    /// `cargo test --release -p piney-game story_4_log -- --ignored
    /// --nocapture`.
    #[test]
    #[ignore]
    fn story_4_log() {
        let Some(mut s) = story_session(4) else { return };
        let _ = piney_event::host::take_unported();
        let mut f = 0u64;
        let (mut seen, mut mode) = (0, 0usize);
        let (mut printed, mut count) = ((-1, -1), 0usize);
        let legs = play_dungeon(&mut s, &mut f, &STORY_4_LEGS, 9000, |s, _| {
            let Stage::Area(a) = &s.stage else { return };
            if a.in_town() {
                return;
            }
            let sc = a.world().scene();
            let here = &**a as *const AreaMode as usize;
            if here != mode || a.calls().len() < seen {
                (mode, seen) = (here, 0);
            }
            let c = a.world().combat();
            let n = c.ctrl.list(piney_battle::enemy::entry::Kind::Gimmick).len()
                + c.ctrl.list(piney_battle::enemy::entry::Kind::Circle).len();
            if c.started && (printed != (sc.floor, sc.block) || n != count) {
                (printed, count) = ((sc.floor, sc.block), n);
                for k in [piney_battle::enemy::entry::Kind::Circle, piney_battle::enemy::entry::Kind::Gimmick] {
                    for i in c.ctrl.list(k) {
                        let o = c.ctrl.entry_obj(i).unwrap();
                        let p = c.scene.chars[i].pos.map(f32::from_bits);
                        println!(
                            "      ({},{}) ctrl ({},{}) {:?} {i} gim {} at ({},{}) f{} b{} on {} act {} item {:x} trap {} listed {}",
                            sc.floor,
                            sc.block,
                            c.ctrl.floor,
                            c.ctrl.block,
                            k,
                            o.gim_id,
                            p[0],
                            p[1],
                            o.ent.floor,
                            o.ent.block,
                            o.obj_flag,
                            o.act_num,
                            o.ent.param[1],
                            o.ent.param[2],
                            c.scene.listed(i)
                        );
                    }
                }
            }
            for (fr, c) in &a.calls()[seen..] {
                println!("{fr:5} ({},{}) {c}", sc.floor, sc.block);
            }
            seen = a.calls().len();
        });
        println!("legs {legs} of {}; {}", STORY_4_LEGS.len(), Mode::title(&s));
        println!("unported: {:?}", piney_event::host::take_unported());
    }

    /// `--mode story:4` played by [`play_dungeon`], with shots into
    /// `$PINEY_SHOTS`: one at each mark of `$PINEY_MARKS` (`CALL,DELAY,NAME`
    /// by `;`; or `box`, `rays`, `idol`), and every other frame around each
    /// room change of `$PINEY_RUNS` (numbers from 0). `cargo test --release
    /// -p piney-game story_4_shots -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn story_4_shots() {
        let Ok(dir) = std::env::var("PINEY_SHOTS") else { return };
        let Some(mut s) = story_session(4) else { return };
        let iso = crate::check_image("infection");
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let mut gs = piney_gs::Gs::headless(piney_gs::Assets::new(archive)).unwrap();
        let marks: Vec<(String, u64, String)> = std::env::var("PINEY_MARKS")
            .unwrap_or_else(|_| {
                "box,20,boxes;open_menu 84,30,box_open;open_menu 84,45,box_rays;remove_trap,4,trap_wire;\
                 remove_trap,21,trap_disarmed;open_menu 85,30,box2_open;idol,10,statue_idol;\
                 message_open 4 9,30,statue"
                    .into()
            })
            .split(';')
            .filter_map(|m| {
                let mut it = m.split(',');
                Some((it.next()?.trim().to_string(), it.next()?.trim().parse().ok()?, it.next()?.trim().to_string()))
            })
            .collect();
        let runs: Vec<usize> = std::env::var("PINEY_RUNS")
            .unwrap_or_else(|_| "0,3,5".into())
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        let mut due: Vec<Option<u64>> = vec![None; marks.len()];
        let mut done = vec![false; marks.len()];
        let mut n = 0u64;
        let mut room = (0, 0);
        let mut changes = 0usize;
        type Shot = (u64, (u32, u32), Vec<u8>, String);
        let mut ring: std::collections::VecDeque<Shot> = Default::default();
        let mut run_left = 0u32;
        let mut run_name = String::new();
        let mut f = 0u64;
        // `$PINEY_LEGS`: d<N> a door, s the stairs, p the portal, o a box
        // or idol opened.
        let legs: Vec<Leg> = std::env::var("PINEY_LEGS").map_or(STORY_4_LEGS.to_vec(), |v| {
            v.split(',')
                .filter_map(|l| match l.trim() {
                    "s" => Some(Leg::Stairs),
                    "p" => Some(Leg::Portal),
                    "o" => Some(Leg::Open),
                    d => d.strip_prefix('d').and_then(|n| n.parse().ok()).map(Leg::Door),
                })
                .collect()
        });
        play_dungeon(&mut s, &mut f, &legs, 9000, |s, frame| {
            n += 1;
            gs.set_overlay(Mode::archive(s));
            gs.render(frame);
            let Stage::Area(a) = &s.stage else { return };
            if a.in_town() {
                return;
            }
            let w = a.world();
            let sc = w.scene();
            let c = w.combat();
            let kite = c.kite.map_or([0.0; 4], |k| c.scene.chars[k].pos.map(f32::from_bits));
            let cam = w.camera().list.active().pos.map(f32::from_bits);
            let info = format!(
                "room ({},{}) kite ({:.0},{:.0},{:.0}) dirc {:.3} player {:.3} cam ({:.0},{:.0},{:.0}) rot {:.3} {:?} {:?}",
                sc.floor,
                sc.block,
                kite[0],
                kite[1],
                kite[2],
                f32::from_bits(c.kite_ref().map_or(0, |k| k.spc.dirc[2])),
                f32::from_bits(w.kite().dirc()[2]),
                cam[0],
                cam[1],
                cam[2],
                f32::from_bits(w.camera().list.rot()[2]),
                w.phase(),
                Mode::title(s)
            );
            let here = (sc.floor, sc.block);
            let save = |name: &str, gs: &piney_gs::Gs, info: &str| {
                let (w, h) = gs.target_size();
                let path = format!("{dir}/{name}.png");
                std::fs::write(&path, piney_data::png::encode(w, h, &gs.read_back())).unwrap();
                println!("{path}: {info}");
            };
            if sc.area == 2 && here != room {
                if runs.contains(&changes) {
                    run_name = format!("run{changes}_{}{}_{}{}", room.0, room.1, here.0, here.1);
                    for (k, sz, px, inf) in ring.drain(..) {
                        let path = format!("{dir}/{run_name}_m{:02}.png", n - k);
                        std::fs::write(&path, piney_data::png::encode(sz.0, sz.1, &px)).unwrap();
                        println!("{path}: {inf}");
                    }
                    run_left = 30;
                }
                changes += 1;
                room = here;
            }
            if run_left > 0 {
                if run_left.is_multiple_of(2) {
                    save(&format!("{run_name}_p{:02}", 30 - run_left), &gs, &info);
                }
                run_left -= 1;
            } else if n.is_multiple_of(2) && runs.contains(&changes) {
                ring.push_back((n, gs.target_size(), gs.read_back(), info.clone()));
                if ring.len() > 3 {
                    ring.pop_front();
                }
            }
            let gims: Vec<(i32, bool, i32, Option<bool>)> = c
                .ctrl
                .list(piney_battle::enemy::entry::Kind::Gimmick)
                .into_iter()
                .filter_map(|i| {
                    c.ctrl.entry_obj(i).map(|o| (o.gim_id, o.obj_flag, o.act_num, c.cast.get(i).map(|a| a.drawn)))
                })
                .collect();
            for (k, (call, after, name)) in marks.iter().enumerate() {
                if done[k] {
                    continue;
                }
                let fired = match call.as_str() {
                    "box" => gims.iter().filter(|g| g.1 && g.0 <= 1).count() == 2,
                    "rays" => !c.rays.is_empty(),
                    "idol" => gims.iter().any(|g| g.1 && g.0 >= 38),
                    c if c.starts_with("room ") => c == format!("room {} {}", here.0, here.1),
                    c if c.starts_with("change ") => c == format!("change {changes}"),
                    // CALL#N: the call's Nth time in the area.
                    c if c.contains('#') => {
                        let (call, k) = c.split_once('#').unwrap();
                        let k: usize = k.parse().unwrap_or(1);
                        a.calls().iter().filter(|(_, x)| x.starts_with(call)).count() >= k
                    }
                    c => a.calls().iter().any(|(_, x)| x.starts_with(c)),
                };
                if due[k].is_none() && fired {
                    due[k] = Some(n + after);
                }
                if due[k] == Some(n) {
                    save(name, &gs, &format!("{info} gimmicks {gims:?} rays {}", c.rays.len()));
                    done[k] = true;
                }
            }
        });
    }

    /// Event 25 in story area 23's dungeon: the Aura shrine.
    mod shrine;

    /// Issue #12: the boxes' bodies in story area 18's dungeon.
    mod boxes;

    /// The dungeon rooms' dressing in Δ and Θ random dungeons.
    mod dressing;

    /// A generated field's gimmicks (`WORLD_MAN::EntryGimmick`).
    mod field_gims;

    /// The chat balloons: Mac Anu's walking players.
    mod chat;

    /// A survey of the main events' starts (ignored; a diagnostic).
    mod survey;

    /// Quarantine's town 5 in event 301.
    mod town06;

    /// A story boss's fight from its arena (Macha's, Tarvos's).
    mod arena;

    /// Quarantine's Macha (event 307).
    mod macha;

    /// Quarantine's Tarvos (event 310).
    mod tarvos;

    /// Quarantine's Corbenik, its three forms (event 313).
    mod corbenik;

    /// Quarantine's ending (event 314).
    mod ending;

    /// A survey of the side events where they play (ignored; a diagnostic).
    mod side_events;

    /// The play time the main loop counts.
    mod play_time;

    /// Back in a town from a field: faces, kit and trade lists.
    mod town_return;

    /// Issues #16 and #67: members who leave by an event's `pc_act 5`.
    mod party_leave;

    /// Issue #66: a PC's fight in an event's show, its hit marks on it.
    mod show_fight;

    /// Issues #14 and #15: a member felled and revived, the markers.
    mod revive;

    /// Issue #41: an enemy revives a dying ally.
    mod enemy_revive;

    /// A foe's condition effect ended where the game clears it.
    mod cond_fx;

    /// A spell or art holds its targets where they stand.
    mod spell_hold;

    /// Every skill's effects drawn (a survey).
    mod skill_fx;

    /// What becomes of every party character's skill words.
    mod skill_words;

    /// Issue #48: the tornados' hits, the system's and the element's.
    mod wood_tornado;

    /// A dungeon portal's group: ccInitRand's draws.
    mod portal_draws;

    // Playthroughs: the story's scripts (run by piney-event's VM, as every
    // event is) played from a start point with a scripted pad, checked.

    /// Event 11 in Mac Anu as a player plays it.
    mod event11;

    /// The gate hack in Mac Anu as a player plays it.
    mod gate_hack;

    /// Dun Loireag through the Chaos Gate and the story.
    mod dun_loireag;

    /// Any Root Town's shots from its start (ignored; a diagnostic).
    mod town_shots;

    /// Event 22 in Mac Anu: Piros's colour.
    mod event22;

    /// Skeith in its arena.
    mod skeith;

    /// Issue #40: the bracelet shines in Chosen Hopeless Nothingness.
    mod bracelet;

    /// Fidchell in its arena: its spells' pictures, voice and names.
    mod fidchell;

    /// The ending's save menus after the staff roll.
    mod ending_save;

    /// Issue #55: CONVERT, the previous part's clear data into the next.
    mod convert;

    /// The riding Grunty: the flute, the ride, the dismount.
    mod ride;

    /// Items used in a field: a Fairy's Orb's portals, a Speed Charm on Kite.
    mod fairy_orb;

    /// Mutation's area 43's story map (`EVENTAREA03`).
    mod area43;
    /// The enemies' weapon trails: a goblin's swing.
    mod weapon;

    /// A Data Bug in a field: its two models, its HP held at half.
    mod data_bug;

    /// Issue #51: out of a dungeon by the Sprite Ocarina or the stairs.
    mod ocarina;

    /// Issue #49: a foe's immunity in its target window.
    mod tolerance;

    /// Golden shots of the story maps and the fields by type.
    mod map_shots;

    /// Golden shots of the fields and dungeons on every volume.
    mod field_shots;

    /// Issue #50: Ryu Book III's "Online" for the people in town.
    mod ryu_book_online;

    /// Issue #61: each Ryu Book's cover on every volume.
    mod ryu_book_covers;

    /// Issue #57: Mutation's Chosen Hopeless Nothingness has no portals.
    mod hopeless_nothingness;

    /// Issue #58: a member's thanks for a gift on every volume.
    mod gift_thanks;

    /// Issue #60: Mutation's Shop Keeper at marker 6 in Dun Loireag.
    mod shop_keeper;

    /// Issue #56: Mutation's breeders offer the Flag Race.
    mod flag_race;

    /// The NPC list in `ccEntryEventMng`'s order and a dungeon's event PC's
    /// steps (`rtpcCheckNote`).
    mod npc_list;

    /// Issue #62: every town's Grunty ranch plays the breeder's tune.
    mod ranch_music;

    /// Kite walked through a town round its walls and people.
    mod town_walk;

    /// From Mutation on, the Event NPC's Item List (menus 90 and 91).
    mod item_list;
    mod kept_dummies;

    /// Issue #65: Kite left standing in Carmina Gadelica.
    mod idle_town;

    /// Issue #63: every walking PC's Talk, every box a line of its own.
    mod pc_talk;

    /// Issue #69: a boss's magic and protect show their pictures.
    mod boss_fx;

    /// Issue #68: Kite's line over him at the town's party call.
    mod party_call;

    /// Issue #70: Mutation's shutdown empties Carmina Gadelica.
    mod shutdown;

    /// Kite's colours in a new game's town on every volume.
    mod kite_colours;

    /// Kyvia's meteors, beams, auras and thunderbolts drawn.
    mod kyvia_fx;

    /// Magus's markers, bursts, needles and laser drawn.
    mod magus_fx;

    /// Issues #71 and #72: event 108 from area 47's dungeon to Kyvia's disc.
    mod kyvia_stage;

    /// The boss effect manager's blur in each fight.
    mod blur;

    /// Kyvia's third fight, event 308 played to its end.
    mod kyvia_third;

    /// Kyvia's fourth fight, event 312 played to its end.
    mod kyvia_fourth;

    /// Issue #73: Outbreak's last fight and its ending, the player's log.
    mod outbreak_end;

    /// Issue #74: Bitter Fantasy Mirror World, fields 66 and 67.
    mod mirror_world;

    /// Players' pad logs replayed (issues #78-#80), a diagnostic.
    mod player_logs;

    /// A pad log replayed with the game's events listened to and without:
    /// the same run.
    mod listening;

    /// Issue #76: the cures' sound.
    mod cure_sound;

    /// The quit prompt holding the game's picture and sound.
    mod quit_sound;

    /// Issue #77: Mac Anu's frame times, a diagnostic.
    mod mac_anu_frames;

    /// The no-cheese dungeon mode: a dungeon left as it was played.
    mod no_cheese;
    mod rules;

    /// A story start's session (`--mode story:N`), its event task recording
    /// the blocks it plays. None without the disc.
    fn story_session(n: i32) -> Option<Session> {
        let iso = crate::check_image("infection");
        if !iso.exists() {
            eprintln!("infection.iso not present; skipped");
            return None;
        }
        story_session_with(n, |_| {})
    }

    /// [`story_session`], `prepare` making changes to the start first.
    fn story_session_with(n: i32, prepare: impl FnOnce(&mut crate::mode::start::Start)) -> Option<Session> {
        story_session_on("infection", n, prepare)
    }

    /// A run's shots: every frame rendered, as the game draws every frame
    /// (a boss's blur feeds back the frame before, its HUD with it: a
    /// frame rendered alone took the last shot's picture), the ones asked
    /// for written as PNGs.
    pub(super) struct Shots {
        gs: Option<piney_gs::Gs>,
    }

    impl Shots {
        pub(super) fn new(dir: &str) -> Shots {
            std::fs::create_dir_all(dir).unwrap();
            Shots { gs: None }
        }

        /// The frame rendered; at `path`, written.
        pub(super) fn frame(&mut self, s: &Session, frame: &Frame, path: Option<String>) {
            let g = self
                .gs
                .get_or_insert_with(|| piney_gs::Gs::headless(piney_gs::Assets::new(s.archive.clone())).unwrap());
            g.set_overlay(Mode::archive(s));
            g.render(frame);
            if let Some(path) = path {
                let (w, h) = g.target_size();
                std::fs::write(&path, piney_data::png::encode(w, h, &g.read_back())).unwrap();
            }
        }
    }

    /// [`story_session_with`] on the disc `disc` (`work/DISC/DISC.iso`).
    fn story_session_on(disc: &str, n: i32, prepare: impl FnOnce(&mut crate::mode::start::Start)) -> Option<Session> {
        let iso = crate::check_image(disc);
        if !iso.exists() {
            return None;
        }
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let mut start = crate::mode::start::build(&iso, n).unwrap();
        start.vm.trace = Some(Vec::new());
        prepare(&mut start);
        Some(Session::resume(iso, archive, None, start.state, start.vm, start.at).unwrap())
    }

    /// The event task, out of the mode it was in (which is left).
    fn take_vm(s: &mut Session) -> Option<Vm> {
        match std::mem::replace(&mut s.stage, Stage::Gone) {
            Stage::Desktop(d) => d.leave().1,
            Stage::TopPage(t) => t.leave().1,
            Stage::Area(w) if w.in_town() => w.leave().0,
            Stage::Area(a) if !a.in_town() => a.leave().0,
            _ => None,
        }
    }

    /// The blocks the task played, (event, block) in order.
    fn blocks(vm: &Vm) -> Vec<(i32, i32)> {
        use piney_event::vm::Trace;
        vm.trace
            .iter()
            .flatten()
            .filter_map(|t| match *t {
                Trace::Block { event, block, .. } => Some((event, block)),
                Trace::Pass { .. } => None,
            })
            .collect()
    }

    /// story:3 against event 2 played (from a new game's Log in, the town's
    /// tutorials walked, to its `scene`), as each arrives in area 14's
    /// field: the scene, `WORLD_MAN`'s area and the party managers; then,
    /// 60 frames on (the set-up's passes made, event 3 open), the flags of
    /// events 0-4 and the gate, word and member bits.
    #[test]
    fn story_3_is_where_event_2_leaves_the_game() {
        use piney_data::save::offset;
        use piney_event::state::ScriptSave as _;
        let Some((mut played, _)) = story_to_field(0) else { return };
        let Some(mut start) = story_session(3) else { return };
        {
            let (Stage::Area(p), Stage::Area(s)) = (&played.stage, &start.stage) else { panic!("not in the field") };
            let (pw, sw) = (p.world(), s.world());
            // The clocks differ: one path played the town, the other did not.
            let clockless = |mut sc: piney_world::area::Scene| {
                sc.game_cnt = [0; 4];
                sc
            };
            assert_eq!(clockless(pw.scene()), clockless(sw.scene()));
            assert_eq!(pw.world_man(), sw.world_man());
            let (ps, ss) = (pw.spcs(), sw.spcs());
            assert_eq!((ps.registry, ps.registry_num), (ss.registry, ss.registry_num));
            assert_eq!((ps.member_id, ps.member_char, ps.num), (ss.member_id, ss.member_char, ss.num));
        }
        let mut pad = Pad::default();
        run(&mut played, &mut pad, 0..60, &[]);
        run(&mut start, &mut pad, 0..60, &[]);
        let (Stage::Area(p), Stage::Area(s)) = (&played.stage, &start.stage) else { panic!("left the field") };
        let (ps, ss) = (&p.world().state().save, &s.world().state().save);
        for e in 0..=4 {
            assert_eq!(ps.flags(e), ss.flags(e), "event {e}'s flags");
        }
        for (at, len) in
            [(offset::GATE_LIST, offset::WORD_LIST + 60 - offset::GATE_LIST), (offset::PARTY_MEMBER_FLAG, 16)]
        {
            assert_eq!(&ps.bytes()[at..at + len], &ss.bytes()[at..at + len], "save +0x{at:04x}");
        }
    }

    /// An area's last magic portal opened (the entry control's
    /// `ccStartThread(ccThDfComp)`) puts up "ALL FIELD PORTALS OPEN" on
    /// the menu's layer: its 90 frames, then gone.
    #[test]
    fn the_last_portal_puts_up_its_banner() {
        let Some(mut s) = story_session(3) else { return };
        let mut pad = Pad::default();
        run(&mut s, &mut pad, 0..60, &[]);
        let Stage::Area(a) = &mut s.stage else { panic!("not in the field: {}", Mode::title(&s)) };
        if a.in_town() {
            panic!("not in the field: {}", Mode::title(&s))
        }
        assert!(!a.ui().df_comp_on());
        let shows = &mut a.world_mut().combat_mut().shows;
        shows.push(piney_world::combat::Show::Entry(piney_battle::enemy::entry::Out::AreaCleared));
        let mut on = 0;
        for _ in 0..120 {
            press(&mut s, &mut pad, Buttons::NONE);
            let Stage::Area(a) = &s.stage else { break };
            if a.in_town() {
                break;
            }
            on += u32::from(a.ui().df_comp_on());
        }
        // Started by the entry control (64) after the menu task, the banner
        // task makes its first Main the next frame: on from that frame's
        // end, then its 90 Mains.
        assert_eq!(on, 91, "the banner's frames");
    }

    /// Pictures of [`the_last_portal_puts_up_its_banner`]'s banner: frames
    /// 5 (sliding in), 40 (held) and 88 (parting) to
    /// `$PINEY_SHOTS/dfcomp-NN.png`.
    #[test]
    #[ignore]
    fn last_portal_banner_shots() {
        let Ok(dir) = std::env::var("PINEY_SHOTS") else { return };
        let Some(mut s) = story_session(3) else { return };
        let mut pad = Pad::default();
        run(&mut s, &mut pad, 0..60, &[]);
        let Stage::Area(a) = &mut s.stage else { panic!() };
        if a.in_town() {
            panic!()
        }
        let shows = &mut a.world_mut().combat_mut().shows;
        shows.push(piney_world::combat::Show::Entry(piney_battle::enemy::entry::Out::AreaCleared));
        std::fs::create_dir_all(&dir).unwrap();
        let mut gs: Option<piney_gs::Gs> = None;
        for n in 1..=90u32 {
            pad.read(&Raw::default());
            let frame = s.step(&pad);
            s.take_events();
            if ![5, 40, 88].contains(&n) {
                continue;
            }
            let g = gs.get_or_insert_with(|| piney_gs::Gs::headless(piney_gs::Assets::new(s.archive.clone())).unwrap());
            g.set_overlay(Mode::archive(&s));
            g.render(&frame);
            let (w, h) = g.target_size();
            let path = format!("{dir}/dfcomp-{n:02}.png");
            std::fs::write(&path, piney_data::png::encode(w, h, &g.read_back())).unwrap();
            println!("{path}");
        }
    }

    #[test]
    fn a_dungeon_start_sets_the_voice_language() {
        let Some(mut s) = story_session(4) else { return };
        let mut pad = Pad::default();
        let mut seen = Vec::new();
        for _ in 0..30 {
            seen.extend(press(&mut s, &mut pad, Buttons::NONE));
        }
        let voice: Vec<_> = seen.iter().filter(|e| matches!(e, Event::VoiceOptions { .. })).collect();
        assert!(!voice.is_empty(), "no voice options in the first 30 frames");
        assert!(voice.iter().all(|e| matches!(e, Event::VoiceOptions { english: true, .. })), "{voice:?}");
    }

    #[test]
    fn story_starts_open_their_event() {
        starts_open_their_event("infection");
    }

    #[test]
    fn mutation_story_starts_open_their_event() {
        starts_open_their_event("mutation");
    }

    #[test]
    fn outbreak_story_starts_open_their_event() {
        starts_open_their_event("outbreak");
    }

    #[test]
    fn quarantine_story_starts_open_their_event() {
        starts_open_their_event("quarantine");
    }

    /// Each start point of the disc's story opens its event where it
    /// should, without the story before it playing again.
    fn starts_open_their_event(disc: &str) {
        use crate::mode::start::{POINTS, Place};
        let iso = crate::check_image(disc);
        let Some(volume) = Iso::open(&iso).ok().and_then(|mut d| d.volume().ok()) else { return };
        let story = crate::mode::start::story(volume);
        let mut checked = 0;
        for n in POINTS.into_iter().filter(|n| story.contains(n)) {
            let Some(mut s) = story_session_on(disc, n, |_| {}) else { return };
            checked += 1;
            let mut pad = Pad::default();
            run(&mut s, &mut pad, 0..120, &[]);
            let place = crate::mode::start::place(n).unwrap();
            let what = Mode::title(&s);
            match (&s.stage, place) {
                (Stage::Desktop(_), Place::Desktop) | (Stage::TopPage(_), Place::Board) => {}
                (Stage::Area(w), Place::Town) => assert_eq!(w.world().party(), [0, -1, -1], "story:{n}"),
                (Stage::Area(a), Place::Field | Place::Dungeon) => {
                    let sc = a.world().scene();
                    let area = if place == Place::Field { 1 } else { 2 };
                    assert_eq!((sc.area, sc.field), (area, 14), "story:{n}");
                    assert_eq!(a.world().party(), [0, 2, -1], "story:{n}");
                    assert!(a.world().char_pos(2, 2).is_some(), "story:{n}: Orca is not there");
                }
                _ => panic!("story:{n} is not where event {n} opens: {what}"),
            }
            let vm = take_vm(&mut s).unwrap();
            let played = blocks(&vm);
            assert!(played.contains(&(n, 0)), "story:{n}: block 0 did not play: {played:?} ({what})");
            let before: Vec<_> = played.iter().filter(|(e, _)| story.contains(e) && *e < n).collect();
            assert!(before.is_empty(), "story:{n}: the story before it played again: {before:?}");
        }
        assert_eq!(checked, story.iter().filter(|n| POINTS.contains(n)).count(), "{disc}: starts checked");
        eprintln!("{disc}: {checked} starts open their events");
    }

    /// Event 4's end (E4-7, E4-8, E4-9): its `mode 3` from the dungeon
    /// (+0x02a2) is `ChangeRequest(3, 7)`, which the session takes to the
    /// desktop; the setup keeps The World's frame rate 2, so block 9's
    /// streams 4, 5 and 6 play at 30 frames a second; its own `mode 3`
    /// (+0x02d8) abandons that setup and sets the desktop up again on the
    /// same task, where event 4 and event 3 are done and event 10 opens -
    /// its windows still at rate 2 - and `SetFrameRate(1)` comes after the
    /// pass at phase 2.
    #[test]
    fn event_4_ends_on_the_desktop() {
        use piney_event::state::{DONE, ScriptSave as _};
        // Event 4 in the dungeon up to block 8's `mode 3`: blocks 2-8 played
        // by the task's own `Execute`, every wait over at once (block 7
        // sets `eventStatus[0]` = 1, which block 9 is set to need).
        let Some(mut s) = story_session_with(4, |start| {
            let mut h = piney_event::host::LogHost::new(start.state.save.clone());
            h.game.status = 5;
            for b in 2..=8 {
                start.vm.play_block(4, b, &mut h);
            }
            start.state.save = h.save;
        }) else {
            return;
        };
        let mut pad = Pad::default();
        // In the dungeon's fade out, the task idle, as block 8's `mode 3`
        // leaves it (the instruction ends its pass).
        run(&mut s, &mut pad, 0..1, &[]);
        assert!(matches!(s.stage, Stage::Area(ref t) if !t.in_town()), "{}", Mode::title(&s));
        assert_eq!(Mode::frame_rate(&s), 2);
        // Block 8's `mode 3`, as the area's host hands it on.
        assert_eq!(s.world_events(vec![Event::ChangeMode { num: 3, sf: 7 }]), Some(3));
        s.change_mode(request::DESKTOP).unwrap();
        assert!(matches!(&s.stage, Stage::Desktop(d) if !d.playing()), "{}", Mode::title(&s));
        let stream_of = |s: &Session| {
            let t = Mode::title(s);
            t.split(" - stream ").nth(1).and_then(|r| r.split(' ').next()).and_then(|k| k.parse::<i32>().ok())
        };
        // Each stream: 60 frames at rate 2, then skipped.
        let (mut seen, mut n, mut streamed) = (Vec::new(), 0, 0);
        while seen.len() < 3 || stream_of(&s).is_some() {
            let playing = stream_of(&s);
            if let Some(k) = playing {
                if seen.last() != Some(&k) {
                    seen.push(k);
                    streamed = 0;
                }
                assert_eq!(Mode::frame_rate(&s), 2, "stream {k}");
                streamed += 1;
            }
            let skip = playing.is_some() && streamed % 60 == 0;
            press(&mut s, &mut pad, if skip { Buttons::CIRCLE | Buttons::START } else { Buttons::NONE });
            n += 1;
            assert!(n < 2000, "streams {seen:?}: {}", Mode::title(&s));
        }
        assert_eq!(seen, [4, 5, 6]);
        // The second setup: event 10's lines at rate 2, then the desktop at 1.
        let mut rates = Vec::new();
        while !matches!(&s.stage, Stage::Desktop(d) if d.playing()) {
            rates.push(Mode::frame_rate(&s));
            let buttons = setup_press(&s, n);
            press(&mut s, &mut pad, buttons);
            n += 1;
            assert!(n < 5000, "the second setup does not end: {}", Mode::title(&s));
        }
        assert!(rates.len() > 60 && rates.iter().all(|&r| r == 2), "the second setup's rates {rates:?}");
        assert_eq!(Mode::frame_rate(&s), 1);
        let Stage::Desktop(d) = std::mem::replace(&mut s.stage, Stage::Gone) else { unreachable!() };
        let (state, vm) = d.leave();
        let played = blocks(vm.as_ref().unwrap());
        assert!(played.contains(&(4, 9)) && played.contains(&(10, 0)), "{played:?}");
        for e in [3, 4] {
            assert_ne!(state.save.flags(e) & DONE, 0, "event {e} done");
        }
        // Block 0's mail 6 and key item 59, The Twilight.
        assert_ne!(state.save.mail(6), 0);
    }

    /// Event 4's streams (Skeith's coming, the drain, the fade) timed as
    /// the window plays them: each session step and its draw on the GPU,
    /// the slowest printed: `cargo test --release -p piney-game
    /// event_4_stream_times -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn event_4_stream_times() {
        let Some(mut s) = story_session_with(4, |start| {
            let mut h = piney_event::host::LogHost::new(start.state.save.clone());
            h.game.status = 5;
            for b in 2..=8 {
                start.vm.play_block(4, b, &mut h);
            }
            start.state.save = h.save;
        }) else {
            return;
        };
        let mut pad = Pad::default();
        run(&mut s, &mut pad, 0..1, &[]);
        let t = std::time::Instant::now();
        s.world_events(vec![Event::ChangeMode { num: 3, sf: 7 }]);
        s.change_mode(request::DESKTOP).unwrap();
        println!("to the desktop: {:.1} ms", t.elapsed().as_secs_f64() * 1e3);
        let mut gs = piney_gs::Gs::headless(piney_gs::Assets::new(s.archive.clone())).unwrap();
        // The sound as the window runs it: the events handed on, a frame of
        // the driver, a 30th of a second rendered.
        let audio = piney_audio::Audio::headless("../../work/infection/infection.iso").ok();
        let mut buf = vec![0i16; 3200];
        let mut times = Vec::new();
        for n in 0..6000u32 {
            let title = Mode::title(&s);
            if n > 100 && !title.contains(" - stream ") {
                break;
            }
            pad.read(&Raw::default());
            let t = std::time::Instant::now();
            let frame = s.step(&pad);
            crate::handle(s.take_events(), audio.as_ref());
            if let Some(a) = &audio {
                a.frame();
                a.render(&mut buf);
            }
            let step = t.elapsed().as_secs_f64() * 1e3;
            let t = std::time::Instant::now();
            gs.set_overlay(Mode::archive(&s));
            gs.render(&frame);
            let _ = gs.read_back();
            let draw = t.elapsed().as_secs_f64() * 1e3;
            times.push((n, step, draw, title));
        }
        let total: f64 = times.iter().map(|t| t.1 + t.2).sum();
        println!("{} frames, {:.0} ms", times.len(), total);
        times.sort_by(|a, b| (b.1 + b.2).total_cmp(&(a.1 + a.2)));
        for (n, step, draw, title) in times.iter().take(16) {
            println!("{n:5} step {step:8.2} draw {draw:8.2}  {title}");
        }
    }

    /// Event 21 in Mac Anu, block 4: Elk (placed at marker 3 by block 3)
    /// walks 300 toward Kite (`pc_walk_dir 10 6144 30`) under his AI's
    /// remote control - a town's remote walk, which the battle's
    /// `ManualControl` runs for a member - and the call is done.
    #[test]
    fn event_21_elk_walks_up_in_mac_anu() {
        let Some(mut s) = story_session(21) else { return };
        let mut pad = Pad::default();
        let (mut before, mut walked) = (None, None);
        for f in 0..6000u64 {
            let raw = story_player(&s, f);
            pad.read(&raw);
            s.step(&pad);
            s.take_events();
            let Stage::Area(w) = &s.stage else { continue };
            if !w.in_town() {
                continue;
            }
            let elk = w.world().combat().member_rec(10).map(|r| r.pos);
            if let Some((_, c)) = w.calls().iter().rev().find(|(_, c)| c.starts_with("pc WalkDir")) {
                assert!(!c.contains("not done"), "{c}");
                if before.is_none() {
                    before = elk;
                }
                walked = elk;
                if f > 0 && w.calls().iter().any(|(_, c)| c.starts_with("gate_add_msg 21")) {
                    break;
                }
            }
        }
        let (Some(a), Some(b)) = (before, walked) else { panic!("block 4 never walked Elk: {}", Mode::title(&s)) };
        let moved = ((f32::from_bits(b[0]) - f32::from_bits(a[0])).powi(2)
            + (f32::from_bits(b[1]) - f32::from_bits(a[1])).powi(2))
        .sqrt();
        assert!(moved > 100.0, "Elk moved {moved}");
    }

    /// `mode 3` from Mac Anu (The World's `ChangeRequest(3, 7)`): the
    /// desktop, its setup at The World's rate until `SetFrameRate(1)`.
    #[test]
    fn mode_3_from_the_town() {
        let Some(mut s) = story_session(11) else { return };
        let mut pad = Pad::default();
        run(&mut s, &mut pad, 0..30, &[]);
        assert!(matches!(s.stage, Stage::Area(ref t) if t.in_town()), "{}", Mode::title(&s));
        s.change_mode(request::DESKTOP).unwrap();
        assert_eq!(Mode::frame_rate(&s), 2);
        settle(&mut s, &mut pad);
        assert_eq!(Mode::frame_rate(&s), 1);
    }

    /// Event 3's camera lesson moves the camera, not only the count: while
    /// `teach_camera1`'s prompt is up L1 turns it, while `teach_camera2`'s
    /// the right stick zooms it, and `teach_camera3`'s R2 turns it back
    /// behind Kite (cpCtrl 5, 6, 7 on the event camera; scheme A-1).
    #[test]
    fn the_camera_lesson_moves_the_camera() {
        // (prompt, the camera's heading and distance from its look-at point)
        let mut seen: Vec<(String, f32, f32)> = Vec::new();
        let r = story_to_field_with(1000, |s| {
            let Stage::Area(a) = &s.stage else { return };
            if a.in_town() {
                return;
            }
            let prompt = a
                .calls()
                .iter()
                .rev()
                .find_map(|(_, c)| {
                    if c.starts_with("message_open") {
                        Some(c.clone())
                    } else if c.starts_with("message_close") || c.starts_with("message_check") {
                        Some(String::new())
                    } else {
                        None
                    }
                })
                .unwrap_or_default();
            let c = a.world().camera().list.active();
            let d: Vec<f32> = (0..3).map(|i| f32::from_bits(c.pos[i]) - f32::from_bits(c.view[i])).collect();
            seen.push((prompt, d[1].atan2(d[0]), (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()));
        });
        if r.is_none() {
            return;
        }
        let during = |p: &str| -> Vec<(f32, f32)> {
            seen.iter().filter(|(c, _, _)| c.starts_with(p)).map(|&(_, h, d)| (h, d)).collect()
        };
        let turn = during("message_open 3 55 ");
        assert!(turn.len() > 100, "teach_camera1 not reached ({} frames)", turn.len());
        let (h0, h1) = (turn[0].0, turn[turn.len() - 1].0);
        assert!((h1 - h0).abs() > 0.5, "L1 did not turn the camera: {h0} -> {h1}");
        let zoom = during("message_open 3 56 ");
        assert!(zoom.len() > 100, "teach_camera2 not reached");
        let (d0, d1) = (zoom[0].1, zoom[zoom.len() - 1].1);
        assert!((d1 - d0).abs() > 50.0, "the stick did not zoom the camera: {d0} -> {d1}");
        // The reset: from the press on, the heading goes back.
        let reset = during("message_open 3 57 ");
        assert!(!reset.is_empty(), "teach_camera3 not reached");
        let (r0, r1) = (reset[0].0, reset[reset.len() - 1].0);
        assert!((r1 - r0).abs() > 0.3, "R2 did not reset the camera: {r0} -> {r1}");
    }
}

/// Area 15's story map through the runtime (`piney_world::story_map::holy_ground`):
/// arriving from the Chaos Gate's words and from a start in the field, the
/// church's door in and out, each a change of scene the session makes.
#[cfg(test)]
mod area15 {
    use std::path::{Path, PathBuf};

    use piney_data::iso::Iso;
    use piney_input::{Buttons, Raw};

    use super::tests::{KindOf, volume_of};
    use super::*;

    pub(super) fn disc() -> Option<(PathBuf, Arc<Archive>)> {
        let iso = crate::check_image("infection");
        if !iso.exists() {
            eprintln!("infection.iso not present; skipped");
            return None;
        }
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        Some((iso, archive))
    }

    /// A new game's save in `scene`, without the event task, as `--mode`
    /// starts it.
    pub(super) fn start(iso: &Path, archive: &Arc<Archive>, field: Option<i32>) -> Session {
        let mut d = Iso::open(iso).unwrap();
        let mut state = crate::mode::world::new_game_state(&mut d).unwrap();
        let mut scene = piney_world::area::Scene::first_log_in(volume_of(iso), &mut state.save);
        let mut wm = None;
        if let Some(n) = field {
            wm = Some(crate::mode::area::story_world_man(&mut d, n, false).unwrap());
            scene.change_scene(1, scene.town, n, -1, -1, -1, &mut state.save);
        }
        Session::in_world(iso.to_path_buf(), archive.clone(), None, state, None, scene, wm).unwrap()
    }

    /// The area mode's world once its fade in has begun.
    pub(super) fn playing(s: &Session) -> Option<&piney_world::world::World> {
        match &s.stage {
            Stage::Area(a) if !a.in_town() && matches!(a.world().phase(), piney_world::Phase::Play(f) if f >= 2) => {
                Some(a.world())
            }
            _ => None,
        }
    }

    /// A new area mode's world set up, before its tasks' first frame (the
    /// scene before plays on under its fade out, the change already made).
    fn arrived(s: &Session) -> Option<&piney_world::world::World> {
        match &s.stage {
            Stage::Area(a) if !a.in_town() && matches!(a.world().phase(), piney_world::Phase::Play(0)) => {
                Some(a.world())
            }
            _ => None,
        }
    }

    /// Frames with the left stick at (lx, ly) until `done`; the sequence
    /// banks the frames asked for.
    pub(super) fn hold(
        s: &mut Session,
        lx: u8,
        ly: u8,
        max: u32,
        done: impl Fn(&Session) -> bool,
    ) -> Vec<piney_audio::SqContext> {
        let mut pad = Pad::default();
        let mut banks = Vec::new();
        for _ in 0..max {
            if done(s) {
                return banks;
            }
            pad.read(&Raw { analog: true, lx, ly, rx: 128, ry: 128, ..Raw::default() });
            s.step(&pad);
            for e in s.take_events() {
                if let Event::SqLoad(c) = e {
                    banks.push(c);
                }
            }
        }
        panic!("not reached in {max} frames: {}", Mode::title(s));
    }

    /// `n` frames with the left stick at (lx, ly): the last one's picture.
    pub(super) fn hold_frame(s: &mut Session, lx: u8, ly: u8, n: u32) -> Frame {
        let mut pad = Pad::default();
        let mut last = Frame::new();
        for _ in 0..n {
            pad.read(&Raw { analog: true, lx, ly, rx: 128, ry: 128, ..Raw::default() });
            last = s.step(&pad);
            s.take_events();
        }
        last
    }

    /// Whether Kite stands within a unit of (x, y, z).
    fn at(w: &piney_world::world::World, want: [f32; 3]) -> bool {
        let p = w.kite().pos().map(f32::from_bits);
        (0..3).all(|k| (p[k] - want[k]).abs() < 1.0)
    }

    /// `n` frames with the pad at rest.
    pub(super) fn wait(s: &mut Session, n: u32) {
        let mut pad = Pad::default();
        for _ in 0..n {
            pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
            s.step(&pad);
            s.take_events();
        }
    }

    /// `--mode field:15`: the holy ground at DMY_marker01; up the bridge
    /// into the church's door (block 1, Kite standing at DMY_marker01_2),
    /// and back out of it (block 0, at DMY_marker02), the story map kept
    /// through both set-ups.
    #[test]
    fn the_church_door_in_and_out() {
        let Some((iso, archive)) = disc() else { return };
        let mut s = start(&iso, &archive, Some(15));
        let banks = hold(&mut s, 128, 128, 200, |s| playing(s).is_some());
        // ccSndSQLoad(5): the story map's event bank.
        assert!(matches!(banks[..], [piney_audio::SqContext::Event { field: 15, .. }]), "{banks:?}");
        let w = playing(&s).unwrap();
        assert!(
            w.area()
                .kind()
                .story()
                .filter(|a| a.def == &piney_world::story_map::holy_ground::HOLY_GROUND)
                .is_some_and(|e| e.block == 0)
        );
        assert_eq!((w.scene().field, w.scene().block), (15, -1));
        assert!(at(w, [0.0, -3600.0, 0.0]), "{}", Mode::title(&s));
        // Up the bridge: Enter on the door, the scene's block 1, a new set-up.
        hold(&mut s, 128, 128, 120, |s| {
            playing(s).is_some_and(|w| w.kite().built().map_or(0, |k| k.ch.spc_char.act_num) == 2)
        });
        let banks = hold(&mut s, 128, 0, 1500, |s| arrived(s).is_some_and(|w| w.scene().block == 1));
        assert!(banks.is_empty(), "the same scene: no bank loaded");
        let w = arrived(&s).unwrap();
        assert!(
            w.area()
                .kind()
                .story()
                .filter(|a| a.def == &piney_world::story_map::holy_ground::HOLY_GROUND)
                .is_some_and(|e| e.block == 1 && e.systems().get::<piney_world::systems::anim::Anim>().is_some())
        );
        assert!(at(w, [0.0, 900.0, 0.0]), "{}", Mode::title(&s));
        assert_eq!(w.kite().built().map_or(0, |k| k.ch.spc_char.act_num), 2, "through the door he stands at once");
        assert_eq!(w.scene().area_prev, 1);
        // Back down the nave and out.
        hold(&mut s, 128, 255, 1500, |s| arrived(s).is_some_and(|w| w.scene().block == 0));
        let w = arrived(&s).unwrap();
        assert!(
            w.area()
                .kind()
                .story()
                .filter(|a| a.def == &piney_world::story_map::holy_ground::HOLY_GROUND)
                .is_some_and(|e| e.block == 0)
        );
        assert!(at(w, [0.0, 2700.0, 200.0]), "{}", Mode::title(&s));
    }

    /// `--mode field:16`: area 16's own map, `EVENTAREA07`, at
    /// DMY_marker01; up the giant's arm into its doorway, `Enter`'s
    /// `ChangeArea(2, 0)` into its dungeon; back out (`GoField`), a new map
    /// that stands the party at DMY_marker02, the dungeon's side.
    #[test]
    fn the_giants_door_to_its_dungeon_and_back() {
        let Some((iso, archive)) = disc() else { return };
        let mut s = start(&iso, &archive, Some(16));
        let banks = hold(&mut s, 128, 128, 200, |s| playing(s).is_some());
        assert!(matches!(banks[..], [piney_audio::SqContext::Event { field: 16, .. }]), "{banks:?}");
        let w = playing(&s).unwrap();
        assert!(
            w.area()
                .kind()
                .story()
                .filter(|g| g.def == &piney_world::story_map::giant::GIANT)
                .is_some_and(|g| g.block == 0
                    && g.systems().get::<piney_world::systems::clouds::Clouds>().is_some_and(|c| c.clouds.len() == 25))
        );
        assert!(at(w, [0.0, -5400.0, -50.0]), "{}", Mode::title(&s));
        hold(&mut s, 128, 128, 120, |s| {
            playing(s).is_some_and(|w| w.kite().built().map_or(0, |k| k.ch.spc_char.act_num) == 2)
        });
        hold(&mut s, 128, 0, 1500, |s| arrived(s).is_some_and(|w| w.scene().area == 2));
        let w = arrived(&s).unwrap();
        assert_eq!((w.scene().area, w.scene().field), (2, 16), "{}", Mode::title(&s));
        let Stage::Area(a) = &mut s.stage else { panic!("not in the dungeon") };
        if a.in_town() {
            panic!("not in the dungeon")
        }
        assert!(a.world_mut().go_field());
        hold(&mut s, 128, 128, 600, |s| {
            arrived(s).is_some_and(|w| {
                w.area().kind().story().is_some_and(|g| g.def == &piney_world::story_map::giant::GIANT)
            })
        });
        let w = arrived(&s).unwrap();
        assert!(
            w.area().kind().story().is_some_and(|g| g.def == &piney_world::story_map::giant::GIANT && g.block == 0),
            "{}",
            Mode::title(&s)
        );
        assert_eq!(w.scene().area_prev, 2);
        let save = piney_data::save::SaveData::default();
        let mut cc = piney_battle::rand::Genrand::default();
        let mut env = piney_world::story_map::MapEnv {
            archive: &archive,
            volume: piney_data::volume::Volume::Inf,
            field: 16,
            area_prev: 2,
            field_prev: -1,
            server: 0,
            save: &save,
            event_start: [0; 4],
            field_rand: &mut piney_data::dungeon::Rng::new(0),
            def_se: 0,
            kept: &mut None,
            cc: &mut cc,
        };
        let giant = &piney_world::story_map::giant::GIANT;
        let back = piney_world::story_map::StoryArea::new(giant, &mut env).unwrap().core.start.map(f32::from_bits);
        assert!(at(w, [back[0], back[1], back[2]]), "{} (DMY_marker02 {back:?})", Mode::title(&s));
    }

    /// From Mac Anu, the Chaos Gate's warp with area 15's words
    /// (`WORLD_MAN::SetGenerateCode`): the story map, not a generated field.
    #[test]
    fn the_gate_takes_its_words_to_the_holy_ground() {
        let Some((iso, archive)) = disc() else { return };
        let mut d = Iso::open(&iso).unwrap();
        let tables = crate::mode::area::area_tables(&mut d).unwrap();
        let code = piney_data::area::story_area_code(tables, 15, false).unwrap();
        let mut s = start(&iso, &archive, None);
        hold(&mut s, 128, 128, 200, |s| matches!(&s.stage, Stage::Area(t) if t.in_town()));
        wait(&mut s, 100);
        s.change_request(SceneTo::Words([code.a, code.b, code.c]));
        hold(&mut s, 128, 128, 400, |s| playing(s).is_some());
        let w = playing(&s).unwrap();
        assert_eq!((w.scene().area, w.scene().field), (1, 15));
        assert_eq!(w.world_man().field_model, 1);
        assert!(
            w.area()
                .kind()
                .story()
                .filter(|a| a.def == &piney_world::story_map::holy_ground::HOLY_GROUND)
                .is_some_and(|e| e.block == 0)
        );
        assert!(at(w, [0.0, -3600.0, 0.0]), "{}", Mode::title(&s));
    }

    /// The console's `gate` takes the Chaos Gate's own path: area 15's
    /// words typed from Mac Anu reach its story field as the gate's do.
    #[test]
    fn the_console_gate_warps_as_the_gate_does() {
        let Some((iso, archive)) = disc() else { return };
        let mut d = Iso::open(&iso).unwrap();
        let tables = crate::mode::area::area_tables(&mut d).unwrap();
        let code = piney_data::area::story_area_code(tables, 15, false).unwrap();
        let mut s = start(&iso, &archive, None);
        hold(&mut s, 128, 128, 200, |s| matches!(&s.stage, Stage::Area(t) if t.in_town()));
        wait(&mut s, 100);
        let words = [code.a, code.b, code.c].map(|id| tables.word_by_id(id).unwrap().text.trim().to_string());
        assert!(s.console_line("gate no such words").starts_with("gate A B C"));
        let said = s.console_line(&format!("gate {}", words.join(" ")));
        assert!(said.starts_with("to "), "{said}");
        hold(&mut s, 128, 128, 400, |s| playing(s).is_some());
        let w = playing(&s).unwrap();
        assert_eq!((w.scene().area, w.scene().field), (1, 15));
    }

    /// `--dvd`: the Chaos Gate's warp to area 15 waits for its files under
    /// the loading display (the area's card fading in, the scene not yet
    /// stepped), then plays. The wait is the disc's time in vertical blanks,
    /// so at the field's two a frame it takes half as many frames (issue
    /// #81: it took one frame a blank, twice the disc's time).
    #[test]
    fn a_warp_waits_for_the_disc_under_the_loading_display() {
        let Some((iso, archive)) = disc() else { return };
        let mut d = Iso::open(&iso).unwrap();
        let tables = crate::mode::area::area_tables(&mut d).unwrap();
        let code = piney_data::area::story_area_code(tables, 15, false).unwrap();
        let mut s = start(&iso, &archive, None);
        s.dvd = Some(crate::extra::dvd::Dvd { rate: 3.0 * 1_385_000.0, seek: 0.12 });
        hold(&mut s, 128, 128, 200, |s| matches!(&s.stage, Stage::Area(t) if t.in_town()));
        wait(&mut s, 100);
        s.change_request(SceneTo::Words([code.a, code.b, code.c]));
        hold(&mut s, 128, 128, 400, |s| s.hold > 0);
        let (blanks, rate) = (s.hold, Mode::frame_rate(&s));
        assert_eq!(rate, 2, "the field's frame rate");
        let frames = blanks.div_ceil(rate);
        eprintln!("area 15 from Mac Anu: {blanks} vertical blanks of disc, {frames} frames");
        assert!(s.load_disp.is_some(), "no loading display");
        assert!(playing(&s).is_none());
        wait(&mut s, frames - 1);
        assert!((1..=rate).contains(&s.hold), "{} blanks left a frame before the end", s.hold);
        assert!(!s.load_started, "the scene ran during the load");
        wait(&mut s, 1);
        assert_eq!(s.hold, 0);
        hold(&mut s, 128, 128, 400, |s| playing(s).is_some());
    }

    /// The game over in area 14's field, forced as a lost key item forces it
    /// (`compulsionGameOver`): the next frame `ccThGameCtrl` signals it,
    /// then `ccSndGameOver`, `ccThGameOver`'s noise and the television
    /// switching off (sound 90), the field's tasks gone, the GAME OVER clip,
    /// and the soft reset to the title, which keeps main's memory: the title
    /// holds `lastRnd` and `ccRand` as the field's last frame left them.
    #[test]
    fn a_game_over_ends_at_the_title() {
        let Some((iso, archive)) = disc() else { return };
        let mut s = start(&iso, &archive, Some(14));
        hold(&mut s, 128, 128, 400, |s| playing(s).is_some());
        wait(&mut s, 30);
        let Stage::Area(a) = &mut s.stage else { panic!("not in the field") };
        if a.in_town() {
            panic!("not in the field")
        }
        a.world_mut().compulsion_game_over = true;
        let (mut sound, mut tv, mut title_at) = (None, None, None);
        let mut pad = Pad::default();
        let mut main = None;
        for f in 0..1500u32 {
            pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
            s.step(&pad);
            for e in s.take_events() {
                match e {
                    Event::SoundGameOver => sound = sound.or(Some(f)),
                    Event::Se(90) => tv = tv.or(Some(f)),
                    _ => {}
                }
            }
            match &s.stage {
                Stage::Area(a) => main = Some(a.world().state().main.clone()),
                Stage::Title(t) => {
                    let main = main.as_ref().expect("the field's memory");
                    assert_ne!(main.gens.rand_s, 0, "ccInitRand moved lastRnd on");
                    assert_eq!((t.state.main.gens.rand_s, &t.state.main.gens.cc), (main.gens.rand_s, &main.gens.cc));
                    title_at = Some(f);
                    break;
                }
                _ => {}
            }
        }
        eprintln!("game over: sound {sound:?}, the TV off {tv:?}, the title {title_at:?}");
        let (sound, tv, title) =
            (sound.expect("no ccSndGameOver"), tv.expect("no sound 90"), title_at.expect("never at the title"));
        // ccThGameOver waits 180 frames, then the noise's phases 1 and 2
        // (51 and 41 frames) before the TV squeezes to its line (9 frames).
        assert!(tv > sound + 180 + 92, "{sound} {tv}");
        assert!(title > tv + 40, "{tv} {title}");
    }

    /// Pictures of the game over (`a_game_over_ends_at_the_title`'s run):
    /// `PINEY_SHOTS=DIR cargo test --release -p piney-game game_over_shots
    /// -- --ignored` (default `/mnt/data/claude/scratch/gameover`).
    #[test]
    #[ignore]
    fn game_over_shots() {
        let Some((iso, archive)) = disc() else { return };
        let dir = std::env::var("PINEY_SHOTS").unwrap_or_else(|_| "/mnt/data/claude/scratch/gameover".into());
        std::fs::create_dir_all(&dir).unwrap();
        let mut gs = piney_gs::Gs::headless(piney_gs::Assets::new(archive.clone())).unwrap();
        let mut s = start(&iso, &archive, Some(14));
        hold(&mut s, 128, 128, 400, |s| playing(s).is_some());
        wait(&mut s, 30);
        let Stage::Area(a) = &mut s.stage else { panic!("not in the field") };
        if a.in_town() {
            panic!("not in the field")
        }
        a.world_mut().compulsion_game_over = true;
        let mut pad = Pad::default();
        for f in 0..470u32 {
            pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
            let frame = s.step(&pad);
            s.take_events();
            gs.set_overlay(Mode::archive(&s));
            gs.render(&frame);
            if [150, 200, 250, 276, 283, 286, 292, 300, 360, 400, 440].contains(&f) {
                let (w, h) = gs.target_size();
                std::fs::write(format!("{dir}/over-{f:03}.png"), piney_data::png::encode(w, h, &gs.read_back()))
                    .unwrap();
            }
            if matches!(s.stage, Stage::Title(_)) {
                break;
            }
        }
    }

    /// Kite's shadow: in story area 14's field and in Mac Anu, once he
    /// walks, the frame carries the characters' shadow packet (256 x 256,
    /// darkness 0x30, on priority 2) holding his volume at full alpha, and
    /// the CPU GS darkens the ground with it.
    #[test]
    fn kite_casts_his_shadow() {
        let Some((iso, archive)) = disc() else { return };
        let mut soft_assets = piney_desktop::draw::soft::Assets::new(archive.clone());
        for (name, field) in [("field", Some(14)), ("town", None)] {
            let mut s = start(&iso, &archive, field);
            if field.is_some() {
                hold(&mut s, 128, 128, 400, |s| playing(s).is_some());
            } else {
                wait(&mut s, 200);
            }
            let frame = hold_frame(&mut s, 200, 40, 120);
            let pass = frame
                .cmds
                .iter()
                .find_map(|c| match c {
                    piney_draw::Cmd::Shadow(p) => Some(p),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{name}: no shadow pass"));
            assert_eq!((pass.width, pass.height, pass.darkness), (256, 256, 0x30), "{name}");
            let tris: usize = pass.groups.iter().map(|g| g.tris.len()).sum();
            assert!(pass.groups.iter().any(|g| g.alpha == 128) && tris > 100, "{name}: {tris} triangles");
            let mut render = |f: &Frame| {
                let mut c = piney_desktop::draw::soft::Canvas::new(512, 448, f.clear);
                c.draw(f, &mut soft_assets);
                c.rgba()
            };
            let with = render(&frame);
            let mut bare = frame.clone();
            bare.cmds.retain(|c| !matches!(c, piney_draw::Cmd::Shadow(_)));
            let without = render(&bare);
            let dark = (0..512 * 448).filter(|&i| with[4 * i] < without[4 * i]).count();
            eprintln!("{name}: {tris} triangles, {dark} pixels darkened");
            assert!(dark > 300, "{name}: {dark}");
        }
    }

    /// Pictures of Kite and the party in story area 14's field and walking
    /// on, their shadows on the ground: `PINEY_SHOTS=DIR cargo test
    /// --release -p piney-game field_shadow_shots -- --ignored` (default
    /// `/mnt/data/claude/scratch/shadow/shots`).
    #[test]
    #[ignore]
    fn field_shadow_shots() {
        let Some((iso, archive)) = disc() else { return };
        let dir = std::env::var("PINEY_SHOTS").unwrap_or_else(|_| "/mnt/data/claude/scratch/shadow/shots".into());
        std::fs::create_dir_all(&dir).unwrap();
        let mut gs = piney_gs::Gs::headless(piney_gs::Assets::new(archive.clone())).unwrap();
        for (name, field) in [("field", Some(14)), ("town", None)] {
            let mut s = start(&iso, &archive, field);
            if field.is_some() {
                hold(&mut s, 128, 128, 400, |s| playing(s).is_some());
            } else {
                wait(&mut s, 200);
            }
            let mut pad = Pad::default();
            for f in 0..160u32 {
                // Still, then walking up and to the right.
                let (lx, ly) = if f < 60 { (128, 128) } else { (200, 40) };
                pad.read(&Raw { analog: true, lx, ly, rx: 128, ry: 128, ..Raw::default() });
                let frame = s.step(&pad);
                s.take_events();
                gs.set_overlay(Mode::archive(&s));
                gs.render(&frame);
                if [59, 150].contains(&f) {
                    let (w, h) = gs.target_size();
                    let with = gs.read_back();
                    std::fs::write(format!("{dir}/{name}-{f:03}.png"), piney_data::png::encode(w, h, &with)).unwrap();
                    let mut bare = frame.clone();
                    bare.cmds.retain(|c| !matches!(c, piney_draw::Cmd::Shadow(_)));
                    gs.render(&bare);
                    let without = gs.read_back();
                    let n =
                        (0..(w * h) as usize).filter(|&i| with[4 * i..4 * i + 3] != without[4 * i..4 * i + 3]).count();
                    eprintln!("{name} frame {f}: {n} pixels in shadow");
                }
            }
        }
    }

    /// From Mac Anu, the gate's warp with "Chronicling" (131) as the first
    /// word, "Passed Over" and "Aqua Field": `WORLD_MAN.timeSym`, the
    /// field's `gameCnt[2]` running from the gate, and in its dungeon
    /// `SetIDOL` making each idol the Zeit statue (row 44).
    #[test]
    fn chronicling_leads_to_the_zeit_statue() {
        let Some((iso, archive)) = disc() else { return };
        let mut s = start(&iso, &archive, None);
        hold(&mut s, 128, 128, 200, |s| matches!(&s.stage, Stage::Area(t) if t.in_town()));
        wait(&mut s, 100);
        s.change_request(SceneTo::Words([131, 13, 26]));
        hold(&mut s, 128, 128, 400, |s| playing(s).is_some());
        let w = playing(&s).unwrap();
        assert!(w.world_man().time_sym());
        let since_gate = w.scene().game_cnt[2];
        assert!((1..400).contains(&since_gate), "gameCnt {:?}", w.scene().game_cnt);
        s.change_area_now(piney_world::area::kind::DUNGEON, 0);
        hold(&mut s, 128, 128, 400, |s| playing(s).is_some_and(|w| w.scene().area == 2));
        wait(&mut s, 30);
        let w = playing(&s).unwrap();
        assert!(w.scene().game_cnt[2] > since_gate, "gameCnt {:?}", w.scene().game_cnt);
        let c = w.combat();
        let idols: Vec<i32> = c
            .ctrl
            .list(piney_battle::enemy::entry::Kind::Gimmick)
            .into_iter()
            .filter_map(|g| match c.ctrl.objs.get(g) {
                // The idols: the spring (20), the Gott statues (38-43), Zeit (44).
                Some(piney_battle::enemy::entry::Obj::Gimmick(o)) if matches!(o.ent.id, 20 | 38..=44) => Some(o.ent.id),
                _ => None,
            })
            .collect();
        eprintln!("idols {idols:?}, {}", Mode::title(&s));
        assert!(!idols.is_empty() && idols.iter().all(|&i| i == 44), "{idols:?}");
    }

    /// `--mode story:11` (Mac Anu at event 11, the event task with it), then
    /// the gate's warp with the words BlackRose gives: the holy ground's
    /// set-up runs event 11's passes there and play begins.
    #[test]
    fn story_11_warps_to_the_holy_ground() {
        let Some((iso, archive)) = disc() else { return };
        let mut d = Iso::open(&iso).unwrap();
        let tables = crate::mode::area::area_tables(&mut d).unwrap();
        let code = piney_data::area::story_area_code(tables, 15, false).unwrap();
        let mut start = crate::mode::start::build(&iso, 11).unwrap();
        start.vm.trace = Some(Vec::new());
        let crate::mode::start::Start { state, vm, at: resume } = start;
        let mut s = Session::resume(iso, archive, None, state, vm, resume).unwrap();
        hold(&mut s, 128, 128, 300, |s| matches!(&s.stage, Stage::Area(t) if t.in_town()));
        // Event 11's first line in Mac Anu, closed as a player would (the
        // gate's menu would not open over it).
        let mut pad = Pad::default();
        for n in 0..240 {
            let buttons = if n % 40 == 39 { Buttons::CROSS } else { Buttons::NONE };
            pad.read(&Raw { buttons, analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
            s.step(&pad);
            s.take_events();
        }
        s.change_request(SceneTo::Words([code.a, code.b, code.c]));
        hold(&mut s, 128, 128, 600, |s| playing(s).is_some());
        let w = playing(&s).unwrap();
        assert_eq!((w.scene().area, w.scene().field), (1, 15));
        assert!(
            w.area()
                .kind()
                .story()
                .filter(|a| a.def == &piney_world::story_map::holy_ground::HOLY_GROUND)
                .is_some_and(|e| e.block == 0)
        );
        assert!(at(w, [0.0, -3600.0, 0.0]), "{}", Mode::title(&s));
        // The event task's passes there are over: play goes on, the events
        // at phase 5.
        wait(&mut s, 60);
        let Stage::Area(a) = std::mem::replace(&mut s.stage, Stage::Gone) else { panic!("left the holy ground") };
        if a.in_town() {
            panic!("left the holy ground")
        }
        let vm = a.leave().0.unwrap();
        let passes: Vec<i32> = vm
            .trace
            .iter()
            .flatten()
            .filter_map(|t| match *t {
                piney_event::vm::Trace::Pass { phase, .. } => Some(phase),
                _ => None,
            })
            .collect();
        assert!(passes.ends_with(&[5, 5, 5]), "{:?}", &passes[passes.len().saturating_sub(8)..]);
    }
}
