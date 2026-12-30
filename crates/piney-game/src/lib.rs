//! The game, run from the disc image or a build: [`run`], which piney-game's
//! `main` calls with its arguments (`[--iso PATH] [--mode MODE] [--shot
//! OUT.png ...]`, `--help` lists them) and piney-apples's game mode with its
//! build. One mode on the game's own clock (NTSC 59.94, a game frame every
//! `frameRate` vertical blanks), the pad read as `ccPad::Read` reads it and
//! each draw list drawn by the renderer ([`render`]) in a 512 x 448 frame
//! at 4:3. Modes: `game` (power-on), `desktop`, `world[:N]`, `field:N[/...]`,
//! `dungeon:N`, `story:N`, `test-card[:FILE]`, `loose:PATH`.
#![forbid(unsafe_code)]

mod deck;
mod extra;
mod figures;
mod host;
mod mode;
mod moves;
mod render;
mod session;
pub mod settings;
mod sound;
mod town_bench;

use crate::extra::frame_cap::FrameCap;
use crate::extra::texts::{Texts, Translated};
use crate::extra::{
    catch_up, console, convert, dvd, earned, export, fast, files, fullscreen, lines, logging, models, padlog, quit,
    rewind, sounds, states, tables, texts, webp,
};
use crate::mode::{area, desktop, launcher, loose, start, world};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_input::{Buttons, Pad, Raw};
use piney_render::{Assets, Gpu, Pcrtc, Presenter, Renderer};
use piney_sound::own::Recordings;
use piney_world::area::SceneTarget;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, OwnedDisplayHandle};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::mode::{Event, Mode, TestCard};
use crate::settings::{Key, Settings, Value};
use crate::sound::Audio;

pub use extra::stage;
pub use launcher::{BUILD, version};
pub use session::{Command, commands};

/// A disc as the game opens it: its data files, never its boot executable
/// ([`Iso::without_executable`]).
pub(crate) fn open_disc(path: impl AsRef<std::path::Path>) -> piney_data::Result<Iso> {
    Iso::open(path).map(Iso::without_executable)
}

/// The check image `work/DISC/DISC.iso` (there or not), with the port
/// data the game reads made beside it as the launcher makes it, when
/// missing ([`piney_build::image_data`]); one test at a time makes it.
#[cfg(test)]
pub(crate) fn check_image(disc: &str) -> PathBuf {
    static MAKING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let iso = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../work/{disc}/{disc}.iso"));
    if iso.exists() {
        let _one = MAKING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        piney_build::image_data(&mut piney_build::Gen::new(), &iso).unwrap_or_else(|e| panic!("{e}"));
    }
    iso
}

struct Display {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    presenter: Presenter,
}

/// The window's own console commands, after the mode's in `help`: a command,
/// two spaces or more, what it does. The settings' follow
/// ([`settings::console_help`]).
const APP_HELP: &str = "\
story N  the game again at event N's start
version  the build this game was made from (give it with a bug report)
pads  every gamepad seen: its names, ids, mapping, and which is read (give it with a bug report)
memory  what the game holds: the process, the GS's textures and files, the GPU's heap and adapter
import_card PATH  copy .hack saves from PCSX2 (a .ps2 card, a folder card, one save folder or a dhdataNN slot file) onto this card
pad_log [FILE|stop]  write this run since power-on (pads, console commands, the card it began with) for a bug report; --replay FILE plays it
settings  every setting as this run has it (the file's, a flag's or the console's); the console's changes last for the run
state_save [N]  keep the whole running game in save state slot N (0-9; the slot chosen without N), written to the game's states folder
state_load [N]  put the game back as slot N kept it, this run or an earlier one; play goes on exactly as it would have
state_slot [N]  choose the save state slot (F6 and F7 step it)
rewind_to F  put the game back as the rewind kept it after frame F (what letting go of the rewind does, kept in a pad log)
rules  every rule that may change play: on or off, its settings, what it does
rule ID [on|off]  a rule on or off for this run (a bundled one's Settings row); rule ID SETTING VALUE sets one of its own
mods [reload|watch] [on|off]  for making a mod: reload reads the mods' scripts again while the game runs, watch does so by itself when one is saved";

/// The window's console commands with the settings' live ones.
fn window_help() -> String {
    [APP_HELP, &settings::console_help()].join("\n")
}

struct App {
    mode: Box<dyn Mode>,
    /// `ccSystem::SetDisplayOffset`'s last (x, y): Adjust Screen's place
    /// for the picture.
    display_offset: (i32, i32),
    /// The run's settings (the file's, the flags' over them, the
    /// console's), and the picture's and window's as they stand: the
    /// deflicker, vsync, the cap on pictures a second, the frame buffer's
    /// scale (handed to the GS once it exists), the HUD's size (to each
    /// mode), fullscreen.
    run: Settings,
    /// The rules without a Settings row of their own: `settings.toml`'s
    /// `rule.` lines and the console's for this run.
    rule_lines: piney_rules::Config,
    /// The rules as the pad log last wrote them (None before power-on's).
    rules_logged: Option<piney_rules::Config>,
    screen: settings::Display,
    /// `settings.toml`, in a window: F11 and the window's size go there.
    settings_path: Option<PathBuf>,
    /// The window's size out of fullscreen as it is now (logical pixels).
    window_size: (u32, u32),
    /// When the next picture may begin, by the cap.
    next_picture: FrameCap,
    /// When the last picture was shown, for the cap.
    presented: Instant,
    deck: deck::Clock,
    journal: deck::journal::Journal,
    redraw_trace: Option<town_bench::live::Trace>,
    // Once the capture fills, defer GPU readback and writing until exit.
    finished_trace: Option<town_bench::live::Trace>,
    /// Held until the window's device exists.
    assets: Option<Assets>,
    renderer: Option<Box<dyn Renderer>>,
    /// The GPU the window's device is on, as `memory` and the log say it.
    adapter: Option<String>,
    win: Option<Display>,
    display: OwnedDisplayHandle,
    instance: Option<wgpu::Instance>,
    keyboard: piney_controls::Keyboard,
    /// The gamepads, gilrs's and our HID reader's as one ([`piney_controls::read`]).
    pads: piney_controls::Pads,
    /// The keys and which of the two is played with, for the rules' signs of
    /// buttons; whether anything has been pressed yet.
    hands: piney_rules::sign::Hands,
    hands_seen: bool,
    /// The mouse as the camera, and the player's sensitivity settings.
    mouse_camera: piney_controls::MouseCamera,
    tuning: piney_controls::Tuning,
    /// The window has the keys and the pointer; the pointer is held.
    focused: bool,
    pointer_held: bool,
    pad: Pad,
    last: Instant,
    /// The game's clock against the window's: the frames each redraw runs.
    pace: fast::Pace,
    /// Fast-forward: on or off, its settings, and the sound's pace.
    fast: fast::FastForward,
    /// Save states: the run's slots, their controls, and the line a save
    /// or a load leaves on the screen for a moment.
    states: states::Slots,
    state_controls: states::Controls,
    notice: Option<(String, Instant)>,
    /// What the player earns, as it is earned ([`earned`]).
    earned: Option<std::sync::mpsc::Receiver<piney_achievements::Earned>>,
    /// Rewind: its settings, the states kept, the rewind while it is held
    /// and the state it was let go on.
    rewind: rewind::Config,
    ring: rewind::Ring,
    rewinding: Option<rewind::Holding>,
    landing: Option<rewind::Back>,
    /// The frame a redraw stepped and has not drawn yet, and the last one
    /// drawn (a save state's picture).
    undrawn: catch_up::CatchUp,
    sound_pace: piney_sound::Pace,
    /// The game's sound, when there is an output device.
    audio: Option<Audio>,
    /// Every game frame's pad since power-on, and the card then; written
    /// out by `--pad-log FILE` or the console's `pad_log`.
    record: padlog::Record,
    /// `--replay FILE`: a pad log's pads and console commands, before the
    /// live pads take over.
    replay: std::collections::VecDeque<padlog::Step>,
    frame_no: u64,
    /// The debug console (F1), and what its `story N` restarts from.
    console: console::Console,
    iso: PathBuf,
    archive: Arc<Archive>,
    card: Option<PathBuf>,
    /// The disc's volume, named in the window's title.
    volume: piney_data::volume::Volume,
    /// Pad 0's motors (`ccPad`'s queue) and the gamepad's rumble.
    actuator: piney_input::actuator::Actuator,
    rumble: Option<piney_controls::Rumble>,
    /// Ctrl held, for the console's keys; Alt, for Alt+Enter.
    ctrl: bool,
    alt: bool,
    /// The mouse in the window, in pixels, for the console's scroll bar.
    mouse: (f64, f64),
    /// Escape's quit prompt while it is open (the game stands still).
    quit: Option<quit::QuitPrompt>,
    /// The prompt's OK: the window closes after this frame.
    exit: bool,
    /// How a game the launcher starts runs (its disc set when it starts).
    options: Options,
    /// No sound was asked for (`--mute`).
    mute: bool,
    /// The launcher is up: no volume is playing yet.
    launching: bool,
    /// Whether the mods' scripts have changed, for `mods watch`.
    watch: Option<piney_mods::Watch>,
}

impl App {
    /// A console line: `story N` restarts the game at a story start here;
    /// the rest go to the mode.
    fn console_line(&mut self, line: &str) -> String {
        let w: Vec<&str> = line.split_whitespace().collect();
        if w.first() == Some(&"pad_log") {
            return self.pad_log(w.get(1).copied());
        }
        if w.first() == Some(&"pads") {
            return self.pads.describe();
        }
        if w.first() == Some(&"version") {
            return launcher::version();
        }
        if w.first() == Some(&"memory") {
            return self.memory();
        }
        if w.first() == Some(&"settings") {
            return settings::TABLE
                .iter()
                .map(|s| format!("{} {}", s.name, s.say(self.run.get(s.key))))
                .collect::<Vec<_>>()
                .join("\n");
        }
        if let Some(s) = settings::TABLE.iter().find(|s| s.live && w.first() == Some(&s.name)) {
            if let Some(arg) = w.get(1) {
                match settings::console_value(s, arg) {
                    Ok(v) => self.set_live(s.key, v),
                    Err(e) => return e,
                }
            }
            return format!("{} {}", s.name, s.say(self.run.get(s.key)));
        }
        if let Some(&("rule" | "rules")) = w.first() {
            return self.rule_line(line);
        }
        if let ["mods", "watch", rest @ ..] = w.as_slice() {
            return self.watch_mods(rest.first() != Some(&"off"));
        }
        if w.first() == Some(&"import_card") {
            let Some(src) = line.split_once(' ').map(|(_, p)| p.trim()).filter(|p| !p.is_empty()) else {
                return "import_card PATH: a PCSX2 card (.ps2), folder card, exported save directory or dhdataNN slot file".into();
            };
            return match &self.card {
                Some(dst) => import_saves(std::path::Path::new(src), dst, Some(self.volume)).unwrap_or_else(|e| e),
                None => "no memory card (--no-card)".into(),
            };
        }
        if w.first() == Some(&"help") {
            return self.help();
        }
        self.record.console(line);
        if let Some(&cmd @ ("state_save" | "state_load" | "state_slot")) = w.first() {
            return self.state_line(cmd, w.get(1).copied());
        }
        if w.first() == Some(&"rewind_to") {
            return self.rewind_line(w.get(1).copied());
        }
        if w.first() == Some(&"story") {
            let Some(n) = w.get(1).and_then(|s| s.parse::<i32>().ok()) else {
                return format!("story N, N one of {:?}", start::POINTS);
            };
            return match start::session(self.iso.clone(), self.archive.clone(), self.card.clone(), n) {
                Ok(s) => {
                    self.mode = Box::new(s);
                    self.ring.clear();
                    self.mode.set_hud(self.hud());
                    self.apply_rules();
                    self.listen();
                    format!("story {n}")
                }
                Err(e) => e,
            };
        }
        self.mode.console(line)
    }

    /// The rules into the game, and into the pad log where they differ from
    /// what it last wrote (power-on writes them all), so a `--replay`
    /// plays under the same rules.
    fn apply_rules(&mut self) {
        let config = self.rule_lines.clone();
        self.mode.set_rules(&config);
        for l in config.lines_since(self.rules_logged.as_ref()) {
            self.record.console(&l);
        }
        self.rules_logged = Some(config);
    }

    /// The switches and settings the rules themselves changed in the last
    /// frame: for this run, and kept as the launcher's Mods page keeps them.
    /// A replay's are the recorded player's, and only played.
    fn keep_rules(&mut self) {
        let lines = self.mode.session().map(crate::session::Session::take_rule_lines).unwrap_or_default();
        if lines.is_empty() {
            return;
        }
        for l in &lines {
            self.rule_line(l);
        }
        let Some(path) = self.settings_path.as_ref().filter(|_| self.replay.is_empty()) else { return };
        let kept = lines.iter().filter_map(|l| piney_rules::Config::kept(l)).map(|(name, v)| (name, Some(v)));
        if let Err(e) = settings::store_rules(path, &kept.collect::<Vec<_>>()) {
            tracing::warn!("{}: {e}", path.display());
        }
    }

    /// The console's `rules` (every rule, on or off) and `rule ID on|off`
    /// or `rule ID SETTING VALUE`, for this run (the launcher's Mods page
    /// keeps them beside the settings).
    fn rule_line(&mut self, line: &str) -> String {
        let w: Vec<&str> = line.split_whitespace().collect();
        match w.len() {
            1 => self.rule_lines.describe(),
            2 => self.rule_lines.clone().apply_line(line).unwrap_or_else(|e| e.to_string()),
            _ => match self.rule_lines.apply_line(line) {
                Ok(said) => {
                    self.apply_rules();
                    said
                }
                Err(e) => e.to_string(),
            },
        }
    }

    /// The console's `mods watch`: the mods' files looked at from here on,
    /// or no more.
    fn watch_mods(&mut self, on: bool) -> String {
        self.watch = None;
        if !on {
            return "mods watch off".into();
        }
        match piney_mods::Watch::begin() {
            Ok(Some(watch)) => {
                self.watch = Some(watch);
                "mods watch on: a script is read again when it is saved".into()
            }
            Ok(None) => "this run has no mods folder".into(),
            Err(e) => format!("mods watch: {e}"),
        }
    }

    /// The mods read again if one has changed: told in the console and at the
    /// side of the screen. A replay keeps those it began with.
    fn see_mods(&mut self) {
        if self.launching || !self.replay.is_empty() || !self.watch.as_ref().is_some_and(piney_mods::Watch::changed) {
            return;
        }
        let said = self.console_line("mods reload");
        self.console.say(&said);
        if let Some(s) = self.mode.session() {
            s.note(format!("Mods: {said}"));
        }
    }

    /// A setting changed for this run (the console, F11), and put into
    /// effect at once.
    fn set_live(&mut self, key: Key, v: Value) {
        self.run.set(key, v);
        self.screen = settings::Display { window: self.screen.window, ..self.run.display() };
        match key {
            Key::Fullscreen => self.show_fullscreen(),
            Key::Vsync => {
                if let (Some(renderer), Some(w)) = (&self.renderer, &mut self.win) {
                    w.config.present_mode = present_mode(self.screen.vsync, self.deck.fifo);
                    w.surface.configure(&renderer.gpu().device, &w.config);
                }
            }
            Key::RenderScale => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.set_scale(self.screen.render_scale);
                }
            }
            Key::SmoothFar => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.set_smooth_far(self.screen.smooth_far);
                }
            }
            Key::Sound => {
                if let Some(audio) = &self.audio {
                    audio.set_modern(self.run.modern_sound());
                }
            }
            Key::VoiceVolume | Key::AmbienceVolume => {
                if let Some(audio) = &self.audio {
                    let [voices, ambience] = self.run.sound_shares();
                    audio.set_shares(voices, ambience);
                }
            }
            Key::ModSounds => {
                if let Some(audio) = &self.audio {
                    audio.set_recordings(recordings(&self.run));
                }
            }
            Key::ModTextures | Key::EnlargeTextures => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.set_pictures(render::pictures(&self.screen, false));
                }
            }
            Key::ModModels => {
                let figures = self.figures();
                if let Some(renderer) = &mut self.renderer {
                    renderer.set_figures(figures);
                }
            }
            Key::PictureShape | Key::HudScale | Key::MinimapScale | Key::DrawDistance => self.mode.set_hud(self.hud()),
            Key::FastForwardMode | Key::FastForwardSpeed | Key::FastForwardKey | Key::FastForwardButton => {
                self.fast.set_config(fast::Config::of(&self.run));
            }
            Key::SaveStateKey
            | Key::LoadStateKey
            | Key::StateSlotPreviousKey
            | Key::StateSlotNextKey
            | Key::SaveStateButton
            | Key::LoadStateButton
            | Key::StateSlotPreviousButton
            | Key::StateSlotNextButton => self.state_controls.config = states::Config::of(&self.run),
            // The hold button decides whether the rewind's button acts alone.
            Key::StateButton => {
                self.state_controls.config = states::Config::of(&self.run);
                self.rewind = rewind::Config::of(&self.run);
            }
            Key::Rewind | Key::RewindSeconds | Key::RewindBudget | Key::RewindKey | Key::RewindButton => {
                self.rewind = rewind::Config::of(&self.run);
                if self.rewind.on {
                    self.ring.trim(&self.rewind);
                } else {
                    self.ring.clear();
                }
            }
            // Read as each picture is shown.
            _ => {}
        }
    }

    /// The window as fullscreen says, the pointer shown with the console
    /// and hidden while the mouse camera holds it.
    fn show_fullscreen(&self) {
        if let Some(w) = &self.win {
            fullscreen::set(&w.window, self.screen.fullscreen, self.console.open);
            if self.pointer_held {
                w.window.set_cursor_visible(false);
            }
        }
    }

    /// The pointer held for the mouse camera, or let go, as its moment
    /// says (`MouseCamera::wants_pointer`): checked each tick, so the
    /// console, the quit prompt and another window always get it back.
    fn hold_pointer(&mut self) {
        let want = self.mouse_camera.wants_pointer(self.focused, self.console.open, self.quit.is_some());
        if want == self.pointer_held {
            return;
        }
        let Some(w) = &self.win else { return };
        match piney_controls::mouse::hold_pointer(&w.window, want) {
            Ok(()) => self.pointer_held = want,
            // Not held: the camera still reads the raw motion; the
            // pointer stays where the system lets it.
            Err(e) if want => {
                tracing::warn!("mouse camera: the pointer could not be held: {e}");
                self.pointer_held = true;
            }
            Err(_) => self.pointer_held = false,
        }
        if !self.pointer_held {
            self.mouse_camera.release();
        }
        self.show_fullscreen();
    }

    /// F11 or Alt+Enter: fullscreen switched, and kept for the next run.
    fn toggle_fullscreen(&mut self) {
        let on = !self.screen.fullscreen;
        self.set_live(Key::Fullscreen, Value::Bool(on));
        self.remember(&[(Key::Fullscreen, Value::Bool(on))]);
    }

    /// `changes` written into `settings.toml`, its other lines kept (a
    /// headless run has none and writes nothing).
    fn remember(&self, changes: &[(Key, Value)]) {
        let Some(path) = &self.settings_path else { return };
        let mut file = Settings::load(path).unwrap_or_default();
        for &(k, v) in changes {
            file.set(k, v);
        }
        if let Err(e) = file.store(path, changes.iter().map(|c| c.0)) {
            tracing::warn!("{}: {e}", path.display());
        }
    }

    /// As the window closes: its size out of fullscreen kept, when the
    /// player changed it.
    fn remember_window(&self) {
        let (w, h) = self.window_size;
        if self.window_size != self.screen.window {
            self.remember(&[(Key::WindowWidth, Value::Int(w as i32)), (Key::WindowHeight, Value::Int(h as i32))]);
        }
    }

    /// The console's `memory`: the process's (where the system says it
    /// here), the GPU adapter, and what the renderer holds ([`Renderer::memory`]).
    fn memory(&self) -> String {
        let mut lines = vec![process_memory().unwrap_or_else(|| "process: see the system's monitor".into())];
        lines.push(match self.ring.span() {
            Some((first, last)) => format!(
                "rewind: {} states of frames {first} to {last}, {:.1} MiB of {} (naming {} disc values)",
                self.ring.len(),
                self.ring.bytes() as f64 / f64::from(1 << 20),
                self.rewind.budget >> 20,
                self.ring.pooled()
            ),
            None => "rewind: nothing kept".into(),
        });
        lines.extend(self.adapter.clone());
        if let Some(renderer) = &self.renderer {
            lines.push(renderer.memory().to_string());
        }
        lines.join("\n")
    }

    /// `help`: the mode's commands, then the window's and the settings'
    /// (not written to a pad log: it changes nothing).
    fn help(&mut self) -> String {
        let answer = self.mode.console("help");
        [answer, window_help()].join("\n")
    }

    /// The console's `pad_log`: start writing the run kept since power-on
    /// to FILE (else a dated file in the build's `padlogs`), or `stop`.
    fn pad_log(&mut self, arg: Option<&str>) -> String {
        if arg == Some("stop") {
            return match self.record.stop() {
                Some(p) => format!("pad log closed: {} (and {}.card)", p.display(), p.display()),
                None => "no pad log is being written".into(),
            };
        }
        if let Some(p) = self.record.writing() {
            return format!("already writing {} (pad_log stop ends it)", p.display());
        }
        let path = match arg {
            Some(f) => PathBuf::from(f),
            None => {
                let secs =
                    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                let dir = piney_data::home::places().map_or_else(|| PathBuf::from("padlogs"), |p| p.pad_logs());
                dir.join(format!("pad-{secs}.log"))
            }
        };
        let header = log_header(&self.pads);
        match self.record.start(&path, &header) {
            Ok(n) => format!(
                "writing {} ({n} frames since power-on so far, the card into {}.card); pad_log stop ends it. Send both.",
                path.display(),
                path.display()
            ),
            Err(e) => e,
        }
    }
}

