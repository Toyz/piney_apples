//! Not the game's: the port's launcher for a build of several discs
//! (`piney-build`, `piney_data::pack`). It plays the four-part selector left
//! unused on Outbreak's disc (`STREAM/STRT.BIN`'s `trial_v2st`,
//! docs/disc/outbreak.md), which the port drives: the chosen row glows, a
//! volume the build lacks is dimmed, the demo's labels hidden; without
//! Outbreak, a list in the game's font. Before it, the title's three logo
//! movies ([`LOGOS`]); under it, the disc's copyright and the port's credit
//! ([`credit`], with the build it was made from).

use piney_data::keyed::Keyed;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::names;
use piney_data::volume::{Game, PerVolume, Volume};
use piney_desktop::assets::SceneFile;
use piney_desktop::draw::anm::{Anm, Ctx};
use piney_desktop::draw::kanji::{Fonts, Kanji, Names};
use piney_input::{Buttons, Pad};
use piney_render::Frame;

use crate::host::movie::{Played, Playing};
use crate::host::stream::StreamPlayer;
use crate::mode::{Event, Mode};

/// The logo movies played before the choice: the title's three
/// (`piney_demo::names::LOGO_MOVIES`), Bandai's, CyberConnect2's and
/// Project .hack's.
pub const LOGOS: [&str; 3] =
    [piney_demo::names::LOGO_MOVIES[0].0, piney_demo::names::LOGO_MOVIES[1].0, piney_demo::names::LOGO_MOVIES[2].0];

/// The selector's scene in `STREAM/STRT.BIN`.
const SELECTOR: &str = "trial_v2st";
const STRT: &str = "STREAM/STRT.BIN";
/// The title screen's sounds (its bank, loaded once the logos are over):
/// the cursor, OK, refused.
const SE_MOVE: i32 = 6;
const SE_OK: i32 = 4;
const SE_REFUSED: i32 = 20;
/// Frames between the choice and the game.
const CHOSEN_FRAMES: u32 = 24;
/// Where the credit's text starts: its right end 24 in from the screen's
/// (the font's type 2 half-width cells are 7.5 across here), on the
/// copyright's second line.
fn credit_x(len: usize) -> f32 {
    512.0 - 24.0 - 7.5 * len as f32
}
const CREDIT_Y: f32 = 424.0;
/// A dimmed row's transparency.
const DIM: f32 = 0.3;
/// The chosen row's glows at their brightest.
const GLOW: f32 = 0.3;
/// The highlight group's place from its row's: the row's text model is
/// centred (x -12300 to 12300) and the highlight's starts at its origin (x
/// -4795.3 to 19800), so the two texts line up 7,504.7 units left of the
/// row's origin.
const HIGHLIGHT_DX: f32 = -12300.0 + 4795.3;
const OK: Buttons = Buttons(Buttons::CROSS.0 | Buttons::START.0);

/// The port's credit, bottom right under the rows.
pub const PORTED_BY: &str = "Ported by helba";
/// The commit the game was built from (build.rs), empty when unknown.
pub const BUILD: &str = env!("PINEY_BUILD");

/// The credit as drawn: with the build when known, for bug reports.
pub fn credit() -> String {
    if BUILD.is_empty() { PORTED_BY.to_string() } else { format!("{PORTED_BY} ({BUILD})") }
}

/// The version line on stdout, the console's `version` and a pad log.
pub fn version() -> String {
    if BUILD.is_empty() {
        "piney-game, build unknown (built without .git)".to_string()
    } else {
        format!("piney-game build {BUILD}")
    }
}

/// The title's copyright line: `OBJ_xdt_cop_00_` of `ANM_xdt_ne09` (the
/// title's "digits and copyright behind", `m_back[2]`), drawn as the title
/// draws it, through `ANM_xdtcam00`, with the animation's other objects
/// (the digits) off.
#[derive(Clone)]
struct Copyright {
    file: Keyed<SceneFile>,
    anm: Anm,
    camera: Option<piney_desktop::draw::camera::Camera>,
}

