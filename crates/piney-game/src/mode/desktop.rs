//! The ALTIMIT desktop (`piney_desktop`) as a mode, with the event scripts
//! (`piney_event`) running beside it as `ccThEvent` runs beside the desktop
//! task. `ccSetupDesktop` calls `ccStartThEvent`, then `ccEnableThEvent` 0, 2
//! and 4, a pass one event frame per game frame (a new game's event 1 plays in
//! the pass at 0). Each frame the desktop checks its operations against
//! `ccEvent.operate` (`operateSet`), then the event task passes. The scripts'
//! windows open in the desktop's message window, a setup's on the setup
//! screen. The order is in docs/engine/desktop.md.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_data::keyed::KeyedSync;
use piney_data::save::{SaveData, offset};
use piney_desktop::card::FilesCard;
use piney_desktop::event::message::{MessageKind as Window, Said};
use piney_desktop::event::name_entry::NameEntry;
use piney_desktop::event::setup::SetupScreen;
use piney_desktop::{Desktop, Request, SaveState};
use piney_event::host::{Announce, DesktopMenu, Game, Host, MessageCall, MessageKind, Place, StoryArea, Wait};
use piney_event::vm::{Library, Vm};
use piney_input::Pad;
use piney_render::Frame;
use piney_toppage::TopPage;

use crate::host::story::Announcements;
use crate::host::stream::{FileList, Place as StreamPlace, StreamPlayer};
use crate::mode::heard::{self, How};
use crate::mode::rules_menus::RulesMenus;
use crate::mode::{Event, Mode};

/// `game.status` on the desktop.
const STATUS_DESKTOP: i32 = 2;

/// The boot as `ccThMother` makes it: the scripts read from the disc, the
/// event manager initialised, and `ccStartEvent(volumeNum, 0)` on the save
/// (1 on Infection; each later volume counts the earlier ones cleared and
/// opens its own story: event 100 done on Mutation, 200 on Outbreak, 300 on
/// Quarantine).
pub fn boot(iso: &mut Iso, state: &mut SaveState) -> Result<Vm, String> {
    let lib = Library::of_disc(iso).map_err(|e| format!("event scripts: {e}"))?;
    let story = Announcements::from_disc(iso)?;
    Ok(boot_with(lib, story, state))
}

/// [`boot`] on the scripts `events`: `ccEvent::Init`, then
/// `ccStartEvent(volumeNum, 0)` through the Bridge on `state`. A later
/// volume's replay of the earlier stories runs their gate instructions,
/// which read the story areas (`gate_add`'s server and words,
/// `virus_core`'s protect items: MUT main 0x001b1fe0 GetEventAreaInfo).
pub(crate) fn boot_with(lib: Library, story: KeyedSync<Announcements>, state: &mut SaveState) -> Vm {
    let volume = lib.volume;
    let mut vm = Vm::new(Arc::new(lib));
    vm.init();
    let mut st = HostState { announcements: Some(story), ..HostState::default() };
    let mut h = Bridge { target: Target::Setup(state, None), st: &mut st };
    vm.start_event(volume.number(), 0, &mut h);
    vm
}

/// What the runtime answers the scripts with, apart from the save.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct HostState {
    /// `ccGame.status` the scripts see: 2 on the desktop, 3 on the board.
    pub(crate) status: i32,
    /// Name entry, while event 1 runs it; the frame it drew this frame.
    name_entry: Option<NameEntry>,
    name_frame: Option<Frame>,
    /// Name entry is skipped, the new game's default names kept (for
    /// tests, which have their own check of it).
    pub(crate) skip_name_entry: bool,
    /// What name entry is built from.
    #[serde(with = "piney_data::keyed::disc")]
    pub(crate) iso: PathBuf,
    #[serde(with = "piney_data::keyed::archive_opt")]
    pub(crate) archive: Option<Arc<Archive>>,
    /// This frame's pad (`ccSys.pad[0]`), and its `ccSys.count` where the
    /// mode is told it.
    pub(crate) pad: Pad,
    sys_frames: u32,
    /// The window last opened is a camera tutorial prompt, whose voice
    /// stops when it closes.
    teach_open: bool,
    /// Lines to print.
    pub(crate) lines: VecDeque<String>,
    /// Every window opened: (event, message).
    shown: Vec<(u16, i16)>,
    /// What the scripts asked of the rest of the game.
    pub(crate) events: Vec<Event>,
    /// The stream the scripts' `stream` plays, and the frame it drew this
    /// frame.
    pub(crate) stream: Option<StreamPlayer>,
    pub(crate) stream_frame: Option<Frame>,
    /// `ccSystem::SetFrameRate` from the scripts (`frame_rate`), and the
    /// rate a setup was entered with until its own `SetFrameRate(1)`.
    pub(crate) frame_rate: Option<u32>,
    /// The story areas the gate instructions read and the text of
    /// `DispInfo`'s announcements.
    pub(crate) announcements: Option<KeyedSync<Announcements>>,
    /// Every announcement's lines, as shown.
    pub(crate) announced: Vec<Vec<Vec<u8>>>,
    /// The `area` instruction's story area and its words, and the `scene`
    /// that follows it (event 314's way into field 126 from here).
    pub(crate) area: Option<(i16, [Option<i32>; 3])>,
    pub(crate) change: Option<crate::host::field_host::SceneChange>,
    /// The scripts' last write to `game.pauseFlag` (`staff_roll`).
    pub(crate) pause_write: Option<bool>,
    /// The scripts' `overlay 3` loaded GCMN.PRG since the session last
    /// looked ([`crate::mode::Mode::take_gcmn_load`]).
    pub(crate) gcmn_loaded: bool,
    /// Not the game's: the rules' menus and lines.
    pub(crate) own: RulesMenus,
}

impl HostState {
    /// The scripts' host for a mode of `ccGame.status` `status`.
    pub(crate) fn new(status: i32, iso: PathBuf, archive: Arc<Archive>, name_entry: bool) -> Self {
        let announcements = announcements(&iso);
        HostState {
            status,
            skip_name_entry: !name_entry,
            iso,
            archive: Some(archive),
            announcements,
            ..HostState::default()
        }
    }
}

/// The announcements' text from the disc at `iso`, read once.
pub(crate) fn announcements(iso: &std::path::Path) -> Option<KeyedSync<Announcements>> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static READ: OnceLock<Mutex<HashMap<PathBuf, KeyedSync<Announcements>>>> = OnceLock::new();
    let mut read = READ.get_or_init(Default::default).lock().ok()?;
    if let Some(a) = read.get(iso) {
        return Some(a.clone());
    }
    let made =
        crate::open_disc(iso).map_err(|e| e.to_string()).and_then(|mut disc| Announcements::from_disc(&mut disc));
    match made {
        Ok(a) => {
            read.insert(iso.to_path_buf(), a.clone());
            Some(a)
        }
        Err(e) => {
            tracing::warn!("{e}; the gate instructions see no story areas");
            None
        }
    }
}

/// Where the scripts' effects land: the save alone during the desktop's
/// setup, the desktop (and its save) once it exists, or the board.
pub(crate) enum Target<'a> {
    /// The save, and the setup screen when the setup draws one.
    Setup(&'a mut SaveState, Option<&'a mut SetupScreen>),
    Desktop(&'a mut Desktop),
    TopPage(&'a mut TopPage),
}

/// The scripts' view of the game.
pub(crate) struct Bridge<'a> {
    pub(crate) target: Target<'a>,
    pub(crate) st: &'a mut HostState,
}

impl Bridge<'_> {
    fn desktop(&mut self) -> Option<&mut Desktop> {
        match &mut self.target {
            Target::Desktop(d) => Some(d),
            Target::Setup(..) | Target::TopPage(_) => None,
        }
    }

    fn save_ref(&self) -> &SaveData {
        &self.state_ref().save
    }

    fn state_ref(&self) -> &SaveState {
        match &self.target {
            Target::Setup(state, _) => state,
            Target::Desktop(d) => d.state(),
            Target::TopPage(t) => t.state(),
        }
    }

    fn state_mut(&mut self) -> &mut SaveState {
        self.target.state_mut()
    }

    /// Not the game's: a line begins, whose voice was the last thing asked
    /// for (docs/port/voices.md).
    fn said(&mut self, said: &Said) {
        let Some(volume) = self.st.announcements.as_ref().map(|a| a.volume) else { return };
        let state = self.target.state_mut();
        let voiced = heard::voiced(volume, state, self.st.events.last().map_or(&[], std::slice::from_ref));
        let sums = heard::told(state, volume, said, How { voiced, balloon: false });
        if !voiced {
            self.st.events.push(heard::in_the_window(sums));
        }
    }
}

impl Target<'_> {
    fn state_mut(&mut self) -> &mut SaveState {
        match self {
            Target::Setup(state, _) => state,
            Target::Desktop(d) => d.state_mut(),
            Target::TopPage(t) => t.state_mut(),
        }
    }
}