impl App {
    /// The game's journal (piney-events' `recent.jsonl` in the port's
    /// folder, which the launcher's Recent tab reads) and the achievements on
    /// a mode that raises events. A pad log's play earns nothing: it may be
    /// another player's.
    fn listen(&mut self) {
        let Some(places) = piney_data::home::places().filter(|p| p.root.is_dir()) else { return };
        let Some(l) = self.mode.listeners() else { return };
        l.attach(Box::new(piney_events::journal::Journal::open(places.recent(), self.volume)));
        self.earned = self.replay.is_empty().then(|| earned::attach(l, places.achievements()));
    }

    /// What was earned since the last redraw: in the log, and on the screen
    /// for a moment when the setting says so.
    fn tell_earned(&mut self) {
        let Some(told) = &self.earned else { return };
        let new: Vec<_> = told.try_iter().collect();
        for e in &new {
            tracing::info!("achievement: {} ({} points)", e.name, e.points);
        }
        if let Some(line) = earned::line(&new).filter(|_| self.run.get(Key::AchievementNotices).as_bool()) {
            self.notice = Some((line, Instant::now()));
        }
    }

    /// The launcher's choice: the game again on the disc at `path`, its
    /// `DATA.BIN`, sound and fonts in place of the launcher's.
    fn boot(&mut self, path: PathBuf) {
        let options = Options { iso: path.clone(), logos_played: launcher::LOGOS.len() as i32, ..self.options.clone() };
        let booted = match boot(&options) {
            Ok(b) => b,
            Err(e) => {
                tracing::error!("{}: {e}", path.display());
                return;
            }
        };
        if let Some(renderer) = &mut self.renderer {
            renderer.set_archive(booted.archive.clone());
            renderer.set_overlay(None);
        }
        // The launcher's sound goes before the game's opens.
        self.audio = None;
        if !self.mute {
            self.audio = open_audio(&path, &self.run);
        }
        self.console.set_fonts(console_fonts(&path, &booted.archive));
        self.archive = booted.archive;
        self.volume = booted.volume;
        self.mode = booted.mode;
        self.deck.history = Default::default();
        self.deck.previous_follow = None;
        self.deck.display_screen = None;
        self.mode.set_hud(self.hud());
        self.apply_rules();
        self.listen();
        self.iso = path;
        let figures = self.figures();
        if let Some(renderer) = &mut self.renderer {
            renderer.set_figures(figures);
        }
        self.options = options;
        self.launching = false;
        // Another disc: its volume's states, and nothing to rewind to.
        self.states = states::Slots::of(self.volume);
        self.ring.clear();
        self.pace.clear();
        // The new disc's sound starts at its own pace; the next redraw sets it.
        self.sound_pace = piney_sound::Pace::Normal;
    }

    /// Escape: the quit prompt opens over the game, or closes if open.
    /// Without the game's fonts there is no window to ask with, and Escape
    /// quits at once.
    fn toggle_quit(&mut self) {
        if self.journal.open {
            self.journal.toggle(self.audio.as_ref());
            self.keyboard.release_all();
            return;
        }
        if self.quit.take().is_some() {
            return;
        }
        let Some(fonts) = self.console.fonts().cloned() else {
            self.exit = true;
            return;
        };
        let save = self.mode.save_copy();
        self.quit = Some(quit::QuitPrompt::open(self.volume, &self.archive, fonts, save));
        self.keyboard.release_all();
    }

    /// A frame with the quit prompt open: the game's picture and sound
    /// held, the window run on the live pad and drawn over it. The first
    /// frame steps the game once on a neutral pad for the picture to hold,
    /// a game frame like any other (in the pad log, its sound frame run).
    fn quit_frame(&mut self, live: &Raw) {
        let Some(q) = &mut self.quit else { return };
        let frame = if q.holding() {
            match q.frame(live) {
                quit::Answer::Quit => self.exit = true,
                quit::Answer::Back => {
                    if let Some(renderer) = &mut self.renderer {
                        renderer.render(&q.backdrop());
                    }
                    self.quit = None;
                    self.keyboard.release_all();
                    return;
                }
                quit::Answer::Open => {}
            }
            q.picture(self.mode.frame_rate())
        } else {
            let still = Raw::default();
            self.pad.read(&still);
            self.frame_no += 1;
            let title = self.mode.title();
            self.record.pad(&still, || format!("{} quit prompt | {} | {title}", self.frame_no, pad_bytes(&still)));
            let f = self.mode.step(&self.pad);
            if let Some(renderer) = &mut self.renderer {
                renderer.set_looks(self.mode.looks());
            }
            handle(self.mode.take_events(), self.audio.as_ref());
            if let Some(a) = &self.audio {
                a.frame();
            }
            self.keep_rewind_state(Some(&f));
            if let Some(renderer) = &mut self.renderer {
                renderer.set_overlay(self.mode.archive());
                renderer.render(&f);
            }
            if let Some(q) = &mut self.quit {
                q.hold(self.renderer.as_deref_mut(), self.audio.as_ref());
            }
            return;
        };
        if let Some(renderer) = &mut self.renderer {
            renderer.render(&frame);
        }
    }

    /// A save state control pressed: a slot chosen, or a save or a load
    /// as the console's `state_save` and `state_load` (so the pad log
    /// keeps it, and a replay does it at the same frame).
    fn state_action(&mut self, a: states::Action) {
        let said = match a {
            states::Action::Slot(on) => {
                let n = self.states.step(on);
                format!("State slot {n}{}", if self.states.is_empty(n) { " (empty)" } else { "" })
            }
            states::Action::Save => self.console_line(&format!("state_save {}", self.states.chosen)),
            states::Action::Load => self.console_line(&format!("state_load {}", self.states.chosen)),
        };
        tracing::info!("{said}");
        self.notice = Some((said, Instant::now()));
    }

    /// The console's `state_save`, `state_load` and `state_slot`, with a
    /// slot or the one chosen: the game kept into it, put back from it,
    /// or the slot chosen.
    fn state_line(&mut self, cmd: &str, arg: Option<&str>) -> String {
        let slot = match states::console_slot(arg, self.states.chosen) {
            Ok(n) => n,
            Err(e) => return e,
        };
        let mut live = states::Live {
            mode: self.mode.as_mut(),
            pad: &mut self.pad,
            actuator: &mut self.actuator,
            frame_no: &mut self.frame_no,
            display_offset: &mut self.display_offset,
            audio: self.audio.as_ref(),
        };
        self.states.chosen = slot;
        match cmd {
            "state_save" => match live.snapshot(self.undrawn.latest()) {
                Some(s) => match self.states.put(slot, s, &self.iso) {
                    None => format!("State {slot} saved"),
                    Some(why) => format!("State {slot} saved until the game closes: {why}"),
                },
                None => "No game is running: no state saved".into(),
            },
            "state_load" => {
                let into =
                    states::file::Loading { archive: self.archive.clone(), disc: &self.iso, card: self.card.clone() };
                let s = match self.states.get(slot, into) {
                    Ok(s) => s,
                    Err(_) if self.states.is_empty(slot) => return format!("State {slot} is empty"),
                    Err(e) => return format!("State {slot} not loaded: {e}"),
                };
                match live.restore(s) {
                    Ok(picture) => {
                        // The picture the state was taken on, drawn, so a
                        // frame that samples the one before reads it.
                        if let (Some(renderer), Some(p)) = (&mut self.renderer, &picture) {
                            renderer.set_overlay(self.mode.archive());
                            renderer.render(p);
                        }
                        self.deck.history = Default::default();
                        self.deck.previous_follow = None;
                        self.deck.display_screen = None;
                        self.undrawn.replaced(picture);
                        // Another time line: the rewind begins again.
                        self.ring.clear();
                        format!("State {slot} loaded")
                    }
                    Err(e) => format!("State {slot} not loaded: {e}"),
                }
            }
            _ => format!("State slot {slot}{}", if self.states.is_empty(slot) { " (empty)" } else { "" }),
        }
    }

    /// What a state is read against: this game's archive, volume, disc and
    /// memory card.
    fn against(&self) -> piney_data::keyed::Against {
        piney_data::keyed::Against {
            archive: self.archive.clone(),
            volume: self.volume,
            disc: Some(self.iso.clone()),
            card: self.card.clone(),
        }
    }

    /// After a frame of the game: a state kept for the rewind on every
    /// [`rewind::EVERY`]th. The quit prompt supplies its own frame.
    /// In play the latest frame can be borrowed in place.
    fn keep_rewind_state(&mut self, picture: Option<&piney_render::Frame>) {
        if !self.rewind.on || !self.frame_no.is_multiple_of(rewind::EVERY) {
            return;
        }
        let picture = picture.or_else(|| self.undrawn.latest());
        let mut live = states::Live {
            mode: self.mode.as_mut(),
            pad: &mut self.pad,
            actuator: &mut self.actuator,
            frame_no: &mut self.frame_no,
            display_offset: &mut self.display_offset,
            audio: self.audio.as_ref(),
        };
        let rate = live.mode.frame_rate().max(1);
        let Some(view) = live.view(picture) else { return };
        if let Err(e) = self.ring.take(&view, self.volume, rate, &self.rewind) {
            tracing::warn!("rewind: frame {}'s state not kept: {e}", self.frame_no);
        }
    }

