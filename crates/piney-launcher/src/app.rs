//! The launcher's window: the Library (a row per volume, each in its own
//! colour, with its state and one action; a Play for the game's own
//! four-part selector when several are ready; discs added by the file
//! picker, a drop or the on-screen finder; a newer release, when one is
//! out), Database, Saves (a slot's save edited; [`saves`]), Settings (the game's settings by section, the save folder, the
//! update check; [`settings_page`]) and Logs and help. It reads a running build and
//! game on a short timer, and a gamepad or the keyboard moves a focus
//! through it ([`crate::nav`]) as the mouse or a touch does.

mod achievements_page;
mod database;
mod import;
mod licenses_page;
mod mods_page;
mod packs;
mod saves;
mod settings_page;
mod widgets;

pub(crate) use import::time_text;

use std::collections::BTreeSet;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use database::Database;
use gpui::{
    AnyElement, App, ClickEvent, Context, ExternalPaths, FocusHandle, FontWeight, IntoElement, KeyDownEvent,
    MouseButton, PathPromptOptions, ScrollHandle, SharedString, Task, Window, div, prelude::*, px, relative,
};
use import::Importer;
use mods_page::{Part, Which};
use piney_data::home::Places;
use piney_data::volume::{Region, Volume};
use piney_desktop::card::Take;
use piney_game::settings::{Key, Value};
use saves::SavePage;
use settings_page::Group;

use crate::config::{self, Config, Plan};
use crate::found::{self, game_mode};
use crate::frame;
use crate::job::{self, BuildJob, Busy, Converting, Lock, Outcome, Playing};
use crate::library::{AutoRebuild, Check, Library, State, Why};
use crate::logs::{self, Kind};
use crate::motif::motif;
use crate::nav::{self, Action, Pads};
use crate::options::Options;
use crate::report::{self, Facts};
use crate::theme;
use crate::update::{self, Release};

/// The newest log's lines a bug report carries, and the Help page shows.
const REPORT_LINES: usize = 40;
const SHOWN_LINES: usize = 12;
/// How often the gamepads are read.
const PAD_POLL: Duration = Duration::from_millis(20);
/// Lines of the disc finder a page turn moves.
const LIST_PAGE: isize = 8;

/// A window less high than this gets the compact page column, and one less
/// high than `SHORT_BELOW` (a Deck desktop scaled to 1.5) its pages closer
/// still, so the last is in sight.
const COMPACT_BELOW: f32 = 900.;
const SHORT_BELOW: f32 = 560.;

/// The pages, as the left column lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Library,
    Database,
    Achievements,
    Saves,
    Mods,
    Settings,
    Help,
    Licenses,
}

impl Page {
    const ALL: [Page; 8] = [
        Page::Library,
        Page::Database,
        Page::Achievements,
        Page::Saves,
        Page::Mods,
        Page::Settings,
        Page::Help,
        Page::Licenses,
    ];

    /// The page `--page` names.
    pub fn named(name: &str) -> Option<Page> {
        match name {
            "library" => Some(Page::Library),
            "database" => Some(Page::Database),
            "achievements" => Some(Page::Achievements),
            "saves" => Some(Page::Saves),
            // Its name up to 0.1.18.
            "mods" | "rules" => Some(Page::Mods),
            "settings" => Some(Page::Settings),
            "help" => Some(Page::Help),
            "licenses" => Some(Page::Licenses),
            _ => None,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Page::Library => "Library",
            Page::Database => "Database",
            Page::Achievements => "Achievements",
            Page::Saves => "Saves",
            Page::Mods => "Mods",
            Page::Settings => "Settings",
            Page::Help => "Logs and help",
            Page::Licenses => "Licenses",
        }
    }

    /// The page `by` places on in the column, kept within it.
    fn moved(self, by: isize) -> Page {
        let at = Page::ALL.iter().position(|&p| p == self).unwrap_or(0);
        Page::ALL[at.saturating_add_signed(by).min(Page::ALL.len() - 1)]
    }
}

/// A line for the player, and how it reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Banner {
    pub tone: Tone,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Good,
    Note,
    Bad,
}

fn banner(tone: Tone, text: impl Into<String>) -> Option<Banner> {
    Some(Banner { tone, text: text.into() })
}

/// What a build is for, as its panel says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JobKind {
    /// Discs were added: "Building the game from your discs".
    Discs,
    /// A new version's formats: "Updating the game data".
    Update,
}

/// A game running: one this window started, or one it found running
/// (started before the window was closed and opened again).
enum Game {
    Ours(Playing),
    Elsewhere,
}

/// What the focus can rest on: each a button, or a row's one action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    PlayAll,
    /// The region whose discs are shown.
    Region(Region),
    /// Build again after a failure, or build what is not built yet.
    TryAgain,
    AddDiscs,
    FindDiscs,
    Cancel,
    FailedLogs,
    Volume(Volume),
    /// A row of the game's settings, and a section's Reset to defaults
    /// with its question's two answers.
    Setting(Key),
    /// A key or button binding's Clear.
    Clear(Key),
    Reset(Group),
    ConfirmReset(Group),
    CancelReset,
    ChangeSaves,
    OpenSaves,
    ResetSaves,
    CopySaves,
    UseSaves,
    KeepSaves,
    /// Import saves from PCSX2: one part's (a Library row), or every
    /// part's (Settings, and beside Play .hack//).
    Import(Option<Volume>),
    Copy,
    GitHub,
    OpenLogs,
    OpenData,
    Repo,
    Releases,
    Issues,
    /// The newer release's page, and not being told of it again.
    UpdateGet,
    UpdateSkip,
    /// The update check on or off.
    UpdateCheck,
    /// Not the game's: whether the texture upscale row's controls are
    /// enabled.
    TextureUpscale,
    /// Not the game's: how many times larger (2-4) it makes each texture.
    TextureUpscaleScale,
    /// Not the game's: runs the texture upscale now.
    TextureUpscaleNow,
    KeepBuilding,
    StopAndClose,
    /// The Database page: a volume, a tab, the filter, the keywords'
    /// server, the search box, the list, the chosen row's Copy and its
    /// detail's links.
    DbVolume(Volume),
    DbTab(database::Tab),
    DbCategory,
    DbServer(piney_data::world::Server),
    DbPick(piney_codex::keywords::Slot),
    DbRandom,
    DbStories,
    DbSection(u8),
    DbSearch,
    DbList,
    DbCopy,
    DbLink(u8),
    /// The Recent tab: where the party is, an entry, Show more.
    DbHere,
    DbEntry(u16),
    DbMore,
    /// The Saves page: the pad's presses go to its own model.
    SaveEditor,
    /// The Mods page: a mod opened, its switch, its settings' Reset and its
    /// folder, back to all of them; a rule's switch, one of its own settings
    /// (rule, setting, by their places); every rule's Reset to defaults, a
    /// texture pack made a mod of, and the mods' folder.
    OpenMod(Which),
    SwitchMod(Which),
    ResetMod(Which),
    ModFolder(Which),
    ModsBack,
    Rule(u8),
    RuleSetting(u8, u8),
    RulesReset,
    AddPack,
    OpenMods,
    /// The Licenses page: a licence's share, the search box, the list, the
    /// chosen project's source and a piece of its licence.
    LicShare(u8),
    LicSearch,
    LicList,
    LicSource,
    LicText(u16),
    /// The Achievements page: one of a set's (set, achievement, by place).
    Achievement(u8, u8),
}

/// A page's parts, top to bottom. Each is a child of the page's scroll
/// view, so the one holding the focus is scrolled into sight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Block {
    /// A game is running, or a texture pack made a mod of: said for as long
    /// as it is.
    Playing,
    /// The build, or Play .hack// ([`Top`]).
    Top,
    Intro,
    /// The regions, when the player has more than one's discs.
    Regions,
    /// A newer release is out.
    Update,
    Banner,
    Volume(Volume),
    SettingsNote,
    /// A section's heading, then its rows.
    Heading(Group),
    Setting(Key),
    UpdateCheck,
    /// Not the game's.
    TextureUpscale,
    TextureUpscaleScale,
    Saves,
    SavesMove,
    ImportSaves,
    Report,
    Links,
    LogTail,
    Unwritable,
    /// The Database page: nothing built, its tabs, the volume (and the
    /// server), the keywords' address, the search, the list, the chosen
    /// row's heading and each section of its detail.
    DbNote,
    DbTabs,
    DbHeader,
    DbAddress,
    DbFilter,
    DbList,
    DbHead,
    DbSection(u8),
    /// The Recent tab: where the party is, an entry of the journal, and
    /// Show more.
    DbHere,
    DbEntry(u16),
    DbMore,
    /// The Saves page: the parts or the save's tabs, a slot or a row, and
    /// the save's Back and Save.
    SaveTop,
    SaveRow(u16),
    SaveFoot,
    /// The Mods page: its note, a part's heading and a mod's card; or the one
    /// that is open, with the way back over it, and its rules and settings.
    ModsNote,
    ModsPart(Part),
    ModCard(Which),
    ModsBack,
    ModHead(Which),
    Rule(u8),
    RuleSetting(u8, u8),
    /// The Licenses page: its note, the licences' shares, the search, the
    /// list, the chosen project and its licence in pieces.
    LicNote,
    LicShares,
    LicSearch,
    LicList,
    LicHead,
    LicText(u16),
    /// The Achievements page: how many the player has, a set's heading and
    /// one of the set's.
    AchievementsNote,
    AchievementSet(u8),
    Achievement(u8, u8),
}

/// Where the focus is: the page column, a Settings section listed under
/// it, the repository's link under it, or an item of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Focus {
    Pages,
    Section(Group),
    RepoLink,
    On(Target),
}

/// The window asked to close while a build runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Closing {
    /// The player is asked: keep building, or cancel and close.
    Asking,
    /// Cancelled; the window closes once the build has stopped.
    Stopping,
}

/// How long a good or plain notice stays.
const NOTICE: Duration = Duration::from_secs(8);

/// A change of save folder waiting for the player's word.
#[derive(Clone, Debug, PartialEq, Eq)]
struct SavesMove {
    to: Option<PathBuf>,
    plan: Plan,
}

pub struct Launcher {
    /// What Play runs: the executable, or the `.AppImage` it came in.
    program: PathBuf,
    places: Places,
    /// Why the data folder cannot be written, when it cannot.
    unwritable: Option<String>,
    library: Library,
    config: Config,
    page: Page,
    banner: Option<Banner>,
    job: Option<BuildJob>,
    /// What the running build is for: discs added, or an update.
    job_kind: JobKind,
    /// Whose build it is: a build is of one region.
    job_region: Region,
    /// Discs came while busy: one more build once the running one ends.
    build_again: bool,
    /// The last build's failure and its log.
    failed: Option<(String, PathBuf)>,
    game: Option<Game>,
    /// A texture pack being made a mod of.
    pack: Option<Converting>,
    /// What came of the last.
    pack_done: Option<Banner>,
    /// Not the game's: a Real-ESRGAN texture upscale running.
    upscale_job: Option<crate::upscale_job::UpscaleJob>,
    options: Options,
    saves_move: Option<SavesMove>,
    /// The section whose Reset to defaults is asking.
    confirm_reset: Option<Group>,
    /// The key binding waiting for the next key pressed.
    binding: Option<Key>,
    gpu: Option<String>,
    /// Whether the window was checked against its display ([`Launcher::fit_display`]).
    fitted: bool,
    gpu_rx: Option<Receiver<String>>,
    /// The newer release the start's check found, and the check's answer
    /// while it is awaited.
    update: Option<Release>,
    update_rx: Option<Receiver<Result<Option<Release>, String>>>,
    log: Option<File>,
    /// The pad's and keys' focus, the place it was last, and whether it is
    /// drawn (after a pad or key moves it, not after a click).
    focus: Focus,
    last_at: (usize, usize),
    show_focus: bool,
    /// The pad was the last input: its hints are shown.
    pad_input: bool,
    closing: Option<Closing>,
    /// The notice shown, and since when.
    shown_banner: Option<(Banner, Instant)>,
    pads: Pads,
    /// The Database page's volume, search and list.
    db: Database,
    /// The Licenses page's search and list.
    licenses: licenses_page::Licenses,
    /// The Achievements page's list of what is earned.
    achievements: achievements_page::Achievements,
    /// The disc or save folder finder, when open, and what it last said.
    finder: Option<found::List>,
    /// The save import's chooser, when open.
    importer: Option<Importer>,
    /// The Saves page's part, slot and the save being edited.
    save_page: SavePage,
    /// The mods switched off, by their ids.
    mods_off: BTreeSet<String>,
    /// The mod whose own view the Mods page shows.
    mod_open: Option<Which>,
    scroll: ScrollHandle,
    /// The Settings section last jumped to, and the page's scroll that
    /// put it at the top: it stays marked until the page moves.
    jumped: Option<(Group, f32)>,
    /// The sidebar's list, scrolled when the window is too short for it.
    side_scroll: ScrollHandle,
    list_scroll: ScrollHandle,
    keys: FocusHandle,
    _ticker: Task<()>,
    _pad_poll: Task<()>,
}

