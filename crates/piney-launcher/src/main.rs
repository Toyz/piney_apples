//! piney-apples: the player's program. One executable holds the launcher,
//! the builder (piney-build's library) and the game (piney-game's): the
//! window builds the game from the player's discs and Play runs this same
//! executable again in game mode (`--play` and the game's arguments).
//! Everything it makes lives in `piney-apples-data` beside it
//! (`piney_data::home`): the build, the saves, the settings, the logs and
//! the disc list. `--help` lists the options for scripts and checks.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![forbid(unsafe_code)]

mod app;
mod builder;
mod config;
mod found;
mod frame;
mod job;
mod library;
mod licenses;
mod logs;
mod motif;
mod nav;
mod options;
mod pcsx2;
mod report;
mod save_edit;
#[cfg(test)]
mod spdx;
mod theme;
mod toolset;
mod update;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use gpui::{
    App, AppContext, Bounds, Context, Render, TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds,
    WindowDecorations, WindowOptions, point, px, size,
};
use piney_data::home::{self, Places};
use piney_data::volume::{Region, Volume};

use crate::config::Config;
use crate::job::{BuildJob, Busy, Lock, Outcome};
use crate::library::{AutoRebuild, Library};

/// piney-apples's version: the release's tag when CI built it, else the
/// crate's.
pub fn version() -> String {
    option_env!("PINEY_RELEASE").unwrap_or(env!("CARGO_PKG_VERSION")).to_string()
}

const HELP: &str = "\
piney-apples                 the launcher's window
piney-apples --add-disc ISO  the disc checked and remembered (repeatable), then the window
piney-apples --page NAME     the window on library, database, achievements, saves, mods, settings, help or licenses
piney-apples --status        each volume's state and whether a rebuild is due
piney-apples --build         the remembered discs built, the progress printed
piney-apples --start N [-- GAME ARGS]  volume N played as its Play does, waited for: 1-4, or infection-jp, mutation-jp, outbreak-jp, quarantine-jp
piney-apples --toolset [N]   the world of volume N in a window, for whoever makes a mod; the first that is built without N
piney-apples --licenses FILE what it is built from and each licence, written to FILE
piney-apples --play ARGS     game mode: the game itself (piney-game's arguments)
Everything goes in piney-apples-data beside the program (an AppImage: beside the .AppImage file).";

/// What a run is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Run {
    /// The game, with its own arguments.
    Game(Vec<String>),
    /// A build's process, for the window that started it ([`builder`]).
    Build {
        out: PathBuf,
        inputs: Vec<PathBuf>,
    },
    /// The window on `page`, after `add`'s discs are added.
    Window {
        add: Vec<PathBuf>,
        page: app::Page,
    },
    /// The toolset on a volume, else on the first that is built.
    Toolset(Option<Volume>),
    /// No window: discs added, then the asked steps.
    Headless(Headless),
    /// The licences of everything built in, written to a file.
    Licenses(PathBuf),
    Help,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Headless {
    add: Vec<PathBuf>,
    status: bool,
    build: bool,
    start: Option<(Volume, Vec<String>)>,
}

fn parse(args: Vec<OsString>) -> Result<Run, String> {
    // A build's paths are taken as the system gives them, whatever their
    // encoding; the rest is text.
    if args.first().is_some_and(|a| a == job::BUILD_MODE) {
        let mut paths = args.into_iter().skip(1).map(PathBuf::from);
        let out = paths.next().ok_or("--build-job wants the build's folder")?;
        return Ok(Run::Build { out, inputs: paths.collect() });
    }
    let args = args
        .into_iter()
        .map(|a| a.into_string().map_err(|a| format!("{} is not text", a.to_string_lossy())))
        .collect::<Result<Vec<String>, String>>()?;
    if args.first().map(String::as_str) == Some(job::GAME_MODE) {
        return Ok(Run::Game(args[1..].to_vec()));
    }
    let mut h = Headless::default();
    let mut page = app::Page::Library;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--add-disc" => h.add.push(it.next().map(PathBuf::from).ok_or("--add-disc wants an image")?),
            "--page" => {
                let name = it.next().unwrap_or_default();
                page =
                    app::Page::named(&name).ok_or(format!("--page wants one of the pages --help lists, not {name}"))?;
            }
            "--status" => h.status = true,
            "--build" => h.build = true,
            "--start" => {
                let v = it.next().and_then(|n| Volume::named(&n)).filter(|v| v.played());
                let v = v.ok_or(
                    "--start wants a volume: 1 to 4, or infection-jp, mutation-jp, outbreak-jp, quarantine-jp",
                )?;
                let rest: Vec<String> = it.by_ref().collect();
                let extra = match rest.split_first() {
                    Some((dash, more)) if dash == "--" => more.to_vec(),
                    Some((other, _)) => {
                        return Err(format!("after --start N comes -- and the game's arguments, not {other}"));
                    }
                    None => Vec::new(),
                };
                h.start = Some((v, extra));
            }
            "--toolset" => {
                let volume = it.next().map(|n| Volume::named(&n).filter(|v| v.played()).ok_or(n)).transpose();
                return volume.map(Run::Toolset).map_err(|n| format!("--toolset wants a volume --help lists, not {n}"));
            }
            "--licenses" => {
                return it.next().map(|f| Run::Licenses(f.into())).ok_or("--licenses wants a file to write".into());
            }
            "-h" | "--help" => return Ok(Run::Help),
            other => return Err(format!("unknown argument {other} (--help lists them)")),
        }
    }
    if h.status || h.build || h.start.is_some() { Ok(Run::Headless(h)) } else { Ok(Run::Window { add: h.add, page }) }
}