    /// A frame with the rewind held: the game not run and its sound held
    /// still, the states kept stepped back through, the one reached shown.
    fn rewind_frame(&mut self) {
        let rate = self.mode.frame_rate().max(1);
        if self.rewinding.is_none() {
            // The frame the game stepped last, drawn before what the
            // rewind shows over it.
            self.draw();
        }
        let against = self.against();
        let audio = self.audio.as_ref();
        let holding = self.rewinding.get_or_insert_with(|| rewind::Holding::new(audio.map(Audio::hold)));
        let moved = match holding.step(&mut self.ring, self.frame_no, rate) {
            Ok(moved) => moved,
            Err(e) => {
                tracing::warn!("rewind: {e}");
                false
            }
        };
        let Some(back) = holding.back.as_ref().filter(|_| moved) else { return };
        match self.ring.picture(back, against) {
            Ok(Some(p)) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.set_overlay(self.mode.archive());
                    renderer.render(&p);
                }
            }
            Ok(None) => {}
            Err(e) => tracing::warn!("rewind: frame {}'s picture: {e}", back.frame),
        }
    }

    /// The rewind let go: the state it reached put back, as the console's
    /// `rewind_to` (so the pad log keeps it), and then the sound let go.
    fn rewind_release(&mut self) {
        let Some(holding) = self.rewinding.take() else { return };
        let (back, sound) = holding.finish();
        if let Some(back) = back {
            let frame = back.frame;
            self.landing = Some(back);
            let said = self.console_line(&format!("rewind_to {frame}"));
            tracing::info!("{said}");
        }
        drop(sound);
    }

    /// The console's `rewind_to F`: the game put back as the rewind kept it
    /// after frame F, the states after it let go.
    fn rewind_line(&mut self, arg: Option<&str>) -> String {
        let Some(frame) = arg.and_then(|a| a.parse::<u64>().ok()) else {
            return "rewind_to F: F the frame of a state the rewind keeps".into();
        };
        let against = self.against();
        let landed = match self.landing.take().filter(|b| b.frame == frame) {
            Some(back) => self.ring.land(back, against),
            None => self.ring.land_at(frame, against),
        };
        let s = match landed {
            Ok(s) => s,
            Err(e) => return format!("Not rewound: {e}"),
        };
        let mut live = states::Live {
            mode: self.mode.as_mut(),
            pad: &mut self.pad,
            actuator: &mut self.actuator,
            frame_no: &mut self.frame_no,
            display_offset: &mut self.display_offset,
            audio: self.audio.as_ref(),
        };
        match live.restore(s) {
            Ok(picture) => {
                if let (Some(renderer), Some(p)) = (&mut self.renderer, &picture) {
                    renderer.set_overlay(self.mode.archive());
                    renderer.render(p);
                }
                self.deck.history = Default::default();
                self.deck.previous_follow = None;
                self.deck.display_screen = None;
                self.undrawn.replaced(picture);
                format!("Rewound to frame {frame}")
            }
            Err(e) => format!("Not rewound: {e}"),
        }
    }

    /// Whether fast-forward runs now: not under the console or the quit
    /// prompt, which hold the game's pad and picture.
    fn fast_speed(&self) -> Option<fast::Speed> {
        self.fast.speed().filter(|_| !self.journal.open && !self.console.open && self.quit.is_none())
    }

    /// Run the game frames that are due (more of them while fast-forward
    /// is on), and draw the newest.
    fn tick(&mut self, now: Instant) {
        let elapsed = now - self.last;
        self.last = now;
        let rate = f64::from(self.mode.frame_rate().max(1));
        let speed = self.fast_speed();
        let measure = !self.deck.wait_for_field && self.redraw_trace.is_some();
        let due = self.pace.due(elapsed, rate, speed, now);
        let mut reading = self.journal.open;
        let pending = self.undrawn.pending();
        let mut submitted = false;
        let mut steps = 0;
        while due.another(steps) {
            steps += 1;
            let mut line = String::new();
            let logging = self.record.writing().is_some();
            let mut live = piney_controls::read(
                &self.keyboard,
                Some(&mut self.pads),
                Some(&mut self.mouse_camera),
                &self.tuning,
                logging.then_some(&mut line),
            );
            extra::hands::see(&mut self.hands, &mut self.hands_seen, &self.keyboard, &self.pads);
            for n in self.pads.take_notes() {
                tracing::info!("{n}");
            }
            if self.journal.enabled {
                let can_open = !self.console.open
                    && self.quit.is_none()
                    && !self.launching
                    && self.rewinding.is_none()
                    && self.replay.is_empty()
                    && self.console.fonts().is_some()
                    && self.win.as_ref().is_some_and(|w| w.config.width >= 320 && w.config.height >= 180);
                if self.journal.controls(&mut live.buttons, can_open, self.audio.as_ref()) {
                    self.keyboard.release_all();
                    reading = true;
                    steps -= 1;
                    break;
                }
            }
            self.see_mods();
            for l in logging::take_for_console() {
                self.console.say(&l);
            }
            // The console holds the game's pad neutral while it is open.
            if self.console.open {
                live = Raw::default();
            }
            // Fast-forward's key and button: the port's, taken out of the
            // game's pad before it or the pad log sees them.
            let key_down = self.fast.config.key.is_some_and(|k| self.keyboard.holds(k));
            let pressed = self.fast.see(key_down, &mut live);
            if pressed
                && measure
                && let Some(trace) = &mut self.redraw_trace
            {
                trace.stages.ff_presses += 1;
                trace.stages.ff_toggle = self.fast.config.how == fast::How::Toggle;
            }
            // The save states' keys and button: the same, and between two
            // frames, so a state is the game as the last frame left it.
            let keys = self.state_controls.config.keys().map(|k| k.is_some_and(|k| self.keyboard.holds(k)));
            // The rewind's key, or its button with the hold button (alone
            // with none), read before the hold button lets the pad go.
            let hold = self.state_controls.config.hold;
            let rewind_key = self.rewind.key.is_some_and(|k| self.keyboard.holds(k));
            let rewind_held = self.rewind.held(rewind_key, &live, hold);
            live.buttons = live.buttons & !self.rewind.taken(hold);
            let action = self.state_controls.see(keys, &mut live);
            // The quit prompt stops the game under it.
            if self.quit.is_some() {
                self.draw();
                self.quit_frame(&live);
                continue;
            }
            // Held, the rewind runs instead of the game; let go, the state
            // it reached is put back before the next frame.
            if rewind_held && !self.launching && !self.console.open && self.replay.is_empty() {
                self.rewind_frame();
                continue;
            }
            self.rewind_release();
            if let Some(a) = action.filter(|_| !self.launching && !self.console.open) {
                self.state_action(a);
            }
            let mut replayed = None;
            while let Some(step) = self.replay.pop_front() {
                match step {
                    padlog::Step::Console(l) => {
                        let answer = self.console_line(&l);
                        tracing::info!("replay console> {l}: {answer}");
                    }
                    padlog::Step::Pad(r) => {
                        replayed = Some(r);
                        break;
                    }
                }
            }
            if replayed.is_some() && self.replay.is_empty() {
                tracing::info!("replay: done at frame {}; the pad is yours", self.frame_no + 1);
            }
            let raw = replayed.unwrap_or(live);
            self.pad.read(&raw);
            self.frame_no += 1;
            // ccSystem::Ctrl before the frame: the motors' time, then what
            // ccPad::Ctrl sends them.
            self.actuator.tick(rate as u16);
            if let Some(m) = self.actuator.ctrl() {
                if self.rumble.is_none() {
                    self.rumble = self.pads.rumble();
                }
                if let Some(r) = &self.rumble {
                    r.set(m);
                }
            }
            {
                let p = &self.pad;
                self.record.pad(&raw, || {
                    format!(
                        "{} {line} | {} | l {:.3} {} r {:.3} {} direct {:04x} | {}",
                        self.frame_no,
                        pad_bytes(&raw),
                        p.dirc_l,
                        p.pow_l,
                        p.dirc_r,
                        p.pow_r,
                        p.direct.bits(),
                        self.mode.title()
                    )
                });
            }
            self.mode.set_hands(&self.hands);
            let begin_step = measure.then(Instant::now);
            let returning = self.deck.return_mode != deck::Pivot::Off;
            if returning {
                // Keep this independent of the logger and its time limit.
                let scene = if speed.is_none()
                    && !self.console.open
                    && self.quit.is_none()
                    && self.rewinding.is_none()
                    && steps == 1
                    && self.deck.missed == 0
                    && rate == 2.0
                {
                    self.mode.motion_scene()
                } else {
                    None
                };
                piney_world::deck_probe::begin_view(
                    scene,
                    self.deck.previous_follow.take(),
                    self.deck.return_mode == deck::Pivot::Show,
                );
                if self.deck.town {
                    piney_world::deck_probe::enable_town();
                }
            } else if self.redraw_trace.is_some() {
                piney_world::deck_probe::begin();
            }
            self.deck.history.3.glow_mode = self.deck.glow_mode;
            self.deck.history.3.anchor_mode = self.deck.anchor_mode;
            self.deck.history.3.ripple = self.deck.ripple;
            self.deck.history.3.prism = self.deck.prism;
            let mut frame = self.journal.capture(rate as u32, || {
                self.deck.history.capture(self.deck.snow, self.deck.shadows, || self.mode.step(&self.pad))
            });
            self.keep_rules();
            if let (Some(t), Some(trace)) = (begin_step, &mut self.redraw_trace) {
                trace.stages.step += t.elapsed();
            }
            if returning || self.redraw_trace.is_some() {
                let probe = piney_world::deck_probe::end();
                self.deck.previous_follow = if probe.shown_radius.is_some() { probe.follow } else { None };
                self.deck.display_screen = probe.screen;
                if let Some(trace) = &mut self.redraw_trace {
                    trace.stages.probe = probe;
                }
            }
            self.deck.detail(&mut frame);
            if let Some(renderer) = &mut self.renderer {
                renderer.set_looks(self.mode.looks());
            }
            if let Some(on) = self.mode.vibration() {
                self.actuator.sw = on;
            }
            let events = self.mode.take_events();
            for e in &events {
                match *e {
                    Event::Actuate { small, power, ms } => self.actuator.set(small, power, ms),
                    Event::DisplayOffset { x, y } => self.display_offset = (x, y),
                    _ => {}
                }
            }
            let boot = boot_request(&events);
            handle(events, self.audio.as_ref());
            if let Some(path) = boot {
                self.boot(path);
                break;
            }
            if let Some(a) = &self.audio {
                a.frame();
            }
            // Drawn when presented, or when the next frame samples it (a
            // stream's feedback).
            if let Some(renderer) = &mut self.renderer {
                submitted = true;
                let mut feedback = std::time::Duration::ZERO;
                self.undrawn.stepped(frame, self.mode.archive(), |f, overlay| {
                    let start = measure.then(Instant::now);
                    renderer.set_overlay(overlay);
                    renderer.render(f);
                    if let Some(start) = start {
                        feedback = start.elapsed();
                    }
                });
                if let Some(trace) = &mut self.redraw_trace {
                    trace.stages.feedback += feedback;
                }
            }
            self.keep_rewind_state(None);
        }
        let regular = !reading
            && speed.is_none()
            && self.fast_speed().is_none()
            && !self.console.open
            && self.quit.is_none()
            && self.rewinding.is_none()
            && rate == 2.0;
        let fast_this_frame = speed.is_some() || self.fast_speed().is_some();
        if measure && let Some(trace) = &mut self.redraw_trace {
            trace.stages.speed = match speed {
                None => "1x",
                Some(fast::Speed::Times(2)) => "2x",
                Some(fast::Speed::Times(3)) => "3x",
                Some(fast::Speed::Times(_)) => "4x",
                Some(fast::Speed::Max) => "max",
            };
            trace.stages.context =
                if reading { "journal" } else { self.mode.motion_context().err().unwrap_or("field") };
            if submitted && trace.stages.context == "field" {
                trace.nearby(self.mode.deck_nearby());
                trace.movement(self.mode.deck_movement());
            } else if trace.stages.context != "field" {
                trace.nearby(None);
                trace.movement(None);
            }
            trace.stages.snow = if self.deck.snow && submitted { self.deck.history.visible_snow() } else { 0 };
            trace.stages.decision = if reading {
                "journal"
            } else if fast_this_frame {
                "fast"
            } else if steps == 0 {
                if self.undrawn.pending() { "exact" } else { "repeat" }
            } else if !regular {
                "control_or_rate"
            } else if pending {
                "pending"
            } else if !submitted {
                "no_draw"
            } else {
                "native"
            };
        }
        self.tell_earned();
        self.draw_window(steps, submitted, regular && !pending);
        if measure && let (Some(trace), Some(renderer)) = (&mut self.redraw_trace, &self.renderer) {
            trace.after_draw(renderer.as_ref());
        }
        // The sound kept in step with the frames run.
        let pace = self.fast.sound(speed, f64::from(steps) * rate, elapsed.as_secs_f64() * fast::VBLANK_HZ);
        if pace != self.sound_pace
            && let Some(a) = &self.audio
        {
            a.set_pace(pace);
            self.sound_pace = pace;
        }
        if steps > 0
            && let Some(w) = &self.win
        {
            // Where the game is: the console's `where`.
            let title = if self.launching { "piney".to_string() } else { format!("piney - {}", self.volume.title()) };
            w.window.set_title(&title);
        }
    }

    /// With two slots per field tick, use the first for a midpoint and the
    /// second for the exact new pose. The pending original stays available
    /// to feedback effects, state saves, and the next tick. On a late tick
    /// discard the extra pose, never a simulation step.
    fn draw_window(&mut self, steps: u32, submitted: bool, regular: bool) {
        self.deck.output = if self.undrawn.pending() {
            deck::Output::Original
        } else if steps > 0 {
            deck::Output::Other
        } else {
            deck::Output::Repeat
        };
        if self.deck.rate == Some(deck::Rate::Smooth) && !self.deck.exact && steps > 0 {
            let scene = if regular && submitted {
                self.mode.motion_scene().or_else(|| if self.deck.prism.gate { self.mode.gate_scene() } else { None })
            } else {
                None
            };
            let continuous = steps == 1 && self.deck.missed == 0;
            let camera = if self.deck.camera && scene.is_some() {
                self.deck.display_screen.or_else(|| self.mode.motion_camera())
            } else {
                None
            };
            let begin = self.redraw_trace.as_ref().map(|_| Instant::now());
            self.deck.history.3.enabled = self.deck.motion;
            self.deck.history.3.models = self.deck.models;
            let target = if camera.is_some() && self.deck.pivot != deck::Pivot::Off {
                self.mode.deck_follow_target()
            } else {
                None
            };
            self.deck.history.3.stride.mode = self.deck.stride_mode;
            self.deck.history.3.retry.mode = self.deck.pivot;
            self.deck.history.3.retry.partial_mode = self.deck.partial_mode;
            let mut result = self.deck.history.advance(scene, continuous, self.undrawn.pair(), camera, target);
            if self.deck.shadows
                && !scene.is_some_and(|s| s[0] < 0)
                && let Ok((mid, ..)) = &mut result
                && let Some((old, _)) = self.undrawn.pair()
            {
                let started = Instant::now();
                self.deck.history.3.shadow =
                    self.deck.history.5.ember(old, mid, self.deck.ripple, self.deck.prism.owners);
                self.deck.history.3.shadow_us = started.elapsed().as_micros() as u64;
            }
            if let (Some(t), Some(trace)) = (begin, &mut self.redraw_trace) {
                trace.stages.interpolate = t.elapsed();
                trace.stages.motion = self.deck.history.3;
                if regular && submitted {
                    trace.stages.decision = match &result {
                        Ok(_) => "midpoint",
                        Err("ineligible") => trace.stages.context,
                        Err(reason) => reason,
                    };
                }
            }
            if let Ok((mid, n, rigid, flakes)) = result
                && let Some(renderer) = &mut self.renderer
            {
                if !self.deck.wait_for_field
                    && let Some(trace) = &mut self.redraw_trace
                {
                    trace.mark_draw(renderer.as_mut(), &mid);
                }
                let begin = self.redraw_trace.as_ref().map(|_| Instant::now());
                renderer.set_overlay(None);
                renderer.render(&mid);
                if let (Some(t), Some(trace)) = (begin, &mut self.redraw_trace) {
                    trace.stages.render = t.elapsed();
                }
                self.deck.output = deck::Output::Intermediate(n, rigid, flakes);
                return;
            }
        }
        if self.undrawn.pending()
            && !self.deck.wait_for_field
            && let (Some(trace), Some(renderer), Some(frame)) =
                (&mut self.redraw_trace, &mut self.renderer, self.undrawn.latest())
        {
            trace.mark_draw(renderer.as_mut(), frame);
        }
        let begin = self.redraw_trace.as_ref().filter(|_| self.undrawn.pending()).map(|_| Instant::now());
        self.draw();
        if let (Some(t), Some(trace)) = (begin, &mut self.redraw_trace) {
            trace.stages.render = t.elapsed();
        }
    }

    /// The frame a redraw held back, drawn.
    fn draw(&mut self) {
        if let Some(renderer) = &mut self.renderer {
            self.undrawn.draw(|f, overlay| {
                renderer.set_overlay(overlay);
                renderer.render(f);
            });
        }
    }

    /// The window's surface on a new device, the renderer put on it: the first
    /// one, or another after the last was lost ([`Gpu::lost`]).
    fn open_display(&mut self, window: Arc<Window>) -> Result<Display, String> {
        let instance = self.instance.get_or_insert_with(|| {
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle(Box::new(self.display.clone())))
        });
        self.deck.history = Default::default();
        self.deck.previous_follow = None;
        self.deck.display_screen = None;
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: Some(&surface),
            apply_limit_buckets: false,
        }))
        .map_err(|e| e.to_string())?;
        let info = adapter.get_info();
        let named = format!(
            "gpu: {} ({:?}, {:?}, {} {})",
            info.name, info.backend, info.device_type, info.driver, info.driver_info
        );
        tracing::info!("{named}");
        self.adapter = Some(named);
        let timestamps = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        let timed = self.redraw_trace.is_some()
            && self.deck.direct
            && adapter.features().contains(timestamps)
            && std::env::var_os("PINEY_NO_TIMESTAMPS").is_none();
        let request = |required_features| {
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("piney"),
                required_features,
                ..Default::default()
            }))
        };
        let (device, queue) = if timed {
            request(timestamps).or_else(|_| request(wgpu::Features::empty()))
        } else {
            request(wgpu::Features::empty())
        }
        .map_err(|e| e.to_string())?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("the surface is not supported by this adapter")?;
        let caps = surface.get_capabilities(&adapter);
        if let Some(f) = caps.formats.iter().find(|f| f.has_srgb_suffix()) {
            config.format = *f;
        }
        config.present_mode = present_mode(self.screen.vsync, self.deck.fifo);
        tracing::info!("Direct scheduling {}, camera matching {}", self.deck.direct, self.deck.camera);
        tracing::info!(
            "Window presentation {:?}, original poses only override {}",
            config.present_mode,
            self.deck.exact
        );
        if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque) {
            config.alpha_mode = wgpu::CompositeAlphaMode::Opaque;
        }
        surface.configure(&device, &config);
        let presenter = Presenter::new(&device, config.format);
        let gpu = Gpu::new(device, queue);
        let figures = self.figures();
        if let Some(trace) = &mut self.redraw_trace {
            trace.set_device(&gpu);
        }
        match &mut self.renderer {
            Some(renderer) => renderer.renew(gpu),
            None => {
                let assets = self.assets.take().ok_or("assets already taken")?;
                let renderer = self.renderer.insert(self.screen.renderer.on(gpu, assets));
                renderer.set_scale(self.screen.render_scale);
                renderer.set_smooth_far(self.screen.smooth_far);
                renderer.set_pictures(render::pictures(&self.screen, false));
                renderer.set_figures(figures);
            }
        }
        Ok(Display { window, surface, config, presenter })
    }

    /// Issue #65: a device lost (a driver reset, say) is made again, the
    /// game going on; the picture comes back with the next frame.
    fn renew_lost_device(&mut self) {
        if !self.renderer.as_ref().is_some_and(|r| r.gpu().lost()) {
            return;
        }
        let Some(w) = self.win.take() else { return };
        tracing::warn!("the GPU device was lost: making another");
        let window = w.window.clone();
        drop(w);
        match self.open_display(window) {
            Ok(w) => self.win = Some(w),
            Err(e) => {
                tracing::error!("no GPU after the device was lost: {e}");
                self.exit = true;
            }
        }
    }

    /// The mods' shapes for the models of the disc that plays.
    fn figures(&self) -> piney_render::Figures {
        figures::figures(&self.screen, false, &self.iso, &self.archive, self.volume)
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        let Some(slot) = self.deck.start(Instant::now()) else { return };
        // Wait out the title and loading screens. Once started, keep the
        // trace continuous even if we leave the field or open a menu.
        if let Some(trace) = &mut self.redraw_trace
            && (!self.deck.wait_for_field || self.mode.motion_scene().is_some())
        {
            self.deck.wait_for_field = false;
            trace.start(self.frame_no, slot);
        }
        self.next_picture.begin(self.screen.fps_cap, Instant::now());
        self.renew_lost_device();
        self.tick(slot);
        self.deck.schedule(slot, self.mode.frame_rate(), self.fast_speed().is_some());
        self.hold_pointer();
        if !self.deck.wait_for_field
            && let Some(trace) = &mut self.redraw_trace
        {
            trace.ticked();
        }
        self.present(slot);
        self.presented = Instant::now();
        if !self.deck.wait_for_field
            && let Some(trace) = &mut self.redraw_trace
            && trace.end(self.presented, self.frame_no, self.deck.output, self.deck.missed)
        {
            self.finished_trace = self.redraw_trace.take();
        }
        if self.exit {
            event_loop.exit();
        }
    }

    /// The HUD and the picture's margins in the window as it is.
    fn hud(&self) -> mode::Hud {
        self.screen.hud(self.win.as_ref().map_or(self.screen.window, |w| (w.config.width, w.config.height)))
    }

    fn present(&mut self, slot: Instant) {
        let speed = self.fast_speed();
        let (Some(renderer), Some(w)) = (&self.renderer, &mut self.win) else { return };
        let frame = match w.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                w.surface.configure(&renderer.gpu().device, &w.config);
                return;
            }
            _ => return,
        };
        if !self.deck.wait_for_field
            && let Some(trace) = &mut self.redraw_trace
        {
            trace.acquired();
        }
        let view = frame.texture.create_view(&Default::default());
        let overlay = self.console.overlay(w.config.width, w.config.height);
        // SetDisplayOffset's DX / DY: 5 video clocks a pixel at 512 wide
        // (MAGH 4), and a line of the interlaced frame a row of the 448.
        let (dx, dy) = self.display_offset;
        let offset = [dx as f32 / 5.0, dy as f32];
        let crtc = Pcrtc { offset, deflicker: self.screen.deflicker, shape: self.screen.fit() };
        // The rewind's or fast-forward's corner mark, when the console is
        // not over it.
        let rate = self.mode.frame_rate();
        let back = self.rewinding.as_ref().map(|h| h.speed(rate));
        let overlay = overlay.or_else(|| match back {
            Some(b) => rewind::mark(self.console.fonts()?, w.config.width, w.config.height, b),
            None => fast::mark(self.console.fonts()?, w.config.width, w.config.height, speed?),
        });
        // A save state's line, for two seconds.
        let notice = self.notice.as_ref().filter(|(_, at)| at.elapsed() < states::NOTICE_FOR);
        let overlay = match notice {
            Some((line, _)) => {
                self.console.fonts().and_then(|f| states::notice(f, w.config.width, w.config.height, line)).or(overlay)
            }
            None => overlay,
        };
        let log = self.console.fonts().and_then(|f| self.journal.overlay(f, w.config.width, w.config.height));
        let commands = w.presenter.present(
            renderer.as_ref(),
            &view,
            w.config.width,
            w.config.height,
            crtc,
            log.or(overlay.as_ref()),
        );
        renderer.gpu().queue.submit([commands]);
        let ready = Instant::now();
        let delay = self.deck.handoff_delay(slot, ready, self.deck.bypass_wait(speed));
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
        if !self.deck.wait_for_field
            && let Some(trace) = &mut self.redraw_trace
        {
            trace.handoff(ready, !delay.is_zero());
        }
        if !self.deck.direct {
            w.window.pre_present_notify();
        }
        renderer.gpu().queue.present(frame);
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.win.is_some() {
            return;
        }
        let (w, h) = self.screen.window;
        let attrs = Window::default_attributes()
            .with_title(if self.launching { "piney".to_string() } else { format!("piney - {}", self.volume.title()) })
            .with_inner_size(winit::dpi::LogicalSize::new(f64::from(w), f64::from(h)))
            .with_fullscreen(self.screen.fullscreen.then_some(winit::window::Fullscreen::Borderless(None)));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                tracing::error!("no window: {e}");
                event_loop.exit();
                return;
            }
        };
        fullscreen::set(&window, self.screen.fullscreen, false);
        let result = self.open_display(window.clone());
        match result {
            Ok(w) => self.win = Some(w),
            Err(e) => {
                tracing::error!("no GPU: {e}");
                event_loop.exit();
                return;
            }
        }
        self.mode.set_hud(self.hud());
        self.last = Instant::now();
        self.deck.next = None;
        self.deck.history = Default::default();
        self.deck.previous_follow = None;
        self.deck.display_screen = None;
        window.request_redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            // The close button asks as Escape does; a second close while
            // the prompt is open quits at once.
            WindowEvent::CloseRequested => {
                if self.quit.is_some() {
                    event_loop.exit();
                } else {
                    self.toggle_quit();
                }
            }
            WindowEvent::Resized(size) => {
                if let (Some(renderer), Some(w)) = (&self.renderer, &mut self.win)
                    && size.width > 0
                    && size.height > 0
                {
                    w.config.width = size.width;
                    w.config.height = size.height;
                    w.surface.configure(&renderer.gpu().device, &w.config);
                    // The size to come back to, out of fullscreen.
                    if !self.screen.fullscreen && !w.window.is_maximized() {
                        let logical = size.to_logical::<f64>(w.window.scale_factor());
                        self.window_size = (logical.width.round() as u32, logical.height.round() as u32);
                    }
                    self.mode.set_hud(self.hud());
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                if let PhysicalKey::Code(code) = event.physical_key {
                    // F11 and Alt+Enter are the window's, never the pad's.
                    if fullscreen::is_switch(code, self.alt) {
                        if pressed && !event.repeat {
                            self.toggle_fullscreen();
                        }
                        return;
                    }
                    if self.journal.enabled && !self.alt && (self.journal.open || code == KeyCode::F4) {
                        if pressed && !event.repeat && (code == KeyCode::F4 || code == KeyCode::Escape) {
                            if self.journal.open
                                || (!self.console.open
                                    && self.quit.is_none()
                                    && !self.launching
                                    && self.rewinding.is_none()
                                    && self.replay.is_empty()
                                    && self.console.fonts().is_some()
                                    && self
                                        .win
                                        .as_ref()
                                        .is_some_and(|w| w.config.width >= 320 && w.config.height >= 180))
                            {
                                self.journal.toggle(self.audio.as_ref());
                                self.keyboard.release_all();
                            }
                        } else if pressed && self.journal.open {
                            self.journal.key(code);
                        }
                        return;
                    }
                    if pressed && matches!(code, KeyCode::F1 | KeyCode::Backquote) {
                        self.console.toggle();
                        if self.console.open {
                            let help = self.help();
                            self.console.set_commands(&help);
                        }
                        self.show_fullscreen();
                        self.keyboard.release_all();
                        return;
                    }
                    if self.console.open {
                        if pressed
                            && let console::Key::Run(line) = self.console.key(code, event.text.as_deref(), self.ctrl)
                        {
                            let answer = self.console_line(&line);
                            self.console.say(&answer);
                        }
                        // Escape closes it: the pointer goes with it.
                        if !self.console.open {
                            self.show_fullscreen();
                        }
                        return;
                    }
                }
                // Escape: the quit prompt, or back to the game from it.
                if event.physical_key == PhysicalKey::Code(KeyCode::Escape) {
                    if pressed && !event.repeat {
                        self.toggle_quit();
                    }
                    return;
                }
                self.keyboard.key(event.physical_key, piney_controls::keyboard::keycap(&event), pressed);
            }
            WindowEvent::ModifiersChanged(m) => {
                self.ctrl = m.state().control_key();
                self.alt = m.state().alt_key();
            }
            // A modifier let go elsewhere is not held here, and the
            // pointer goes back (`hold_pointer`).
            WindowEvent::Focused(false) => {
                self.ctrl = false;
                self.alt = false;
                self.focused = false;
                self.hold_pointer();
            }
            WindowEvent::Focused(true) => self.focused = true,
            // The console's scroll bar: the wheel, the thumb dragged, a page
            // by a click on the track.
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse = (position.x, position.y);
                self.console.motion(position.y);
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                if state == ElementState::Pressed {
                    self.console.press(self.mouse.0, self.mouse.1);
                } else {
                    self.console.release();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => self.console.wheel(match delta {
                MouseScrollDelta::LineDelta(_, y) => y,
                MouseScrollDelta::PixelDelta(p) => (p.y / 40.0) as f32,
            }),
            WindowEvent::RedrawRequested if !self.deck.direct => self.redraw(event_loop),
            _ => {}
        }
    }

    /// The mouse's raw motion, for the mouse camera while it holds the
    /// pointer.
    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event
            && self.pointer_held
        {
            self.mouse_camera.motion(dx, dy);
        }
    }

    /// The next picture: at once, or with `fps_cap` when its time comes.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.deck.direct && self.win.is_some() {
            // The deadline itself starts a draw. There is no second wait for
            // RedrawRequested or a Wayland frame callback. FIFO still limits
            // the surface queue. The clock never spins ahead of a deadline.
            self.redraw(event_loop);
            if let Some(next) = self.deck.next {
                event_loop.set_control_flow(ControlFlow::WaitUntil(next));
            }
            return;
        }
        if let Some(next) = self.deck.next {
            let now = Instant::now();
            if now < next {
                event_loop.set_control_flow(ControlFlow::WaitUntil(next));
            } else if let Some(w) = &self.win {
                // A desktop compositor can coalesce requests. Sleep while
                // waiting for a callback instead of polling for it.
                event_loop.set_control_flow(ControlFlow::WaitUntil(now + deck::SLOT));
                w.window.request_redraw();
            }
            return;
        }
        if let Some(next) = self.next_picture.wait(self.screen.fps_cap, Instant::now()) {
            event_loop.set_control_flow(ControlFlow::WaitUntil(next));
            return;
        }
        event_loop.set_control_flow(ControlFlow::Poll);
        if let Some(w) = &self.win {
            w.window.request_redraw();
        }
    }
}