impl Launcher {
    pub fn new(
        program: PathBuf,
        places: Places,
        unwritable: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Launcher {
        let log =
            unwritable.is_none().then(|| logs::fresh(&places.logs(), Kind::Launcher).ok().map(|(_, f)| f)).flatten();
        let library = Library::load(places.clone());
        let options = Options::load(places.settings());
        let config = Config::load(&places);
        let update_rx = (config.check_for_updates && unwritable.is_none()).then(update::start);
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(report::gpu_line());
        });
        let ticker = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(150)).await;
                if this.update(cx, |this, cx| this.tick(cx)).is_err() {
                    break;
                }
            }
        });
        let pads = Pads::new();
        let pad_poll = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(PAD_POLL).await;
                if this.update_in(cx, |this, window, cx| this.poll_pads(window, cx)).is_err() {
                    break;
                }
            }
        });
        let keys = cx.focus_handle();
        window.focus(&keys, cx);
        // The system's close (the frame's, Alt+F4) asks first while a build runs.
        let me = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| me.update(cx, |this, cx| this.want_close(cx)).unwrap_or(true));
        let game = Lock::held(&places, Busy::Playing).then_some(Game::Elsewhere);
        let mut me = Launcher {
            program,
            places,
            unwritable,
            library,
            config,
            page: Page::Library,
            banner: None,
            job: None,
            job_kind: JobKind::Discs,
            job_region: Region::America,
            build_again: false,
            failed: None,
            game,
            pack: None,
            pack_done: None,
            upscale_job: None,
            options,
            saves_move: None,
            confirm_reset: None,
            binding: None,
            gpu: None,
            fitted: false,
            gpu_rx: Some(rx),
            update: None,
            update_rx,
            log,
            focus: Focus::Pages,
            last_at: (0, 0),
            show_focus: false,
            pad_input: false,
            closing: None,
            shown_banner: None,
            pads,
            db: Database::default(),
            licenses: licenses_page::Licenses::default(),
            achievements: achievements_page::Achievements::default(),
            finder: None,
            importer: None,
            save_page: SavePage::default(),
            mods_off: BTreeSet::new(),
            mod_open: None,
            scroll: ScrollHandle::new(),
            jumped: None,
            side_scroll: ScrollHandle::new(),
            list_scroll: ScrollHandle::new(),
            keys,
            _ticker: ticker,
            _pad_poll: pad_poll,
        };
        me.note(&format!("piney-apples {}, data folder {}", crate::version(), me.places.root.display()));
        me.mods_off = piney_mods::switched_off(&me.places.mods());
        for m in piney_mods::loaded() {
            me.note(&m.to_string());
        }
        me.pads.ignore();
        me.log_pads();
        if me.unwritable.is_none() {
            // Another window's build owns its partial files while it runs.
            if !Lock::held(&me.places, Busy::Building) {
                for r in Region::ALL {
                    job::remove_partial_build(&me.places.build(r));
                }
            }
            for v in Volume::PLAYED {
                let line = format!("{}: {:?}", v.name(), me.library.state(v));
                me.note(&line);
            }
            if me.game.is_some() {
                me.note("a game started earlier is running");
            } else {
                me.auto_rebuild(&Region::ALL);
            }
        }
        me.focus = me.first_focus();
        me
    }

    pub fn show(&mut self, page: Page) {
        self.go_to_page(page);
        self.focus = self.first_focus();
    }

    /// A line in the launcher's log.
    pub fn note(&mut self, line: &str) {
        if let Some(f) = &mut self.log {
            let _ = writeln!(f, "{line}");
            let _ = f.flush();
        }
    }

    /// The pads' connections and what the guard learnt, into the log.
    fn log_pads(&mut self) {
        for n in self.pads.take_notes() {
            self.note(&n);
        }
    }

    fn busy(&self) -> bool {
        self.job.is_some() || self.game.is_some() || self.pack.is_some()
    }

    fn card(&self) -> PathBuf {
        self.config.card(&self.places)
    }

    /// The newer release, unless the player skipped that version.
    fn shown_update(&self) -> Option<&Release> {
        self.update.as_ref().filter(|r| self.config.skip_version.as_deref() != Some(r.version.to_string().as_str()))
    }

    /// The launcher's own choices written; a failure said.
    fn store_config(&mut self) {
        if let Err(e) = self.config.store(&self.places) {
            self.banner = banner(Tone::Bad, format!("piney apples could not save its settings: {e}"));
        }
    }

    /// The region whose discs the Library shows: the one chosen while the
    /// player has a disc or a build of it, else the one they have.
    fn region(&self) -> Region {
        let have = self.library.regions();
        let chosen = Some(self.config.region).filter(|r| have.contains(r));
        chosen.or(have.first().copied()).unwrap_or(Region::America)
    }

    fn show_region(&mut self, r: Region) {
        if self.config.region != r {
            self.config.region = r;
            self.store_config();
        }
    }

    /// The first of `regions` whose build is another version's made again,
    /// from the remembered discs and the build itself; the regions after it
    /// follow once it is done.
    fn auto_rebuild(&mut self, regions: &[Region]) {
        for &r in regions {
            match self.library.auto_rebuild(r) {
                AutoRebuild::Nothing => self.note(&format!("auto rebuild, {r}: not needed")),
                AutoRebuild::Start(inputs) => {
                    self.note(&format!("auto rebuild, {r}: started from {} disc(s) and the build", inputs.len()));
                    self.start_build(r, inputs, JobKind::Update);
                    return;
                }
                AutoRebuild::Waiting(missing) => {
                    let names: Vec<&str> = missing.iter().map(|v| v.name()).collect();
                    self.note(&format!("auto rebuild, {r}: waiting for {}", names.join(", ")));
                    self.banner = banner(
                        Tone::Bad,
                        format!(
                            "piney apples was updated and the game must be made again, but these discs are not where they were: {}. Point at them again.",
                            names.join(", ")
                        ),
                    );
                }
            }
        }
    }

    /// The timer: a build's and a game's end noticed, the adapter's line
    /// taken when it comes.
    fn tick(&mut self, cx: &mut Context<Self>) {
        let mut changed = self.job.is_some();
        // A good or plain notice goes after a while; a problem stays.
        match (&self.banner, &self.shown_banner) {
            (Some(b), Some((was, since))) if b == was => {
                if b.tone != Tone::Bad && since.elapsed() > NOTICE {
                    self.banner = None;
                    changed = true;
                }
            }
            (Some(b), _) => self.shown_banner = Some((b.clone(), Instant::now())),
            (None, _) => self.shown_banner = None,
        }
        changed |= self.db.poll();
        changed |= self.poll_import();
        changed |= self.save_page.poll();
        changed |= self.page == Page::Achievements && self.achievements.poll(&self.places);
        if let Some(line) = self.gpu_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.gpu = Some(line);
            self.gpu_rx = None;
            changed = true;
        }
        if let Some(answer) = self.update_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.update_rx = None;
            match answer {
                Ok(Some(r)) => {
                    self.note(&format!("update check: {} is out ({})", r.version, r.url));
                    self.update = Some(r);
                    changed = true;
                }
                Ok(None) => self.note("update check: this is the newest version"),
                Err(e) => self.note(&format!("update check failed: {e}")),
            }
        }
        if let Some(outcome) = self.job.as_mut().and_then(BuildJob::finished) {
            let log = self.job.take().map(|j| j.log).unwrap_or_default();
            self.library.reload_build();
            if self.page == Page::Saves {
                self.open_saves();
            }
            self.note(&format!("build ended: {outcome:?}"));
            self.banner = match &outcome {
                Outcome::Done => banner(Tone::Good, "The game is ready."),
                Outcome::Cancelled => banner(Tone::Note, "Build cancelled; the game is as it was before."),
                // Said in the build's panel, with Try again.
                Outcome::Failed(_) => None,
            };
            let done = outcome == Outcome::Done;
            let again = std::mem::take(&mut self.build_again) && done;
            if !done {
                self.show_region(self.job_region);
            }
            self.failed = match outcome {
                Outcome::Failed(e) => Some((e, log)),
                _ => None,
            };
            if again {
                self.build_library();
            } else if done && self.job_kind == JobKind::Update {
                let next = Region::ALL.iter().position(|&r| r == self.job_region).map_or(0, |i| i + 1);
                self.auto_rebuild(&Region::ALL[next..]);
            }
        }
        // Not the game's: a Real-ESRGAN texture upscale running. Its own
        // `changed`, not folded into the build job's: an upscale can run
        // with no build of its own going, and still wants its bar to move
        // every tick on its own.
        if let Some(outcome) = self.upscale_job.as_mut().and_then(crate::upscale_job::UpscaleJob::finished) {
            self.upscale_job = None;
            self.banner = match &outcome {
                Outcome::Done => banner(Tone::Good, "Textures upscaled. Turn the mod on from the Mods page."),
                Outcome::Cancelled => None,
                Outcome::Failed(e) => banner(Tone::Bad, format!("Texture upscale failed: {e}")),
            };
            changed = true;
        } else if let Some(job) = &self.upscale_job {
            let line = job.snapshot().line;
            if !line.is_empty() {
                self.banner = banner(Tone::Note, line);
            }
            changed = true;
        }
        changed |= self.poll_pack();
        match &mut self.game {
            Some(Game::Ours(p)) => {
                if let Ok(Some(status)) = p.child.try_wait() {
                    let (name, log) = (playing_name(p.volume), p.log.clone());
                    self.game_ended();
                    self.note(&format!("{name} closed: {status}"));
                    if !status.success() {
                        self.banner = banner(
                            Tone::Bad,
                            format!(
                                "{name} closed with an error. Its log is kept ({}); Logs and help has the bug report.",
                                file_name(&log)
                            ),
                        );
                    }
                    changed = true;
                }
            }
            Some(Game::Elsewhere) if !Lock::held(&self.places, Busy::Playing) => {
                self.game_ended();
                self.note("the game started earlier closed");
                self.banner = None;
                self.auto_rebuild(&Region::ALL);
                changed = true;
            }
            _ => {}
        }
        if changed {
            cx.notify();
        }
    }

    fn game_ended(&mut self) {
        self.game = None;
        // The game writes the options as its menus change them.
        self.options = Options::load(self.places.settings());
        if std::mem::take(&mut self.build_again) {
            self.build_library();
        }
    }

    fn start_build(&mut self, r: Region, inputs: Vec<PathBuf>, kind: JobKind) {
        // No images and nothing built: nothing to make. Images missing
        // with a build: the builder makes it again from itself.
        if self.busy() || inputs.is_empty() && !self.library.any_built(r) {
            return;
        }
        if Lock::held(&self.places, Busy::Building) {
            self.note("build not started: another window's build is running");
            self.banner = banner(
                Tone::Note,
                "Another piney apples window is building the game. Wait for it to finish, then open this one again.",
            );
            return;
        }
        match BuildJob::start(&self.program, &self.places, r, inputs) {
            Ok(j) => {
                self.note(&format!("{r} build started, log {}", j.log.display()));
                self.job_region = r;
                self.failed = None;
                self.job = Some(j);
                self.job_kind = kind;
            }
            Err(e) => self.failed = Some((format!("the build could not start: {e}"), PathBuf::new())),
        }
    }

    /// Not the game's: a texture upscale of every disc that is built (IMOQ,
    /// whichever regions), if `piney-texpack` is beside this program.
    fn start_texture_upscale(&mut self) {
        let exe_suffix = if cfg!(windows) { ".exe" } else { "" };
        let texpack_bin = self.program.with_file_name(format!("piney-texpack{exe_suffix}"));
        if !texpack_bin.exists() {
            self.note(&format!("texture upscale: no {} beside the program, skipped", texpack_bin.display()));
            return;
        }
        let discs: Vec<Volume> = Volume::ALL.into_iter().filter(|v| self.library.disc(*v).is_some()).collect();
        if discs.is_empty() {
            self.note("texture upscale: no disc built yet, skipped");
            return;
        }
        self.note("texture upscale: started");
        let scale = self.config.texture_upscale_scale;
        self.upscale_job = Some(crate::upscale_job::UpscaleJob::start(
            self.program.clone(),
            texpack_bin,
            self.places.clone(),
            scale,
            discs,
        ));
    }

    /// A region's one build, the shown region's first: every disc found, the
    /// build's own for the rest, one without the disc it needs beside it left out.
    /// Asked for while a build or a game runs, it comes once that ends: the
    /// builder cannot take a disc into a build already running. The other
    /// region's comes after it the same way.
    fn build_library(&mut self) {
        let wants = |r: &Region| self.library.wants_build(*r);
        let mut waiting = Region::ALL.to_vec();
        waiting.sort_by_key(|&r| r != self.region());
        waiting.retain(wants);
        let Some(&r) = waiting.first() else { return };
        if self.busy() {
            self.build_again = true;
            return;
        }
        let inputs = self.library.build_inputs(r);
        self.start_build(r, inputs, JobKind::Discs);
        self.build_again = self.job.is_some() && waiting.len() > 1;
    }

    /// Images the player gave (folders: their `.iso` files), each checked
    /// and said.
    pub fn add_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let mut said = Vec::new();
        let mut tone = Tone::Good;
        for path in expand(paths) {
            let added = self.library.add(&path);
            self.note(&format!("{}: {}", path.display(), added.message));
            match added.volume {
                Some(v) => self.show_region(v.region()),
                None => tone = Tone::Bad,
            }
            said.push(added.message);
        }
        for v in Volume::PLAYED {
            if let State::Wants(other) = self.library.state(v) {
                let other = other.name();
                said.push(format!("To build {}, add {other}'s disc too: its data is made with {other}'s.", v.name()));
                break;
            }
        }
        if self.job.is_some() || self.game.is_some() {
            said.push("It is built once the running build or game ends.".into());
        }
        // Adding discs builds the game: one shared copy for a region's.
        self.build_library();
        if !said.is_empty() {
            let b = Banner { tone, text: said.join(" ") };
            self.banner = Some(b);
        }
        cx.notify();
    }

    /// The system's own dialog (the XDG portal on Linux, the native one on
    /// Windows and macOS) for `what`. In the Deck's Game Mode, where those
    /// do not show usably, discs are found instead ([`crate::found`]).
    fn system_dialog(&mut self, what: Dialog, cx: &mut Context<Self>) {
        if game_mode() {
            if matches!(what, Dialog::Discs | Dialog::ScanFolder) {
                self.open_finder();
            }
            return;
        }
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: what == Dialog::Discs,
            directories: what != Dialog::Discs,
            multiple: what == Dialog::Discs,
            prompt: Some(what.prompt().into()),
        });
        cx.spawn(async move |this, cx| {
            let answer = rx.await;
            let _ = this.update(cx, |this, cx| {
                let failed = match answer {
                    Ok(Ok(Some(paths))) => {
                        this.dialog_answer(what, paths, cx);
                        None
                    }
                    // Closed without a choice.
                    Ok(Ok(None)) => None,
                    Ok(Err(e)) => Some(format!("{e:#}")),
                    Err(_) => Some("it closed without an answer".to_string()),
                };
                match failed {
                    Some(why) if what == Dialog::TexturePack => this.pack_dialog_failed(&why),
                    Some(why) => this.dialog_failed(&why),
                    None => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The dialog failed: said plainly, with the other way in.
    fn dialog_failed(&mut self, why: &str) {
        self.note(&format!("the system's file dialog failed: {why}"));
        self.banner = banner(
            Tone::Bad,
            format!("The system's file dialog did not open: {why}. Drop your disc images on this window instead."),
        );
    }

    fn dialog_answer(&mut self, what: Dialog, mut paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        match what {
            Dialog::Discs => self.add_paths(paths, cx),
            Dialog::ScanFolder => {
                if let Some(dir) = paths.pop() {
                    self.scan_folder(&dir, cx);
                }
            }
            Dialog::SaveFolder => {
                if let Some(dir) = paths.pop() {
                    self.move_saves_to(Some(dir));
                }
            }
            Dialog::TexturePack => {
                if let Some(dir) = paths.pop() {
                    self.add_pack(&dir);
                }
            }
        }
    }

    /// The .hack discs in `dir` and the folders in it, added; other images
    /// are only counted.
    fn scan_folder(&mut self, dir: &Path, cx: &mut Context<Self>) {
        let images = found::images_in(dir, 2);
        let hack = found::find(&[found::Place { dir: dir.to_path_buf(), depth: 2 }]);
        let others = images.len() - hack.len();
        self.note(&format!("scanned {}: {} image(s), {} .hack", dir.display(), images.len(), hack.len()));
        if hack.is_empty() {
            self.banner = banner(
                Tone::Bad,
                format!("No .hack disc in {} ({others} other disc image(s) there).", shown_path(dir)),
            );
            return;
        }
        self.add_paths(hack.into_iter().map(|f| f.path).collect(), cx);
        if others > 0
            && let Some(b) = &mut self.banner
        {
            b.text.push_str(&format!(" {others} other disc image(s) there were left alone."));
        }
    }

    /// The Deck's list of discs found in the usual places.
    fn open_finder(&mut self) {
        let list = found::List::search(self.program.parent());
        self.note(&format!("found {} .hack disc(s)", list.found.len()));
        self.finder = Some(list);
        self.list_scroll.scroll_to_item(0);
    }

    /// Volume `v` played, or (None) the game's own four-part selector.
    fn play(&mut self, v: Option<Volume>) {
        if self.busy() {
            return;
        }
        let name = playing_name(v);
        let region = v.map_or(self.region(), Volume::region);
        match job::play(&self.program, &self.places, region, v, &self.card(), &[]) {
            Ok(p) => {
                self.note(&format!("{name} started, log {}", p.log.display()));
                self.banner = None;
                self.game = Some(Game::Ours(p));
            }
            Err(e) => self.banner = banner(Tone::Bad, format!("{name} could not start: {e}")),
        }
    }

    /// The save folder to become `to` (None: the default), or the player
    /// asked first when there are saves to carry.
    fn move_saves_to(&mut self, to: Option<PathBuf>) {
        let from = self.card();
        let dest = to.clone().unwrap_or_else(|| self.places.memory_card());
        match config::plan(&from, &dest) {
            Err(e) => self.banner = banner(Tone::Bad, e),
            Ok(Plan::Switch) => self.set_save_folder(to),
            Ok(plan) => {
                self.saves_move = Some(SavesMove { to, plan });
                self.focus = Focus::On(Target::CopySaves);
            }
        }
    }

    fn set_save_folder(&mut self, to: Option<PathBuf>) {
        self.config.save_folder = to;
        self.saves_move = None;
        let shown = shown_path(&self.card());
        self.banner = match self.config.store(&self.places) {
            Ok(()) => banner(Tone::Good, format!("Saves now go to {shown}.")),
            Err(e) => banner(Tone::Bad, format!("The choice could not be kept: {e}")),
        };
        self.note(&format!("save folder: {}", self.card().display()));
    }

    /// The pending change's answer: copy then switch, switch, or keep.
    fn answer_saves_move(&mut self, t: Target) {
        let Some(m) = self.saves_move.take() else { return };
        match t {
            Target::CopySaves => {
                let to = m.to.clone().unwrap_or_else(|| self.places.memory_card());
                match config::copy_saves(&self.card(), &to) {
                    Ok(n) => {
                        self.note(&format!("copied {n} save file(s) to {}", to.display()));
                        self.set_save_folder(m.to);
                    }
                    Err(e) => self.banner = banner(Tone::Bad, format!("The saves could not be copied: {e}")),
                }
            }
            Target::UseSaves => self.set_save_folder(m.to),
            _ => self.banner = banner(Tone::Note, "The save folder is as it was."),
        }
        self.focus = Focus::On(Target::ChangeSaves);
    }

    /// The bug report's facts as they stand.
    fn facts(&self) -> Facts {
        let logs_dir = self.places.logs();
        let newest = [Kind::Game, Kind::Build]
            .into_iter()
            .filter_map(|k| logs::latest(&logs_dir, k))
            .max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
        let have = self.library.regions();
        let discs = Volume::PLAYED
            .iter()
            .filter(|v| v.region() == Region::America || have.contains(&v.region()))
            .map(|&v| {
                let given = match self.library.disc(v).map(|d| &d.check) {
                    Some(Check::Found(id)) => id.boot.clone(),
                    Some(Check::Moved) => "moved".into(),
                    Some(Check::Changed(m)) => m.clone(),
                    None => "none".into(),
                };
                format!("{} ({given}): {}", v.name(), state_text(&self.library.state(v)))
            })
            .collect();
        Facts {
            version: crate::version(),
            build: piney_game::version(),
            os: report::os_line(),
            gpu: self.gpu.clone().unwrap_or_else(|| "(still being looked up)".into()),
            discs,
            saves: self.card().display().to_string(),
            pads: self.pads.describe().lines().map(String::from).collect(),
            log_name: newest.as_deref().map(file_name).unwrap_or_default(),
            log_tail: newest.map(|p| logs::last_lines(&p, REPORT_LINES)).unwrap_or_default(),
        }
    }

    fn report_text(&self) -> String {
        let (home, user) = report::who();
        self.facts().text(home.as_deref(), user.as_deref())
    }

    /// The facts alone, for the bug form's System report.
    fn report_system(&self) -> String {
        let (home, user) = report::who();
        self.facts().system(home.as_deref(), user.as_deref())
    }
}

/// The focus: what each page holds, moving through it, and acting.
impl Launcher {
    fn blocks(&self) -> Vec<Block> {
        if self.unwritable.is_some() {
            return vec![Block::Unwritable];
        }
        let mut b = Vec::new();
        let banner = self.banner.is_some().then_some(Block::Banner);
        match self.page {
            Page::Library => {
                b.extend((self.game.is_some() || self.pack.is_some()).then_some(Block::Playing));
                b.extend(self.shown_update().map(|_| Block::Update));
                b.push(Block::Intro);
                b.extend((self.library.regions().len() > 1).then_some(Block::Regions));
                b.extend(self.top().map(|_| Block::Top));
                b.extend(banner);
                b.extend(self.region().played().map(Block::Volume));
            }
            Page::Database => {
                b.extend(banner);
                b.extend(self.database_blocks());
            }
            Page::Achievements => {
                b.extend(banner);
                b.extend(self.achievement_blocks());
            }
            Page::Saves => {
                b.extend(banner);
                b.extend(self.save_blocks());
            }
            Page::Mods => {
                b.extend(banner);
                b.extend(self.mods_blocks());
            }
            Page::Settings => {
                b.extend(banner);
                b.extend(self.settings_blocks());
            }
            Page::Help => {
                b.extend(banner);
                b.push(Block::Report);
                b.push(Block::Links);
                b.push(Block::LogTail);
            }
            Page::Licenses => {
                b.extend(banner);
                b.extend(self.licenses_blocks());
            }
        }
        b
    }

    fn targets(&self, b: Block) -> Vec<Target> {
        match b {
            Block::Top => match self.top() {
                Some(Top::Building) => vec![Target::Cancel],
                Some(Top::Failed) => vec![Target::TryAgain, Target::FailedLogs],
                Some(Top::NotBuilt) => vec![Target::TryAgain],
                Some(Top::PlayAll) => vec![Target::Import(None), Target::PlayAll],
                None => vec![],
            },
            Block::Intro if game_mode() => vec![Target::AddDiscs],
            Block::Intro => vec![Target::FindDiscs, Target::AddDiscs],
            Block::Regions => self.library.regions().into_iter().map(Target::Region).collect(),
            Block::Volume(v) => row_targets(v, &self.library.state(v)),
            Block::Heading(g) => self.heading_targets(g),
            Block::Setting(k) if settings_page::is_binding(k) => vec![Target::Setting(k), Target::Clear(k)],
            Block::Setting(k) => vec![Target::Setting(k)],
            Block::Update => vec![Target::UpdateGet, Target::UpdateSkip],
            Block::UpdateCheck => vec![Target::UpdateCheck],
            Block::TextureUpscale => vec![Target::TextureUpscale],
            Block::TextureUpscaleScale => vec![Target::TextureUpscaleScale, Target::TextureUpscaleNow],
            Block::Saves if game_mode() => vec![Target::ResetSaves],
            Block::Saves => vec![Target::ChangeSaves, Target::OpenSaves, Target::ResetSaves],
            Block::ImportSaves => vec![Target::Import(None)],
            Block::SavesMove => match self.saves_move.as_ref().map(|m| &m.plan) {
                Some(Plan::OfferCopy) => vec![Target::CopySaves, Target::UseSaves, Target::KeepSaves],
                _ => vec![Target::UseSaves, Target::KeepSaves],
            },
            Block::Report => vec![Target::Copy, Target::GitHub, Target::OpenLogs, Target::OpenData],
            Block::Links => vec![Target::Repo, Target::Releases, Target::Issues],
            Block::DbNote
            | Block::DbTabs
            | Block::DbHeader
            | Block::DbAddress
            | Block::DbFilter
            | Block::DbList
            | Block::DbHead
            | Block::DbSection(_)
            | Block::DbHere
            | Block::DbEntry(_)
            | Block::DbMore => self.database_targets(b),
            Block::SaveTop => vec![Target::SaveEditor],
            Block::SaveRow(_) | Block::SaveFoot => vec![],
            Block::ModsNote
            | Block::ModsPart(_)
            | Block::ModCard(_)
            | Block::ModsBack
            | Block::ModHead(_)
            | Block::Rule(_)
            | Block::RuleSetting(..) => self.mods_targets(b),
            Block::LicNote
            | Block::LicShares
            | Block::LicSearch
            | Block::LicList
            | Block::LicHead
            | Block::LicText(_) => self.licenses_targets(b),
            Block::Achievement(i, j) => vec![Target::Achievement(i, j)],
            Block::AchievementsNote | Block::AchievementSet(_) => vec![],
            Block::Playing | Block::Banner | Block::SettingsNote | Block::LogTail | Block::Unwritable => vec![],
        }
    }

    /// The page's targets as rows, and where `t` is among them.
    fn grid(&self) -> (Vec<Vec<Target>>, Vec<usize>) {
        let rows: Vec<Vec<Target>> = self.blocks().into_iter().map(|b| self.targets(b)).collect();
        let lens = rows.iter().map(Vec::len).collect();
        (rows, lens)
    }

    fn find(rows: &[Vec<Target>], t: Target) -> Option<(usize, usize)> {
        rows.iter().enumerate().find_map(|(r, row)| row.iter().position(|&x| x == t).map(|i| (r, i)))
    }

    /// Where the focus lands on entering the page: on the Library the Play
    /// for the selector, else the first volume ready, else Add discs; on
    /// the others their first item.
    fn first_focus(&self) -> Focus {
        if self.page == Page::Library && self.unwritable.is_none() {
            let top = self.targets(Block::Top);
            if let Some(&t) = top.iter().find(|&&t| t == Target::PlayAll).or(top.first()) {
                return Focus::On(t);
            }
            let first_ready = self.region().played().find(|&v| self.library.state(v) == State::Ready);
            return Focus::On(first_ready.map_or(Target::AddDiscs, Target::Volume));
        }
        let (rows, lens) = self.grid();
        // Settings and Mods: the first row, not a Reset or the way back.
        let row = |t: &&Target| matches!(t, Target::Setting(_) | Target::OpenMod(_) | Target::SwitchMod(_));
        let first_row = rows.iter().flatten().find(row);
        if let (Page::Settings | Page::Mods, Some(&t)) = (self.page, first_row) {
            return Focus::On(t);
        }
        match nav::clamp(&lens, (0, 0)) {
            Some((r, i)) => Focus::On(rows[r][i]),
            None => Focus::Pages,
        }
    }

    /// What the panel above the rows shows, if anything: the build while
    /// one runs, its failure, discs not built yet, else Play .hack// for
    /// two or more volumes ready (one is played from its row).
    fn top(&self) -> Option<Top> {
        if self.job.is_some() {
            Some(Top::Building)
        } else if self.failed.is_some() {
            Some(Top::Failed)
        } else if self.library.wants_build(self.region()) && self.game.is_none() {
            Some(Top::NotBuilt)
        } else {
            (self.library.ready(self.region()) >= 2).then_some(Top::PlayAll)
        }
    }

    /// Whether the focus is on `t` and drawn.
    fn lit(&self, t: Target) -> bool {
        self.show_focus && self.finder.is_none() && self.importer.is_none() && self.focus == Focus::On(t)
    }

    fn go_to_page(&mut self, page: Page) {
        self.page = page;
        // A Reset's question, or a wait for a key, does not outlive its page.
        self.confirm_reset = None;
        self.binding = None;
        self.jumped = None;
        self.mod_open = None;
        self.scroll.scroll_to_item(0);
        match page {
            Page::Database => self.open_database(),
            Page::Saves => self.open_saves(),
            Page::Achievements => {
                self.achievements.poll(&self.places);
            }
            _ => {}
        }
    }

    /// One press of the pad or a key.
    fn act(&mut self, a: Action, window: &mut Window, cx: &mut Context<Self>) {
        self.show_focus = true;
        if self.closing == Some(Closing::Asking) {
            match (a, self.focus) {
                (Action::Choose, Focus::On(t)) => self.activate(t, true, window, cx),
                (Action::Back, _) => self.activate(Target::KeepBuilding, true, window, cx),
                (Action::Left, _) => self.focus = Focus::On(Target::KeepBuilding),
                (Action::Right, _) => self.focus = Focus::On(Target::StopAndClose),
                _ => {}
            }
            cx.notify();
            return;
        }
        if self.finder.is_some() {
            self.act_in_finder(a, cx);
            cx.notify();
            return;
        }
        if self.importer.is_some() {
            self.act_in_importer(a, cx);
            cx.notify();
            return;
        }
        // A row waiting for a key: the pad's Back stops it, else the pad
        // waits too (a key press binds; `key_down`). One waiting for a
        // button takes the pad's next press instead (`poll_pads`).
        if let Some(k) = self.binding {
            if a == Action::Back && !settings_page::is_button(k) {
                self.binding = None;
            }
            cx.notify();
            return;
        }
        if self.page == Page::Saves && self.focus == Focus::On(Target::SaveEditor) && self.save_page.takes(a) {
            self.act_in_saves(a);
            cx.notify();
            return;
        }
        match (self.focus, a) {
            (_, Action::PrevPage | Action::NextPage) => {
                self.go_to_page(self.page.moved(if a == Action::PrevPage { -1 } else { 1 }));
                self.focus = Focus::Pages;
            }
            (Focus::Pages, Action::Down) if self.page.moved(1) == self.page => self.focus = Focus::RepoLink,
            (Focus::Pages, Action::Down) if self.page == Page::Settings => {
                self.focus = Group::all().next().map_or(Focus::Pages, Focus::Section);
            }
            (Focus::Pages, Action::Up | Action::Down) => {
                self.go_to_page(self.page.moved(if a == Action::Up { -1 } else { 1 }));
            }
            (Focus::Pages, Action::Right | Action::Choose) => self.focus = self.first_focus(),
            (Focus::Pages, _) => {}
            (Focus::Section(g), Action::Up | Action::Down) => {
                let groups: Vec<Group> = Group::all().collect();
                let at = groups.iter().position(|&x| x == g).unwrap_or(0);
                self.focus = match (a, at.checked_sub(1), groups.get(at + 1)) {
                    (Action::Up, Some(up), _) => Focus::Section(groups[up]),
                    (Action::Down, _, Some(&next)) => Focus::Section(next),
                    (Action::Down, _, None) => {
                        self.go_to_page(Page::Help);
                        Focus::Pages
                    }
                    _ => Focus::Pages,
                };
            }
            (Focus::Section(g), Action::Right | Action::Choose) => self.jump_to(g),
            (Focus::Section(_), Action::Back) => self.focus = Focus::Pages,
            (Focus::Section(_), _) => {}
            (Focus::RepoLink, Action::Choose) => cx.open_url(report::REPO),
            (Focus::RepoLink, Action::Up | Action::Back) => self.focus = Focus::Pages,
            (Focus::RepoLink, _) => {}
            (Focus::On(Target::ConfirmReset(_) | Target::CancelReset), Action::Back) => {
                self.answer_reset(Target::CancelReset);
            }
            (Focus::On(t), a) if self.page == Page::Database && self.db_act(t, a) => {}
            (Focus::On(t), a) if self.page == Page::Licenses && self.licenses_act(t, a) => {}
            (Focus::On(_), Action::Back) if self.close_mod() => {}
            (Focus::On(_), Action::Back) => self.focus = Focus::Pages,
            (Focus::On(t), Action::Choose) => self.activate(t, true, window, cx),
            (Focus::On(t), Action::Left | Action::Right) if settings_page::steps(t) => {
                self.change_option(t, Some(a == Action::Right));
            }
            (Focus::On(t), dir) => {
                let (rows, lens) = self.grid();
                let at = Self::find(&rows, t).or_else(|| nav::clamp(&lens, self.last_at));
                match at.and_then(|at| nav::step(&lens, at, dir)) {
                    Some((r, i)) => {
                        self.focus = Focus::On(rows[r][i]);
                        self.last_at = (r, i);
                        // The page's first child is its title.
                        self.scroll.scroll_to_item(if r == 0 { 0 } else { r + 1 });
                        // The sidebar's mark follows once the page has moved:
                        // the scroll is applied in the frame after this one.
                        cx.on_next_frame(window, |_, window, cx| cx.on_next_frame(window, |_, _, cx| cx.notify()));
                    }
                    None => self.focus = Focus::Pages,
                }
            }
        }
        if let Some(i) = self.side_item() {
            self.side_scroll.scroll_to_item(i);
        }
        cx.notify();
    }

    /// The sidebar's entry holding the focus, counted down its list: the
    /// pages, the Settings sections after Settings while it is the page
    /// (so no page after them is the page then).
    fn side_item(&self) -> Option<usize> {
        let page = |p: Page| Page::ALL.iter().position(|&x| x == p);
        match self.focus {
            Focus::Pages => page(self.page),
            Focus::Section(g) => Some(page(Page::Settings)? + 1 + Group::all().position(|x| x == g)?),
            Focus::RepoLink | Focus::On(_) => None,
        }
    }

    fn act_in_finder(&mut self, a: Action, cx: &mut Context<Self>) {
        let Some(list) = &mut self.finder else { return };
        match a {
            Action::Up => list.move_by(-1),
            Action::Down => list.move_by(1),
            Action::PrevPage => list.move_by(-LIST_PAGE),
            Action::NextPage => list.move_by(LIST_PAGE),
            Action::Choose => {
                let at = list.chosen;
                self.finder_add(at, cx);
            }
            Action::Back => self.finder = None,
            Action::Left | Action::Right => {}
        }
        if let Some(list) = &self.finder {
            self.list_scroll.scroll_to_item(list.chosen);
        }
    }

    /// The found disc at `at` added.
    fn finder_add(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(path) = self.finder.as_ref().and_then(|l| l.found.get(at)).map(|f| f.path.clone()) else { return };
        if let Some(l) = &mut self.finder {
            l.chosen = at;
        }
        self.add_paths(vec![path], cx);
    }

    /// `t` acted on, by the pad (`by_pad`) or a click. The system's file
    /// picker cannot be driven by a pad, so a pad gets the on-screen finder.
    fn activate(&mut self, t: Target, by_pad: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !by_pad {
            self.show_focus = false;
            self.pad_input = false;
        }
        self.focus = Focus::On(t);
        if self.binding.is_some_and(|k| t != Target::Setting(k)) {
            self.binding = None;
        }
        match t {
            Target::PlayAll => self.play(None),
            Target::Region(r) => self.show_region(r),
            Target::TryAgain => self.build_library(),
            Target::AddDiscs => self.system_dialog(Dialog::Discs, cx),
            Target::FindDiscs => self.system_dialog(Dialog::ScanFolder, cx),
            Target::Cancel => {
                if let Some(j) = &self.job {
                    j.cancel();
                }
            }
            Target::FailedLogs | Target::OpenLogs => open_folder(&self.places.logs(), cx),
            Target::OpenData => open_folder(&self.places.root, cx),
            Target::Volume(v) => match self.row_action(v) {
                Some((RowAction::Play, true)) => self.play(Some(v)),
                Some((_, true)) => self.system_dialog(Dialog::Discs, cx),
                _ => {}
            },
            Target::Setting(_) | Target::UpdateCheck | Target::TextureUpscale | Target::TextureUpscaleScale => {
                self.change_option(t, None);
            }
            Target::TextureUpscaleNow if !self.busy() && self.upscale_job.is_none() => self.start_texture_upscale(),
            Target::TextureUpscaleNow => {}
            Target::Rule(_) | Target::RuleSetting(..) => self.change_rule(t, None),
            Target::OpenMod(w) => self.open_mod(w),
            Target::SwitchMod(w) => self.switch_mod(w),
            Target::ResetMod(w) => self.reset_mod(w),
            Target::ModFolder(w) => self.open_mod_folder(w, cx),
            Target::ModsBack => {
                self.close_mod();
            }
            Target::RulesReset => self.reset_rules(),
            Target::AddPack if self.pack_can_be_added() => self.system_dialog(Dialog::TexturePack, cx),
            Target::AddPack => {}
            Target::OpenMods => open_folder(&self.places.mods(), cx),
            Target::Clear(k) if settings_page::is_button(k) => self.bind(k, Value::Button(None)),
            Target::Clear(k) => self.bind(k, Value::Key(None)),
            Target::Reset(_) | Target::ConfirmReset(_) | Target::CancelReset => self.answer_reset(t),
            Target::UpdateGet => {
                if let Some(r) = self.shown_update() {
                    cx.open_url(&r.url);
                }
            }
            Target::UpdateSkip => {
                if let Some(v) = self.shown_update().map(|r| r.version.to_string()) {
                    self.config.skip_version = Some(v);
                    self.store_config();
                    self.focus = self.first_focus();
                }
            }
            Target::ChangeSaves if self.game.is_none() => self.system_dialog(Dialog::SaveFolder, cx),
            Target::OpenSaves => open_folder(&self.card(), cx),
            Target::ResetSaves if self.game.is_none() && self.config.save_folder.is_some() => {
                self.move_saves_to(None);
            }
            Target::CopySaves | Target::UseSaves | Target::KeepSaves => self.answer_saves_move(t),
            Target::Import(part) if self.import_blocked().is_none() => {
                self.open_importer(part.map_or(Take::All { hint: None }, Take::Part));
            }
            Target::Import(_) => {}
            Target::ChangeSaves | Target::ResetSaves => {}
            Target::Copy => {
                let text = self.report_text();
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                self.banner = banner(Tone::Good, "The bug report is on the clipboard.");
            }
            Target::GitHub => {
                let url = report::issue_url("", &self.report_system());
                cx.open_url(&url);
            }
            Target::KeepBuilding => {
                self.closing = None;
                self.focus = Focus::On(Target::Cancel);
            }
            Target::StopAndClose => self.stop_and_close(window, cx),
            Target::DbVolume(_)
            | Target::DbTab(_)
            | Target::DbServer(_)
            | Target::DbPick(_)
            | Target::DbRandom
            | Target::DbStories
            | Target::DbSection(_)
            | Target::DbCategory
            | Target::DbSearch
            | Target::DbList
            | Target::DbCopy
            | Target::DbLink(_)
            | Target::DbHere
            | Target::DbEntry(_)
            | Target::DbMore => self.db_activate(t, cx),
            Target::LicShare(_) | Target::LicSearch | Target::LicList | Target::LicSource | Target::LicText(_) => {
                self.licenses_activate(t, cx);
            }
            // Rows to read: the focus only takes the page along.
            Target::SaveEditor | Target::Achievement(..) => {}
            Target::Repo => cx.open_url(report::REPO),
            Target::Releases => cx.open_url(report::RELEASES),
            Target::Issues => cx.open_url(report::ISSUES),
        }
        cx.notify();
    }

    /// Whether the window may close now: not while a build runs, which
    /// asks the player first.
    fn want_close(&mut self, cx: &mut Context<Self>) -> bool {
        // An import writing the save folder ends in a moment: not cut off.
        if self.importer.as_ref().is_some_and(Importer::running) {
            return false;
        }
        if self.job.is_none() || self.closing == Some(Closing::Stopping) {
            return true;
        }
        self.closing = Some(Closing::Asking);
        self.finder = None;
        self.focus = Focus::On(Target::KeepBuilding);
        self.show_focus = self.pad_input;
        cx.notify();
        false
    }

    /// The build cancelled, and the window closed once it has stopped (the
    /// old build stays as it was).
    fn stop_and_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(j) = &self.job {
            j.cancel();
        }
        self.closing = Some(Closing::Stopping);
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(100)).await;
                let stopped = this
                    .update(cx, |this, _| this.job.as_ref().is_none_or(|j| j.snapshot().outcome.is_some()))
                    .unwrap_or(true);
                if stopped {
                    let _ = cx.update(|window, _| window.remove_window());
                    break;
                }
            }
        })
        .detach();
    }

    /// The pads read: presses acted on while the window is in front and
    /// no game has the pad.
    fn poll_pads(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let in_front = window.is_window_active();
        let free = self.game.is_none();
        if !in_front || !free {
            self.pads.ignore();
            self.log_pads();
            return;
        }
        let acts = self.pads.poll(Instant::now());
        self.log_pads();
        // A row waiting for a button takes the pad's next press; its
        // presses do nothing else meanwhile.
        if self.binding.is_some_and(settings_page::is_button) {
            if self.buttons_for_binding(self.pads.pressed()) {
                self.pad_input = true;
                self.show_focus = true;
                cx.notify();
            }
            return;
        }
        for a in acts {
            self.pad_input = true;
            self.act(a, window, cx);
        }
    }

    fn key_down(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(k) = self.binding {
            if !e.is_held {
                self.pad_input = false;
                self.key_for_binding(k, &e.keystroke.key);
                cx.notify();
            }
            return;
        }
        let m = &e.keystroke.modifiers;
        let plain = !(m.control || m.alt || m.platform || m.function);
        let editing = self.page == Page::Saves
            && self.focus == Focus::On(Target::SaveEditor)
            && self.finder.is_none()
            && self.importer.is_none()
            && self.closing.is_none();
        if editing && plain && self.save_page.type_key(&e.keystroke.key, e.keystroke.key_char.as_deref()) {
            self.show_focus = true;
            self.pad_input = false;
            cx.notify();
            return;
        }
        let typing = matches!(self.page, Page::Database | Page::Licenses)
            && self.finder.is_none()
            && self.importer.is_none()
            && self.closing.is_none();
        let paste = m.control && e.keystroke.key == "v";
        if typing
            && paste
            && let Some(text) = cx.read_from_clipboard().and_then(|c| c.text())
        {
            match self.page {
                Page::Licenses => self.licenses_paste(&text),
                _ => self.db_paste(&text),
            }
            self.show_focus = true;
            cx.notify();
            return;
        }
        let (key, typed) = (&e.keystroke.key, e.keystroke.key_char.as_deref());
        let taken = typing
            && plain
            && match self.page {
                Page::Licenses => self.licenses_type(key, typed),
                _ => self.db_type(key, typed),
            };
        if taken {
            self.show_focus = true;
            cx.notify();
            return;
        }
        let Some(a) = Action::of_key(&e.keystroke.key) else { return };
        // A held key repeats a move, not a choice.
        if e.is_held && !matches!(a, Action::Up | Action::Down | Action::Left | Action::Right) {
            return;
        }
        if e.keystroke.modifiers.modified() {
            return;
        }
        self.pad_input = false;
        self.act(a, window, cx);
    }
}