fn main() -> ExitCode {
    if let Some(code) = one_to_one_under_gamescope() {
        return code;
    }
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let run = match parse(args) {
        // Before the program's folder is looked at: only FILE is written.
        Ok(Run::Licenses(file)) => return write_licenses(&file),
        Ok(r) => r,
        Err(e) => {
            eprintln!("piney-apples: {e}");
            return ExitCode::from(2);
        }
    };
    let Some(home::Portable { program, root }) = std::env::current_exe().ok().and_then(|e| home::portable(&e)) else {
        eprintln!("piney-apples: cannot tell where the program is");
        return ExitCode::FAILURE;
    };
    home::use_portable(root.clone());
    let places = Places::new(root);
    match run {
        Run::Game(args) => {
            let _lock = Lock::take(&places, Busy::Playing);
            piney_game::run(args)
        }
        Run::Build { out, inputs } => {
            let _lock = Lock::take(&places, Busy::Building);
            builder::run(out, inputs)
        }
        Run::Window { add, page } => window(program, places, add, page),
        Run::Toolset(volume) => toolset(program, places, volume),
        Run::Headless(h) => headless(&program, &places, h),
        Run::Licenses(file) => write_licenses(&file),
        Run::Help => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
    }
}

/// The downloads' list of what is built in; a build that has none fails.
fn write_licenses(file: &Path) -> ExitCode {
    let written = if licenses::PARTS.is_empty() {
        Err("this build was made without the list".to_string())
    } else {
        std::fs::write(file, licenses::whole()).map_err(|e| e.to_string())
    };
    match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("piney-apples: {}: {e}", file.display());
            ExitCode::FAILURE
        }
    }
}

/// The smallest the window may be made.
const MIN_SIZE: (f32, f32) = (760., 480.);

/// The window's first size on a screen `screen` big (logical pixels): 1180
/// by 760, within 94% of its width and 90% of its height, never under
/// [`MIN_SIZE`].
pub(crate) fn first_size(screen: Option<(f32, f32)>) -> (f32, f32) {
    let (w, h) = (1180_f32, 760_f32);
    match screen {
        Some((sw, sh)) => (w.min(sw * 0.94).max(MIN_SIZE.0), h.min(sh * 0.9).max(MIN_SIZE.1)),
        None => (w, h),
    }
}