/// This process's memory as Linux counts it (`/proc/self/status`: resident,
/// of which anonymous, and the peak); None elsewhere.
fn process_memory() -> Option<String> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let mb = |key: &str| -> Option<f64> {
        let line = status.lines().find(|l| l.starts_with(key))?;
        Some(line.split_whitespace().nth(1)?.parse::<f64>().ok()? / 1024.0)
    };
    Some(format!(
        "process: resident {:.0} MB ({:.0} MB anonymous), peak {:.0} MB",
        mb("VmRSS:")?,
        mb("RssAnon:")?,
        mb("VmHWM:")?
    ))
}

/// Use strict FIFO for the opt-in Deck test, including after a reconfigure.
/// Otherwise keep the driver's usual choice for the saved setting.
fn present_mode(vsync: bool, fifo: bool) -> wgpu::PresentMode {
    if fifo {
        wgpu::PresentMode::Fifo
    } else if vsync {
        wgpu::PresentMode::AutoVsync
    } else {
        wgpu::PresentMode::AutoNoVsync
    }
}

/// A pad as a pad log line carries it for [`padlog::read`]: `bytes LX LY
/// RX RY buttons HEX`.
fn pad_bytes(raw: &Raw) -> String {
    format!("bytes {} {} {} {} buttons {:04x}", raw.lx, raw.ly, raw.rx, raw.ry, raw.buttons.bits())
}