/// The panel above the rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Top {
    Building,
    Failed,
    /// Discs added and not built (a build cancelled, or left at start).
    NotBuilt,
    PlayAll,
}

/// What a system dialog is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dialog {
    /// Disc images, several at once.
    Discs,
    /// A folder to look for discs in.
    ScanFolder,
    /// The save folder.
    SaveFolder,
    /// A texture pack made for PCSX2.
    TexturePack,
}

impl Dialog {
    fn prompt(self) -> &'static str {
        match self {
            Dialog::Discs => "Add",
            Dialog::ScanFolder => "Scan",
            Dialog::SaveFolder => "Use for saves",
            Dialog::TexturePack => "Add",
        }
    }
}

/// A row's one action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowAction {
    Play,
    /// Add its disc.
    Add,
    /// Point at its disc again.
    Find,
    /// Add the disc its data needs beside it.
    AddOther(Volume),
}

impl RowAction {
    fn label(self) -> SharedString {
        match self {
            RowAction::Play => "Play".into(),
            RowAction::Add => "Add disc".into(),
            RowAction::Find => "Find the disc".into(),
            RowAction::AddOther(v) => format!("Add {}'s disc", v.name()).into(),
        }
    }
}

impl Launcher {
    /// Whether volume `v` is being built now.
    fn building(&self, v: Volume) -> bool {
        let found = matches!(self.library.disc(v).map(|d| &d.check), Some(Check::Found(_)));
        let left_out = matches!(self.library.state(v), State::Wants(_));
        self.job.is_some() && self.job_region == v.region() && !left_out && (found || self.library.is_built(v))
    }