/// A message record as text: the game's bytes, ASCII kept, anything else
/// shown as `?`.
fn text(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { '?' }).collect()
}

impl Host for Bridge<'_> {
    fn save(&mut self) -> &mut SaveData {
        match &mut self.target {
            Target::Setup(state, _) => &mut state.save,
            Target::Desktop(d) => &mut d.state_mut().save,
            Target::TopPage(t) => &mut t.state_mut().save,
        }
    }

    fn rules(&mut self) -> Option<(&mut piney_rules::Book, &mut SaveData)> {
        let s = self.target.state_mut();
        Some((&mut s.rules, &mut s.save))
    }

    fn game(&self) -> Game {
        Game { status: self.st.status, ..Game::default() }
    }

    fn pad_pushed(&self) -> u32 {
        self.st.pad.push.bits()
    }

    fn desktop_menu(&self) -> DesktopMenu {
        match &self.target {
            Target::Desktop(d) => {
                let (menu_type, request) = d.menu_state();
                DesktopMenu { menu_type, request }
            }
            Target::TopPage(t) => {
                let (menu_type, request) = t.menu_state();
                DesktopMenu { menu_type, request }
            }
            Target::Setup(..) => DesktopMenu { menu_type: -1, request: -1 },
        }
    }

    fn message_open(&mut self, call: &MessageCall<'_>) {
        self.st.shown.push((call.event, call.msg));
        // `ccEvVoiceRequest` as the window opens, reading the save's
        // Voiceover option and parody flag then; the camera tutorial's
        // prompts ask with event 3.
        let options = crate::mode::voice_options(self.state_ref());
        let event = if matches!(call.kind, MessageKind::Teach(_)) { 3 } else { i32::from(call.event) };
        self.st.events.extend([options, Event::Voice { event, msg: i32::from(call.msg) }]);
        self.st.teach_open = matches!(call.kind, MessageKind::Teach(_));
        let record = call.record;
        let name = record.and_then(|m| m.name.as_ref()).map(|n| n.as_bytes());
        let lines: Vec<&[u8]> = record.map_or(Vec::new(), |m| m.lines.iter().map(|l| l.as_bytes()).collect());
        let emode = record.map_or(0, |m| m.mode);
        if !matches!(call.kind, MessageKind::Info | MessageKind::InfoNow)
            && let Some(said) = Said::new(emode, name, &lines)
        {
            self.said(&said);
        }
        let window = match call.kind {
            MessageKind::Info => Window::Info,
            MessageKind::InfoNow => Window::InfoNow,
            MessageKind::Speech | MessageKind::Teach(_) => Window::Speech,
        };
        match (call.place, &mut self.target) {
            (Place::Desktop, Target::Desktop(d)) => d.open_message(window, emode, name, &lines),
            (Place::Desktop, Target::TopPage(t)) => t.open_message(window, emode, name, &lines),
            (Place::Setup, Target::Setup(_, Some(screen))) => screen.open_message(window, emode, name, &lines),
            _ => {
                let lines: Vec<String> = lines.iter().map(|l| text(l)).collect();
                let name = name.map(text).unwrap_or_default();
                self.st.lines.push_back(format!(
                    "event {} message {} {name}: {}",
                    call.event,
                    call.msg,
                    lines.join(" / ")
                ));
            }
        }
    }

    fn message_check(&mut self) -> i32 {
        let pad = self.st.pad;
        match &mut self.target {
            Target::Desktop(d) => d.message_check(&pad),
            Target::TopPage(t) => t.message_check(&pad),
            Target::Setup(_, Some(screen)) => screen.message_check(&pad),
            Target::Setup(_, None) => 1,
        }
    }

    fn message_close(&mut self) {
        if std::mem::take(&mut self.st.teach_open) {
            self.st.events.push(Event::VoiceStop);
        }
        match &mut self.target {
            Target::Desktop(d) => d.close_message(),
            Target::TopPage(t) => t.close_message(),
            Target::Setup(_, Some(screen)) => screen.close_message(),
            Target::Setup(_, None) => {}
        }
    }

    fn desktop_message_done(&mut self) {
        match &mut self.target {
            Target::Desktop(d) => d.message_done(),
            Target::TopPage(t) => t.message_done(),
            Target::Setup(..) => {}
        }
    }

    /// `ccEvent::DispInfo` on the desktop or the board: when no menu is
    /// open, the fade menu (`dtMenu +0x06 = 7`), then `ccMsg->ChangeInfo`
    /// with the lines `Execute` composed; before play, the setup screen's
    /// own window.
    fn announce(&mut self, a: Announce) {
        let lines = self.st.announcements.as_ref().map(|t| t.lines(a, self.save_ref())).unwrap_or_default();
        let refs: Vec<&[u8]> = lines.iter().map(|l| &l[..]).collect();
        match &mut self.target {
            Target::Desktop(d) => d.open_message(Window::Info, 0, None, &refs),
            Target::TopPage(t) => t.open_message(Window::Info, 0, None, &refs),
            Target::Setup(_, Some(screen)) => screen.open_message(Window::Info, 0, None, &refs),
            Target::Setup(_, None) => {
                let lines: Vec<String> = lines.iter().map(|l| text(l)).collect();
                self.st.lines.push_back(format!("event announcement {a:?}: {}", lines.join(" / ")));
            }
        }
        self.st.announced.push(lines);
    }

    /// `WORLD_MAN::GetEventAreaInfo` and `GetWordParamFromEvCode`: the
    /// gate instructions' server and words.
    fn story_area(&self, area: i16) -> Option<StoryArea> {
        self.st.announcements.as_ref().and_then(|t| t.areas.get(&area).copied())
    }

    fn desktop_menu_open(&mut self, num: i16) {
        match &mut self.target {
            Target::Desktop(d) => d.open_menu(num),
            Target::TopPage(t) => t.open_menu(num),
            Target::Setup(..) => {}
        }
    }

    fn set_pause_flag(&mut self, on: bool) {
        self.st.pause_write = Some(on);
    }

    /// `staff_roll` (case 147): dtMenu's forbid, ccSleepAllThread(): what
    /// follows runs over nothing.
    fn staff_roll_sleep(&mut self) {
        if let Some(d) = self.desktop() {
            d.set_menu_forbid(true);
            d.set_slept(true);
        }
    }

    /// `staff_roll` (case 147): `ccThStaffRoll` started; [`Host::busy`]
    /// waits for it.
    fn begin(&mut self, w: Wait) {
        if w == Wait::StaffRoll
            && let Some(d) = self.desktop()
            && let Err(e) = d.start_staff_roll()
        {
            tracing::warn!("the staff roll: {e}");
        }
    }

    /// Nothing is restored after a wait on the desktop (the staff roll's
    /// menus come back with `staff_roll_done`).
    fn end(&mut self, _w: Wait) {}

    /// `ccSndBgmCtrl` (the staff roll's step 5): the desktop's case plays
    /// sequence 1 for `dtBgm` 27 and 7, else 0, unless `sound 10` held it
    /// (piney-sound's driver keeps the loaded bank and the hold).
    fn bgm_control(&mut self) {
        let save = self.save().clone();
        self.st.events.push(Event::BgmCtrl(piney_sound::BgmWorld {
            scene_replaced: false,
            town: 0,
            crisis: save.u8(offset::CRISIS) != 0,
            dt_bgm: i32::from(save.u8(offset::DT_BGM) as i8),
        }));
    }

    /// The end of `staff_roll`: `ccWakeAllThread()` and dtMenu's forbid
    /// off.
    fn staff_roll_done(&mut self) {
        if let Some(d) = self.desktop() {
            d.set_slept(false);
            d.set_menu_forbid(false);
        }
    }

    /// `virus_core`'s `SimGenerateCode` while a volume's events are brought
    /// forward (level 1, Mutation's boot pass over Infection's events): it
    /// leaves `WORLD_MAN`'s area, which only a field's Area Information
    /// shows, and entering any area (or the Chaos Gate's own simulation)
    /// sets it anew first. Nothing here shows it.
    fn generate_area(&mut self, _words: [Option<i32>; 3]) {}

    fn name_entry_start(&mut self) {
        if self.st.skip_name_entry {
            return;
        }
        let Target::Setup(state, _) = &mut self.target else { return };
        let Some(archive) = self.st.archive.clone() else { return };
        let made = crate::open_disc(&self.st.iso)
            .map_err(|e| e.to_string())
            .and_then(|mut disc| NameEntry::new(&mut disc, &archive, state).map_err(|e| e.to_string()));
        match made {
            Ok(n) => self.st.name_entry = Some(n),
            Err(e) => tracing::warn!("name entry: {e}; keeping the default name"),
        }
    }

    fn name_entry_step(&mut self) -> bool {
        let Target::Setup(state, _) = &mut self.target else { return true };
        let Some(n) = &mut self.st.name_entry else { return true };
        let pad = self.st.pad;
        self.st.name_frame = Some(n.step(&pad, state, self.st.sys_frames));
        for r in n.take_requests() {
            if let Request::Se(se) = r {
                self.st.events.push(Event::Se(se.0));
            }
        }
        n.done()
    }

    fn name_entry_end(&mut self) {
        self.st.name_entry = None;
        self.st.name_frame = None;
        // The lines after it name the player as entered.
        if let Target::Setup(state, Some(screen)) = &mut self.target {
            screen.update(state);
        }
    }

    fn change_request(&mut self, num: i32, sf: i32) {
        self.st.events.push(Event::ChangeMode { num, sf });
    }

    /// `area` (instruction 118) on the desktop: recorded for the scene
    /// that follows, as in a field (event 314's `area 126`).
    fn area(&mut self, area: i16) {
        let words = self.story_area(area).map(|a| a.words).unwrap_or_default();
        self.st.area = Some((area, words));
    }

    /// `ccGame::ChangeScene` on the desktop (event 314's `scene 1 0 126`
    /// after its `mode 5`): recorded for the session, and its
    /// `ChangeRequest(6, 7)`, the last request of the frame.
    fn change_scene(&mut self, area: i16, town: i16, field: i16, dungeon: i16, floor: i16, block: i16) {
        let scene = [area, town, field, dungeon, floor, block];
        self.st.change = Some(crate::host::field_host::SceneChange { scene, area: self.st.area });
        self.st.events.push(Event::ChangeMode { num: 6, sf: 7 });
    }

    fn sound_effect(&mut self, se: i32) {
        self.st.events.push(Event::Se(se));
    }

    /// `overlay`: the game loads DEMO.PRG, DESKTOP.PRG, TOPPAGE.PRG or
    /// GCMN.PRG over its overlay region before a mode change. The port
    /// keeps every overlay's code at once; GCMN.PRG's load brings back its
    /// data and zeroes its bss (nine scripts' `overlay 3` before their
    /// movies; event 314's goes on into field 126 without a log in).
    fn load_overlay(&mut self, which: piney_event::host::Overlay) {
        if which == piney_event::host::Overlay::Gcmn {
            self.state_mut().load_gcmn();
            self.st.gcmn_loaded = true;
        }
    }

    /// The phase-4 pass's end: the game sets `ccMenu +0x104` while
    /// `WORLD_MAN +0xf0` is 3. `ccMenu` is the field's menu, which does not
    /// run on the desktop, so nothing here reads it.
    fn play_pass_done(&mut self) {}

    /// `ccClearGtHack` (0x001b77c0), from `ccStartThEvent`: `gtHackFlag`
    /// cleared (it is kept only in a field or dungeon entered from a town).
    /// The port sets the flag nowhere yet, so there is nothing to clear.
    fn clear_gate_hack(&mut self) {}

    /// `ccEventStream(num, 1)`: `ccRequestLoadStream` plays the stream
    /// inside the call; here it starts, and [`Host::busy`] steps it a frame
    /// at a time. A stream not on this disc counts as played.
    fn stream(&mut self, num: i16) {
        let iso = self.st.iso.clone();
        let game = piney_sound::stream::StreamGame { status: self.st.status, field: 0 };
        let data = self.st.archive.clone();
        let place = StreamPlace { list: FileList::Desktop, screen: Default::default() };
        let Bridge { target, st } = self;
        let started = usize::try_from(num).map_err(|_| format!("stream {num}")).and_then(|n| {
            StreamPlayer::event(&iso, data.as_deref(), n, target.state_mut(), game, place, &mut st.events)
        });
        match started {
            Ok(p) => self.st.stream = Some(p),
            Err(e) => tracing::warn!("events: {e}; counted as played"),
        }
    }

    /// The stream plays while the call waits: one frame of it per game
    /// frame.
    fn busy(&mut self, w: Wait) -> bool {
        if w == Wait::StaffRoll {
            return self.desktop().is_some_and(|d| d.staff_roll_running());
        }
        if w != Wait::Stream {
            return false;
        }
        let Bridge { target, st } = self;
        let Some(p) = &mut st.stream else { return false };
        match p.step(&st.pad, &mut target.state_mut().main.gens.rand, &mut st.events) {
            Some(f) => {
                st.stream_frame = Some(f);
                true
            }
            None => {
                st.stream = None;
                false
            }
        }
    }

    /// `ccSystem::SetFrameRate(rate)`: vertical blanks per game frame.
    fn set_frame_rate(&mut self, rate: i16) {
        let rate = u32::try_from(rate).unwrap_or(1).max(1);
        self.st.frame_rate = Some(rate);
        // `ccSys` has one rate: the endings' `frame_rate 2` before
        // `staff_roll` runs the roll at 30 frames a second, as long as its
        // music, and the instruction's own `SetFrameRate(2)` its save menus.
        if let Target::Desktop(d) = &mut self.target {
            d.set_frame_rate(rate);
        }
    }

    /// `ccSndEvRequest` ([`crate::mode::sound_request`]).
    fn sound(&mut self, cmd: i16, p0: i16, p1: i16, p2: i16) {
        self.st.lines.push_back(format!("event sound request {cmd} ({p0}, {p1}, {p2})"));
        self.st.events.extend(crate::mode::sound_request(cmd, p0, p1, p2));
    }
}

