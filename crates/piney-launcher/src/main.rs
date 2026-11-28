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
mod job;
mod library;
mod logs;
mod options;
mod report;
mod theme;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use gpui::{App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use piney_data::home::{self, Places};
use piney_data::volume::Volume;

use crate::job::{BuildJob, Outcome};
use crate::library::{AutoRebuild, Library};

/// piney-apples's version: the release's tag when CI built it, else the
/// crate's.
pub fn version() -> String {
    option_env!("PINEY_RELEASE").unwrap_or(env!("CARGO_PKG_VERSION")).to_string()
}

const HELP: &str = "\
piney-apples                 the launcher's window
piney-apples --add-disc ISO  the disc checked and remembered (repeatable), then the window
piney-apples --page NAME     the window on library, settings or help
piney-apples --status        each volume's state and whether a rebuild is due
piney-apples --build         the remembered discs built, the progress printed
piney-apples --start N [-- GAME ARGS]  volume N (1-4) played as Play does, waited for
piney-apples --play ARGS     game mode: the game itself (piney-game's arguments)
Everything goes in piney-apples-data beside the program.";

/// What a run is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Run {
    /// The game, with its own arguments.
    Game(Vec<String>),
    /// The window on `page`, after `add`'s discs are added.
    Window {
        add: Vec<PathBuf>,
        page: app::Page,
    },
    /// No window: discs added, then the asked steps.
    Headless(Headless),
    Help,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Headless {
    add: Vec<PathBuf>,
    status: bool,
    build: bool,
    start: Option<(Volume, Vec<String>)>,
}

fn parse(args: Vec<String>) -> Result<Run, String> {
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
                page = app::Page::named(&name).ok_or(format!("--page wants library, settings or help, not {name}"))?;
            }
            "--status" => h.status = true,
            "--build" => h.build = true,
            "--start" => {
                let n = it.next().and_then(|n| n.parse().ok()).and_then(Volume::from_number);
                let v = n.ok_or("--start wants a volume, 1 to 4")?;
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
            "-h" | "--help" => return Ok(Run::Help),
            other => return Err(format!("unknown argument {other} (--help lists them)")),
        }
    }
    if h.status || h.build || h.start.is_some() { Ok(Run::Headless(h)) } else { Ok(Run::Window { add: h.add, page }) }
}

/// Whether `root` can be made and written; why not.
fn writable(root: &Path) -> Result<(), String> {
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let probe = root.join(".write-check");
    std::fs::write(&probe, b"").map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let run = match parse(args) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("piney-apples: {e}");
            return ExitCode::from(2);
        }
    };
    let Some((exe, root)) = std::env::current_exe().ok().and_then(|e| Some((e.clone(), home::portable_beside(&e)?)))
    else {
        eprintln!("piney-apples: cannot tell where the program is");
        return ExitCode::FAILURE;
    };
    home::use_portable(root.clone());
    let places = Places::new(root);
    match run {
        Run::Game(args) => piney_game::run(args),
        Run::Window { add, page } => window(exe, places, add, page),
        Run::Headless(h) => headless(&exe, &places, h),
        Run::Help => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
    }
}

fn window(exe: PathBuf, places: Places, add: Vec<PathBuf>, page: app::Page) -> ExitCode {
    let unwritable = writable(&places.root).err();
    Application::new().run(move |cx: &mut App| {
        let font = theme::load_fonts(cx);
        let bounds = Bounds::centered(None, size(px(1180.), px(760.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions { title: Some("piney apples".into()), ..Default::default() }),
            window_min_size: Some(size(px(900.), px(600.))),
            app_id: Some("piney-apples".into()),
            ..Default::default()
        };
        let opened = cx.open_window(options, |_, cx| {
            cx.new(|cx| {
                let mut l = app::Launcher::new(exe, places, unwritable, cx);
                l.show(page);
                if let Err(e) = font {
                    l.note(&format!("the built-in font: {e}"));
                }
                if !add.is_empty() {
                    l.add_paths(add, cx);
                }
                l
            })
        });
        if opened.is_err() {
            cx.quit();
            return;
        }
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
    ExitCode::SUCCESS
}

fn headless(exe: &Path, places: &Places, h: Headless) -> ExitCode {
    if let Err(e) = writable(&places.root) {
        eprintln!(
            "piney-apples: cannot write {} ({e}); move the program somewhere you can write",
            places.root.display()
        );
        return ExitCode::FAILURE;
    }
    let mut lib = Library::load(places.clone());
    for p in &h.add {
        println!("{}: {}", p.display(), lib.add(p).message);
    }
    if h.status {
        for v in Volume::ALL {
            println!("{}: {:?}", v.name(), lib.state(v));
        }
        println!("auto rebuild: {:?}", lib.auto_rebuild());
    }
    if h.build {
        let inputs = match lib.auto_rebuild() {
            AutoRebuild::Start(inputs) => inputs,
            _ => lib.build_inputs(),
        };
        let mut job = match BuildJob::start(places, inputs) {
            Ok(j) => j,
            Err(e) => {
                eprintln!("piney-apples: the build could not start: {e}");
                return ExitCode::FAILURE;
            }
        };
        println!("build log: {}", job.log.display());
        let outcome = loop {
            std::thread::sleep(Duration::from_secs(5));
            if let Some(o) = job.finished() {
                break o;
            }
            let s = job.snapshot();
            let line: Vec<String> = Volume::ALL
                .iter()
                .filter(|&&v| s.discs[v as usize].step.is_some())
                .map(|&v| format!("{}: {}", v.name(), s.discs[v as usize].text()))
                .collect();
            println!("{}", line.join("; "));
        };
        println!("build: {outcome:?}");
        if outcome != Outcome::Done {
            return ExitCode::FAILURE;
        }
        lib.reload_build();
    }
    if let Some((v, extra)) = h.start {
        let mut p = match job::play(exe, places, v, &extra) {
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
    use super::*;

    fn args(s: &[&str]) -> Vec<String> {
        s.iter().map(|a| a.to_string()).collect()
    }

    #[test]
    fn the_runs() {
        let lib = app::Page::Library;
        assert_eq!(parse(args(&[])), Ok(Run::Window { add: vec![], page: lib }));
        assert_eq!(parse(args(&["--page", "help"])), Ok(Run::Window { add: vec![], page: app::Page::Help }));
        assert!(parse(args(&["--page", "desktop"])).is_err());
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
        assert!(parse(args(&["--start", "5"])).is_err());
        assert!(parse(args(&["--frobnicate"])).is_err());
    }

    #[test]
    fn a_folder_it_cannot_write() {
        let dir = std::env::current_exe().unwrap().with_file_name("piney-launcher-writable-test");
        assert_eq!(writable(&dir), Ok(()));
        let _ = std::fs::remove_dir_all(&dir);
        // A file where the folder would be.
        let file = std::env::current_exe().unwrap().with_file_name("piney-launcher-not-a-folder");
        std::fs::write(&file, b"x").unwrap();
        assert!(writable(&file.join("data")).is_err());
        let _ = std::fs::remove_file(&file);
    }
}