impl Copyright {
    fn read(archive: &piney_data::archive::Archive, volume: Volume) -> Option<Copyright> {
        let file = SceneFile::read(archive, piney_demo::names::title_file(volume)).ok()?;
        let cop = file.ccs.find_object("OBJ_xdt_cop_00_")?;
        let mut anm = Anm::new();
        anm.set(&file, names::ANM_XDT_NE09);
        anm.forward();
        for (obj, _, _) in anm.instances_all() {
            anm.set_disp(obj, obj == cop);
        }
        let mut cam = Anm::new();
        cam.set(&file, piney_demo::names::CAMERA);
        cam.forward();
        Some(Copyright { file, anm, camera: cam.camera })
    }
}

/// Which build disc is which volume, None where the build lacks it.
pub type Discs = PerVolume<Option<PathBuf>>;

#[derive(Clone)]
pub struct LauncherMode {
    discs: Discs,
    /// The logo playing, and the next to play (all played: [`LOGOS`]'s
    /// length).
    logo: Option<Playing>,
    next_logo: usize,
    /// Where the last choice is kept (`launcher.txt` in the build).
    memo: Option<PathBuf>,
    cursor: Volume,
    selector: Option<StreamPlayer>,
    /// Not the game's: the selector's own `rand()` (its scene starts no
    /// effect task, so nothing draws from it).
    rand: piney_data::rand::Rand,
    /// The fallback list's font, and the credit's.
    fonts: Option<Fonts>,
    copyright: Option<Copyright>,
    /// The kept options' main volume, for the title's music (a new save's
    /// without them).
    main_volume: Option<i16>,
    /// The opening is over and the rows answer.
    menu: bool,
    /// The icons' turn about y (`m_Rot_ICO.y`, the title's).
    icon_rot: f32,
    /// The row chosen and the frames until its game starts.
    chosen: Option<(Volume, u32)>,
    frame: u32,
    events: Vec<Event>,
}

impl LauncherMode {
    /// A launcher over `discs`; `memo` keeps the last choice. The
    /// selector plays from Outbreak's disc when the build has it, else
    /// `fonts` draw a list.
    /// `archive`: the launcher's disc's `DATA.BIN` and volume, for the
    /// title's copyright line.
    pub fn new(
        discs: Discs,
        memo: Option<PathBuf>,
        fonts: Option<Fonts>,
        archive: Option<(&piney_data::archive::Archive, Volume)>,
    ) -> LauncherMode {
        let first = discs.iter().find(|(_, d)| d.is_some()).map_or(Volume::Inf, |(v, _)| v);
        let remembered = memo
            .as_ref()
            .and_then(|m| std::fs::read_to_string(m).ok())
            .and_then(|s| s.trim().parse::<usize>().ok())
            .and_then(|r| Game::ALL.get(r))
            .map(|&g| first.sibling(g))
            .filter(|&v| discs[v].is_some());
        LauncherMode {
            discs,
            logo: None,
            next_logo: 0,
            memo,
            cursor: remembered.unwrap_or(first),
            selector: None,
            rand: piney_data::rand::Rand::default(),
            fonts,
            copyright: archive.and_then(|(a, v)| Copyright::read(a, v)),
            main_volume: None,
            menu: false,
            chosen: None,
            frame: 0,
            icon_rot: 0.0,
            events: Vec::new(),
        }
    }

    /// The main volume the kept options give, if any.
    pub fn with_main_volume(mut self, v: Option<i16>) -> Self {
        self.main_volume = v;
        self
    }

    /// The logos' disc: Outbreak's, else the first the build has.
    fn logo_disc(&self) -> Option<&Path> {
        self.discs[Volume::Out].as_deref().or_else(|| self.discs.values().flatten().next().map(PathBuf::as_path))
    }