/// Where the mode is.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
enum Stage {
    /// `ccSetupDesktop`'s waits: the event task's pass at `phase` (0, then
    /// 2) runs one event frame per game frame on the save until it settles.
    Setup {
        save: Box<SaveState>,
        phase: i32,
        frames: u32,
        /// Black, and the event's own window when it opens one.
        screen: Box<SetupScreen>,
    },
    Play(Box<Desktop>),
    /// Only while changing over.
    Gone,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct DesktopMode {
    stage: Stage,
    /// The event scripts, when they run.
    vm: Option<Vm>,
    st: HostState,
    frames: u64,
    /// What the desktop is built from when the setup ends.
    #[serde(with = "piney_data::keyed::disc")]
    iso: PathBuf,
    #[serde(with = "piney_data::keyed::archive")]
    archive: Arc<Archive>,
    #[serde(with = "piney_data::keyed::card")]
    card: Option<PathBuf>,
    /// `ccSaveSys`'s port and file for the Data screen, when the title
    /// left them somewhere.
    card_position: Option<(i32, i32)>,
    /// A movie of the Audio screen (`SimplePlayStream`): an in-engine
    /// stream, with every desktop task asleep; and the sequence slot
    /// `ccSndMoviePlayer` stopped for it.
    movie: Option<(StreamPlayer, i32)>,
    /// A script asked for another mode during a setup pass: `ccSetupDesktop`
    /// returns after that wait (it tests `game +0x04`), with no more passes,
    /// no `SetFrameRate(1)` and no desktop.
    abandoned: bool,
    /// `ccSys.count` for this frame, as the session counts it from
    /// power-on ([`DesktopMode::set_sys_frames`]).
    sys_frames: Option<u32>,
}

impl DesktopMode {
    /// The desktop on `state`; with `scripts`, the official event scripts
    /// from the disc run from the boot on, as for a new game.
    pub fn new(
        iso: PathBuf,
        archive: Arc<Archive>,
        mut state: SaveState,
        scripts: bool,
        card: Option<PathBuf>,
        name_entry: bool,
    ) -> Result<Self, String> {
        // The boot's ccStartEvent writes the save whether or not the task
        // is kept.
        let mut disc = crate::open_disc(&iso).map_err(|e| format!("{}: {e}", iso.display()))?;
        let vm = boot(&mut disc, &mut state)?;
        let vm = scripts.then_some(vm);
        DesktopMode::enter(iso, archive, state, vm, card, name_entry)
    }

    /// `ccSetupDesktop` on a running game. With the event task (started at
    /// boot) it makes its passes at phases 0 and 2 first, one frame at a
    /// time, and the desktop is built on the save they leave; without it the
    /// desktop is built at once. `card` is the directory that stands for
    /// memory card slot 1 (its `BASLUS-20267DOTHACK` directory and slot
    /// files, as the Data screen writes them); None for no card.
    pub fn enter(
        iso: PathBuf,
        archive: Arc<Archive>,
        mut state: SaveState,
        mut vm: Option<Vm>,
        card: Option<PathBuf>,
        name_entry: bool,
    ) -> Result<Self, String> {
        let mut st = HostState::new(STATUS_DESKTOP, iso.clone(), archive.clone(), name_entry);
        if let Some(vm) = &mut vm {
            let mut h = Bridge { target: Target::Setup(&mut state, None), st: &mut st };
            vm.start_thread(&mut h);
            vm.enable(0);
        }
        let scripts = vm.is_some();
        // `ccAllSoundOff` (0x0016847c) comes after the event task's phase-0
        // pass and `DESKTOP.PRG`'s load ([`Self::setup_frame`]); without the
        // scripts there is no pass to wait for.
        if !scripts {
            st.events.push(Event::AllSoundOff);
        }
        let mut mode = DesktopMode {
            stage: Stage::Gone,
            vm,
            st,
            frames: 0,
            iso,
            archive,
            card,
            card_position: None,
            movie: None,
            abandoned: false,
            sys_frames: None,
        };
        mode.stage = if scripts {
            let mut disc = crate::open_disc(&mode.iso).map_err(|e| format!("{}: {e}", mode.iso.display()))?;
            let screen =
                SetupScreen::new(&mut disc, &mode.archive.clone(), &state).map_err(|e| format!("setup: {e}"))?;
            Stage::Setup { save: Box::new(state), phase: 0, frames: 0, screen: Box::new(screen) }
        } else {
            Stage::Play(Box::new(mode.build(state)?))
        };
        mode.flush();
        Ok(mode)
    }