    /// Volume `v`'s action and whether it can be taken now; None while it
    /// is being played or built (a build is one for every disc, cancelled
    /// from its own line above the rows).
    fn row_action(&self, v: Volume) -> Option<(RowAction, bool)> {
        let playing = matches!(&self.game, Some(Game::Ours(p)) if p.volume == Some(v));
        if playing || self.building(v) {
            return None;
        }
        let free = !self.busy();
        Some(match self.library.state(v) {
            State::Ready => (RowAction::Play, free),
            // Built by the library's one build, not from the row.
            State::ReadyToBuild | State::NeedsRebuild(_) => return None,
            State::Wants(other) => (RowAction::AddOther(other), free),
            State::Moved(_) => (RowAction::Find, free),
            State::NoDisc => (RowAction::Add, free),
        })
    }
}

/// A volume row's targets: Import saves beside Play once it is built and
/// current, else its one action.
fn row_targets(v: Volume, state: &State) -> Vec<Target> {
    match state {
        State::Ready => vec![Target::Import(Some(v)), Target::Volume(v)],
        _ => vec![Target::Volume(v)],
    }
}

/// Folders given: their `.iso` files; files as they are.
fn expand(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths
        .into_iter()
        .flat_map(|p| {
            if p.is_dir() {
                let mut isos: Vec<PathBuf> = std::fs::read_dir(&p)
                    .into_iter()
                    .flatten()
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|f| f.extension().is_some_and(|x| x.eq_ignore_ascii_case("iso")))
                    .collect();
                isos.sort();
                isos
            } else {
                vec![p]
            }
        })
        .collect()
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A path as the window shows it: the home folder as `~` and the user's
/// name taken out, as the bug report has them. Every path on screen goes
/// through here.
fn shown_path(p: &Path) -> String {
    let (home, user) = report::who();
    report::scrub(&p.display().to_string(), home.as_deref(), user.as_deref())
}