    /// A frame of the logos while they last: the next one opened as the
    /// last ends, a push stopping them all. None once they are over, and
    /// then the selector (or the list) set up.
    fn logos(&mut self, pad: &Pad) -> Option<Frame> {
        while self.next_logo < LOGOS.len() || self.logo.is_some() {
            if let Some(p) = &mut self.logo {
                let stop = (OK | Buttons::CIRCLE).bits();
                match p.step_stopped_by(pad, stop) {
                    Played::Showing(frame) => return Some(frame),
                    Played::Ended => {}
                    Played::Skipped => self.next_logo = LOGOS.len(),
                }
                self.logo = None;
                self.events.push(Event::MovieAudioStop);
                continue;
            }
            let path = LOGOS[self.next_logo];
            self.next_logo += 1;
            let Some(disc) = self.logo_disc().map(Path::to_path_buf) else { continue };
            match Playing::open(&disc, path, false, &mut self.events) {
                Ok(p) => self.logo = Some(p),
                // Counted as played.
                Err(e) => tracing::warn!("launcher: {e}"),
            }
        }
        if self.selector.is_none() && !self.menu {
            // The selector's scene has no sound of its own: the title's
            // bank (its cursor, OK and refusal sounds), and its music as
            // the title starts it after the logos (`LogoMain`'s LogoAct
            // 4: the main volume, sequence 0), at a new save's volume.
            let main = self
                .main_volume
                .unwrap_or_else(|| piney_desktop::SaveState::fresh().save.i16(piney_data::save::offset::MAIN_VOL));
            self.events.extend([
                Event::AllSoundOff,
                Event::SqLoad(piney_sound::SqContext::Title),
                Event::MainVolume(i32::from(main)),
                Event::SqPlay(0),
            ]);
            self.selector = self.discs[Volume::Out].clone().and_then(|out| {
                match selector(&out, &mut self.rand, &mut self.events) {
                    Ok(p) => Some(p),
                    Err(e) => {
                        tracing::warn!("launcher: {e}; a list instead");
                        None
                    }
                }
            });
            self.menu = self.selector.is_none();
        }
        None
    }

    /// The rows: the four volumes of the build's region.
    fn rows(&self) -> [Volume; 4] {
        self.cursor.region().volumes()
    }

    /// The next row up or down with a disc, if any.
    fn next(&self, down: bool) -> Option<Volume> {
        let have = |v: &Volume| self.discs[*v].is_some();
        if down {
            self.rows().into_iter().filter(|&v| v.game() > self.cursor.game()).find(have)
        } else {
            self.rows().into_iter().rev().filter(|&v| v.game() < self.cursor.game()).find(have)
        }
    }

    fn input(&mut self, pad: &Pad) {
        if !self.menu || self.chosen.is_some() {
            return;
        }
        let moved = if pad.repeat.contains(Buttons::UP) {
            self.next(false)
        } else if pad.repeat.contains(Buttons::DOWN) {
            self.next(true)
        } else {
            None
        };
        if let Some(r) = moved {
            self.cursor = r;
            self.events.push(Event::Se(SE_MOVE));
        }
        if pad.push.intersects(OK) {
            if self.discs[self.cursor].is_some() {
                self.events.push(Event::Se(SE_OK));
                self.chosen = Some((self.cursor, CHOSEN_FRAMES));
            } else {
                self.events.push(Event::Se(SE_REFUSED));
            }
        }
    }