    /// The desktop itself, on `state`.
    fn build(&self, state: SaveState) -> Result<Desktop, String> {
        let mut disc = crate::open_disc(&self.iso).map_err(|e| format!("{}: {e}", self.iso.display()))?;
        let mut desktop = Desktop::new(&mut disc, self.archive.clone(), state).map_err(|e| format!("desktop: {e}"))?;
        if let Some(dir) = &self.card {
            let volume = disc.volume().map_err(|e| e.to_string())?;
            desktop.set_card(Box::new(FilesCard::slot1(volume, dir.clone())));
        }
        if let Some((port, file)) = self.card_position {
            desktop.set_card_position(port, file);
        }
        Ok(desktop)
    }

    /// Where the Data screen's card cursor starts: the title's `ccSaveSys`
    /// is the desktop's too.
    pub fn set_card_position(&mut self, (port, file): (i32, i32)) {
        self.card_position = Some((port, file));
        if let Stage::Play(desktop) = &mut self.stage {
            desktop.set_card_position(port, file);
        }
    }

    /// `ccSystem`'s frame rate as the mode before left it: `ccSetupDesktop`
    /// does not set one until its `SetFrameRate(1)` after the pass at phase
    /// 2, so a setup entered from The World runs at 2 (30 frames a second),
    /// its passes' windows and streams with it (event 4's streams 4-6).
    pub fn carry_frame_rate(&mut self, rate: u32) {
        if matches!(self.stage, Stage::Setup { .. }) {
            self.st.frame_rate = Some(rate.max(1));
        }
    }

    /// One frame of the setup: the setup screen (black, and the event's
    /// window when one is up), the event task's pass, then, when it has
    /// settled, the next wait or the desktop.
    fn setup_frame(&mut self, pad: &Pad) -> Result<Frame, String> {
        let Stage::Setup { save, phase, frames, screen } = &mut self.stage else { return Ok(Frame::new()) };
        let Some(vm) = &mut self.vm else { return Ok(Frame::new()) };
        if self.abandoned {
            return Ok(Frame::new());
        }
        let mut frame = screen.step(pad);
        let mut h = Bridge { target: Target::Setup(save, Some(&mut **screen)), st: &mut self.st };
        vm.frame(&mut h);
        // A stream the scripts play draws instead.
        if let Some(f) = self.st.stream_frame.take() {
            frame = f;
        }
        // Name entry draws over the setup's black while event 1 runs it.
        if let Some(f) = self.st.name_frame.take()
            && self.st.name_entry.is_some()
        {
            frame = f;
        }
        for r in screen.take_requests() {
            match r {
                Request::Se(se) => self.st.events.push(Event::Se(se.0)),
                Request::VoiceStop => self.st.events.push(Event::VoiceStop),
                _ => {}
            }
        }
        *frames += 1;
        // `ccEnableThEvent` breathes until the pass settles, however long:
        // event 314's pass at phase 2 plays streams 89-93, about 12,000
        // frames, at the World's rate 2 (QUA main 0x001c8620).
        if !vm.enable_settled(*phase) {
            return Ok(frame);
        }
        tracing::debug!("events: the pass at phase {phase} took {frames} frames");
        // After each wait `ccSetupDesktop` returns if a mode change was asked
        // (event 4's `mode 3` at +0x02d8, in the pass at phase 2).
        if self.st.events.iter().any(|e| matches!(e, Event::ChangeMode { .. })) {
            self.abandoned = true;
            return Ok(frame);
        }
        if *phase == 0 {
            // `ccSetupDesktop` (0x00168320): the phase-0 pass (New Game's name
            // entry among it) still sounds on the last mode's ports; then
            // `ccAllSoundOff`, which zeroes every port's volume until the
            // desktop's bank loads, and the pass at phase 2.
            self.st.events.push(Event::AllSoundOff);
            vm.enable(2);
            (*phase, *frames) = (2, 0);
            return Ok(frame);
        }
        vm.enable(4);
        // `ccSystem::SetFrameRate(1)` (0x001684dc), after the load: until
        // here the setup ran at the rate it was entered with.
        self.st.frame_rate = Some(piney_desktop::FRAME_RATE);
        let Stage::Setup { save, .. } = std::mem::replace(&mut self.stage, Stage::Gone) else { unreachable!() };
        self.stage = Stage::Play(Box::new(self.build(*save)?));
        Ok(frame)
    }

    /// The save the desktop holds, for the game's events' view.
    pub fn save(&self) -> Option<&SaveData> {
        match &self.stage {
            Stage::Play(d) => Some(&d.state().save),
            Stage::Setup { save, .. } => Some(&save.save),
            Stage::Gone => None,
        }
    }

    /// The save state the desktop holds: its set-up's, then its play's.
    pub(crate) fn save_state_mut(&mut self) -> Option<&mut SaveState> {
        match &mut self.stage {
            Stage::Play(d) => Some(d.state_mut()),
            Stage::Setup { save, .. } => Some(save),
            Stage::Gone => None,
        }
    }

    /// Not the game's: what a rule is told of the screen: the page that is
    /// open, and whether the desktop's opening, the story, a movie or the name
    /// entry has it.
    pub(crate) fn screen(&self) -> (Option<piney_rules::hook::Page>, bool) {
        let Stage::Play(d) = &self.stage else { return (None, true) };
        (d.page(), busy(d) || self.movie.is_some() || self.st.stream.is_some())
    }

    /// Not the game's: a hook the desktop's set-up tells the rules.
    pub fn tell_rules(&mut self, volume: piney_data::volume::Volume, hook: &piney_rules::Hook) {
        if let Some(s) = self.save_state_mut() {
            s.rules.tell(volume, hook, &mut s.save);
        }
    }

    /// The save the desktop holds, for the main loop's play time.
    pub fn save_mut(&mut self) -> Option<&mut SaveData> {
        match &mut self.stage {
            Stage::Play(d) => Some(&mut d.state_mut().save),
            Stage::Setup { save, .. } => Some(&mut save.save),
            Stage::Gone => None,
        }
    }

    /// Leave the desktop: the save and the event task, for the next mode.
    /// `ccGame::ChangeRequest` disables the task's phase.
    /// The scene the scripts sent the player to from the desktop.
    pub fn scene_change(&self) -> Option<&crate::host::field_host::SceneChange> {
        self.st.change.as_ref()
    }

    pub fn leave(self) -> (SaveState, Option<Vm>) {
        let DesktopMode { stage, mut vm, .. } = self;
        if let Some(vm) = &mut vm {
            vm.disable();
        }
        let state = match stage {
            Stage::Play(desktop) => desktop.state().clone(),
            Stage::Setup { save, .. } => *save,
            Stage::Gone => SaveState::fresh(),
        };
        (state, vm)
    }

    /// The field's menus run beside it, once the rules have had something.
    #[cfg(test)]
    pub(crate) fn rules_desk(&self) -> Option<&piney_fieldui::desk::Desk> {
        self.st.own.desk()
    }

    /// The START button's menu and the save, once the desktop runs.
    #[cfg(test)]
    pub(crate) fn rules_menus(&mut self) -> Option<(&mut piney_desktop::event::dtmenu::DtMenu, &mut SaveState)> {
        match &mut self.stage {
            Stage::Play(d) => Some(d.rules_menus()),
            _ => None,
        }
    }

    /// Whether the setup is over and the desktop runs.
    #[cfg(test)]
    pub(crate) fn playing(&self) -> bool {
        matches!(self.stage, Stage::Play(_))
    }

    /// The event task, for inspection.
    #[cfg(test)]
    pub(crate) fn vm(&self) -> Option<&Vm> {
        self.vm.as_ref()
    }

    /// The desktop, once the setup is over.
    #[cfg(test)]
    pub(crate) fn desktop(&self) -> Option<&Desktop> {
        match &self.stage {
            Stage::Play(d) => Some(d),
            _ => None,
        }
    }

    /// Whether New Game's name entry is up.
    #[cfg(test)]
    pub(crate) fn naming(&self) -> bool {
        self.st.name_entry.is_some()
    }