/// What is being played, said.
fn playing_name(v: Option<Volume>) -> String {
    v.map_or_else(|| "the four-part selector".to_string(), |v| v.name().to_string())
}

/// A state, said on its row.
fn state_text(s: &State) -> SharedString {
    match s {
        State::NoDisc => "No disc".into(),
        State::Moved(_) => "Disc moved".into(),
        State::Wants(other) => format!("Needs {}'s disc too", other.name()).into(),
        State::ReadyToBuild | State::NeedsRebuild(Why::OtherDisc) => "Not built yet".into(),
        State::NeedsRebuild(Why::OtherVersion) => "Needs updating".into(),
        State::Ready => "Built".into(),
    }
}

fn state_tone(s: &State) -> gpui::Rgba {
    match s {
        State::Ready => theme::good(),
        State::ReadyToBuild | State::NeedsRebuild(_) => theme::accent(),
        State::Moved(_) | State::Wants(_) => theme::warn(),
        State::NoDisc => theme::muted_light(),
    }
}

/// How a button reads: the page's main action, or a quieter one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Primary,
    Secondary,
}

/// A button: `label`, lit on hover and when the focus is on it, `on` when
/// clicked or touched.
fn button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    enabled: bool,
    focused: bool,
    on: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    styled_button(id, label, Look::Primary, enabled, focused, on)
}