/// What a mode asked for: sound to the audio, the rest (mode changes,
/// movies) printed until those parts exist.
fn handle(events: Vec<Event>, audio: Option<&Audio>) {
    for e in events {
        match e {
            Event::MovieAudio(pcm) => {
                if let Some(a) = audio {
                    a.movie_stream(pcm);
                }
                continue;
            }
            Event::StreamPcm(pcm) => {
                if let Some(a) = audio {
                    a.stream_pcm(pcm);
                }
                continue;
            }
            _ => {}
        }
        match (&e, audio) {
            (Event::Se(n), Some(a)) => a.se_on(*n as usize),
            (Event::SeNote { n, note }, Some(a)) => a.se_on_note(*n, *note),
            (Event::Se3d { n, pos, note, ear }, Some(a)) => a.se_on_3d(*n, ear.as_ref(), pos, *note),
            (Event::TobjSeLoopStart, Some(a)) => a.tobj_se_loop_start(),
            (Event::SeLoopOn { keeper, n, pos, ear }, Some(a)) => a.kept_loop_on(*keeper, *n, ear.as_ref(), pos),
            (Event::SeLoopOff { keeper, n, forget }, Some(a)) => a.kept_loop_off(*keeper, *n, *forget),
            (Event::SoundGameOver { replaced }, Some(a)) => a.game_over(*replaced),
            (Event::TobjSeLoop { pos, rate, ear }, Some(a)) => a.tobj_se_loop(ear, pos, *rate),
            (Event::DesktopBgm(n), Some(a)) => a.desktop_bgm(*n),
            (Event::Bgm(n), Some(a)) => a.bgm(*n),
            (Event::SoundFadeOut, Some(a)) => a.sound_fade_out(),
            (Event::BgmStream(n), Some(a)) => {
                if let Err(e) = a.bgm_stream(*n) {
                    tracing::warn!("BGM.BIN track {n}: {e}");
                }
            }
            (Event::BgmStreamStop, Some(a)) => a.bgm_stream_stop(),
            (Event::SkillWords { event_running, char_type, char_id, sid, type_bit }, Some(a)) => {
                a.words_play(*event_running, *char_type, *char_id, *sid, *type_bit);
            }
            (Event::GameArea(area), Some(a)) => a.set_game_area(*area),
            (Event::SceneSound(s), Some(a)) => a.scene_sound(s),
            (Event::Volumes { main, se, bgm, output }, Some(a)) => {
                a.set_volumes(*main, *se, *bgm);
                a.set_output_mode(*output);
            }
            (Event::Voice { event, msg }, Some(a)) => {
                a.voice(*event, *msg);
            }
            (Event::VoiceStop, Some(a)) => a.voice_stop(),
            (Event::VoiceOptions { english, parody, talk_num }, Some(a)) => {
                a.set_voice_options(*english, *parody, *talk_num)
            }
            (Event::SqLoad(ctx), Some(a)) => a.sq_load(*ctx),
            (Event::Brought(order), Some(a)) => a.order(order.clone()),
            (Event::BgmCtrl(w), Some(a)) => {
                a.bgm_ctrl(*w);
            }
            (Event::GameStart, Some(a)) => a.game_start(),
            (Event::InBattle(on), Some(a)) => a.set_in_battle(*on),
            (Event::PgBgm(p), Some(a)) => a.pg_bgm(*p),
            (Event::GateHackSound(n), Some(a)) => a.gate_hack(*n),
            (Event::StreamMusic { num, size, after, game }, Some(a)) => a.stream_music(*num, *size, *after, *game),
            (Event::StreamBgm(r), Some(a)) => a.stream_bgm(*r),
            (Event::SqPlay(n), Some(a)) => a.sq_play(*n),
            (Event::SqStop(n), Some(a)) => a.sq_stop(*n),
            (Event::SqFade { seq, volume, time, mode }, Some(a)) => a.sq_fade(*seq, *volume, *time, *mode),
            (Event::MainVolume(v), Some(a)) => a.set_main_volume(*v),
            (Event::PortVolume { port, volume }, Some(a)) => a.port_volume(*port, *volume),
            (Event::HoldBgm, Some(a)) => a.hold_bgm(),
            (Event::AllSoundOff, Some(a)) => a.all_sound_off(),
            (Event::GameInterrupt { replaced }, Some(a)) => a.game_interrupt(*replaced),
            (Event::MovieAudioStop, Some(a)) => a.movie_stream_stop(),
            // Nothing to hear without an output.
            (
                Event::Voice { .. }
                | Event::VoiceStop
                | Event::VoiceOptions { .. }
                | Event::SqLoad(_)
                | Event::Brought(_)
                | Event::BgmCtrl(_)
                | Event::BgmStream(_)
                | Event::BgmStreamStop
                | Event::SkillWords { .. }
                | Event::GameArea(_)
                | Event::SceneSound(_)
                | Event::GameStart
                | Event::InBattle(_)
                | Event::PgBgm(_)
                | Event::GateHackSound(_)
                | Event::Se3d { .. }
                | Event::TobjSeLoopStart
                | Event::SoundGameOver { .. }
                | Event::TobjSeLoop { .. }
                | Event::SqPlay(_)
                | Event::SqStop(_)
                | Event::SqFade { .. }
                | Event::MainVolume(_)
                | Event::PortVolume { .. }
                | Event::HoldBgm
                | Event::AllSoundOff
                | Event::GameInterrupt { .. }
                | Event::MovieAudio(_)
                | Event::StreamPcm(_)
                | Event::StreamMusic { .. }
                | Event::StreamBgm(_)
                | Event::MovieAudioStop,
                None,
            ) => {}
            // The pad's motors and the picture's place are the app's.
            (Event::Actuate { .. } | Event::DisplayOffset { .. }, _) => {}
            // The game on another disc: the loop that owns the disc does it.
            (Event::Boot(_), _) => {}
            _ => tracing::debug!("mode asks: {e:?}"),
        }
    }
}

/// One `--press` item: frames `from..=to` hold `buttons`, or push a stick
/// fully (x, y; 128 centred), or on frame `from` call a mode's test hook.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Press {
    from: u32,
    to: u32,
    buttons: Buttons,
    stick: Option<(Stick, u8, u8)>,
    #[serde(with = "piney_data::keyed::name_opt")]
    hook: Option<piney_data::keyed::Name>,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
enum Stick {
    Left,
    Right,
}

/// The test hooks `--press F:NAME` can call (`Mode::hook`).
const HOOKS: [&str; 2] = ["gateout", "gofield"];

/// `F:BUTTON,...` or `F-G:BUTTON,...` to presses: BUTTON is a button name,
/// or `lup`, `ldown`, `lleft`, `lright` (`rup` ... for the right stick), or
/// a test hook (`gateout`, `gofield`).
/// The console's font: the game's own bitmap fonts with `xasc00`'s
/// palette; None (no console text) when they cannot be read.
fn console_fonts(iso: &std::path::Path, archive: &Archive) -> Option<piney_desktop::draw::kanji::Fonts> {
    let volume = crate::open_disc(iso).ok()?.volume().ok()?;
    piney_desktop::assets::read_fonts(volume, archive).map_err(|e| tracing::warn!("the console's font: {e}")).ok()
}

/// `dst` made a copy of the directory `src` (a memory card's: one level
/// of save directories and their files).
fn copy_card(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    if dst.exists() {
        std::fs::remove_dir_all(dst)?;
    }
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let to = dst.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_card(&e.path(), &to)?;
        } else {
            std::fs::copy(e.path(), to)?;
        }
    }
    Ok(())
}

fn parse_presses(s: &str) -> Result<Vec<Press>, String> {
    s.split(',')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (f, b) = p.split_once(':').ok_or(format!("{p}: want FRAME:BUTTON"))?;
            let (from, to) = match f.split_once('-') {
                Some((a, b)) => (a.parse(), b.parse()),
                None => (f.parse(), f.parse()),
            };
            let (from, to) = (from.map_err(|_| format!("{p}: bad frame"))?, to.map_err(|_| format!("{p}: bad frame"))?);
            let b = b.to_ascii_lowercase();
            let stick = match b.as_str() {
                "lup" => Some((Stick::Left, 128, 0)),
                "ldown" => Some((Stick::Left, 128, 255)),
                "lleft" => Some((Stick::Left, 0, 128)),
                "lright" => Some((Stick::Left, 255, 128)),
                "rup" => Some((Stick::Right, 128, 0)),
                "rdown" => Some((Stick::Right, 128, 255)),
                "rleft" => Some((Stick::Right, 0, 128)),
                "rright" => Some((Stick::Right, 255, 128)),
                _ => None,
            };
            let hook = HOOKS.iter().copied().find(|h| *h == b);
            let buttons = if stick.is_some() || hook.is_some() {
                Buttons::NONE
            } else {
                piney_controls::button(&b).ok_or(format!("{p}: unknown button"))?
            };
            Ok(Press { from, to, buttons, stick, hook })
        })
        .collect()
}

/// How the game runs, from the command line.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Options {
    iso: PathBuf,
    /// Mails delivered and headlines posted by hand before the desktop.
    mail: Vec<usize>,
    news: Vec<usize>,
    /// The official event scripts run.
    scripts: bool,
    /// The directory standing for memory card slot 1.
    card: Option<PathBuf>,
    /// New Game's name entry runs.
    name_entry: bool,
    /// The logo movies the launcher played, which the title then skips.
    logos_played: i32,
    /// The options kept across the parts (`settings.toml`), in a window;
    /// None headless, which leaves the file alone.
    settings: Option<PathBuf>,
    /// The disc's timing and the voices' language for the run.
    session: session::SessionOptions,
}

/// The disc a mode's events ask the game to start on (the launcher's).
fn boot_request(events: &[Event]) -> Option<PathBuf> {
    events.iter().find_map(|e| match e {
        Event::Boot(p) => Some(p.clone()),
        _ => None,
    })
}

/// A game started on `o.iso`: its archive, volume and mode.
struct Booted {
    archive: Arc<Archive>,
    volume: piney_data::volume::Volume,
    mode: Box<dyn Mode>,
}

/// `archive`, of the disc `volume`, with what the mods have in place of its
/// files and how they have the bodies in them move.
fn with_mods(archive: Archive, volume: piney_data::volume::Volume) -> Archive {
    let mods = piney_mods::loaded();
    moves::with_moves(piney_mods::with_versions(archive, mods, volume), mods)
}

fn boot(o: &Options) -> Result<Booted, String> {
    let mut disc = crate::open_disc(&o.iso).map_err(|e| e.to_string())?;
    let volume = piney_data::volume::of_disc(&mut disc).map_err(|e| e.to_string())?;
    let data = disc.read_path("DATA/DATA.BIN").map_err(|e| e.to_string())?;
    let archive = Arc::new(with_mods(Archive::new(data).map_err(|e| e.to_string())?, volume));
    let mut assets = Assets::new(archive.clone());
    let mode = make_mode("game", &mut assets, o)?;
    Ok(Booted { archive, volume, mode })
}

/// The mods' texts from here on, for a run that takes them.
fn use_texts(run: &settings::Settings) {
    let mods = piney_mods::loaded().iter().filter(|_| run.get(Key::ModText).as_bool());
    let found = Arc::new(Texts::of(mods.filter_map(|m| m.text.as_ref())));
    if found.len() == 0 {
        return;
    }
    tracing::info!("texts of the mods' own: {}", found.len());
    for v in piney_data::volume::Volume::PLAYED {
        piney_data::words::use_words(v, Arc::new(Translated::new(found.clone(), v)));
    }
}

/// The mods' own sounds, for a run that takes them.
fn recordings(run: &settings::Settings) -> Arc<Recordings> {
    let mods = piney_mods::loaded().iter().filter(|_| run.get(Key::ModSounds).as_bool());
    let found = Recordings::of(mods.filter_map(|m| m.sounds.as_ref()));
    if !found.is_empty() {
        tracing::info!("sounds of the mods' own: {}", found.len());
    }
    Arc::new(found)
}

/// The sound for the disc at `path` as `run` has it, or None (said why).
fn open_audio(path: &std::path::Path, run: &settings::Settings) -> Option<Audio> {
    match Audio::open(path) {
        Ok(a) => {
            a.set_modern(run.modern_sound());
            let [voices, ambience] = run.sound_shares();
            a.set_shares(voices, ambience);
            a.set_recordings(recordings(run));
            if a.is_silent() {
                tracing::warn!("no sound: {}", a.silent_reason.as_deref().unwrap_or("no output device"));
            }
            Some(a)
        }
        Err(e) => {
            tracing::warn!("no sound: {e}");
            None
        }
    }
}

fn make_mode(name: &str, assets: &mut Assets, o: &Options) -> Result<Box<dyn Mode>, String> {
    let (kind, arg) = name.split_once(':').unwrap_or((name, ""));
    match kind {
        // An archive no stream table lists, its streams played for looking
        // at them: `loose:STREAM/STRT.BIN:N` (Outbreak's unused scenes).
        "loose" => {
            let (path, n) = arg.rsplit_once(':').filter(|(_, n)| n.parse::<usize>().is_ok()).unwrap_or((arg, "0"));
            let path = if path.is_empty() { "STREAM/STRT.BIN" } else { path };
            Ok(Box::new(loose::LooseMode::new(&o.iso, path, n.parse().unwrap_or(0))?))
        }
        "game" => Ok(Box::new(
            session::Session::after_logos(
                o.iso.clone(),
                assets.archive().clone(),
                o.scripts,
                o.card.clone(),
                o.name_entry,
                o.logos_played,
                o.settings.clone(),
            )?
            .with_options(o.session),
        )),
        "desktop" => {
            // The boot's save (ccSaveData::Init, its text from the disc),
            // the player named Kite.
            let mut disc = crate::open_disc(&o.iso).map_err(|e| format!("{}: {e}", o.iso.display()))?;
            let text = piney_desktop::InitText::from_disc(&mut disc).map_err(|e| format!("ccSaveData::Init: {e}"))?;
            let mut state = piney_desktop::SaveState::fresh_with(&text);
            state.voice = crate::mode::voice_given(text.volume, o.session.voice);
            // Until the event scripts run: mail delivered as `NewMail` does.
            for &m in &o.mail {
                state.save.new_mail(m);
            }
            // Headlines posted (`webnewsList[n]` = 1), likewise.
            for &n in &o.news {
                state.save.set_webnews(n, 1);
            }
            let archive = assets.archive().clone();
            let d = desktop::DesktopMode::new(o.iso.clone(), archive, state, o.scripts, o.card.clone(), o.name_entry)?;
            Ok(Box::new(d))
        }
        // Straight into The World on a new game's save (NewGame(0) over
        // ccSaveData::Init), the player named Kite: `world` in Mac Anu, `world:N` in
        // Root Town N (`saveData.lastTown`), `field:N` in story area N's field (as
        // event 2's `area` and `scene` leave it for 14); `field:N/TYPE,ROW[,SEED]`
        // with another field's type, weather row and seed.
        "world" | "field" | "dungeon" => {
            let mut disc = crate::open_disc(&o.iso).map_err(|e| format!("{}: {e}", o.iso.display()))?;
            // The event task as a new game brings it here (the boot, the
            // desktop's event 1 with the first mails read, the board), so
            // that event 2 opens; `--no-events` leaves it out. The fields
            // start without it.
            let (mut state, vm) = if kind == "world" && o.scripts {
                let (state, vm) = world::new_game_events(&mut disc)?;
                (state, Some(vm))
            } else {
                (world::new_game_state(&mut disc)?, None)
            };
            if kind == "world" && !arg.is_empty() {
                let t: i32 = arg.parse().map_err(|_| format!("world:{arg}: want a town number"))?;
                if !piney_world::town_ported(t) {
                    return Err(format!(
                        "world:{t}: only Mac Anu (0), Dun Loireag (1) and Carmina Gade (2) are ported"
                    ));
                }
                state.save.set_u8(piney_data::save::offset::LAST_TOWN, t as u8);
            }
            let volume = disc.volume().map_err(|e| e.to_string())?;
            let mut scene = piney_world::area::Scene::first_log_in(volume, &mut state.save);
            let mut world_man = None;
            if kind != "world" {
                let (arg, look) = arg.split_once('/').map_or((arg, None), |(a, l)| (a, Some(l)));
                let n: i32 = arg.parse().map_err(|_| format!("{kind}:{arg}: want a story area number"))?;
                let crisis = state.save.u8(piney_data::save::offset::CRISIS) != 0;
                let mut town = scene.town;
                let volume = disc.volume().map_err(|e| e.to_string())?;
                world_man = Some(match area::story_world_man(&mut disc, n, crisis) {
                    Ok(w) => w,
                    // A story map without words (fields 1-8, the boss
                    // arenas): GO(1) keeps the WORLD_MAN of the area the
                    // party came from, area 27 (Theta, town 1) for Skeith's.
                    Err(_) if piney_world::story_map::StoryMapDef::of(n, volume).is_some() => {
                        town = 1;
                        area::story_world_man(&mut disc, 27, crisis)?
                    }
                    Err(e) => return Err(e),
                });
                if let (Some(w), Some(look)) = (world_man.as_mut(), look) {
                    let v: Vec<u32> = look.split(',').filter_map(|x| x.parse().ok()).collect();
                    let [ty, row, ..] = v[..] else { return Err(format!("{kind}:{arg}/{look}: want TYPE,ROW")) };
                    w.field_type = ty;
                    w.weather = row;
                    w.field_seed = v.get(2).copied().unwrap_or(w.field_seed);
                }
                scene.change_scene(SceneTarget::field(town, n), &mut state.save);
                // The dungeon as its entrance leaves it: ChangeArea(2, 0).
                if kind == "dungeon" {
                    scene.change_area(2, 0, &mut state.save);
                }
            }
            let s = session::Session::in_world(
                o.iso.clone(),
                assets.archive().clone(),
                o.card.clone(),
                state,
                vm,
                scene,
                world_man,
            )?
            .with_options(o.session);
            Ok(Box::new(s))
        }
        // Where event N opens, the story before it brought forward; the
        // scripts always run.
        "story" => {
            let n: i32 = arg.parse().map_err(|_| format!("story:{arg}: want an event, one of {:?}", start::POINTS))?;
            let s = start::session(o.iso.clone(), assets.archive().clone(), o.card.clone(), n)?;
            Ok(Box::new(s.with_options(o.session)))
        }
        "test-card" => {
            let file = if arg.is_empty() { "xddesk01" } else { arg };
            Ok(Box::new(TestCard::new(assets, file).ok_or(format!("{file}: not in DATA.BIN"))?))
        }
        _ => Err(format!("unknown mode {name}")),
    }
}