    /// Whether a stream plays: the scripts' or an Audio screen movie.
    #[cfg(test)]
    pub(crate) fn streaming(&self) -> bool {
        self.movie.is_some() || self.st.stream.is_some()
    }

    /// Print what the scripts showed.
    fn flush(&mut self) {
        for line in self.st.lines.drain(..) {
            tracing::debug!("{line}");
        }
    }
}

/// The sequence `ccSndMoviePlayer` (0x00180b30) stops for a movie and plays
/// again after it: slot 1 under the desktop music 27 or 7, else slot 0.
/// Stopping is `ccSqStop`'s (sequencer off, its fade off, status 0), only
/// when that slot plays; playing again is `ccSqPlay`'s from tick 0.
fn movie_sq_slot(bgm: usize) -> i32 {
    if bgm == 27 || bgm == 7 { 1 } else { 0 }
}

/// A request of the desktop or its system menu, for the runtime.
pub fn event(r: &Request) -> Option<Event> {
    match *r {
        Request::Se(se) => Some(Event::Se(se.0)),
        Request::Bgm(n) => Some(Event::DesktopBgm(n)),
        Request::SoundFadeOut => Some(Event::SoundFadeOut),
        Request::ChangeMode { num, sf } => Some(Event::ChangeMode { num, sf }),
        Request::ChangeBgm { wave, .. } => Some(Event::Bgm(wave)),
        Request::Movie { stream, .. } => Some(Event::Movie(stream)),
        Request::SoundEnv { main, bgm, se, output } => Some(Event::Volumes { main, se, bgm, output }),
        Request::VoiceStop => Some(Event::VoiceStop),
        Request::BgmStream(n) => usize::try_from(n).ok().map(Event::BgmStream),
        Request::BgmStreamStop => Some(Event::BgmStreamStop),
        // Switched on, the pad buzzes once (the switch itself is the
        // save's, which the runtime reads: `Mode::vibration`).
        Request::Vibration { on } => on.then_some(Event::Actuate { small: true, power: 160, ms: 200 }),
        Request::DisplayOffset { x, y } => Some(Event::DisplayOffset { x, y }),
        // The field's camera scheme has nothing to act on yet.
        Request::CameraType(_) | Request::EnableReset(_) => None,
    }
}

/// Whether the desktop's opening has it, or someone who speaks.
fn busy(d: &Desktop) -> bool {
    d.is_opening() || d.menu().msg.window_status != 0
}

impl Mode for DesktopMode {
    /// The cursor blink and the staff roll's `srand` read it.
    fn set_sys_frames(&mut self, n: u32) {
        self.sys_frames = Some(n);
        self.st.sys_frames = n;
    }

    /// `ccSetupDesktop` returned to the mother task, its
    /// `ccEnableThEvent(4)` made.
    fn in_play(&self) -> bool {
        matches!(self.stage, Stage::Play(_)) && self.vm.as_ref().is_none_or(|vm| vm.phase() >= 4)
    }

    /// The event task runs before the desktop's: a save request's write
    /// comes last.
    fn take_pause_write(&mut self) -> Option<bool> {
        let scripts = self.st.pause_write.take();
        let sys = match &mut self.stage {
            Stage::Play(d) => d.take_pause_write(),
            _ => None,
        };
        sys.or(scripts)
    }

    fn take_gcmn_load(&mut self) -> bool {
        std::mem::take(&mut self.st.gcmn_loaded)
    }

    fn step(&mut self, pad: &Pad) -> Frame {
        self.frames += 1;
        self.st.pad = *pad;
        let frame = match &mut self.stage {
            Stage::Play(desktop) => 'play: {
                if let Some(n) = self.sys_frames {
                    desktop.set_count(n);
                }
                // The Audio screen's movie: the desktop and the event task
                // sleep until it ends.
                if let Some((m, slot)) = &mut self.movie {
                    match m.step(pad, &mut desktop.state_mut().main.gens.rand, &mut self.st.events) {
                        Some(f) => break 'play f,
                        None => {
                            // `ccSndMoviePlayer(1, bgm)`: the music again
                            // from the start.
                            self.st.events.push(Event::SqPlay(*slot));
                            self.movie = None;
                        }
                    }
                }
                // The event task first: its pass sees the operation the
                // desktop recorded last frame, then clears it for this one.
                if let Some(vm) = &mut self.vm {
                    vm.set_operate_set(desktop.state().operate_set);
                    let mut h = Bridge { target: Target::Desktop(desktop), st: &mut self.st };
                    vm.frame(&mut h);
                    let s = desktop.state_mut();
                    s.operate = vm.operate();
                    s.operate_set = vm.operate_set();
                }
                // A stream the scripts play holds the desktop too.
                if let Some(f) = self.st.stream_frame.take() {
                    break 'play f;
                }
                if desktop.state().rules.listening(piney_rules::HookKind::ReplyNamed) {
                    desktop.set_answers(crate::extra::answers::of(desktop.volume()));
                }
                let mut frame = desktop.step(pad);
                // The staff roll has the screen to itself.
                if !desktop.staff_roll_running() {
                    let shows = (desktop.frame_rate(), busy(desktop));
                    self.st.rules_menus(desktop.rules_menus(), pad, shows, &mut frame);
                }
                frame
            }
            _ => self.setup_frame(pad).unwrap_or_else(|e| {
                tracing::warn!("{e}");
                Frame::new()
            }),
        };
        self.flush();
        frame
    }

    fn take_events(&mut self) -> Vec<Event> {
        // The frame's order: the event task's pass (and a movie's end)
        // before the desktop's own. The pass that settles the set-up comes
        // before `ccSetupDesktop`'s `ccSndChangeData` and `ccSndBgmCtrl`, so
        // an ending's `sound 10` holds the music even in that frame (#73).
        let mut out = std::mem::take(&mut self.st.events);
        if let Stage::Play(desktop) = &mut self.stage {
            for r in desktop.take_requests() {
                match r {
                    // `SimplePlayStream`: the movie is a stream, played
                    // between `ccSndMoviePlayer(0, bgm)` and `(1, bgm)`.
                    Request::Movie { stream, bgm } => {
                        let state = desktop.state_mut();
                        let started = usize::try_from(stream)
                            .map_err(|_| format!("stream {stream}"))
                            .and_then(|n| StreamPlayer::movie(&self.iso, &self.archive, n, state, &mut out));
                        match started {
                            Ok(p) => {
                                let slot = movie_sq_slot(bgm);
                                out.push(Event::SqStop(slot));
                                self.movie = Some((p, slot));
                            }
                            Err(e) => tracing::warn!("{e}"),
                        }
                    }
                    r => out.extend(event(&r)),
                }
            }
        }
        if let Some(state) = self.save_state_mut() {
            heard::cries(&mut state.rules, &mut out);
        }
        out
    }

    fn frame_rate(&self) -> u32 {
        match &self.stage {
            // `SimplePlayStream` sets rate 2 for its movie.
            Stage::Play(_) if self.movie.is_some() => 2,
            Stage::Play(desktop) => {
                self.st.frame_rate.filter(|_| self.st.stream.is_some()).unwrap_or(desktop.frame_rate())
            }
            _ => self.st.frame_rate.unwrap_or(piney_desktop::FRAME_RATE),
        }
    }

    fn archive(&self) -> Option<Arc<Archive>> {
        self.movie.as_ref().map(|m| &m.0).or(self.st.stream.as_ref()).map(StreamPlayer::archive)
    }

    fn title(&self) -> String {
        let events = match &self.vm {
            Some(vm) => format!(" - events phase {}", vm.phase()),
            None => String::new(),
        };
        let stream = match self.movie.as_ref().map(|m| &m.0).or(self.st.stream.as_ref()) {
            Some(p) => format!(" - {}", p.status()),
            None => String::new(),
        };
        match &self.stage {
            Stage::Play(desktop) => {
                let roll = if desktop.staff_roll_running() { " - staff roll" } else { "" };
                format!("desktop - frame {} - icon {}{events}{stream}{roll}", self.frames, desktop.selection())
            }
            _ => format!("desktop setup - frame {}{events}{stream}", self.frames),
        }
    }
}