fn styled_button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    look: Look,
    enabled: bool,
    focused: bool,
    on: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let base = div()
        .id(id.into())
        .px_4()
        .py_1p5()
        .rounded_md()
        .text_size(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .border_2()
        .child(label.into());
    let rim = match (focused, look) {
        (true, _) => theme::focus(),
        (false, Look::Primary) => theme::clear(),
        (false, Look::Secondary) => theme::line_strong(),
    };
    let base = base.border_color(rim);
    match (enabled, look) {
        (true, Look::Primary) => base
            .bg(theme::accent())
            .text_color(theme::ink_light())
            .cursor_pointer()
            .hover(|s| s.bg(theme::accent_hover()))
            .on_click(on),
        (true, Look::Secondary) => {
            base.text_color(theme::ink_light()).cursor_pointer().hover(|s| s.bg(theme::hover())).on_click(on)
        }
        (false, _) => base.bg(theme::faint()).text_color(theme::muted_light()).border_color(theme::clear()),
    }
}

/// A panel: one flat surface with a 1px line round it.
fn panel() -> gpui::Div {
    div().bg(theme::tile()).border_1().border_color(theme::line()).rounded_md().text_color(theme::ink_light())
}

impl Launcher {
    /// The page column. A window under [`COMPACT_BELOW`] high (the Steam
    /// Deck's 800) spaces it tighter, so the pages, Settings' sections and
    /// the foot fit without the list scrolling.
    fn sidebar(&self, height: gpui::Pixels, cx: &mut Context<Self>) -> impl IntoElement {
        let (compact, short) = (height < px(COMPACT_BELOW), height < px(SHORT_BELOW));
        let by = |tight: f32, close: f32, open: f32| {
            px(if short {
                tight
            } else if compact {
                close
            } else {
                open
            })
        };
        let mut entries: Vec<AnyElement> = Vec::new();
        for p in Page::ALL {
            let current = p == self.page;
            let focused = current && self.show_focus && self.focus == Focus::Pages && self.finder.is_none();
            let entry = div()
                .id(SharedString::from(format!("page-{p:?}")))
                .px_4()
                .py(by(2., 6., 8.))
                .rounded_md()
                .text_size(px(16.))
                .cursor_pointer()
                .border_2()
                .border_color(if focused { theme::focus() } else { theme::clear() })
                .when(current, |d| d.bg(theme::accent()).font_weight(FontWeight::SEMIBOLD))
                .when(!current, |d| d.hover(|s| s.bg(theme::hover())))
                .mb(by(1., 4., 8.))
                .child(p.title())
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.show_focus = false;
                    this.go_to_page(p);
                    this.focus = this.first_focus();
                    cx.notify();
                }));
            entries.push(entry.into_any_element());
            if current && p == Page::Settings {
                entries.extend(self.section_links(compact, cx));
            }
        }
        div()
            .w(px(210.))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .px_4()
            .pt(px(if compact { 16. } else { 24. }))
            .bg(theme::column())
            .border_r_1()
            .border_color(theme::line())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .mb(by(8., 14., 32.))
                    .child(div().text_size(px(26.)).font_weight(FontWeight::SEMIBOLD).child("piney apples"))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme::muted_light())
                            .child("a native port of the .hack games"),
                    ),
            )
            // The list scrolls rather than push the foot off a short window.
            .child(
                div()
                    .id("pages")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.side_scroll)
                    .children(entries),
            )
            .children(self.pad_input.then(|| {
                div()
                    .px_3()
                    .mt_2()
                    .mb_2()
                    .flex()
                    .flex_col()
                    .text_size(px(12.))
                    .text_color(theme::muted_light())
                    .child("A  choose")
                    .child("B  back")
                    .children(
                        matches!(self.page, Page::Settings | Page::Saves | Page::Mods)
                            .then_some("Left / Right  change"),
                    )
                    .child("L1 / R1  pages")
            }))
            .child(self.repo_link(compact, cx))
            .child(
                div()
                    .px_3()
                    .mb_3()
                    .text_size(px(11.))
                    .text_color(theme::muted_light())
                    .child(format!("version {}", crate::version())),
            )
    }

    /// The repository's quiet link at the foot of the column.
    fn repo_link(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.show_focus && self.focus == Focus::RepoLink && self.finder.is_none();
        div()
            .id("repo-link")
            .mt(px(if compact { 4. } else { 8. }))
            .mb(px(if compact { 4. } else { 12. }))
            .px_3()
            .py(px(if compact { 4. } else { 6. }))
            .rounded_md()
            .flex()
            .flex_col()
            .cursor_pointer()
            .border_2()
            .border_color(if focused { theme::focus() } else { theme::clear() })
            .hover(|s| s.bg(theme::hover()))
            .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child("GitHub"))
            .child(div().text_size(px(12.)).text_color(theme::muted_light()).child("Toyz/piney_apples"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.show_focus = false;
                cx.open_url(report::REPO);
            }))
    }

    fn title_bar(&self) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .pt_5()
            .pb_3()
            .child(div().text_size(px(30.)).font_weight(FontWeight::SEMIBOLD).child(self.page.title()))
            .into_any_element()
    }

    fn block_view(&self, b: Block, cx: &mut Context<Self>) -> AnyElement {
        match b {
            Block::Playing => self.playing_view(),
            Block::Top => self.top_view(cx),
            Block::Intro => self.intro_view(cx),
            Block::Regions => self.regions_view(cx),
            Block::Banner => self.banner_view(),
            Block::Volume(v) => self.volume_row(v, cx),
            Block::SettingsNote => self.settings_note(),
            Block::Heading(g) => self.heading_view(g, cx),
            Block::Setting(k) => self.setting_row(k, cx),
            Block::Update => self.update_view(cx),
            Block::UpdateCheck => self.update_check_row(cx),
            Block::TextureUpscale => self.texture_upscale_row(cx),
            Block::TextureUpscaleScale => self.texture_upscale_scale_row(cx),
            Block::Saves => self.saves_view(cx),
            Block::SavesMove => self.saves_move_view(cx),
            Block::ImportSaves => self.import_row(cx),
            Block::Report => self.report_view(cx),
            Block::Links => self.links_view(cx),
            Block::LogTail => self.log_tail_view(),
            Block::Unwritable => self.unwritable_view(),
            Block::DbNote
            | Block::DbTabs
            | Block::DbHeader
            | Block::DbAddress
            | Block::DbFilter
            | Block::DbList
            | Block::DbHead
            | Block::DbSection(_)
            | Block::DbHere
            | Block::DbEntry(_)
            | Block::DbMore => self.database_view(b, cx),
            Block::SaveTop | Block::SaveRow(_) | Block::SaveFoot => self.save_block_view(b, cx),
            Block::ModsNote => self.mods_note(cx),
            Block::ModsPart(p) => self.mods_part(p, cx),
            Block::ModCard(w) => self.mod_card(w, cx),
            Block::ModsBack => self.mods_back(cx),
            Block::ModHead(w) => self.mod_head(w, cx),
            Block::Rule(i) => self.rule_row(i, cx),
            Block::RuleSetting(i, j) => self.rule_setting_row(i, j, cx),
            Block::LicNote
            | Block::LicShares
            | Block::LicSearch
            | Block::LicList
            | Block::LicHead
            | Block::LicText(_) => self.licenses_view(b, cx),
            Block::AchievementsNote => self.achievements_note(),
            Block::AchievementSet(i) => self.achievement_set(i),
            Block::Achievement(i, j) => self.achievement_row(i, j),
        }
    }

    /// A button for target `t`, clicked as the pad chooses it.
    fn target_button(
        &self,
        t: Target,
        label: impl Into<SharedString>,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.looked_button(t, label, Look::Primary, enabled, cx)
    }

    fn looked_button(
        &self,
        t: Target,
        label: impl Into<SharedString>,
        look: Look,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let on = cx.listener(move |this, _: &ClickEvent, window, cx| this.activate(t, false, window, cx));
        styled_button(SharedString::from(format!("{t:?}")), label, look, enabled, self.lit(t), on).into_any_element()
    }

    fn banner_view(&self) -> AnyElement {
        let Some(b) = &self.banner else { return div().into_any_element() };
        banner_line(b)
    }

    /// A newer release: its page, or not being told of it again.
    fn update_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(r) = self.shown_update() else { return div().into_any_element() };
        panel()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .px_4()
            .py_3()
            .border_color(theme::accent())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("piney apples {} is out", r.version)),
                    )
                    .child(div().text_size(px(13.)).text_color(theme::muted_light()).child(format!(
                        "You have {}. Download it from its release page and put it in place of this program; piney-apples-data beside it, with your game and saves, stays as it is.",
                        crate::version()
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap_2()
                    .child(self.target_button(Target::UpdateGet, "Get it", true, cx))
                    .child(self.looked_button(Target::UpdateSkip, "Skip this version", Look::Secondary, true, cx)),
            )
            .into_any_element()
    }

    fn playing_view(&self) -> AnyElement {
        if let Some(text) = self.pack_running() {
            let text = format!("{text} Play and the build wait until it is done.");
            return banner_line(&Banner { tone: Tone::Note, text });
        }
        let what = match &self.game {
            Some(Game::Ours(p)) => format!("Playing {}.", playing_name(p.volume)),
            _ => "A game started earlier is still running.".to_string(),
        };
        banner_line(&Banner {
            tone: Tone::Good,
            text: format!(
                "{what} Play, the build and Settings wait until it closes; closing this window leaves it running."
            ),
        })
    }

    fn intro_view(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .min_w_0()
                    .text_size(px(15.))
                    .text_color(theme::muted_light())
                    .child("Drop your .hack disc images (.iso) here, or add them: the four North American volumes, or the four Japanese ones."),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap_2()
                    .children(
                        (!game_mode())
                            .then(|| self.looked_button(Target::FindDiscs, "Scan a folder", Look::Secondary, true, cx)),
                    )
                    .child(self.target_button(
                        Target::AddDiscs,
                        if game_mode() { "Find discs" } else { "Add discs" },
                        true,
                        cx,
                    )),
            )
            .into_any_element()
    }

    /// The regions side by side, the one shown filled.
    fn regions_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let shown = self.region();
        let regions = self.library.regions().into_iter();
        let parts = regions.map(|r| self.db_segment(Target::Region(r), r.to_string(), r == shown, cx)).collect();
        div().flex().child(widgets::segmented(parts)).into_any_element()
    }

    /// The panel above the rows: the one build with its bar, step and
    /// Cancel; a failure with Try again; discs not built yet; else
    /// Play .hack//.
    fn top_view(&self, cx: &mut Context<Self>) -> AnyElement {
        match self.top() {
            Some(Top::PlayAll) => self.play_all_view(cx),
            Some(Top::Building) => self.building_view(cx),
            Some(Top::Failed) => self.failed_view(cx),
            Some(Top::NotBuilt) => self.not_built_view(cx),
            None => div().into_any_element(),
        }
    }

    /// The panel's frame: a strip of the volumes' colours (lit where `lit`
    /// says), a title and a line on the left, its buttons on the right.
    fn top_panel(
        &self,
        lit: impl Fn(Volume) -> bool,
        focused: bool,
        left: impl IntoElement,
        right: impl IntoElement,
    ) -> AnyElement {
        let bar = |v| div().h(px(4.)).flex_1().bg(if lit(v) { theme::volume(v) } else { theme::faint() });
        let stops: Vec<gpui::Div> = self.region().played().map(bar).collect();
        panel()
            .flex()
            .flex_col()
            .overflow_hidden()
            .border_2()
            .border_color(if focused { theme::focus() } else { theme::line() })
            .child(div().flex().gap_1().children(stops))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .px_5()
                    .py(px(9.))
                    .child(div().flex().flex_col().flex_1().min_w_0().child(left))
                    .child(div().flex().flex_none().gap_2().child(right)),
            )
            .into_any_element()
    }

    fn building_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(job) = &self.job else { return div().into_any_element() };
        let snap = job.snapshot();
        let part: Vec<Volume> = Volume::PLAYED.into_iter().filter(|&v| self.building(v)).collect();
        let overall = part.iter().map(|&v| snap.discs[v].fraction()).sum::<f32>() / part.len().max(1) as f32;
        // The disc being worked on: the last one started and not done.
        let now = part
            .iter()
            .rev()
            .find(|&&v| snap.discs[v].step.is_some() && snap.discs[v].fraction() < 1.0)
            .map(|&v| format!("{}: {}", v.name(), snap.discs[v].text()))
            .unwrap_or_else(|| "Starting".to_string());
        let title = match self.job_kind {
            JobKind::Discs => "Building the game from your discs",
            JobKind::Update => "Updating the game data",
        };
        let left = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).child(title))
            .child(
                div()
                    .h(px(6.))
                    .w_full()
                    .rounded_sm()
                    .bg(theme::faint())
                    .child(div().h_full().rounded_sm().w(relative(overall)).bg(theme::accent())),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::muted_light())
                    .truncate()
                    .child(format!("{:.0}%  {now}", 100.0 * overall)),
            );
        let cancel = self.looked_button(Target::Cancel, "Cancel", Look::Secondary, true, cx);
        self.top_panel(|v| part.contains(&v), self.lit(Target::Cancel), left, cancel)
    }

    fn failed_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let why = self.failed.as_ref().map(|(e, _)| e.clone()).unwrap_or_default();
        let left = div()
            .flex()
            .flex_col()
            .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).child("The build stopped"))
            .child(div().text_size(px(13.)).text_color(theme::muted_light()).child(shown_path(Path::new(&why))));
        let right = div()
            .flex()
            .gap_2()
            .child(self.looked_button(Target::FailedLogs, "Open log", Look::Secondary, true, cx))
            .child(self.target_button(Target::TryAgain, "Try again", !self.busy(), cx));
        let focused = self.lit(Target::TryAgain) || self.lit(Target::FailedLogs);
        self.top_panel(|v| self.library.state(v) == State::Ready, focused, left, right)
    }

    fn not_built_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let names: Vec<&str> = self
            .region()
            .played()
            .filter(|&v| matches!(self.library.state(v), State::ReadyToBuild | State::NeedsRebuild(_)))
            .map(Volume::name)
            .collect();
        let left = div()
            .flex()
            .flex_col()
            .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).child("Not built yet"))
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme::muted_light())
                    .child(format!("{}. One shared copy of the game holds all its parts.", names.join(", "))),
            );
        let build = self.target_button(Target::TryAgain, "Build", !self.busy(), cx);
        self.top_panel(|v| self.library.state(v) == State::Ready, self.lit(Target::TryAgain), left, build)
    }

    fn play_all_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let all = self.library.ready(self.region()) == 4;
        let lit = self.lit(Target::PlayAll);
        let left = div()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(if all { 26. } else { 20. }))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Play .hack//"),
            )
            .child(
                div().text_size(px(13.)).text_color(theme::muted_light()).child("Pick a part in the game's own menu."),
            );
        let play = button(
            "play-all",
            "Play",
            !self.busy(),
            lit,
            cx.listener(|this, _: &ClickEvent, window, cx| this.activate(Target::PlayAll, false, window, cx)),
        )
        .when(all, |b| b.px_8().py_2p5().text_size(px(19.)));
        let import = self.looked_button(
            Target::Import(None),
            "Import saves",
            Look::Secondary,
            self.import_blocked().is_none(),
            cx,
        );
        let right = div().flex().items_center().gap_2().child(import).child(play);
        let focused = lit || self.lit(Target::Import(None));
        self.top_panel(|v| self.library.state(v) == State::Ready, focused, left, right)
    }

    fn volume_row(&self, v: Volume, cx: &mut Context<Self>) -> AnyElement {
        let state = self.library.state(v);
        let disc = self.library.disc(v);
        let accent = theme::volume(v);
        let building = self.building(v);
        let playing = matches!(&self.game, Some(Game::Ours(p)) if p.volume == Some(v));
        let lit = self.lit(Target::Volume(v));
        let rimmed = lit || self.lit(Target::Import(Some(v)));
        let ready = state == State::Ready && !building;
        let quiet = state == State::NoDisc && !building;
        let detail = match disc.map(|d| (&d.check, &d.path)) {
            Some((Check::Found(id), path)) => format!("{} - {}", id.boot, file_name(path)),
            Some((Check::Moved, path)) => format!("{} - not found: {}", v.executable(), file_name(path)),
            Some((Check::Changed(m), _)) => m.clone(),
            None if self.library.is_built(v) => format!("{} - in the game", v.executable()),
            None => v.executable().to_string(),
        };
        // The state in words where it needs saying: built is said by the
        // lit bar and Play; the build's progress is in the panel above.
        let said = if playing {
            Some((SharedString::from("Playing"), theme::good()))
        } else if building {
            Some(("Building".into(), accent))
        } else if ready {
            None
        } else {
            Some((state_text(&state), state_tone(&state)))
        };
        let pill = said.map(|(text, mark)| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap_1p5()
                .px_2()
                .rounded_sm()
                .bg(gpui::Rgba { a: 0.16, ..mark })
                .child(div().size(px(7.)).rounded_full().bg(mark))
                .child(div().text_size(px(12.)).text_color(theme::ink_light()).child(text))
        });
        let action = self.row_action(v).map(|(a, enabled)| {
            let look = match a {
                RowAction::Play => Look::Primary,
                _ => Look::Secondary,
            };
            styled_button(
                SharedString::from(format!("row-{}", v.id())),
                a.label(),
                look,
                enabled,
                lit,
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.activate(Target::Volume(v), false, window, cx)
                }),
            )
        });
        // Beside Play: this part's saves brought over from PCSX2.
        let import = (state == State::Ready).then(|| {
            let free = self.import_blocked().is_none();
            self.looked_button(Target::Import(Some(v)), "Import saves", Look::Secondary, free, cx)
        });
        // A missing volume is quieter: its art and words dimmed, its
        // action at full strength.
        let dim = if quiet { 0.45 } else { 1.0 };
        div()
            .id(SharedString::from(format!("vol-{}", v.id())))
            .flex()
            .items_center()
            .h(px(86.))
            .rounded_md()
            .overflow_hidden()
            .bg(theme::tile())
            .border_2()
            .border_color(if rimmed { theme::focus() } else { theme::line() })
            .child(
                div()
                    .w(px(128.))
                    .h_full()
                    .flex_none()
                    .overflow_hidden()
                    .opacity(dim)
                    .border_r_1()
                    .border_color(theme::line())
                    .child(motif(v)),
            )
            // The bar is fully lit for a volume ready to play.
            .child(
                div()
                    .w(px(if ready { 5. } else { 3. }))
                    .h_full()
                    .flex_none()
                    .bg(accent)
                    .when(!ready, |d| d.opacity(0.35)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px_5()
                    .flex()
                    .flex_col()
                    .opacity(dim)
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap_3()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(accent)
                                    .child(format!("VOL. {}", v.number())),
                            )
                            .child(div().text_size(px(26.)).font_weight(FontWeight::SEMIBOLD).child(v.name())),
                    )
                    .child(div().flex().items_center().gap_3().min_w_0().children(pill).child(
                        div().min_w_0().text_size(px(12.)).text_color(theme::muted_light()).truncate().child(detail),
                    )),
            )
            .child(div().flex_none().pr_5().pl_2().flex().gap_2().justify_end().children(import).children(action))
            .into_any_element()
    }

    fn saves_move_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(m) = &self.saves_move else { return div().into_any_element() };
        let to = m.to.clone().unwrap_or_else(|| self.places.memory_card());
        let (from, to) = (shown_path(&self.card()), shown_path(&to));
        let (text, buttons) = match m.plan {
            Plan::OfferCopy => (
                format!("Your saves are in {from}. Copy them to {to}? The originals stay where they are."),
                vec![
                    (Target::CopySaves, "Copy my saves there"),
                    (Target::UseSaves, "Use it empty"),
                    (Target::KeepSaves, "Cancel"),
                ],
            ),
            _ => (
                format!(
                    "{to} already holds saves, so nothing is copied or overwritten. Your saves in {from} stay there. Play with the saves in {to}?"
                ),
                vec![(Target::UseSaves, "Use its saves"), (Target::KeepSaves, "Cancel")],
            ),
        };
        panel()
            .flex()
            .flex_col()
            .gap_2()
            .px_4()
            .py_3()
            .border_color(theme::warn())
            .child(div().text_size(px(14.)).child(text))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .children(buttons.into_iter().map(|(t, label)| self.target_button(t, label, true, cx))),
            )
            .into_any_element()
    }

    fn report_view(&self, cx: &mut Context<Self>) -> AnyElement {
        panel()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .child(div().text_size(px(15.)).child(
                "A bug report holds the version, your system and graphics card, your discs' ids, the save folder and the last lines of the newest log, with your home folder and user name taken out. Nothing is sent by the program: you read it, then post it yourself.",
            ))
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme::muted_light())
                    .truncate()
                    .child(format!("Data folder: {}", middle_cut(&shown_path(&self.places.root), 90))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(self.target_button(Target::Copy, "Copy bug report", true, cx))
                    .child(self.target_button(Target::GitHub, "Report on GitHub", true, cx))
                    .child(self.target_button(Target::OpenLogs, "Open logs folder", true, cx))
                    .child(self.target_button(Target::OpenData, "Open data folder", true, cx)),
            )
            .into_any_element()
    }

    fn links_view(&self, cx: &mut Context<Self>) -> AnyElement {
        panel()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .px_4()
            .py_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child("Toyz/piney_apples on GitHub"),
                    )
                    .child(
                        div().text_size(px(13.)).text_color(theme::muted_light()).child(
                            "New versions are on the Releases page. At start the program asks GitHub for the newest version number and nothing else (Settings turns it off); nothing is downloaded or sent.",
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap_2()
                    .child(self.looked_button(Target::Repo, "Repository", Look::Secondary, true, cx))
                    .child(self.looked_button(Target::Releases, "Releases", Look::Secondary, true, cx))
                    .child(self.looked_button(Target::Issues, "Issues", Look::Secondary, true, cx)),
            )
            .into_any_element()
    }

    fn log_tail_view(&self) -> AnyElement {
        let facts = self.facts();
        let tail = facts.log_tail[facts.log_tail.len().saturating_sub(SHOWN_LINES)..].to_vec();
        let (home, user) = report::who();
        panel()
            .flex()
            .flex_col()
            .p_4()
            .gap_1()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(if facts.log_name.is_empty() {
                "No log yet".to_string()
            } else {
                format!("The end of {}", facts.log_name)
            }))
            .children(tail.into_iter().map(|l| {
                let l = report::scrub(&l, home.as_deref(), user.as_deref());
                div().text_size(px(12.)).text_color(theme::muted_light()).whitespace_nowrap().truncate().child(l)
            }))
            .into_any_element()
    }

    fn unwritable_view(&self) -> AnyElement {
        let why = self.unwritable.clone().unwrap_or_default();
        let dir = self.places.root.parent().map(Path::to_path_buf).unwrap_or_default();
        panel().p_6().flex().flex_col().gap_3().max_w(px(640.)).child(
            div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child("piney apples cannot write beside itself"),
        ).child(div().text_size(px(15.)).child(format!(
            "It keeps the game it builds, your saves, settings and logs in a folder next to the program, and {} cannot be written to ({why}).",
            shown_path(&dir)
        ))).child(div().text_size(px(15.)).child(
            "Move the program to a folder you can write to, such as one in your home or Documents folder, and start it again.",
        ))
        .into_any_element()
    }

    /// The Deck's found discs, over the window.
    fn finder_view(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let list = self.finder.as_ref()?;
        let given = |p: &Path| {
            let real = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            Volume::PLAYED.iter().any(|&v| self.library.disc(v).is_some_and(|d| d.path == real))
        };
        let lines = list.found.iter().enumerate().map(|(i, f)| {
            let chosen = i == list.chosen;
            let added = given(&f.path);
            div()
                .id(SharedString::from(format!("found-{i}")))
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .py_1p5()
                .rounded_md()
                .cursor_pointer()
                .border_2()
                .border_color(if chosen { theme::focus() } else { theme::clear() })
                .when(chosen, |d| d.bg(theme::hover()))
                .hover(|s| s.bg(theme::hover()))
                .child(div().w(px(4.)).h(px(28.)).flex_none().bg(theme::volume(f.id.volume)))
                .child(
                    div()
                        .w(px(130.))
                        .flex_none()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(f.id.volume.name()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.))
                        .text_color(theme::muted_light())
                        .truncate()
                        .child(format!("{}  {:.1} GB  {}", f.id.boot, f.id.size as f64 / 1e9, shown_path(&f.path))),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(13.))
                        .text_color(if added { theme::good() } else { theme::muted_light() })
                        .child(if added { "Added" } else { "A to add" }),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.finder_add(i, cx);
                    cx.notify();
                }))
        });
        let looked: Vec<String> = list.looked.iter().map(|p| shown_path(p)).collect();
        let empty = list.found.is_empty().then(|| {
            div().flex().flex_col().gap_2().text_size(px(14.)).child("No .hack disc images were found.").child(
                div().text_color(theme::muted_light()).child(format!(
                    "Looked in: {}. In Desktop Mode, copy your .iso files to Downloads or an SD card, then come back.",
                    looked.join(", ")
                )),
            )
        });
        let close = cx.listener(|this, _: &ClickEvent, _, cx| {
            this.finder = None;
            cx.notify();
        });
        Some(
            div()
                .absolute()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(theme::scrim())
                .child(
                    panel()
                        .w(relative(0.82))
                        .max_w(px(920.))
                        .h(relative(0.8))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .p_5()
                        .child(div().text_size(px(22.)).font_weight(FontWeight::SEMIBOLD).child("Find discs"))
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(theme::muted_light())
                                .child("The .hack discs beside piney apples, in Downloads, Games, your home folder and on SD cards and USB drives."),
                        )
                        .child(
                            div()
                                .id("found-list")
                                .flex_1()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .overflow_y_scroll()
                                .track_scroll(&self.list_scroll)
                                .children(lines)
                                .children(empty),
                        )
                        .children(self.banner.as_ref().map(banner_line))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(div().text_size(px(12.)).text_color(theme::muted_light()).child("A  add     B  close"))
                                .child(button("found-close", "Close", true, false, close)),
                        ),
                )
                .into_any_element(),
        )
    }

    /// Asked when the window closes during a build.
    fn closing_view(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let closing = self.closing?;
        let (text, buttons) = match closing {
            Closing::Asking => (
                "A build is running. Close now and it is cancelled; the game stays as it was before the build.",
                vec![
                    (Target::KeepBuilding, "Keep building", Look::Primary),
                    (Target::StopAndClose, "Cancel the build and close", Look::Secondary),
                ],
            ),
            Closing::Stopping => ("Stopping the build, then closing...", vec![]),
        };
        Some(
            div()
                .absolute()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(theme::scrim())
                .child(
                    panel()
                        .max_w(px(560.))
                        .p_5()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child("Close piney apples?"))
                        .child(div().text_size(px(14.)).child(text))
                        .child(div().flex().gap_2().children(
                            buttons.into_iter().map(|(t, label, look)| self.looked_button(t, label, look, true, cx)),
                        )),
                )
                .into_any_element(),
        )
    }
}