/// The build played when none is named: America's, else Japan's.
fn default_build() -> Option<PathBuf> {
    piney_data::volume::Region::ALL
        .into_iter()
        .filter_map(piney_data::home::build)
        .find(|d| !piney_data::pack::volumes_in(d).is_empty())
}

/// Volume `v`'s tables from `disc`, all of them read: what is wrong with
/// the disc's data is said before the game starts.
fn use_tables(v: piney_data::volume::Volume, disc: PathBuf) -> Result<(), String> {
    let name = disc.display().to_string();
    piney_data::store::use_disc(v, disc)
        .and_then(|()| piney_data::store::preload(v))
        .and_then(|()| piney_battle::tables::Tables::try_of(v).map(|_| ()))
        .map_err(|e| format!("{name}: the port's data for this disc cannot be used: {e}"))
}

/// PCSX2's `.hack` saves (a `.ps2` card image, a folder card, one
/// exported save directory or a slot file, a later part's taken as
/// `volume`'s) onto the card directory `dst`.
fn import_saves(
    src: &std::path::Path,
    dst: &std::path::Path,
    volume: Option<piney_data::volume::Volume>,
) -> Result<String, String> {
    use piney_desktop::card::{self, Brought, Take};
    let done = card::import(src, dst, Take::All { hint: volume }).map_err(|e| e.to_string())?;
    let list: Vec<String> = done.brought.iter().map(Brought::said).collect();
    let kept = done.backup.map(|b| format!("; what it replaced is in {}", b.display())).unwrap_or_default();
    Ok(format!("imported into {}: {}{kept}", dst.display(), list.join(", ")))
}

/// What a mod's author is given to begin from ([`export`], [`sounds`]), and
/// a texture pack made for an emulator as a mod ([`convert`]).
enum Make {
    Textures(PathBuf),
    Music(PathBuf),
    Voices(PathBuf),
    Text(PathBuf),
    Lines(PathBuf),
    Tables(PathBuf),
    Models(PathBuf),
    Files(PathBuf),
    Patches(PathBuf),
    Converted(PathBuf),
}

impl Make {
    /// Made from `discs` as the command line's settings have it, `mods` its
    /// mods folder: where it is and what was done.
    fn of(self, discs: &[PathBuf], run: &Settings, mods: Option<&Path>) -> Result<(PathBuf, String), String> {
        let done = match &self {
            Make::Textures(dir) => export::textures(discs, dir),
            Make::Music(dir) => sounds::music(discs, dir, run.modern_sound()),
            Make::Voices(dir) => sounds::voices(discs, dir, run.get(Key::Voice).as_bool()),
            Make::Text(dir) => texts::export(discs, dir),
            Make::Lines(dir) => lines::export(discs, dir, run.get(Key::Voice).as_bool()),
            Make::Tables(dir) => tables::export(discs, dir),
            Make::Models(dir) => models::export(discs, dir),
            Make::Files(dir) => files::export(discs, dir),
            Make::Patches(of) => files::patches(discs, of),
            Make::Converted(pack) => {
                let mods = mods.map(Path::to_path_buf).or_else(|| Some(piney_data::home::places()?.mods()));
                let (dir, done) = convert::pack(discs, pack, &mods.ok_or("there is no folder for mods")?)?;
                return Ok((dir, done.to_string()));
            }
        };
        let (Make::Textures(dir)
        | Make::Music(dir)
        | Make::Voices(dir)
        | Make::Text(dir)
        | Make::Lines(dir)
        | Make::Tables(dir)
        | Make::Models(dir)
        | Make::Files(dir)
        | Make::Patches(dir)
        | Make::Converted(dir)) = self;
        Ok((dir, done?.to_string()))
    }
}

/// What there is to do for one who makes a mod, with no disc.
enum Begun {
    Mod(String, piney_mods::Language),
    Names(PathBuf),
}

impl Begun {
    /// Done, `mods` the command line's mods folder: what it says.
    fn done(self, mods: Option<PathBuf>) -> Result<String, String> {
        match self {
            Begun::Mod(name, language) => {
                let dir = mods.or_else(|| Some(piney_data::home::places()?.mods()));
                let dir = dir.ok_or("there is no folder for mods")?;
                let of = piney_mods::begin(&dir, &name, language).map_err(|e| format!("{}: {e}", dir.display()))?;
                Ok(format!("begun: {}", of.display()))
            }
            Begun::Names(of) if !of.join(piney_mods::MANIFEST).is_file() => {
                Err(format!("{}: no {} there", of.display(), piney_mods::MANIFEST))
            }
            Begun::Names(of) => {
                piney_mods::write_names(&of).map_err(|e| format!("{}: {e}", of.display()))?;
                Ok(format!("written: the names in {}", of.display()))
            }
        }
    }
}

/// A pad log's first lines: the build, then the gamepads.
fn log_header(pads: &piney_controls::Pads) -> String {
    format!("{}\n{}", launcher::version(), pads.describe())
}