/// A window of the program's, `title` in the system's lists.
fn window_options(title: &str, cx: &App) -> WindowOptions {
    // 1180 by 760, or less on a smaller screen (a Steam Deck desktop
    // scaled to 1.25 or 1.5 is 1024 by 640 or 853 by 533).
    // Wayland names no primary display (gpui 0.3.0): the smallest output.
    let screen = cx.primary_display().map(|d| d.bounds().size).or_else(|| {
        cx.displays().iter().map(|d| d.bounds().size).min_by(|a, b| {
            (f32::from(a.width) * f32::from(a.height)).total_cmp(&(f32::from(b.width) * f32::from(b.height)))
        })
    });
    let (w, h) = first_size(screen.map(|s| (f32::from(s.width), f32::from(s.height))));
    let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
    // In the Steam Deck's Game Mode the window is the whole screen;
    // elsewhere a window of its own.
    let bounds = match found::game_mode() {
        true => WindowBounds::Fullscreen(bounds),
        false => WindowBounds::Windowed(bounds),
    };
    WindowOptions {
        window_bounds: Some(bounds),
        // Our own frame (frame.rs): the system's bar made transparent
        // (Windows, macOS) or left out (Linux, client decorations).
        titlebar: Some(TitlebarOptions {
            title: Some(title.to_string().into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(12.), px(10.))),
        }),
        window_decorations: Some(WindowDecorations::Client),
        window_min_size: Some(size(px(MIN_SIZE.0), px(MIN_SIZE.1))),
        app_id: Some("piney-apples".into()),
        window_background: WindowBackgroundAppearance::Opaque,
        ..Default::default()
    }
}