/// `s` cut to `max` characters by taking out its middle, so both its start
/// and its end (the folder's name) show.
fn middle_cut(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        return s.to_string();
    }
    let keep = max.saturating_sub(3);
    let head: String = s.chars().take(keep / 2).collect();
    let tail: String = s.chars().skip(n - (keep - keep / 2)).collect();
    format!("{head}...{tail}")
}

fn banner_line(b: &Banner) -> AnyElement {
    let mark = match b.tone {
        Tone::Good => theme::good(),
        Tone::Note => theme::accent(),
        Tone::Bad => theme::bad(),
    };
    panel()
        .flex()
        .items_center()
        .gap_3()
        .px_4()
        .py_2()
        .child(div().w(px(6.)).h(px(22.)).flex_none().rounded_sm().bg(mark))
        .child(div().flex_1().min_w_0().text_size(px(15.)).child(b.text.clone()))
        .into_any_element()
}

/// The folder shown in the system's file manager (made first if need be).
fn open_folder(dir: &Path, cx: &mut App) {
    let _ = std::fs::create_dir_all(dir);
    cx.open_with_system(dir);
}

impl Launcher {
    /// Once the window knows its display (on Wayland only after it is
    /// shown): a window bigger than the display, as a scaled small screen
    /// gives, is made to fit it ([`crate::first_size`]'s share).
    fn fit_display(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.fitted || window.is_fullscreen() || window.is_maximized() {
            return;
        }
        let Some(screen) = window.display(cx).map(|d| d.bounds().size) else { return };
        self.fitted = true;
        let (sw, sh) = (f32::from(screen.width), f32::from(screen.height));
        let now = window.viewport_size();
        let (w, h) = (f32::from(now.width), f32::from(now.height));
        let (fw, fh) = crate::first_size(Some((sw, sh)));
        if w > sw || h > sh {
            window.resize(gpui::size(px(fw.min(w)), px(fh.min(h))));
        }
    }
}