pub fn run(args: impl IntoIterator<Item = String>) -> ExitCode {
    logging::init();
    println!("{}", launcher::version());
    // The disc: --iso, or a build's (--game, else the one piney-build left
    // in the port's folder), else the working tree's Infection image.
    let mut iso = PathBuf::from("work/infection/infection.iso");
    let mut iso_given = false;
    let mut game: Option<PathBuf> = None;
    let mut volume_arg: Option<piney_data::volume::Volume> = None;
    let mut card_given = false;
    let mut mode_name = String::from("game");
    let mut shot: Option<String> = None;
    let mut deck = deck::Clock::default();
    let mut journal = deck::journal::Journal::default();
    let mut town_bench = None;
    let mut frames = 60u32;
    let mut presses = String::new();
    let mut mail: Vec<usize> = Vec::new();
    let mut news: Vec<usize> = Vec::new();
    let mut scripts = true;
    let mut mute = false;
    // The settings' flags, over the file's for this run.
    let mut over = settings::Settings::default();
    let mut pad_log: Option<String> = None;
    let mut mods: Option<PathBuf> = None;
    let mut making: Option<Make> = None;
    let mut begun: Option<Begun> = None;
    let mut import_card: Option<PathBuf> = None;
    let mut replay: Option<String> = None;
    let mut states_dir: Option<PathBuf> = None;
    let mut every: Option<u32> = None;
    let mut console_lines: Option<String> = None;
    let mut quit_at: Option<u32> = None;
    let mut webp_out: Option<String> = None;
    let mut webp_every = 1u32;
    let mut webp_from = 0u32;
    let mut webp_quality = 80.0f32;
    let mut frames_given = false;
    // `--fast N`: a picture every N game frames, as fast-forward shows them.
    let mut fast_every = 1u32;
    let mut name_entry = true;
    let mut card = Some(PathBuf::from("work/memcard/slot1"));
    let mut args = args.into_iter().peekable();
    // `--shot` with no file after it: a headless run all the same.
    let mut shot_bare = false;
    // For another program, by its asking ([`stage`]).
    let mut staged = false;
    while let Some(a) = args.next() {
        match settings::cli::flag(&a, &mut args) {
            Some(Ok((key, v))) => {
                over.set(key, v);
                continue;
            }
            Some(Err(e)) => {
                tracing::error!("{e}");
                return ExitCode::from(2);
            }
            None => {}
        }
        match a.as_str() {
            "--deck-rate" => {
                deck.rate = match args.next().as_deref() {
                    Some("30") => Some(deck::Rate::Native),
                    Some("60") => Some(deck::Rate::Smooth),
                    _ => {
                        tracing::error!("--deck-rate expects 30 or 60");
                        return ExitCode::from(2);
                    }
                };
            }
            "--deck-original-detail" => deck.original_detail = true,
            "--deck-fifo" => deck.fifo = true,
            "--deck-direct" => deck.direct = true,
            "--deck-paced" => deck.paced = true,
            "--deck-camera" => deck.camera = true,
            "--deck-snow" => deck.snow = true,
            "--deck-steady" => deck.steady = true,
            "--deck-motion" => deck.motion = true,
            "--deck-shadows" => deck.shadows = true,
            "--deck-models" => deck.models = true,
            "--deck-town" => deck.town = true,
            "--deck-journal" => journal.enabled = true,
            "--deck-hud" => deck.prism.hud = true,
            "--deck-gate" => deck.prism.gate = true,
            "--deck-field-fx" => deck.prism.field = true,
            "--deck-no-bubbles" => deck.prism.bubbles_off = true,
            "--deck-owners" => deck.prism.owners = true,
            "--deck-ember" => deck.prism.ember = true,
            "--deck-prism" => deck.prism.smooth = true,
            "--deck-water-time" => deck.prism.reflection = true,
            "--deck-water-fine" => deck.prism.fine = true,
            "--deck-ripple" => deck.ripple = true,
            "--deck-anchor" => deck.anchor_mode = deck::Pivot::Show,
            "--deck-anchor-observe" => deck.anchor_mode = deck::Pivot::Observe,
            "--deck-glow" => deck.glow_mode = deck::Pivot::Show,
            "--deck-glow-observe" => deck.glow_mode = deck::Pivot::Observe,
            "--deck-return" => deck.return_mode = deck::Pivot::Show,
            "--deck-return-observe" => deck.return_mode = deck::Pivot::Observe,
            "--deck-stride" => deck.stride_mode = deck::Pivot::Show,
            "--deck-stride-observe" => deck.stride_mode = deck::Pivot::Observe,
            "--deck-pivot" => deck.pivot = deck::Pivot::Show,
            "--deck-scenery" => deck.partial_mode = deck::Pivot::Show,
            "--deck-scenery-observe" => deck.partial_mode = deck::Pivot::Observe,
            "--deck-observe" => deck.pivot = deck::Pivot::Observe,
            "--deck-exact" => deck.exact = true,
            "--trace-field" => deck.wait_for_field = true,
            "--town-bench" | "--probe-check" => {
                let Some(out) = args.next() else {
                    tracing::error!("{a} needs a new output directory");
                    return ExitCode::from(2);
                };
                town_bench = Some((PathBuf::from(out), a == "--probe-check"));
            }
            "--iso" => {
                iso = args.next().map(PathBuf::from).unwrap_or(iso);
                iso_given = true;
            }
            "--game" => game = args.next().map(PathBuf::from),
            "--volume" => {
                let said = args.next().unwrap_or_default();
                volume_arg = piney_data::volume::Volume::named(&said);
                if volume_arg.is_none() {
                    tracing::error!(
                        "--volume wants 1-4 or inf, mut, out, qua (5 to 8, or infj, mutj, outj, quaj, for Japan's), not {said:?}"
                    );
                    return ExitCode::from(2);
                }
            }
            "--mode" => mode_name = args.next().unwrap_or(mode_name),
            "--shot" => match args.peek() {
                Some(n) if !n.starts_with("--") => shot = args.next(),
                _ => shot_bare = true,
            },
            "--frames" => {
                frames = args.next().and_then(|n| n.parse().ok()).unwrap_or(frames);
                frames_given = true;
            }
            "--replay" => replay = args.next(),
            "--states" => states_dir = args.next().map(PathBuf::from),
            "--every" => every = args.next().and_then(|n| n.parse().ok()),
            "--fast" => fast_every = args.next().and_then(|n| n.parse().ok()).unwrap_or(1).max(1),
            "--quit" => quit_at = args.next().and_then(|n| n.parse().ok()),
            "--webp" => webp_out = args.next(),
            "--webp-every" => webp_every = args.next().and_then(|n| n.parse().ok()).unwrap_or(1).max(1),
            "--webp-from" => webp_from = args.next().and_then(|n| n.parse().ok()).unwrap_or(0),
            "--webp-quality" => webp_quality = args.next().and_then(|n| n.parse().ok()).unwrap_or(80.0),
            "--console" => console_lines = args.next(),
            "--press" => presses = args.next().unwrap_or_default(),
            "--mail" => mail = args.next().unwrap_or_default().split(',').filter_map(|m| m.parse().ok()).collect(),
            "--no-events" => scripts = false,
            "--mute" => mute = true,
            "--stage" => staged = true,
            "--pad-log" => pad_log = args.next(),
            "--mods" => mods = args.next().map(PathBuf::from),
            "--export-textures" => making = args.next().map(|dir| Make::Textures(dir.into())),
            "--convert-textures" => making = args.next().map(|pack| Make::Converted(pack.into())),
            "--export-music" => making = args.next().map(|dir| Make::Music(dir.into())),
            "--export-voices" => making = args.next().map(|dir| Make::Voices(dir.into())),
            "--export-text" => making = args.next().map(|dir| Make::Text(dir.into())),
            "--export-lines" => making = args.next().map(|dir| Make::Lines(dir.into())),
            "--export-tables" => making = args.next().map(|dir| Make::Tables(dir.into())),
            "--export-models" => making = args.next().map(|dir| Make::Models(dir.into())),
            "--export-files" => making = args.next().map(|dir| Make::Files(dir.into())),
            "--make-patches" => making = args.next().map(|of| Make::Patches(of.into())),
            "--new-mod" => begun = args.next().map(|name| Begun::Mod(name, piney_mods::Language::Lua)),
            "--new-rhai-mod" => begun = args.next().map(|name| Begun::Mod(name, piney_mods::Language::Rhai)),
            "--mod-names" => begun = args.next().map(|of| Begun::Names(of.into())),
            "--import-card" => import_card = args.next().map(PathBuf::from),
            "--skip-name" => name_entry = false,
            "--card" => {
                card = args.next().map(PathBuf::from);
                card_given = true;
            }
            "--no-card" => {
                card = None;
                card_given = true;
            }
            "--news" => news = args.next().unwrap_or_default().split(',').filter_map(|n| n.parse().ok()).collect(),
            "-V" | "--version" => return ExitCode::SUCCESS,
            "-h" | "--help" => {
                println!(
                    "piney-game [--iso PATH | --game DIR [--volume N]] [--mode MODE] [--no-events] [--mute] {} [--card DIR | --no-card] [--mail N,...] [--news N,...] [--pad-log FILE] [--replay FILE] [--mods DIR] [--export-textures DIR] [--import-card PATH] [--version]",
                    settings::cli::usage()
                );
                println!(
                    "--iso PATH: a disc image, or a disc of a build (DIR/outbreak.disc); --game DIR: a piney-build build (by default {}), its launcher when it holds more than one disc; --volume 1-4 (inf, mut, out, qua): that disc of the build, no launcher",
                    default_build().map_or_else(|| "none".into(), |d| d.display().to_string())
                );
                println!(
                    "piney-game [--iso PATH] [--mode MODE] --shot OUT.png [--frames N] [--press F[-G]:BUTTON,... | --replay FILE] [--every N] [--fast N]"
                );
                println!(
                    "--pad-log FILE: every frame's pad into FILE, the card as it was into FILE.card; --replay FILE: those pads again from a copy of that card (FILE.card-replay), then the live pad"
                );
                println!(
                    "--game DIR --town-bench NEW_DIR [--render-scale N]: compare the renderers in Infection's Mac Anu without a memory card"
                );
                println!("--deck-rate 30|60: pace the window at native or smooth cadence, overriding the FPS cap");
                println!("--deck-original-detail: let Modern honor the original model choices in play");
                println!("--deck-paced: align the handoff after GPU submission with --deck-direct --deck-fifo");
                println!("--deck-direct: use the Deck deadline directly with --deck-rate");
                println!("--deck-shadows: rebuild matched shadow volumes at each accepted midpoint");
                println!("--deck-models: recover nearby animated models in world space");
                println!("--deck-town: extend Return to cleared town contacts");
                println!(
                    "--deck-anchor / --deck-anchor-observe  Sample paw dust, status sprites and the primary cursor\n--deck-journal  History with Start + Select, L3 + Up or F4\n--deck-hud  Smooth actor-linked targeting and combat marks\n--deck-gate  Sample the Chaos Gate on stable gate pages\n--deck-field-fx  Smooth field fades and lens flares\n--deck-no-bubbles  Keep original NPC speech motion\n--deck-ember  Interpolate smoke, clouds and drifting masks\n--deck-owners  Require matching shadow owners\n--deck-prism  Smooth bubble groups and pickup particles\n--deck-water-time  Half-step canal coordinates\n--deck-water-fine  Sample the canal image at 512x512\n--deck-ripple  Add water, magic circle sparks and chest shadow pairing to Anchor"
                );
                println!("--deck-glow / --deck-glow-observe: smooth or measure dungeon glow sprites");
                println!("--deck-return / --deck-return-observe: ease or observe large follow camera releases");
                println!("--deck-stride / --deck-stride-observe: move a held pose or just log the possible recovery");
                println!("--deck-scenery / --deck-scenery-observe: show or only measure partial scenery recovery");
                println!("--deck-pivot: retry low-match follow-camera moves with a stable target");
                println!("--deck-observe: measure the same retry but retain the original decision");
                println!("--deck-motion: sample short field camera turns on their arc for matched scenery");
                println!("--deck-steady: keep fixed-speed fast-forward and recovery on paced deadlines");
                println!("--deck-snow: render supported field flakes between eligible game poses");
                println!("--deck-camera: match rigid scenery in world space at 60");
                println!("--deck-fifo: request strict FIFO presentation for this session");
                println!("--deck-exact: keep the presentation cadence but skip intermediate poses");
                println!("--trace-field: wait until the first playable area to start PINEY_REDRAW_CSV");
                println!("--probe-check NEW_DIR: check the timers with a synthetic frame, no disc needed");
                println!("--every N: with --shot, a picture every N frames too (OUT-FRAME.png)");
                println!(
                    "--states DIR: with --replay, the pad log's state_save and state_load lines keep the slots as files in DIR (as the window keeps them in the home's states folder); without it, for the run"
                );
                println!(
                    "--fast N: with --shot, the game drawn only every N frames, as fast-forward shows it (the frames are the same; the pictures asked for are drawn)"
                );
                println!(
                    "--export-textures DIR: every texture of the discs as a PNG in DIR, under the name a mod's own would have, then done; files there already are left alone"
                );
                println!(
                    "--convert-textures PACK: the folder PACK, a texture pack made for an emulator (PNG and DDS files), as a mod of its name, each picture for the texture it looks like, then done"
                );
                println!(
                    "--export-music DIR: the discs' music as FLAC files in DIR, under the names a mod's own recordings would have, then done (with --sound modern, as that plays it); files there already are left alone"
                );
                println!("--export-voices DIR: the same for the voice lines, in the language of --voice");
                println!(
                    "--export-text DIR: what a player reads in the game as translation files (.po) in DIR, a file a disc and each text once, then done; a file there already is left alone, its texts too"
                );
                println!(
                    "--export-lines DIR: what is said in the game as a table (.csv) in DIR, a file a disc: each line, who says it, what a recording of it is called and whether the game has one, then done; a file there already is left alone"
                );
                println!(
                    "--export-tables DIR: the numbers, switches and names of the game's tables as TOML files in DIR, a folder a disc, then done; a file there already is left alone"
                );
                println!(
                    "--export-models DIR: the characters, monsters, weapons and other models of the discs as .glb files in DIR, which Blender opens, under the names a mod's own would have, then done; files there already are left alone"
                );
                println!(
                    "--export-files DIR: the scene files of the discs' DATA.BIN (.ccs) in DIR, one that differs from disc to disc in a folder of each, then done; files there already are left alone"
                );
                println!(
                    "--make-patches MOD: for each .ccs in the folder disc of the mod in the folder MOD, a patch to the game's file (.bps) beside it, which is what to hand on, then done"
                );
                println!(
                    "--new-mod NAME: a mod called so begun in the mods folder (--mods DIR another): a manifest, a script in Lua that does a little and the names an editor completes, then done; --new-rhai-mod NAME: its script in Rhai"
                );
                println!(
                    "--mod-names MOD: this version's names for an editor put into the folder MOD of a mod in Lua, then done"
                );
                println!("--quit N: with --shot, Escape's quit prompt opened at frame N (the game stops under it)");
                println!(
                    "--webp OUT.webp [--webp-from F] [--webp-every N] [--webp-quality Q]: the frames from F on (every Nth, lossy at Q, 80) as one animated WebP; runs headless like --shot (--shot OUT.webp does the same); a loose stream with no --frames records once through"
                );
                println!(
                    "--console \"CMD;CMD\": with --shot, the debug console's commands run first and the console shown (in the window, F1 opens it; help lists them)"
                );
                println!(
                    "modes: game (default), desktop, world[:TOWN], field:N, dungeon:N, story:N (N = 3, 4, 10-31), test-card[:FILE], loose[:PATH][:N] (an untabled stream archive, STREAM/STRT.BIN by default; START for the next)"
                );
                println!(
                    "The settings' flags hold for this run, over settings.toml (the voices' over the save's Option menu too), and are not written back:"
                );
                println!("{}", settings::cli::help());
                return ExitCode::SUCCESS;
            }
            other => {
                tracing::error!("unknown argument {other}");
                return ExitCode::from(2);
            }
        }
    }
    if let Some(begun) = begun {
        return match begun.done(mods) {
            Ok(said) => {
                println!("{said}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }

    if let Some((out, check)) = &town_bench {
        let scale = over.display().render_scale;
        if *check {
            return town_bench::check(out, scale);
        }
        if game.is_none() || import_card.is_some() || replay.is_some() || iso_given {
            tracing::error!("--town-bench needs --game DIR and runs without imports, ISO or replay");
            return ExitCode::from(2);
        }
        card = None;
        card_given = true;
        scripts = false;
        mode_name = "world:0".into();
        volume_arg = Some(piney_data::volume::Volume::Inf);
    }
    // A build of the discs (piney-build): which disc, or the launcher.
    let mut launch: Option<(PathBuf, launcher::Discs)> = None;
    let mut built: Vec<PathBuf> = Vec::new();
    let build = match &game {
        Some(dir) => Some(dir.clone()),
        None if !iso_given => default_build(),
        None => None,
    };
    if volume_arg.is_some() && build.is_none() {
        tracing::error!("--volume picks a disc of a build: give --game DIR, or build one with piney-build");
        return ExitCode::from(2);
    }
    if let Some(dir) = &build {
        let found = piney_data::pack::volumes_in(dir);
        if found.is_empty() {
            tracing::error!("{}: no build there (piney-build makes one)", dir.display());
            return ExitCode::from(1);
        }
        built = found.iter().map(|(_, p)| p.clone()).collect();
        let mut discs: launcher::Discs = Default::default();
        for (v, path) in &found {
            discs[*v] = Some(path.clone());
        }
        iso = match volume_arg {
            Some(v) => match discs[v].clone() {
                Some(p) => p,
                None => {
                    tracing::error!("{}: the build has no {}", dir.display(), v.title());
                    return ExitCode::from(1);
                }
            },
            // The launcher plays from Outbreak's disc when there is one.
            None => discs[piney_data::volume::Volume::Out].clone().unwrap_or_else(|| found[0].1.clone()),
        };
        if volume_arg.is_none() && mode_name == "game" && found.len() > 1 {
            launch = Some((dir.clone(), discs));
        } else if volume_arg.is_none() {
            iso = found[0].1.clone();
        }
        // A build's saves live in the port's folder, not the working tree.
        if !card_given {
            card = piney_data::home::places().map(|p| p.memory_card());
        }
    }
    // --import-card: PCSX2's saves onto the card, then done.
    if let Some(src) = import_card {
        let Some(dst) = &card else {
            tracing::error!("--import-card: no memory card (--no-card)");
            return ExitCode::from(2);
        };
        // The save directories are named by the build's discs (worklog 637).
        for (v, path) in build.iter().flat_map(|d| piney_data::pack::volumes_in(d)) {
            if let Err(e) = use_tables(v, path) {
                tracing::error!("{e}");
                return ExitCode::from(1);
            }
        }
        match import_saves(&src, dst, volume_arg) {
            Ok(text) => println!("{text}"),
            Err(e) => {
                tracing::error!("{e}");
                return ExitCode::from(1);
            }
        }
        return ExitCode::SUCCESS;
    }
    // The port's data from the disc (`plans/build-data.md`): a disc image's
    // made once into the port's folder, while the executable can still be
    // read; a build's discs hold their own. A build's every disc, though one
    // volume plays: the card's saves are listed by each volume's tables.
    let playing: Vec<PathBuf> = if built.is_empty() { vec![iso.clone()] } else { built };
    // Every disc named first: a later volume's data is made with
    // Infection's beside it, whichever comes first or has its data.
    let mut cx = piney_build::Gen::new();
    for path in &playing {
        if let Ok(v) = crate::open_disc(path).and_then(|mut d| d.volume()) {
            cx.use_disc(v, path.clone());
        }
    }
    for path in &playing {
        match piney_build::image_data(&mut cx, path) {
            Ok(true) => println!("{}: the port's data made from the disc (once)", path.display()),
            Ok(false) => {}
            Err(e) => {
                tracing::error!("{e}");
                return ExitCode::from(1);
            }
        }
        let ready = crate::open_disc(path).map(|mut d| piney_data::pack::has_port_data(&mut d)).unwrap_or(false);
        if !ready {
            tracing::error!(
                "{}: no port data of this version (a build another version made): run piney-build again",
                path.display()
            );
            return ExitCode::from(1);
        }
    }
    // A window keeps the settings across the parts; a headless run leaves
    // the file alone and takes the defaults, under the flags.
    let windowed = !(town_bench.is_some() || shot.is_some() || shot_bare || webp_out.is_some() || staged);
    let settings_path = windowed.then(settings::path).flatten();
    let file = settings_path.as_deref().and_then(settings::Settings::load);
    let run = file.unwrap_or_default().with(&over);
    // The player's mods, before anything asks which rules there are and
    // before a table is read, in whose words it is; a headless run has none
    // but those it is told of, and what a mod is made from is the discs'.
    if making.is_none() {
        if let Some(dir) = mods.as_ref().filter(|dir| !dir.is_dir()) {
            eprintln!("--mods {}: no such folder", dir.display());
            return ExitCode::FAILURE;
        }
        let own = || Some(piney_data::home::places().filter(|_| windowed)?.mods());
        if let Some(dir) = mods.clone().or_else(own) {
            piney_mods::load(&dir);
            use_texts(&run);
        }
        piney_mods::load_shipped();
        piney_mods::use_tables();
        piney_world::shape::read_by(figures::solids);
    }
    // Each volume's tables come from its disc's port data.
    for path in &playing {
        if let Ok(v) = crate::open_disc(path).and_then(|mut d| d.volume())
            && let Err(e) = use_tables(v, path.clone())
        {
            tracing::error!("{e}");
            return ExitCode::from(1);
        }
    }
    // What a mod is made from, then done.
    if let Some(making) = making {
        let done = making.of(&playing, &over, mods.as_deref());
        return match done {
            Ok((dir, done)) => {
                println!("{}: {done}", dir.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                tracing::error!("{e}");
                ExitCode::from(1)
            }
        };
    }
    let mut disc = match crate::open_disc(&iso) {
        Ok(d) => d,
        Err(e) => {
            tracing::error!("{}: {e}", iso.display());
            return ExitCode::from(1);
        }
    };
    // Which of the four discs (plans/volumes.md); the window's title names it.
    let volume = match piney_data::volume::of_disc(&mut disc) {
        Ok(v) => v,
        Err(e) => {
            tracing::error!("{}: {e}", iso.display());
            return ExitCode::from(1);
        }
    };
    let data = match disc.read_path("DATA/DATA.BIN") {
        Ok(d) => d,
        Err(e) => {
            tracing::error!("{}: {e}", iso.display());
            return ExitCode::from(1);
        }
    };
    let archive = match Archive::new(data) {
        Ok(a) => Arc::new(with_mods(a, volume)),
        Err(e) => {
            tracing::error!("{}: DATA/DATA.BIN: {e}", iso.display());
            return ExitCode::from(1);
        }
    };
    // An empty directory is a formatted card with no save on it yet.
    if let Some(dir) = &card
        && let Err(e) = std::fs::create_dir_all(dir)
    {
        tracing::warn!("{}: {e}; no memory card", dir.display());
        card = None;
    }
    let replay = match &replay {
        Some(path) => {
            let snap = PathBuf::from(format!("{path}.card"));
            if snap.is_dir() {
                let copy = PathBuf::from(format!("{path}.card-replay"));
                match copy_card(&snap, &copy) {
                    Ok(()) => card = Some(copy),
                    Err(e) => tracing::warn!("{}: {e}", copy.display()),
                }
            } else {
                tracing::warn!("{}: no card kept with the log; the current card is used", snap.display());
            }
            match padlog::read(path) {
                Ok(r) => {
                    tracing::error!(
                        "replay: {} frames from {path}",
                        r.iter().filter(|s| matches!(s, padlog::Step::Pad(_))).count()
                    );
                    r
                }
                Err(e) => {
                    tracing::error!("{e}");
                    return ExitCode::from(2);
                }
            }
        }
        None => std::collections::VecDeque::new(),
    };
    // The card as the run begins (the replay's copy when replaying), kept
    // for a pad log written now or later from the console.
    let record = padlog::Record::new(card.as_deref());
    let mut assets = Assets::new(archive.clone());
    // The toolset's world has the player's switches, and writes none.
    let rule_lines = settings_path
        .clone()
        .or_else(|| staged.then(settings::path).flatten())
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| settings::rule_lines(&t))
        .unwrap_or_default();
    let display = run.display();
    // The disc's time between areas (issue #81), and the voices' language.
    let session = session::SessionOptions {
        dvd: run.disc_speed().map(dvd::Dvd::at),
        voice: over.is_given(Key::Voice).then(|| over.get(Key::Voice).as_bool()),
    };
    let options = Options {
        iso: iso.clone(),
        mail,
        news,
        scripts,
        card: card.clone(),
        name_entry,
        logos_played: 0,
        settings: settings_path.clone(),
        session,
    };
    let launching = launch.is_some();
    let made = match &launch {
        Some((dir, discs)) => Ok(Box::new(
            launcher::LauncherMode::new(
                discs.clone(),
                Some(dir.join("launcher.txt")),
                console_fonts(&iso, &archive),
                Some((&archive, volume)),
            )
            .with_main_volume(file.map(|s| s.main_volume())),
        ) as Box<dyn Mode>),
        None => make_mode(&mode_name, &mut assets, &options),
    };
    let mut mode = match made {
        Ok(m) => m,
        Err(e) => {
            tracing::error!("{e}");
            return ExitCode::from(2);
        }
    };

    if let Some((out, _)) = town_bench {
        return town_bench::measure(&out, mode.as_mut(), &archive, display.render_scale, false);
    }
    // A shot named `.webp` is the recording; `--webp` or a bare `--shot`
    // alone still runs headless, with no PNG.
    if shot.as_deref().is_some_and(|s| s.to_ascii_lowercase().ends_with(".webp")) {
        webp_out = shot.take();
    }
    if !windowed {
        let out = shot.clone().unwrap_or_default();
        let presses = match parse_presses(&presses) {
            Ok(p) => p,
            Err(e) => {
                tracing::error!("{e}");
                return ExitCode::from(2);
            }
        };
        let mut renderer = match Gpu::headless().map(|gpu| display.renderer.on(gpu, assets)) {
            Ok(g) => g,
            Err(e) => {
                tracing::error!("no GPU: {e}");
                return ExitCode::from(1);
            }
        };
        renderer.set_scale(display.render_scale);
        renderer.set_smooth_far(display.smooth_far);
        renderer.set_pictures(render::pictures(&display, true));
        renderer.set_figures(figures::figures(&display, true, &iso, &archive, volume));
        mode.set_hud(display.hud(display.window));
        mode.set_rules(&rule_lines);
        mode.set_hands(&extra::hands::of(&settings::keys::bindings(&run)));
        if staged {
            let (asks, answers) = (std::io::stdin().lock(), std::io::stdout());
            return match stage::run(mode.as_mut(), renderer.as_mut(), asks, answers) {
                // Who asks may close while a frame is on its way.
                Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => {
                    tracing::error!("--stage: {e}");
                    ExitCode::FAILURE
                }
                _ => ExitCode::SUCCESS,
            };
        }
        let mut pad = Pad::default();
        let mut replay = replay;
        if !frames_given && !replay.is_empty() {
            frames = replay.iter().filter(|s| matches!(s, padlog::Step::Pad(_))).count() as u32;
        }
        // `--every`'s pictures are named after the PNG, or the WebP.
        let named = if out.is_empty() { webp_out.clone().unwrap_or_else(|| "shot".into()) } else { out.clone() };
        let stem = named.strip_suffix(".png").or_else(|| named.strip_suffix(".webp")).unwrap_or(&named).to_string();
        // A mode that ends by itself (a loose stream), with no `--frames`,
        // runs once through (up to ten minutes).
        let to_end = !frames_given && mode.ends();
        if to_end {
            frames = 60 * 60 * 10;
        }
        let mut console = console::Console::new(None);
        if console_lines.is_some() {
            console = console::Console::new(console_fonts(&iso, &archive));
            console.open = true;
        }
        let mut prompt: Option<quit::QuitPrompt> = None;
        // `--webp`: the frames kept, and the vertical blanks since the last.
        let mut recorder: Option<webp::Recorder> = None;
        let mut since = 0u32;
        let record =
            |renderer: &dyn Renderer, f: u32, rate: u32, recorder: &mut Option<webp::Recorder>, since: &mut u32| {
                if webp_out.is_none() || f < webp_from {
                    return;
                }
                *since += rate;
                if !(f - webp_from).is_multiple_of(webp_every) {
                    return;
                }
                let (w, h) = renderer.target_size();
                if recorder.is_none() {
                    match webp::Recorder::new(w, h, webp_quality) {
                        Ok(r) => *recorder = Some(r),
                        Err(e) => {
                            tracing::error!("{e}");
                            return;
                        }
                    }
                }
                if let Some(r) = recorder.as_mut()
                    && let Err(e) = r.add(&renderer.read_back(), *since)
                {
                    tracing::error!("{e}");
                }
                *since = 0;
            };
        let mut ran = 0u32;
        // Under `--fast`, the frames not shown, drawn only when a later
        // one reads them (as the window's fast-forward).
        let mut undrawn = catch_up::CatchUp::default();
        let mut headless_states = states::Headless::new(states::Slots::new(states_dir));
        // A pad log with `rewind_to` lines: the states the window kept for
        // its rewind, kept again at the same frames.
        let rewinds = replay.iter().any(|s| matches!(s, padlog::Step::Console(l) if l.starts_with("rewind_to")));
        let rewind_config = rewind::Config { on: rewinds, ..rewind::Config::of(&run) };
        let mut ring = rewind::Ring::default();
        for f in 0..frames {
            // The console's commands once the mode has run a frame.
            if f == 1
                && let Some(lines) = &console_lines
            {
                for l in lines.split(';') {
                    console.say(&format!("> {l}"));
                    let answer = mode.console(l);
                    println!("console> {l}\n{answer}");
                    console.say(&answer);
                }
            }
            let analog = presses.iter().any(|p| p.stick.is_some());
            let mut raw = Raw { analog, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
            while let Some(step) = replay.pop_front() {
                match step {
                    // A save state's line, as the window does it.
                    padlog::Step::Console(l) if l.starts_with("state_") => {
                        let picture = undrawn.latest().cloned();
                        let answer = headless_states.line(
                            mode.as_mut(),
                            &mut pad,
                            &l,
                            picture.as_ref(),
                            (&archive, &iso, card.as_deref()),
                        );
                        if let Ok(Some(p)) = &answer {
                            renderer.set_overlay(mode.archive());
                            renderer.render(p);
                        }
                        if let Ok(p) = &answer
                            && l.starts_with("state_load")
                        {
                            undrawn.replaced(p.clone());
                            ring.clear();
                        }
                        println!("frame {f}: replay console> {l}\n{}", answer.map_or_else(|e| e, |_| "done".into()));
                    }
                    // The rewind let go, as the window does it.
                    padlog::Step::Console(l) if l.starts_with("rewind_to") => {
                        let against = piney_data::keyed::Against {
                            archive: archive.clone(),
                            volume,
                            disc: Some(iso.clone()),
                            card: card.clone(),
                        };
                        let answer = l
                            .split_whitespace()
                            .nth(1)
                            .and_then(|n| n.parse::<u64>().ok())
                            .ok_or_else(|| format!("{l}: want a frame"))
                            .and_then(|at| ring.land_at(at, against))
                            .and_then(|s| headless_states.live(mode.as_mut(), &mut pad).restore(s));
                        if let Ok(p) = &answer {
                            if let Some(p) = p {
                                renderer.set_overlay(mode.archive());
                                renderer.render(p);
                            }
                            undrawn.replaced(p.clone());
                        }
                        println!("frame {f}: replay console> {l}\n{}", answer.map_or_else(|e| e, |_| "done".into()));
                    }
                    padlog::Step::Console(l) => {
                        let answer = mode.console(&l);
                        println!("replay console> {l}\n{answer}");
                    }
                    padlog::Step::Pad(r) => {
                        raw = r;
                        break;
                    }
                }
            }
            for p in presses.iter().filter(|p| (p.from..=p.to).contains(&f)) {
                raw.buttons |= p.buttons;
                match p.stick {
                    Some((Stick::Left, x, y)) => (raw.lx, raw.ly) = (x, y),
                    Some((Stick::Right, x, y)) => (raw.rx, raw.ry) = (x, y),
                    None => {}
                }
                if let Some(h) = p.hook.filter(|_| f == p.from)
                    && !mode.hook(h)
                {
                    tracing::warn!("frame {f}: the mode has no hook {h}");
                }
            }
            // Escape's prompt from frame `quit_at`: the game's frame then
            // held, the prompt run on the presses after it.
            if quit_at == Some(f)
                && let Some(fonts) = console_fonts(&iso, &archive)
            {
                prompt = Some(quit::QuitPrompt::open(volume, &archive, fonts, mode.save_copy()));
            }
            if let Some(q) = prompt.as_mut().filter(|q| q.holding()) {
                let answer = q.frame(&raw);
                println!("frame {f}: quit prompt {answer:?}");
                let frame = q.picture(mode.frame_rate());
                renderer.render(&frame);
                record(renderer.as_ref(), f, mode.frame_rate(), &mut recorder, &mut since);
                ran = f + 1;
                if answer != quit::Answer::Open {
                    renderer.render(&q.backdrop());
                    prompt = None;
                }
                if let Some(n) = every.filter(|&n| n > 0 && (f + 1) % n == 0) {
                    let _ = n;
                    let (w, h) = renderer.target_size();
                    let path = format!("{stem}-{:06}.png", f + 1);
                    if let Err(e) = std::fs::write(&path, piney_data::png::encode(w, h, &renderer.read_back())) {
                        tracing::warn!("{path}: {e}");
                    }
                }
                continue;
            }
            pad.read(&raw);
            let mut frame = mode.step(&pad);
            renderer.set_looks(mode.looks());
            headless_states.stepped();
            if to_end && mode.finished() {
                break;
            }
            if console.open {
                console.draw(&mut frame);
            }
            let events = mode.take_events();
            let boot_path = boot_request(&events);
            handle(events, None);
            // Every frame, as the window draws them; under `--fast` the
            // shown ones and those a picture is asked of.
            let asked = every.is_some_and(|n| n > 0 && (f + 1) % n == 0)
                || webp_out.is_some() && f >= webp_from && (f - webp_from).is_multiple_of(webp_every);
            let shown = (f + 1).is_multiple_of(fast_every) || f + 1 == frames;
            undrawn.stepped(frame, mode.archive(), |fr, overlay| {
                renderer.set_overlay(overlay);
                renderer.render(fr);
            });
            if rewind_config.on && headless_states.frame_no().is_multiple_of(rewind::EVERY) {
                let rate = mode.frame_rate().max(1);
                let mut live = headless_states.live(mode.as_mut(), &mut pad);
                let frame_no = *live.frame_no;
                if let Some(view) = live.view(undrawn.latest())
                    && let Err(e) = ring.take(&view, volume, rate, &rewind_config)
                {
                    tracing::warn!("rewind: frame {frame_no}'s state not kept: {e}");
                }
            }
            if shown || asked || prompt.is_some() || boot_path.is_some() {
                undrawn.draw(|fr, overlay| {
                    renderer.set_overlay(overlay);
                    renderer.render(fr);
                });
            }
            // The prompt opened this frame: this picture held under it.
            if let Some(q) = prompt.as_mut() {
                q.hold(Some(renderer.as_mut()), None);
            }
            record(renderer.as_ref(), f, mode.frame_rate(), &mut recorder, &mut since);
            ran = f + 1;
            if let Some(n) = every.filter(|&n| n > 0 && (f + 1) % n == 0) {
                let _ = n;
                let (w, h) = renderer.target_size();
                let path = format!("{stem}-{:06}.png", f + 1);
                if let Err(e) = std::fs::write(&path, piney_data::png::encode(w, h, &renderer.read_back())) {
                    tracing::warn!("{path}: {e}");
                }
                println!("{path}: {}", mode.title());
            }
            // The launcher's choice, once its last frame is drawn: the game
            // on that disc from here.
            if let Some(path) = boot_path {
                match boot(&Options {
                    iso: path.clone(),
                    logos_played: launcher::LOGOS.len() as i32,
                    ..options.clone()
                }) {
                    Ok(b) => {
                        renderer.set_archive(b.archive.clone());
                        renderer.set_figures(figures::figures(&display, true, &path, &b.archive, b.volume));
                        mode = b.mode;
                        println!("launcher: {} at frame {}", b.volume.title(), f + 1);
                    }
                    Err(e) => tracing::warn!("{}: {e}", path.display()),
                }
            }
        }
        undrawn.draw(|fr, overlay| {
            renderer.set_overlay(overlay);
            renderer.render(fr);
        });
        let full = |p: &str| std::fs::canonicalize(p).map_or_else(|_| p.to_string(), |a| a.display().to_string());
        if !out.is_empty() {
            let (w, h) = renderer.target_size();
            if let Err(e) = std::fs::write(&out, piney_data::png::encode(w, h, &renderer.read_back())) {
                tracing::error!("{out}: {e}");
                return ExitCode::from(1);
            }
            println!("{} after {ran} frames -> {}", mode.title(), full(&out));
        } else {
            println!("{} after {ran} frames", mode.title());
        }
        if let (Some(r), Some(path)) = (recorder, webp_out.as_deref()) {
            match r.finish(path, mode.frame_rate() * webp_every) {
                Ok(n) => println!("{n} frames -> {}", full(path)),
                Err(e) => tracing::error!("{e}"),
            }
        }
        return ExitCode::SUCCESS;
    }

    let event_loop = match EventLoop::new() {
        Ok(l) => l,
        Err(e) => {
            tracing::error!("no display to open a window on: {e}");
            return ExitCode::from(1);
        }
    };
    event_loop.set_control_flow(ControlFlow::Poll);
    // The pads present at start, said in the log at once.
    let mut pads = piney_controls::Pads::new();
    pads.poll(Instant::now());
    for n in pads.take_notes() {
        tracing::info!("{n}");
    }
    let mut record = record;
    if let Some(path) = pad_log {
        let header = log_header(&pads);
        match record.start(std::path::Path::new(&path), &header) {
            Ok(_) => tracing::info!("pad log: {path}"),
            Err(e) => tracing::error!("{e}"),
        }
    }
    let audio = if mute { None } else { open_audio(&iso, &run) };
    let bindings = settings::keys::bindings(&run);
    let (tuning, mouse_camera) = (settings::tuning::tuning(&run), settings::tuning::mouse(&run));
    let fast = fast::FastForward::new(fast::Config::of(&run));
    let state_controls = states::Controls::new(states::Config::of(&run));
    if (deck.town || deck.glow_mode != deck::Pivot::Off) && deck.return_mode != deck::Pivot::Show {
        tracing::error!("Orbit requires --deck-return");
        return ExitCode::from(2);
    }
    if deck.return_mode != deck::Pivot::Off && (deck.pivot != deck::Pivot::Show || deck.exact) {
        tracing::error!("Return requires --deck-pivot and smooth presentation");
        return ExitCode::from(2);
    }
    if deck.stride_mode != deck::Pivot::Off && (!deck.models || deck.partial_mode != deck::Pivot::Off) {
        tracing::error!("Stride requires --deck-models and runs separately from Scenery");
        return ExitCode::from(2);
    }
    if deck.partial_mode != deck::Pivot::Off && deck.pivot != deck::Pivot::Show {
        tracing::error!("Scenery comparison requires --deck-pivot");
        return ExitCode::from(2);
    }
    if (deck.shadows || deck.models) && deck.pivot != deck::Pivot::Show {
        tracing::error!("--deck-shadows and --deck-models require --deck-pivot");
        return ExitCode::from(2);
    }
    if deck.pivot != deck::Pivot::Off && !(deck.motion && deck.camera && deck.rate == Some(deck::Rate::Smooth)) {
        tracing::error!("the camera trial requires --deck-camera --deck-motion --deck-rate 60");
        return ExitCode::from(2);
    }
    if deck.steady && !deck.paced {
        tracing::error!("--deck-steady requires --deck-paced");
        return ExitCode::from(2);
    }
    if deck.paced && !(deck.direct && deck.fifo && deck.rate == Some(deck::Rate::Smooth)) {
        tracing::error!("--deck-paced requires --deck-direct --deck-fifo --deck-rate 60");
        return ExitCode::from(2);
    }
    if deck.direct && deck.rate.is_none() {
        tracing::error!("--deck-direct requires --deck-rate");
        return ExitCode::from(2);
    }
    let mut app = App {
        journal,
        mode,
        display_offset: (0, 0),
        run,
        rule_lines,
        rules_logged: None,
        screen: display,
        settings_path,
        window_size: display.window,
        next_picture: FrameCap::new(Instant::now()),
        presented: Instant::now(),
        deck,
        redraw_trace: town_bench::live::Trace::requested(),
        finished_trace: None,
        assets: Some(assets),
        renderer: None,
        adapter: None,
        win: None,
        display: event_loop.owned_display_handle(),
        instance: None,
        hands: extra::hands::of(&bindings),
        hands_seen: false,
        keyboard: piney_controls::Keyboard::new(bindings),
        pads,
        mouse_camera,
        tuning,
        focused: true,
        pointer_held: false,
        pad: Pad::default(),
        last: Instant::now(),
        pace: fast::Pace::default(),
        fast,
        states: states::Slots::of(volume),
        state_controls,
        notice: None,
        earned: None,
        rewind: rewind::Config::of(&run),
        ring: rewind::Ring::default(),
        rewinding: None,
        landing: None,
        undrawn: catch_up::CatchUp::default(),
        sound_pace: piney_sound::Pace::Normal,
        audio,
        record,
        replay,
        frame_no: 0,
        console: console::Console::new(console_fonts(&iso, &archive)),
        iso,
        archive,
        card,
        volume,
        actuator: piney_input::actuator::Actuator::default(),
        rumble: None,
        ctrl: false,
        alt: false,
        mouse: (0.0, 0.0),
        quit: None,
        exit: false,
        options,
        mute,
        launching,
        watch: None,
    };
    app.mode.set_hud(app.hud());
    app.apply_rules();
    app.listen();
    // The console's lines typed, kept between runs in the build's folder.
    if let Some(places) = piney_data::home::places().filter(|p| p.root.is_dir()) {
        app.console.keep_history(places.console_history());
    }
    if let Err(e) = event_loop.run_app(&mut app) {
        tracing::error!("{e}");
    }
    app.remember_window();
    ExitCode::SUCCESS
}

#[cfg(test)]
mod test_mods;
#[cfg(test)]
mod testing {
    /// FNV-1a, as the harnesses under `tools/` hash a line of text.
    pub fn fnv(b: &[u8]) -> u32 {
        b.iter().fold(0x811c_9dc5, |h, &c| (h ^ u32::from(c)).wrapping_mul(0x0100_0193))
    }

    /// The check image of `volume` ([`crate::check_image`]), or None, said
    /// aloud, when it is not there or the game does not take that disc yet.
    pub fn check_disc(volume: piney_data::volume::Volume) -> Option<std::path::PathBuf> {
        if !volume.taken() {
            eprintln!("{} is taken only with PINEY_UNFINISHED; skipped", volume.dir());
            return None;
        }
        let iso = crate::check_image(volume.dir());
        if !iso.exists() {
            eprintln!("{}.iso not present; skipped", volume.dir());
            return None;
        }
        Some(iso)
    }
}