/// The program's one window, `title`, on what `made` makes, until it is closed.
fn one_window<V: Render + 'static>(
    title: &'static str,
    made: impl FnOnce(&mut Window, &mut Context<V>, Result<(), String>) -> V + 'static,
) {
    gpui_platform::application().run(move |cx: &mut App| {
        let font = theme::load_fonts(cx);
        let options = window_options(title, cx);
        let opened = cx.open_window(options, move |window, cx| cx.new(|cx| made(window, cx, font)));
        // The window opens on the next turn of the loop (GPUI 0.3).
        cx.spawn(async move |cx| {
            if opened.await.is_err() {
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}

fn window(program: PathBuf, places: Places, add: Vec<PathBuf>, page: app::Page) -> ExitCode {
    let unwritable = config::writable(&places.root).err();
    // Before the settings are read: a rule's line is taken once it is there.
    piney_mods::load_to_show(&places.mods());
    piney_mods::load_shipped();
    // For the Database and the save editor, whose items are then the game's.
    piney_mods::use_tables();
    one_window("piney apples", move |window, cx, font| {
        let mut l = app::Launcher::new(program, places, unwritable, window, cx);
        l.show(page);
        if let Err(e) = font {
            l.note(&format!("the built-in font: {e}"));
        }
        if !add.is_empty() {
            l.add_paths(add, cx);
        }
        l
    });
    ExitCode::SUCCESS
}

/// The toolset's window on volume `v`, else on the first that is built.
fn toolset(program: PathBuf, places: Places, v: Option<Volume>) -> ExitCode {
    let library = Library::load(places.clone());
    let Some(v) = v.or_else(|| Volume::PLAYED.into_iter().find(|&v| library.is_built(v))) else {
        eprintln!("piney-apples: no volume is built yet; add a disc in the launcher first");
        return ExitCode::FAILURE;
    };
    if !library.is_built(v) {
        eprintln!("piney-apples: {} is not built yet; add its disc in the launcher first", v.title());
        return ExitCode::FAILURE;
    }
    one_window("piney apples toolset", move |window, cx, _| toolset::Toolset::new(program, places, v, window, cx));
    ExitCode::SUCCESS
}

/// GPUI's scale on X11 when nothing else gives one.
const X11_SCALE: &str = "GPUI_X11_SCALE_FACTOR";

/// Under gamescope (the Deck's Game Mode) GPUI's X11 backend takes its
/// scale from the panel's physical size: 2.25 on the Deck's 1280x800,
/// which leaves a 569x356 window (#102). Game Mode draws its own UI 1:1,
/// so the launcher runs itself again with the scale at 1 unless the player
/// set one (an environment variable cannot be set in-process without
/// `unsafe`). None: carry on in this process.
fn one_to_one_under_gamescope() -> Option<ExitCode> {
    if !found::game_mode() || std::env::var_os(X11_SCALE).is_some() {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let status = std::process::Command::new(exe).args(std::env::args_os().skip(1)).env(X11_SCALE, "1").status().ok()?;
    Some(status.code().and_then(|c| u8::try_from(c).ok()).map_or(ExitCode::FAILURE, ExitCode::from))
}

fn headless(program: &Path, places: &Places, h: Headless) -> ExitCode {
    if let Err(e) = config::writable(&places.root) {
        eprintln!(
            "piney-apples: cannot write {} ({e}); move the program somewhere you can write",
            places.root.display()
        );
        return ExitCode::FAILURE;
    }
    if (h.build || h.start.is_some()) && Lock::held(places, Busy::Playing) {
        eprintln!("piney-apples: a game is running; close it first");
        return ExitCode::FAILURE;
    }
    if h.build && Lock::held(places, Busy::Building) {
        eprintln!("piney-apples: a build is running already; wait for it to end");
        return ExitCode::FAILURE;
    }
    let mut lib = Library::load(places.clone());
    for p in &h.add {
        println!("{}: {}", p.display(), lib.add(p).message);
    }
    if h.status {
        for v in Volume::PLAYED {
            println!("{}: {:?}", v.name(), lib.state(v));
        }
        for r in Region::ALL {
            println!("auto rebuild, {r}: {:?}", lib.auto_rebuild(r));
        }
    }
    // A build is of one region: each that the player has, in turn.
    for r in lib.regions().into_iter().filter(|_| h.build) {
        let inputs = match lib.auto_rebuild(r) {
            AutoRebuild::Start(inputs) => inputs,
            _ => lib.build_inputs(r),
        };
        let mut job = match BuildJob::start(program, places, r, inputs) {
            Ok(j) => j,
            Err(e) => {
                eprintln!("piney-apples: the build could not start: {e}");
                return ExitCode::FAILURE;
            }
        };
        println!("{r} build log: {}", job.log.display());
        let outcome = loop {
            std::thread::sleep(Duration::from_secs(5));
            if let Some(o) = job.finished() {
                break o;
            }
            let s = job.snapshot();
            let line: Vec<String> = r
                .played()
                .filter(|&v| s.discs[v].step.is_some())
                .map(|v| format!("{}: {}", v.name(), s.discs[v].text()))
                .collect();
            println!("{}", line.join("; "));
        };
        println!("{r} build: {outcome:?}");
        if outcome != Outcome::Done {
            return ExitCode::FAILURE;
        }
        lib.reload_build();
    }
    if let Some((v, extra)) = h.start {
        let card = Config::load(places).card(places);
        let mut p = match job::play(program, places, v.region(), Some(v), &card, &extra) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("piney-apples: {} could not start: {e}", v.name());
                return ExitCode::FAILURE;
            }
        };
        println!("game log: {}", p.log.display());
        return match p.child.wait() {
            Ok(s) if s.success() => ExitCode::SUCCESS,
            Ok(s) => {
                println!("{} closed: {s}", v.name());
                ExitCode::FAILURE
            }
            Err(e) => {
                eprintln!("piney-apples: {e}");
                ExitCode::FAILURE
            }
        };
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_first_size_fits_the_screen() {
        use super::first_size;
        assert_eq!(first_size(None), (1180., 760.));
        assert_eq!(first_size(Some((1920., 1080.))), (1180., 760.));
        let (w, h) = first_size(Some((1024., 640.)));
        assert!(w <= 1024. && h <= 640., "a Deck desktop at 1.25: {w} x {h}");
        let (w, h) = first_size(Some((853., 533.)));
        assert!((w - 801.82).abs() < 0.01 && h == 480., "at 1.5, never under the least: {w} x {h}");
    }

    use super::*;

    fn args(s: &[&str]) -> Vec<String> {
        s.iter().map(|a| a.to_string()).collect()
    }

    fn parse(a: Vec<String>) -> Result<Run, String> {
        super::parse(a.into_iter().map(OsString::from).collect())
    }

    #[test]
    fn the_runs() {
        let lib = app::Page::Library;
        assert_eq!(parse(args(&[])), Ok(Run::Window { add: vec![], page: lib }));
        assert_eq!(parse(args(&["--page", "help"])), Ok(Run::Window { add: vec![], page: app::Page::Help }));
        assert!(parse(args(&["--page", "desktop"])).is_err());
        assert_eq!(parse(args(&["--page", "licenses"])), Ok(Run::Window { add: vec![], page: app::Page::Licenses }));
        assert_eq!(parse(args(&["--licenses", "l.txt"])), Ok(Run::Licenses("l.txt".into())));
        assert!(parse(args(&["--licenses"])).is_err());
        assert_eq!(parse(args(&["--page", "mods"])), Ok(Run::Window { add: vec![], page: app::Page::Mods }));
        assert_eq!(parse(args(&["--page", "rules"])), Ok(Run::Window { add: vec![], page: app::Page::Mods }));
        assert_eq!(parse(args(&["--play", "--volume", "2"])), Ok(Run::Game(args(&["--volume", "2"]))));
        assert_eq!(parse(args(&["--add-disc", "a.iso"])), Ok(Run::Window { add: vec!["a.iso".into()], page: lib }));
        let h = parse(args(&["--add-disc", "a.iso", "--build", "--start", "3", "--", "--shot", "x.png"])).unwrap();
        assert_eq!(
            h,
            Run::Headless(Headless {
                add: vec!["a.iso".into()],
                status: false,
                build: true,
                start: Some((Volume::Out, args(&["--shot", "x.png"]))),
            })
        );
        let h = parse(args(&["--start", "infection-jp"]));
        assert_eq!(h, Ok(Run::Headless(Headless { start: Some((Volume::InfJp, vec![])), ..Headless::default() })));
        let h = parse(args(&["--start", "quarantine-jp"]));
        assert_eq!(h, Ok(Run::Headless(Headless { start: Some((Volume::QuaJp, vec![])), ..Headless::default() })));
        assert!(parse(args(&["--start", "9"])).is_err());
        assert!(parse(args(&["--frobnicate"])).is_err());
        // A build's process, as the window starts it.
        let b = parse(args(&["--build-job", "/d/build", "/discs/inf.iso", "/discs"])).unwrap();
        assert_eq!(b, Run::Build { out: "/d/build".into(), inputs: vec!["/discs/inf.iso".into(), "/discs".into()] });
        assert_eq!(
            parse(args(&["--build-job", "/d/build"])),
            Ok(Run::Build { out: "/d/build".into(), inputs: vec![] })
        );
        assert!(parse(args(&["--build-job"])).is_err());
    }

    #[test]
    fn a_folder_it_cannot_write() {
        let dir = std::env::current_exe().unwrap().with_file_name("piney-launcher-writable-test");
        assert_eq!(config::writable(&dir), Ok(()));
        let _ = std::fs::remove_dir_all(&dir);
        // A file where the folder would be.
        let file = std::env::current_exe().unwrap().with_file_name("piney-launcher-not-a-folder");
        std::fs::write(&file, b"x").unwrap();
        assert!(config::writable(&file.join("data")).is_err());
        let _ = std::fs::remove_file(&file);
    }
}