impl Render for Launcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.fit_display(window, cx);
        let blocks: Vec<AnyElement> = std::iter::once(self.title_bar())
            .chain(self.blocks().into_iter().map(|b| self.block_view(b, cx)))
            .collect();
        let height = window.viewport_size().height;
        let framed = frame::drawn(window);
        // The edges resize where the window manager does not.
        let resizes = framed && cfg!(target_os = "linux");
        let me = cx.weak_entity();
        let bar = framed.then(|| {
            frame::title_bar(window, move |window, cx| {
                if me.update(cx, |this, cx| this.want_close(cx)).unwrap_or(true) {
                    window.remove_window();
                }
            })
        });
        let finder = self.finder_view(cx);
        let importer = self.importer_view(cx);
        let save_sheet = self.save_overlay(cx);
        let closing = self.closing_view(cx);
        div()
            .id("root")
            .track_focus(&self.keys)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| this.key_down(e, window, cx)))
            .on_modifiers_changed(cx.listener(|this, e: &gpui::ModifiersChangedEvent, _, cx| {
                if this.binding.is_some() {
                    this.modifiers_for_binding(&e.modifiers);
                    cx.notify();
                }
            }))
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .font_family(theme::FONT)
            .text_color(theme::ink_light())
            .bg(theme::page())
            .when(framed && !window.is_maximized(), |d| d.border_1().border_color(theme::line_strong()))
            .when(resizes, |d| {
                d.child(frame::resize_band()).on_mouse_move(|_, window, _| window.refresh()).on_mouse_down(
                    MouseButton::Left,
                    |e, window, _| {
                        frame::press(e.position, window);
                    },
                )
            })
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| match paths.paths() {
                _ if this.unwritable.is_some() => {}
                [dir] if this.page == Page::Mods && dir.is_dir() => this.add_pack(dir),
                paths => this.add_paths(paths.to_vec(), cx),
            }))
            .drag_over::<ExternalPaths>(|s, _, _, _| s.border_2().border_color(theme::focus()))
            .children(bar)
            .child(
                div().flex().flex_grow(1.0).min_h_0().child(self.sidebar(height, cx)).child(
                    div()
                        .id("page")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(if self.page == Page::Settings { 6. } else { 12. }))
                        .px_6()
                        .pb_6()
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .children(blocks),
                ),
            )
            .children(finder)
            .children(save_sheet)
            .children(importer)
            .children(closing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pages_in_turn() {
        assert_eq!(Page::Library.moved(1), Page::Database);
        assert_eq!(Page::Database.moved(1), Page::Achievements);
        assert_eq!(Page::Achievements.moved(1), Page::Saves);
        assert_eq!(Page::Saves.moved(1), Page::Mods);
        assert_eq!(Page::Mods.moved(1), Page::Settings);
        assert_eq!(Page::Help.moved(1), Page::Licenses);
        assert_eq!(Page::Licenses.moved(1), Page::Licenses);
        assert_eq!(Page::Library.moved(-1), Page::Library);
        assert_eq!(Page::Help.moved(-1), Page::Settings);
    }

    #[test]
    fn a_long_path_loses_its_middle() {
        assert_eq!(middle_cut("/short", 10), "/short");
        let cut = middle_cut("/mnt/data/somewhere/deep/piney-apples/piney-apples-data", 24);
        assert_eq!(cut, "/mnt/data/...apples-data");
        assert_eq!(cut.chars().count(), 24);
    }

    #[test]
    fn what_is_played() {
        assert_eq!(playing_name(None), "the four-part selector");
        assert_eq!(playing_name(Some(Volume::Mut)), "Mutation");
    }
}