#[cfg(test)]
mod openings;

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use piney_input::{Buttons, Raw};

    use super::*;
    use crate::testing::{check_disc, fnv};

    static MAIL_LOG: piney_rules::Manifest = piney_rules::Manifest {
        id: "mail_log",
        name: "Mail log",
        about: "a test's: every mail read, kept",
        on_by_default: false,
        cheat: false,
        carries: false,
        hooks: &[piney_rules::HookKind::MailRead],
        settings: &[],
    };

    /// A toy rule that keeps each mail read (its number, and whose for the
    /// port's) in its saved state.
    struct MailLog;

    impl piney_rules::Rule for MailLog {
        fn manifest(&self) -> &'static piney_rules::Manifest {
            &MAIL_LOG
        }

        fn hook(
            &self,
            _: &piney_rules::Cx<'_>,
            hook: &piney_rules::Hook,
            state: &mut piney_rules::State,
        ) -> Vec<piney_rules::Action> {
            if let piney_rules::Hook::MailRead(r) = hook {
                let mut heard: Vec<(u16, Option<String>)> = state.saved();
                heard.push((r.mail, r.port.as_ref().map(|p| format!("{}/{}", p.rule, p.key))));
                state.set_saved(&heard);
            }
            Vec::new()
        }
    }

    fn mail_log() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| piney_rules::register(&MailLog).expect("the toy rule"));
    }

    /// The Bridge as the harness's `Execute` sees the rest of the game: the
    /// desktop menu's type fixed, `ccMessage::Check` 0 until poll `poll`,
    /// every call logged with its frame.
    struct Rec<'a> {
        b: Bridge<'a>,
        menu: i32,
        poll: u32,
        polls: u32,
        frame: u32,
        log: Vec<(&'static str, u32, i32)>,
    }

    impl Host for Rec<'_> {
        fn save(&mut self) -> &mut SaveData {
            self.b.save()
        }
        fn rules(&mut self) -> Option<(&mut piney_rules::Book, &mut SaveData)> {
            self.b.rules()
        }
        fn game(&self) -> Game {
            self.b.game()
        }
        fn story_area(&self, area: i16) -> Option<StoryArea> {
            self.b.story_area(area)
        }
        fn desktop_menu(&self) -> DesktopMenu {
            DesktopMenu { menu_type: self.menu, request: -1 }
        }
        fn sound_effect(&mut self, se: i32) {
            self.log.push(("se", self.frame, se));
        }
        fn announce(&mut self, a: Announce) {
            self.log.push(("change", self.frame, 0));
            self.b.announce(a);
        }
        fn message_check(&mut self) -> i32 {
            self.log.push(("check", self.frame, 0));
            self.polls += 1;
            i32::from(self.polls >= self.poll)
        }
        fn message_close(&mut self) {
            self.log.push(("close", self.frame, 0));
        }
    }

    /// Every case of each volume's `crates/piney-game/tests/announce_fixture*.txt`,
    /// the game's own `ccEvent::Execute` of `gate_add_msg`, `member_add_msg`
    /// and `desktop_item` on the desktop and the board (tools/
    /// test_desktop_announce_rs.py), replayed through the port's event task
    /// with the Bridge and its announcements on a new game's save: the
    /// sounds, each line `DispInfo` hands `ChangeInfo` (length and hash), the
    /// frames of the window, its polls, its close and the instruction's end,
    /// and every save byte it changed.
    #[test]
    fn announcements_match_the_game() {
        use piney_data::volume::Volume::{Inf, InfJp, Mut, MutJp, Out, OutJp, Qua, QuaJp};
        for (volume, suffix, cases) in [
            (InfJp, "_jp", 135),
            (MutJp, "_mut_jp", 143),
            (OutJp, "_out_jp", 159),
            (QuaJp, "_qua_jp", 160),
            (Inf, "", 159),
            (Mut, "_mut", 160),
            (Out, "_out", 160),
            (Qua, "_qua", 160),
        ] {
            announcements_of(volume, suffix, cases);
        }
    }

    fn announcements_of(volume: piney_data::volume::Volume, suffix: &str, cases: usize) {
        use piney_event::ir::{Block, Event as Script, GameText, Op};
        use piney_event::state::ScriptSave as _;
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let Some(iso) = check_disc(volume) else { return };
        let text = std::fs::read_to_string(root.join(format!("tests/announce_fixture{suffix}.txt"))).unwrap();
        // An event of the volume's own main story, which the pass walks
        // (Infection's 1, Mutation's 101, ...).
        let number = 100 * (volume.number() - 1) as u16 + 1;
        let mut disc = Iso::open(&iso).unwrap();
        // The game's new game as the harness makes it (the boot's save,
        // NewGame(1), NewGame(0)), without the volume's start event.
        let init = piney_desktop::InitText::from_disc(&mut disc).unwrap();
        let mut base = SaveState::fresh_with(&init);
        piney_fieldui::newgame::new_game_on(&mut base, &mut disc, false).unwrap();
        let started = piney_rules::Hook::GameStarted(piney_rules::hook::GameStarted { carried: false });
        base.rules.tell(volume, &started, &mut base.save);
        let ann = Announcements::from_disc(&mut disc).unwrap();
        let mut n = 0;
        for line in text.lines().filter(|l| l.starts_with("announce ")) {
            let parts: Vec<Vec<&str>> = line.split(" | ").map(|p| p.split_whitespace().collect()).collect();
            let num = |s: &str| s.parse::<i64>().unwrap();
            let head = &parts[0];
            let (kind, status, menu, poll) = (head[1], num(head[2]) as i32, num(head[3]) as i32, num(head[4]) as u32);
            let (a, b) = (num(head[5]) as i16, num(head[6]) as i16);
            let op = match kind {
                "gate" => Op::GateAddMsg { area: a },
                "member" => Op::MemberAddMsg { pc: a },
                _ => Op::DesktopItem { ty: a, id: b },
            };
            let script = piney_event::ir::Script {
                open: Vec::new(),
                blocks: vec![Block { tags: Vec::new(), conds: Vec::new(), ops: vec![op] }],
            };
            let event = Script { number, label: GameText::default(), script, messages: Vec::new(), parody: Vec::new() };
            let mut vm = Vm::new(Arc::new(Library::new(volume, [event])));
            let mut state = base.clone();
            let mut st = HostState { status, announcements: Some(ann.clone()), ..HostState::default() };
            let mut h = Rec {
                b: Bridge { target: Target::Setup(&mut state, None), st: &mut st },
                menu,
                poll,
                polls: 0,
                frame: 0,
                log: Vec::new(),
            };
            // Play (phase 4, then 5): the pass walks event 1 and plays it.
            vm.enable(4);
            let mut end = None;
            for f in 0..200 {
                h.frame = f;
                vm.frame(&mut h);
                if end.is_none() && h.b.save_ref().flags(i32::from(number)) & 1 != 0 {
                    end = Some(f);
                }
            }
            let first = h.log.first().map_or(0, |e| e.1);
            let at = |w: &str| h.log.iter().filter(|e| e.0 == w).map(|e| (e.1 - first).to_string()).collect::<Vec<_>>();
            let se: Vec<String> = h.log.iter().filter(|e| e.0 == "se").map(|e| e.2.to_string()).collect();
            assert_eq!(se, parts[1][1..], "{line}: sounds");
            let lines = h.b.st.announced.last().cloned().unwrap_or_default();
            let got: Vec<String> = (0..4)
                .flat_map(|i| match lines.get(i) {
                    Some(l) => [l.len().to_string(), fnv(l).to_string()],
                    None => ["-1".to_string(), "0".to_string()],
                })
                .collect();
            assert_eq!(got, parts[2][1..], "{line}: lines");
            let mut frames = [at("change"), at("check"), at("close")].concat();
            frames.push((end.expect("the instruction ends") - first).to_string());
            assert_eq!(frames, parts[3][1..], "{line}: frames");
            // DispInfo on the desktop: the fade menu asked for when none is
            // open, `dtMenu +0x10` set after the close (the port's
            // `dtmenu::open_message` and `desktop_message_done`).
            let req = if menu == -1 { "7" } else { "-1" };
            assert_eq!(parts[4][1..], [req, "1"], "{line}: dtMenu");
            let after = h.b.save_ref().bytes().to_vec();
            let diff: Vec<String> = base
                .save
                .bytes()
                .iter()
                .zip(&after)
                .enumerate()
                .filter(|(_, (x, y))| x != y)
                .flat_map(|(i, (_, y))| [i.to_string(), y.to_string()])
                .collect();
            assert_eq!(diff, parts[5][1..], "{line}: the save");
            n += 1;
        }
        assert_eq!(n, cases, "{suffix}");
    }

    /// The desktop with the movies `unlocked` (`dtStrList`'s first word)
    /// and the game cleared, stepped to OK on the Audio screen's first
    /// movie listed, until it plays; with the events so far. None without
    /// the disc.
    fn desktop_at_movie(unlocked: i32) -> Option<(DesktopMode, Pad, Vec<Event>)> {
        let iso = crate::check_image("infection");
        if !iso.exists() {
            eprintln!("infection.iso not present; skipped");
            return None;
        }
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let mut state = SaveState::fresh();
        state.save.set_i32(offset::DT_STR_LIST, unlocked);
        state.save.set_u8(offset::CLEAR_FLAG, 1);
        let mut mode = DesktopMode::new(iso, archive, state, false, None, false).unwrap();
        let mut pad = Pad::default();
        // Down to AUDIO, OK; down to Movie, OK; OK on the first movie.
        let presses = [
            (500, Buttons::DOWN),
            (510, Buttons::DOWN),
            (520, Buttons::DOWN),
            (540, Buttons::CROSS),
            (640, Buttons::DOWN),
            (660, Buttons::CROSS),
            (720, Buttons::CROSS),
        ];
        let mut events = Vec::new();
        let mut f = 0;
        while !mode.streaming() {
            let buttons = presses.iter().filter(|p| p.0 == f).fold(Buttons::NONE, |b, p| b | p.1);
            pad.read(&Raw { buttons, ..Raw::default() });
            mode.step(&pad);
            events.extend(mode.take_events());
            f += 1;
            assert!(f < 900, "no movie: {}", mode.title());
        }
        Some((mode, pad, events))
    }

    /// The movie's next frame, its events dropped, and its effects' draws
    /// on that step (the effects' and the particles').
    fn movie_step(mode: &mut DesktopMode, pad: &mut Pad) -> (Frame, usize) {
        pad.read(&Raw::default());
        let frame = mode.step(pad);
        mode.take_events();
        let fx = mode.movie.as_mut().and_then(|(p, _)| p.stream_mut().effects());
        let drawn = fx.map_or(0, |fx| fx.draws().0.len() + fx.draws().1.len());
        (frame, drawn)
    }

    /// The Audio screen's Movie 01 plays as a stream with the desktop held:
    /// `ccSndMoviePlayer` stops the music's sequence as it starts and plays
    /// it again once the movie is skipped, and the desktop takes over again.
    #[test]
    fn audio_movie_plays_as_a_stream() {
        // Movies 1 and 2 unlocked: OK plays the first.
        let Some((mut mode, mut pad, events)) = desktop_at_movie(0b11) else { return };
        assert!(events.contains(&Event::SqStop(0)), "{events:?}");
        assert_eq!(mode.frame_rate(), 2);
        let drawn = (0..60)
            .filter(|_| {
                pad.read(&Raw::default());
                let frame = mode.step(&pad);
                mode.take_events();
                !frame.cmds.is_empty()
            })
            .count();
        assert!(drawn > 30, "the movie drew {drawn} of 60 frames");
        // Cancel and START until it ends.
        let mut events = Vec::new();
        let mut n = 0;
        while mode.streaming() {
            let buttons = if n % 30 == 29 { Buttons::CIRCLE | Buttons::START } else { Buttons::NONE };
            pad.read(&Raw { buttons, ..Raw::default() });
            mode.step(&pad);
            events.extend(mode.take_events());
            n += 1;
            assert!(n < 20_000, "the movie does not end: {}", mode.title());
        }
        mode.step(&pad);
        events.extend(mode.take_events());
        assert!(events.contains(&Event::SqPlay(0)), "{events:?}");
        assert_eq!(mode.frame_rate(), piney_desktop::FRAME_RATE);
        assert!(mode.title().starts_with("desktop - "), "{}", mode.title());
    }

    /// Issue #53: Movie 13 (stream 16, `str0610`) opens on Kite gating in.
    /// Its task's cue 500 on step 2 is `effTransferStr`, which the stream's
    /// own effect system draws: `RequestStrPlay` starts `ccThEffectStr` for
    /// every stream, and the desktop's file list holds gcmn's
    /// `PARTICLE.CCS`. The rings come first, the swirl's particles after.
    #[test]
    fn audio_movie_draws_the_gate_in() {
        let Some((mut mode, mut pad, _)) = desktop_at_movie(1 << 12) else { return };
        assert!(mode.title().contains("stream 16 "), "{}", mode.title());
        let drawn: Vec<usize> = (0..60).map(|_| movie_step(&mut mode, &mut pad).1).collect();
        assert!(drawn[..2].iter().all(|&n| n == 0), "{drawn:?}");
        assert!(drawn[2..].iter().all(|&n| n > 0), "the transfer is not drawn: {drawn:?}");
    }

    /// Issue #54: Movie 16 (stream 18, `str9102`: Kite drains Skeith) names
    /// Kite, the backdrop and the bracelet's rings as `#` objects of
    /// `STR8000E.CCS` and `STR8001E.CCS`, which `ccSetFileListDesktop`
    /// keeps in memory as a field does. Its own files hold Skeith alone.
    #[test]
    fn audio_movie_draws_the_drain_s_resident_models() {
        let Some((mut mode, mut pad, _)) = desktop_at_movie(1 << 15) else { return };
        assert!(mode.title().contains("stream 18 "), "{}", mode.title());
        let mut files: std::collections::BTreeMap<String, usize> = Default::default();
        while mode.streaming() {
            let (frame, _) = movie_step(&mut mode, &mut pad);
            // The step it ends on is the desktop's again.
            if !mode.streaming() {
                break;
            }
            for c in &frame.cmds {
                if let piney_render::Cmd::Model(m) = c {
                    *files.entry(m.file.clone()).or_default() += 1;
                }
            }
        }
        let resident = ["str8000e", "str8001e"];
        assert!(resident.iter().all(|f| files.contains_key(*f)), "{files:?}");
        assert!(files.keys().all(|f| f == "str9102e" || resident.contains(&f.as_str())), "{files:?}");
    }

    /// Shots of the two movies at the reporters' moments, to
    /// `$PINEY_SHOTS` (/mnt/data/claude/scratch/i5354): Movie 13's steps
    /// 20 and 60 (#53), Movie 16's every 100th step (#54).
    #[test]
    #[ignore]
    fn audio_movie_shots() {
        let dir = std::env::var("PINEY_SHOTS").unwrap_or_else(|_| "/mnt/data/claude/scratch/i5354".into());
        std::fs::create_dir_all(&dir).unwrap();
        for (bit, name, steps) in [(12, "movie13", vec![20, 60]), (15, "movie16", (1..=10).map(|k| 100 * k).collect())]
        {
            let Some((mut mode, mut pad, _)) = desktop_at_movie(1 << bit) else { return };
            let data = mode.archive.clone();
            let mut gs = crate::render::headless(data).unwrap();
            for step in 1..=*steps.last().unwrap() {
                let (frame, _) = movie_step(&mut mode, &mut pad);
                gs.set_overlay(crate::mode::Mode::archive(&mode));
                gs.render(&frame);
                if steps.contains(&step) {
                    let (w, h) = gs.target_size();
                    let path = format!("{dir}/{name}-{step:04}.png");
                    std::fs::write(&path, piney_data::png::encode(w, h, &gs.read_back())).unwrap();
                    println!("{path}");
                }
            }
        }
    }

    /// The ML events are in Infection's script set and open in its play:
    /// ML-BLACKROSE-01 (event 401) opens once event 14 is done, on the
    /// desktop (`game_status` 2), and with Black Rose's friendship (row 15)
    /// at 50 its first block, which waits for the desktop's set-up
    /// (`phase >= 4`), sends mail 85. (With event 15 open, its block 2
    /// holds the pass, so every Infection event is marked done here.)
    #[test]
    fn black_rose_writes_when_friendly() {
        use piney_event::state::{DONE, ScriptSave as _};
        let iso = crate::check_image("infection");
        if !iso.exists() {
            return;
        }
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let run = |friendship: i16| {
            let mut state = SaveState::fresh();
            // Infection's story and side events all done, so none holds the
            // pass that walks the ML events after them.
            for e in 0..100 {
                state.save.update_flags(e, |f| f | DONE);
            }
            state.save.set_friendship(15, friendship);
            let mut mode = DesktopMode::new(iso.clone(), archive.clone(), state, true, None, false).unwrap();
            let mut pad = Pad::default();
            for f in 0..600 {
                let buttons = if f % 30 == 29 { Buttons::CROSS } else { Buttons::NONE };
                pad.read(&Raw { buttons, ..Raw::default() });
                mode.step(&pad);
            }
            assert!(mode.playing(), "the desktop is set up");
            match &mode.stage {
                Stage::Play(d) => d.state().save.mail(85),
                _ => unreachable!(),
            }
        };
        // Delivered (1), and seen by the desktop's mailer icon (2).
        assert_eq!(run(50), 2, "mail 85 delivered");
        assert_eq!(run(49), 0, "not below 50");
    }

    /// Pictures of the port's own two mails on Japan's Infection, for the eye:
    /// `$PINEY_SHOTS/mail-N.png`.
    #[test]
    #[ignore]
    fn port_mail_shots() {
        use piney_rules::hook::{DesktopEntered, Hook, MailSent};
        let dir = std::env::var("PINEY_SHOTS").expect("PINEY_SHOTS");
        let iso = crate::check_image("infection-jp");
        if !iso.exists() {
            eprintln!("infection-jp.iso not present; skipped");
            return;
        }
        let archive = Arc::new(Archive::new(Iso::open(&iso).unwrap().read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let mut state = SaveState::fresh();
        let mut config = piney_rules::Config::default();
        config.apply_line("rule unlisted_areas on").unwrap();
        state.rules.configure(&config);
        let volume = piney_data::volume::Volume::InfJp;
        state.rules.tell(volume, &Hook::MailSent(MailSent { mail: 4, play: true }), &mut state.save);
        state.rules.tell(
            volume,
            &Hook::DesktopEntered(DesktopEntered { first: true, areas: 1, ended: false }),
            &mut state.save,
        );
        let mut mode = DesktopMode::new(iso, archive.clone(), state, false, None, false).unwrap();
        let mut gs = crate::render::headless(archive).unwrap();
        let mut pad = Pad::default();
        // The mailer, past its notice, the newest mail; back, down, the next, and
        // down it.
        let (o, x, d) = (Buttons::CIRCLE, Buttons::CROSS, Buttons::DOWN);
        let presses =
            [(200, x), (300, x), (400, x), (500, x), (620, o), (700, d), (730, x), (840, d), (850, d), (860, d)];
        for f in 0..900 {
            let buttons = presses.iter().find(|p| p.0 == f).map_or(Buttons::NONE, |p| p.1);
            pad.read(&Raw { buttons, ..Raw::default() });
            let frame = mode.step(&pad);
            if f % 40 == 39 && f > 300 {
                gs.render(&frame);
                let (w, h) = gs.target_size();
                let png = piney_data::png::encode(w, h, &gs.read_back());
                std::fs::write(format!("{dir}/mail-{f:03}.png"), png).unwrap();
            }
        }
    }

    /// A new game on the desktop, the scripts running: event 1 delivers
    /// mails 4, 5 and 320 and locks every icon but the mailer; trying NEWS
    /// is refused; reading the three mails releases the locks.
    #[test]
    fn new_game_events_run_on_the_desktop() {
        let iso = crate::check_image("infection");
        if !iso.exists() {
            eprintln!("infection.iso not present; skipped");
            return;
        }
        let mut disc = Iso::open(iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let iso_path = crate::check_image("infection");
        let mut mode = DesktopMode::new(iso_path, archive, SaveState::fresh(), true, None, false).unwrap();
        // The setup: event 1's pass at phase 0 - streams 2 and 106, skipped
        // with cancel or START; two lines that wait for a press each - then
        // phase 2.
        let mut setup = 0;
        let mut pad = Pad::default();
        while !mode.playing() {
            let buttons = match setup % 30 {
                29 if mode.streaming() => Buttons::CIRCLE | Buttons::START,
                29 => Buttons::CROSS,
                _ => Buttons::NONE,
            };
            pad.read(&Raw { buttons, ..Raw::default() });
            mode.step(&pad);
            setup += 1;
            assert!(setup < 2000, "the setup does not end");
        }
        assert!(setup > 61, "{setup} frames: the lines waited for no one");
        fn helba_slot(book: &piney_rules::Book) -> u16 {
            piney_rules::bundled::old_worlds::slot(book).expect("Helba's mail has a slot")
        }
        fn desktop(m: &DesktopMode) -> &Desktop {
            match &m.stage {
                Stage::Play(d) => d,
                _ => unreachable!(),
            }
        }
        let save = &desktop(&mode).state().save;
        assert!([4, 5, 320].iter().all(|&m| save.mail(m) == 1), "mail delivered");
        let locked = mode.vm.as_ref().unwrap().operate();
        assert_ne!(locked, 0);

        let mut run = |mode: &mut DesktopMode, frames: std::ops::Range<u32>, presses: &[(u32, Buttons)]| {
            for f in frames {
                let buttons = presses.iter().filter(|p| p.0 == f).fold(Buttons::NONE, |b, p| b | p.1);
                pad.read(&Raw { buttons, ..Raw::default() });
                mode.step(&pad);
            }
        };
        // NEWS while locked: event 1 block 1 opens its window on the desktop
        // (Kite's line that the mail comes first): a first Cross finishes the typing,
        // a second closes it.
        run(&mut mode, 0..460, &[(400, Buttons::DOWN), (430, Buttons::CROSS)]);
        assert_eq!(mode.vm.as_ref().unwrap().operate(), locked);
        assert!(mode.st.shown.contains(&(1, 0)), "{:?}", mode.st.shown);
        assert_ne!(desktop(&mode).menu_state().0, -1, "the window is open");
        run(&mut mode, 460..510, &[(460, Buttons::CROSS), (490, Buttons::CROSS)]);
        assert_eq!(desktop(&mode).menu_state().0, -1, "the window has closed");
        // Up to the mailer, open it and read the four mails (the game's
        // three and the port's from Helba, the Old Worlds rule's, on top),
        // a toy rule hearing each read.
        mail_log();
        let mut config = piney_rules::Config::default();
        config.apply_line(&piney_rules::Config::line(MAIL_LOG.id, true)).unwrap();
        mode.save_state_mut().expect("the desktop's save").rules.configure(&config);
        let (c, o, d) = (Buttons::CROSS, Buttons::CIRCLE, Buttons::DOWN);
        let reads = [
            (510, Buttons::UP),
            (530, c),
            (570, c),
            (620, o),
            (640, d),
            (660, c),
            (710, o),
            (730, d),
            (750, c),
            (800, o),
            (820, d),
            (840, c),
            (890, o),
            (920, o),
        ];
        run(&mut mode, 510..980, &reads);
        let state = desktop(&mode).state();
        let save = &state.save;
        let helba = helba_slot(&state.rules) as usize;
        assert!([4, 5, 320, helba].iter().all(|&m| save.mail(m) >= 4), "mail read");
        let heard: Vec<(u16, Option<String>)> = state.rules.state(MAIL_LOG.id).unwrap().saved();
        let mut mails: Vec<u16> = heard.iter().map(|h| h.0).collect();
        mails.sort_unstable();
        mails.dedup();
        assert_eq!(mails, [4, 5, 320, helba as u16], "the reads the rule heard: {heard:?}");
        assert!(heard.iter().all(|(m, port)| (*m == helba as u16) == (port.as_deref() == Some("old_worlds/helba"))));
        assert_eq!(mode.vm.as_ref().unwrap().operate(), 0, "locks released");
    }

    /// A mod's mails with characters the font does not have, a line of 200
    /// letters and a title of 360, and one with nothing in it: read, paged
    /// through and answered.
    #[test]
    fn a_wild_mod_s_mails_can_be_read() {
        use crate::test_mods::{self, WILD};
        use piney_event::state::{DONE, ScriptSave as _};
        test_mods::load();
        let Some(iso) = check_disc(piney_data::volume::Volume::Inf) else { return };
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let mut state = SaveState::fresh();
        for e in 0..100 {
            state.save.update_flags(e, |f| f | DONE);
        }
        let mut config = piney_rules::Config::none_on();
        config.apply_line(&piney_rules::Config::line(WILD, true)).unwrap();
        state.rules.configure(&config);
        let mut mode = DesktopMode::new(iso, archive, state, true, None, false).unwrap();
        let mut pad = Pad::default();
        // `buttons` pressed every 50 frames until the desktop is `there`.
        let mut press = |mode: &mut DesktopMode, buttons: Buttons, there: &dyn Fn(&Desktop) -> bool| {
            for f in 0..2000 {
                match &mode.stage {
                    Stage::Play(d) if there(d) => return,
                    _ => {}
                }
                let buttons = if f % 50 == 10 { buttons } else { Buttons::NONE };
                pad.read(&Raw { buttons, ..Raw::default() });
                mode.step(&pad);
            }
            panic!("{buttons:?} does nothing");
        };
        fn tap(mode: &mut DesktopMode, buttons: Buttons) {
            let mut pad = Pad::default();
            for f in 0..20 {
                pad.read(&Raw { buttons: if f == 10 { buttons } else { Buttons::NONE }, ..Raw::default() });
                mode.step(&pad);
            }
        }
        let (x, o, down) = (Buttons::CROSS, Buttons::CIRCLE, Buttons::DOWN);
        press(&mut mode, x, &|_| true);
        // The session's word as the desktop comes up.
        let entered = piney_rules::hook::DesktopEntered { first: true, areas: 0, ended: false };
        mode.tell_rules(piney_data::volume::Volume::Inf, &piney_rules::Hook::DesktopEntered(entered));
        let slot = |mode: &DesktopMode, key: &str| {
            let Stage::Play(d) = &mode.stage else { unreachable!() };
            usize::from(d.state().rules.state(WILD).and_then(|r| r.mail_slot(key)).expect("delivered"))
        };
        let (empty, far) = (slot(&mode, ""), slot(&mode, "far"));
        // The newest mail first, the empty one; then the long one, paged to
        // its end and answered.
        press(&mut mode, x, &|d| d.mailer().open_mail() == Some(empty));
        press(&mut mode, o, &|d| d.state().save.mail(empty) >= 4);
        tap(&mut mode, down);
        press(&mut mode, x, &|d| d.mailer().open_mail() == Some(far));
        for _ in 0..60 {
            tap(&mut mode, down);
        }
        // To the question whether to send it, YES (its cursor begins on NO).
        press(&mut mode, x, &|d| d.mailer().reply_state().2 == 14);
        tap(&mut mode, down);
        press(&mut mode, x, &|d| d.state().save.mail(far) > 4);
    }
}