    /// Each row's objects drawn as the choice has them. The scene has two
    /// of most objects: the opening's (`tristr00`, animated: the rows
    /// `men_X1` and their icons) and a still set at the origin, never shown
    /// by the scene, which the demo's code would have brought out. Of the
    /// still set the port uses each row's highlight, `men_X0` (the row's
    /// text) with its two glows `lig_X0` and `lig_X1`: put on the chosen
    /// row, pulsing. A row the build lacks is dimmed.
    fn dress(&mut self) {
        let menu = self.menu;
        let cursor = self.chosen.map_or(self.cursor, |(r, _)| r);
        let flash = self.chosen.is_some();
        let pulse = 0.7 + 0.3 * (self.frame as f32 * 0.12).sin();
        let have = self.rows().map(|v| self.discs[v].is_some());
        let frame = self.frame;
        // The title's m_Rot_ICO a vblank on, twice a launcher frame.
        if menu {
            self.icon_rot = piney_demo::opening::spin_icons(piney_demo::opening::spin_icons(self.icon_rot));
        }
        let rot = self.icon_rot;
        let Some(scene) = self.selector.as_mut().and_then(|p| p.stream_mut().scene_mut()) else { return };
        let first = |scene: &piney_stream::scene::Scene, name: &str| scene.nodes_named(name).first().copied();
        for (row, &have) in have.iter().enumerate() {
            let lit = menu && row == cursor.game() as usize;
            // The row's own text at full; the glows faint, pulsing, and
            // flashing once the row is chosen.
            let (text, glow) = if !lit {
                (0.0, 0.0)
            } else if flash {
                (1.0, if (frame / 2).is_multiple_of(2) { 0.6 } else { 0.1 })
            } else {
                (1.0, GLOW * pulse)
            };
            let Some(anim) = first(scene, &format!("OBJ_xdt_men_{row}1_")) else { continue };
            let mut at = scene.world(anim);
            at[3][0] = (f32::from_bits(at[3][0]) + HIGHLIGHT_DX).to_bits();
            if let Some(group) = first(scene, &format!("OBJ_xdt_men_{row}0_")) {
                scene.place(group, lit.then_some(at));
                scene.set_alpha(group, Some(text));
            }
            for k in 0..2 {
                if let Some(g) = first(scene, &format!("OBJ_xdt_lig_{row}{k}_")) {
                    scene.set_alpha(g, Some(glow));
                }
            }
            let dim = (!have).then_some(DIM);
            scene.set_alpha(anim, dim);
            for k in 0..3 {
                if let Some(i) = first(scene, &format!("OBJ_xdt_ico_{row}{k}_")) {
                    scene.set_alpha(i, dim);
                }
            }
            // The icon turns once the rows answer, as the title's do: the
            // whole icon (its root, the shell, and the letter with it)
            // about y at its place by `m_Rot_ICO` (`AllAnimate`).
            if menu && let Some(i) = first(scene, &format!("OBJ_xdt_ico_{row}0_")) {
                scene.turn_y(i, rot.to_bits());
            }
        }
    }

    /// The copyright line and the port's credit over `frame`, their
    /// uploads numbered after the frame's own.
    fn credits(&self, frame: &mut Frame) {
        let mut view = piney_desktop::draw::view::View::default();
        if let Some(cam) = self.copyright.as_ref().and_then(|c| c.camera) {
            view.set_camera(&cam);
        }
        let mut ctx = Ctx::new(view);
        ctx.uploads = std::mem::take(&mut frame.uploads);
        if let Some(c) = &self.copyright {
            piney_demo::draw::draw_anm(&mut ctx, &c.file, &c.anm);
        }
        if let Some(fonts) = &self.fonts {
            let view = piney_desktop::event::message::menu_view();
            let mut k = Kanji::init(2, 96);
            let credit = credit();
            k.dx = credit_x(credit.len());
            k.dy = CREDIT_Y;
            k.colour = [128, 128, 128, 128];
            ctx.disp(fonts, &mut k, 0, &view, credit.as_bytes(), &Names::default());
        }
        let m = ctx.finish();
        frame.uploads = m.uploads;
        frame.cmds.extend(m.cmds);
    }

    /// Without the selector: the volumes as a list in the game's font.
    fn list(&self) -> Frame {
        let mut f = Frame::new();
        let Some(fonts) = &self.fonts else { return f };
        let mut ctx = piney_desktop::draw::anm::Ctx::new(piney_desktop::draw::view::View::default());
        let view = piney_desktop::event::message::menu_view();
        let names = Names::default();
        let line = |ctx: &mut piney_desktop::draw::anm::Ctx, y: f32, text: &str, colour: [u8; 4]| {
            let mut k = Kanji::init(2, 96);
            k.dx = 128.0;
            k.dy = y;
            k.colour = colour;
            ctx.disp(fonts, &mut k, 0, &view, text.as_bytes(), &names);
        };
        line(&mut ctx, 120.0, "Choose a game", [128, 128, 128, 128]);
        for (row, v) in self.rows().iter().enumerate() {
            let chosen = *v == self.chosen.map_or(self.cursor, |(r, _)| r);
            let colour = if self.discs[*v].is_none() {
                [48, 48, 48, 128]
            } else if chosen {
                [128, 128, 40, 128]
            } else {
                [128, 128, 128, 128]
            };
            let mark = if chosen { "> " } else { "  " };
            line(&mut ctx, 170.0 + 28.0 * row as f32, &format!("{mark}{}", v.title()), colour);
        }
        f = ctx.finish();
        f.clear = piney_render::Rgba::BLACK;
        f
    }
}

/// The selector's stream, from Outbreak's disc at `out`: held on its last
/// frame.
fn selector(out: &Path, rand: &mut piney_data::rand::Rand, events: &mut Vec<Event>) -> Result<StreamPlayer, String> {
    let mut disc = crate::open_disc(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let raw = disc.read_path(STRT).map_err(|e| format!("{STRT}: {e}"))?;
    let entries = piney_stream::load::scan(&raw).map_err(|e| format!("{STRT}: {e}"))?;
    let stream = piney_stream::load::loose_streams(&entries)
        .into_iter()
        .find(|s| s.iter().any(|e| e.name == SELECTOR))
        .ok_or_else(|| format!("{STRT}: no {SELECTOR}"))?;
    let mut p = StreamPlayer::loose(out, STRT, stream, rand, events)?;
    p.stream_mut().hold_end(true);
    Ok(p)
}

impl Mode for LauncherMode {
    fn step(&mut self, pad: &Pad) -> Frame {
        if let Some(frame) = self.logos(pad) {
            return frame;
        }
        self.frame += 1;
        if let Some((row, left)) = self.chosen {
            if left == 0 {
                if let Some(path) = self.discs[row].clone() {
                    if let Some(m) = &self.memo {
                        let _ = std::fs::write(m, format!("{}\n", row.game() as usize));
                    }
                    self.events.push(Event::Boot(path));
                }
                self.chosen = None;
                self.menu = false;
            } else {
                self.chosen = Some((row, left - 1));
            }
        }
        // A push during the opening goes to the rows.
        if !self.menu
            && let Some(p) = self.selector.as_mut()
            && pad.push.intersects(OK | Buttons::CIRCLE)
        {
            p.stream_mut().fast_forward();
        }
        self.input(pad);
        let Some(p) = self.selector.as_mut() else { return self.list() };
        if p.stream_mut().scene_mut().is_some_and(|s| s.ended()) {
            self.menu = true;
        }
        self.dress();
        let Some(p) = self.selector.as_mut() else { return Frame::new() };
        // The stream sees no buttons: nothing skips it.
        let mut frame = p.step(&Pad::default(), &mut self.rand, &mut self.events).unwrap_or_default();
        self.credits(&mut frame);
        frame
    }

    fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// The logos at the title's rate (1), the selector at its stream's.
    fn frame_rate(&self) -> u32 {
        if self.logo.is_some() { 1 } else { 2 }
    }

    fn archive(&self) -> Option<Arc<Archive>> {
        self.selector.as_ref().map(StreamPlayer::archive)
    }

    fn title(&self) -> String {
        if self.logo.is_some() {
            return format!("launcher - logo {}", self.next_logo);
        }
        let row = self.chosen.map_or(self.cursor, |(r, _)| r);
        format!("launcher - {} - frame {}", row.title(), self.frame)
    }
}

/// A player's `pad_log` (and its `.card`, copied to `.card-test` beside
/// it) replayed as `main` runs it: the launcher on the build's discs on the
/// row the log's titles show (its sound from the launcher's disc), then on
/// its `Event::Boot` the game after
/// the logos with a fresh engine for the chosen disc; its console lines
/// before the frames they came before. `each` sees every
/// frame after its events went through [`crate::handle`] and the engine's
/// frame ran: its line in the log, the mode and its events, the engine
/// (whose `render` takes the frame's samples).
#[cfg(test)]
pub(crate) fn replay_pad_log(log: &str, each: impl FnMut(u32, &mut dyn Mode, &[Event], &crate::sound::Audio, &Frame)) {
    replay_pad_log_with(log, |_, _, raw| raw, |_| true, each);
}

/// [`replay_pad_log`] with `pad` choosing each frame's pad (the log's
/// given) and `heard` the events routed to the engine.
#[cfg(test)]
pub(crate) fn replay_pad_log_with(
    log: &str,
    pad_of: impl FnMut(u32, &mut dyn Mode, piney_input::Raw) -> piney_input::Raw,
    heard: impl Fn(&Event) -> bool,
    each: impl FnMut(u32, &mut dyn Mode, &[Event], &crate::sound::Audio, &Frame),
) {
    replay_pad_log_booting(log, pad_of, heard, |_| {}, each);
}

/// [`replay_pad_log_with`] with `booted` given the game's session as the
/// launcher's boot makes it, before its first frame (to attach observers).
#[cfg(test)]
pub(crate) fn replay_pad_log_booting(
    log: &str,
    mut pad_of: impl FnMut(u32, &mut dyn Mode, piney_input::Raw) -> piney_input::Raw,
    heard: impl Fn(&Event) -> bool,
    mut booted: impl FnMut(&mut dyn Mode),
    mut each: impl FnMut(u32, &mut dyn Mode, &[Event], &crate::sound::Audio, &Frame),
) {
    fn copy(src: &Path, dst: &Path) {
        std::fs::create_dir_all(dst).unwrap();
        for e in std::fs::read_dir(src).unwrap().flatten() {
            let to = dst.join(e.file_name());
            if e.path().is_dir() {
                copy(&e.path(), &to);
            } else {
                std::fs::copy(e.path(), to).unwrap();
            }
        }
    }
    let dir = piney_data::home::build(piney_data::volume::Region::America).expect("a build");
    let disc = |v: &str| Some(dir.join(format!("{v}.disc"))).filter(|p| p.exists());
    let discs = PerVolume::from_fn(|v| disc(v.dir()));
    let first = discs.values().flatten().next().unwrap().clone();
    let launcher_iso = discs[Volume::Out].clone().unwrap_or(first);
    let card = PathBuf::from(format!("{log}.card-test"));
    let _ = std::fs::remove_dir_all(&card);
    copy(Path::new(&format!("{log}.card")), &card);
    // The row the player's launcher remembered: its first title's volume.
    let text = std::fs::read_to_string(log).unwrap_or_default();
    let row = text.lines().find_map(|l| {
        let t = l.split(" | launcher - ").nth(1)?;
        Volume::AMERICAN.iter().position(|v| t.starts_with(&format!("{} - ", v.title())))
    });
    // A log begun from the console's `pad_log` keeps no titles of the
    // launcher's: `PINEY_LAUNCHER_ROW` names the row (0 Infection .. 3
    // Quarantine).
    let row = std::env::var("PINEY_LAUNCHER_ROW").ok().and_then(|r| r.parse::<usize>().ok()).or(row);
    let memo = PathBuf::from(format!("{log}.launcher-test"));
    std::fs::write(&memo, row.unwrap_or(0).to_string()).unwrap();
    let mut steps = crate::extra::padlog::read(log).unwrap();
    let mut audio = crate::sound::Audio::headless(&launcher_iso).unwrap();
    let mut mode: Box<dyn Mode> = Box::new(LauncherMode::new(discs, Some(memo), None, None));
    let mut pad = Pad::default();
    let mut line = 0u32;
    while let Some(step) = steps.pop_front() {
        let raw = match step {
            crate::extra::padlog::Step::Pad(raw) => raw,
            // A console line before the frame's pad, as `main` runs it.
            crate::extra::padlog::Step::Console(l) => {
                eprintln!("replay console> {l}: {}", mode.console(&l));
                continue;
            }
        };
        let raw = pad_of(line, mode.as_mut(), raw);
        pad.read(&raw);
        let frame = mode.step(&pad);
        let events = mode.take_events();
        let boot = events.iter().find_map(|e| if let Event::Boot(p) = e { Some(p.clone()) } else { None });
        crate::handle(events.iter().filter(|e| heard(e)).cloned().collect(), Some(&audio));
        audio.frame();
        each(line, mode.as_mut(), &events, &audio, &frame);
        if let Some(path) = boot {
            let data = crate::open_disc(&path).unwrap().read_path("DATA/DATA.BIN").unwrap();
            let archive = Arc::new(Archive::new(data).unwrap());
            let played = LOGOS.len() as i32;
            let s = crate::session::Session::after_logos(
                path.clone(),
                archive,
                true,
                Some(card.clone()),
                true,
                played,
                None,
            );
            mode = Box::new(s.unwrap());
            booted(mode.as_mut());
            audio = crate::sound::Audio::headless(&path).unwrap();
        }
        line += 1;
    }
}

#[cfg(test)]
mod tests {
    use piney_data::iso::Iso;

    use super::*;

    /// The logos are silent; once they are over (a push stops them) the
    /// selector sounds as the title does: its music from the title's bank,
    /// and the cursor's sound over it.
    #[test]
    fn selector_sounds_like_the_title() {
        let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/outbreak/outbreak.iso");
        if !out.exists() {
            eprintln!("outbreak.iso not present; skipped");
            return;
        }
        let audio = crate::sound::Audio::headless(&out).unwrap();
        let mut l = LauncherMode::new(
            PerVolume::from_fn(|v| (v.played() && v != Volume::Qua).then(|| out.clone())),
            None,
            None,
            None,
        );
        let mut pad = Pad::default();
        let mut buf = vec![0i16; 2 * 800];
        let (mut logo_heard, mut menu_heard) = (0, 0);
        for f in 0..400u32 {
            let b = match f {
                40 | 120 => Buttons::CROSS,
                200 | 240 => Buttons::UP,
                _ => Buttons::NONE,
            };
            pad.read(&piney_input::Raw { buttons: b, ..piney_input::Raw::default() });
            let before = l.logo.is_some();
            l.step(&pad);
            let logo = before && l.logo.is_some();
            crate::handle(l.take_events(), Some(&audio));
            audio.frame();
            audio.render(&mut buf);
            let loud = buf.iter().any(|&x| x != 0);
            if logo {
                logo_heard += u32::from(loud);
            } else if f > 150 {
                menu_heard += u32::from(loud);
            }
        }
        assert_eq!(logo_heard, 0, "the logos are silent");
        assert!(l.menu, "the rows answer");
        assert!(menu_heard > 100, "the selector heard for {menu_heard} frames");
    }

    /// The rows' icons turning, shot headless every 5 frames of a turn
    /// once the rows answer, to hold against the title's
    /// (`PINEY_SHOTS=DIR`, default `/mnt/data/claude/scratch/icons`).
    #[test]
    #[ignore]
    fn selector_icon_shots() {
        let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/outbreak/outbreak.iso");
        if !out.exists() {
            return;
        }
        let dir = std::env::var("PINEY_SHOTS").unwrap_or_else(|_| "/mnt/data/claude/scratch/icons".into());
        std::fs::create_dir_all(&dir).unwrap();
        // The disc's fonts as main gives them, so the credit is drawn too.
        let archive = Archive::new(Iso::open(&out).unwrap().read_path("DATA/DATA.BIN").unwrap()).unwrap();
        let fonts = crate::console_fonts(&out, &archive);
        let discs = PerVolume::from_fn(|v| v.played().then(|| out.clone()));
        let mut l = LauncherMode::new(discs, None, fonts, Some((&archive, Volume::Out)));
        let mut pad = Pad::default();
        let mut gs = None;
        let mut shots = 0;
        for f in 0..2000u32 {
            let b = if f.is_multiple_of(20) && !l.menu { Buttons::CROSS } else { Buttons::NONE };
            pad.read(&piney_input::Raw { buttons: b, ..piney_input::Raw::default() });
            let frame = l.step(&pad);
            l.take_events();
            if !l.menu || !l.frame.is_multiple_of(5) {
                continue;
            }
            let gs = gs.get_or_insert_with(|| crate::render::headless(l.archive().unwrap()).unwrap());
            gs.set_overlay(l.archive());
            gs.render(&frame);
            let (w, h) = gs.target_size();
            let path = format!("{dir}/l-{:03}.png", l.frame);
            std::fs::write(&path, piney_data::png::encode(w, h, &gs.read_back())).unwrap();
            shots += 1;
            if shots == 12 {
                break;
            }
        }
        assert_eq!(shots, 12);
    }

    /// Infection's menu sound effects by number, each played alone on a
    /// fresh headless audio: which are heard (a diagnostic).
    #[test]
    #[ignore]
    fn menu_sounds_heard() {
        let iso = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/infection/infection.iso");
        if !iso.exists() {
            return;
        }
        for n in [2i32, 4, 6, 7, 17, 18, 19] {
            let audio = crate::sound::Audio::headless(&iso).unwrap();
            crate::handle(vec![Event::Se(n)], Some(&audio));
            let mut buf = vec![0i16; 2 * 800];
            let mut peak = 0i32;
            for _ in 0..30 {
                audio.frame();
                audio.render(&mut buf);
                peak = peak.max(buf.iter().map(|&x| i32::from(x).abs()).max().unwrap_or(0));
            }
            eprintln!("Se({n}): peak {peak}");
        }
    }

    /// Once the opening is over the four rows stand one under the other,
    /// each with a still highlight to bring onto it.
    #[test]
    fn selector_rows_at_the_end() {
        let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/outbreak/outbreak.iso");
        if !out.exists() {
            eprintln!("outbreak.iso not present; skipped");
            return;
        }
        let (mut events, mut rand) = (Vec::new(), piney_data::rand::Rand(1));
        let mut p = selector(&out, &mut rand, &mut events).unwrap();
        // The scene starts on the first frame.
        p.step(&Pad::default(), &mut rand, &mut events);
        p.stream_mut().fast_forward();
        assert!(p.stream_mut().scene_mut().unwrap().ended());
        let scene = p.stream_mut().scene_mut().unwrap();
        // Each row: the opening's animated line, one under the other, and a
        // still highlight group to bring onto it.
        let mut ys = Vec::new();
        for row in 0..4 {
            let anim = scene.nodes_named(&format!("OBJ_xdt_men_{row}1_"));
            assert_eq!(anim.len(), 2, "row {row}: the opening's and the still copy");
            ys.push(f32::from_bits(scene.world(anim[0])[3][1]));
            assert_eq!(scene.nodes_named(&format!("OBJ_xdt_men_{row}0_")).len(), 1);
            assert_eq!(scene.nodes_named(&format!("OBJ_xdt_lig_{row}1_")).len(), 1);
        }
        assert_eq!(ys, vec![9000.0, 4500.0, 0.0, -4500.0]);
    }

    /// A player's `pad_log` replayed as `main` runs it ([`super::replay_pad_log`]).
    /// Each press that asks for a sound, and whether it is heard, is
    /// printed. A diagnostic: `PINEY_PADLOG=FILE cargo test --release -p
    /// piney-game replay_through_the_launcher -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn replay_through_the_launcher() {
        let Some(log) = std::env::var_os("PINEY_PADLOG") else { return };
        let mut buf = vec![0i16; 2 * 800];
        let mut pending: Vec<(u32, Vec<i32>)> = Vec::new();
        super::replay_pad_log(&log.into_string().unwrap(), |f, mode, events, audio, _| {
            for e in events {
                if matches!(
                    e,
                    Event::Volumes { .. }
                        | Event::MainVolume(_)
                        | Event::PortVolume { .. }
                        | Event::AllSoundOff
                        | Event::SqLoad(_)
                        | Event::GameInterrupt { .. }
                        | Event::GameStart
                ) {
                    eprintln!("frame {f}: {e:?}");
                }
                if let Event::Boot(p) = e {
                    eprintln!("frame {f}: boot {}", p.display());
                }
            }
            audio.render(&mut buf);
            let peak = buf.iter().map(|&x| i32::from(x).abs()).max().unwrap_or(0);
            for p in &mut pending {
                p.1.push(peak);
            }
            pending.retain(|(at, peaks)| {
                if peaks.len() < 12 {
                    return true;
                }
                eprintln!("frame {at}: peak over the 12 frames after {}", peaks.iter().max().unwrap());
                false
            });
            let ses: Vec<i32> =
                events.iter().filter_map(|e| if let Event::Se(n) = e { Some(*n) } else { None }).collect();
            if !ses.is_empty() {
                eprintln!("frame {f}: se {ses:?} | {}", mode.title());
                pending.push((f, Vec::new()));
            }
        });
    }
}
