//! The two things the launcher starts: a build, on a thread of its own with
//! its account in a log file and its progress where the window reads it,
//! and a game, the same program again in game mode ([`GAME_MODE`]) with
//! its output in a log file. The game outlives the window: it holds
//! [`GameLock`] while it runs, so a window opened later sees it too.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use piney_build::build::{self, Options, Progress, Report, Step, Stop};
use piney_data::home::Places;
use piney_data::volume::Volume;

use crate::logs::{self, Kind};

/// The argument that runs the executable as the game: the game's own
/// arguments follow it.
pub const GAME_MODE: &str = "--play";

/// How far one disc of a build is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DiscProgress {
    pub step: Option<Step>,
    pub done: u64,
    pub total: u64,
}

impl DiscProgress {
    /// The whole disc's share done, 0 to 1: its files are most of it.
    pub fn fraction(&self) -> f32 {
        let part = if self.total == 0 { 0.0 } else { self.done as f32 / self.total as f32 };
        match self.step {
            None => 0.0,
            Some(Step::Files) => 0.85 * part,
            Some(Step::PortData) => 0.85 + 0.05 * part,
            Some(Step::Verify) => 0.9 + 0.1 * part,
        }
    }

    /// The step, said for the player.
    pub fn text(&self) -> String {
        let gb = |n: u64| n as f64 / 1e9;
        match self.step {
            None => "Waiting".into(),
            Some(Step::Files) => format!("Reading the disc: {:.1} of {:.1} GB", gb(self.done), gb(self.total)),
            Some(Step::PortData) if self.done < self.total => "Making the port's data".into(),
            Some(Step::PortData) => "Waiting to check".into(),
            Some(Step::Verify) => {
                format!("Checking every file: {:.0}%", 100.0 * self.done as f64 / self.total.max(1) as f64)
            }
        }
    }
}

/// How a build ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    Cancelled,
    Failed(String),
}

/// What the window reads of a running build.
#[derive(Clone, Debug, Default)]
pub struct Shared {
    pub discs: [DiscProgress; 4],
    /// The account's last line.
    pub line: String,
    pub outcome: Option<Outcome>,
}

/// A build running on its own thread.
pub struct BuildJob {
    shared: Arc<Mutex<Shared>>,
    cancel: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// Its account.
    pub log: PathBuf,
}

/// The build's [`Report`]: its lines into the log, its numbers into
/// [`Shared`], the cancel flag read.
struct Reporter {
    shared: Arc<Mutex<Shared>>,
    cancel: Arc<AtomicBool>,
    log: File,
}

impl Report for Reporter {
    fn say(&mut self, line: &str) {
        let _ = writeln!(self.log, "{line}");
        let _ = self.log.flush();
        self.shared.lock().unwrap_or_else(PoisonError::into_inner).line = line.trim().to_string();
    }

    fn progress(&mut self, p: Progress) {
        let mut s = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        s.discs[p.volume as usize] = DiscProgress { step: Some(p.step), done: p.done, total: p.total };
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

impl BuildJob {
    /// A build of `inputs` into the data folder's build, started.
    pub fn start(places: &Places, inputs: Vec<PathBuf>) -> std::io::Result<BuildJob> {
        let (log, file) = logs::fresh(&places.logs(), Kind::Build)?;
        let shared = Arc::new(Mutex::new(Shared::default()));
        let cancel = Arc::new(AtomicBool::new(false));
        let options = Options { inputs, out: places.build(), verify: true, export: None };
        let mut reporter = Reporter { shared: shared.clone(), cancel: cancel.clone(), log: file };
        let thread = std::thread::Builder::new().name("build".into()).spawn(move || {
            // A panic in the generator is a failed build, not a dead window.
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build::run(&options, &mut reporter)));
            let outcome = match ran {
                Ok(Ok(())) => Outcome::Done,
                Ok(Err(Stop::Cancelled)) => Outcome::Cancelled,
                Ok(Err(Stop::Failed(e))) => Outcome::Failed(e),
                Err(panic) => Outcome::Failed(panic_text(panic.as_ref())),
            };
            let line = match &outcome {
                Outcome::Done => "build finished".to_string(),
                Outcome::Cancelled => "build cancelled; the build before it is as it was".to_string(),
                Outcome::Failed(e) => format!("build failed: {e}"),
            };
            reporter.say(&line);
            reporter.shared.lock().unwrap_or_else(PoisonError::into_inner).outcome = Some(outcome);
        })?;
        Ok(BuildJob { shared, cancel, thread: Some(thread), log })
    }

    /// The build as it stands.
    pub fn snapshot(&self) -> Shared {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// The outcome once the build ended, its thread joined.
    pub fn finished(&mut self) -> Option<Outcome> {
        let outcome = self.snapshot().outcome?;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        Some(outcome)
    }
}

fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "the builder stopped unexpectedly".into())
}

/// A game being played: the child process and its log.
pub struct Playing {
    /// The volume, or None for the game's own four-part selector.
    pub volume: Option<Volume>,
    pub child: Child,
    pub log: PathBuf,
}

/// The data folder's game lock, held by a game in game mode for as long as
/// it runs (the lock goes with the process, however it ends). The window
/// reads it to know a game it did not start, or started before it was
/// closed and opened again, is still running.
pub struct GameLock {
    _file: File,
}

impl GameLock {
    /// The lock taken; None when another game holds it or the folder
    /// cannot be written (the game runs either way).
    pub fn take(places: &Places) -> Option<GameLock> {
        let file = open_lock(places)?;
        file.try_lock().ok()?;
        Some(GameLock { _file: file })
    }

    /// Whether a game holds the lock now.
    pub fn held(places: &Places) -> bool {
        let Some(file) = open_lock(places) else { return false };
        match file.try_lock() {
            Ok(()) => {
                let _ = file.unlock();
                false
            }
            Err(TryLockError::WouldBlock) => true,
            Err(TryLockError::Error(_)) => false,
        }
    }
}

fn open_lock(places: &Places) -> Option<File> {
    std::fs::create_dir_all(&places.root).ok()?;
    OpenOptions::new().read(true).write(true).create(true).truncate(false).open(places.game_lock()).ok()
}

/// The game's arguments: the build in `places`, volume `v` (None: the
/// game's four-part selector, for a build of several), the save folder.
pub fn game_args(places: &Places, v: Option<Volume>, card: &Path) -> Vec<String> {
    let mut args = vec!["--game".to_string(), places.build().display().to_string()];
    if let Some(v) = v {
        args.extend(["--volume".to_string(), v.number().to_string()]);
    }
    args.extend(["--card".to_string(), card.display().to_string()]);
    args
}

/// Volume `v` (None: the selector) started: `program` (the executable, or
/// the `.AppImage` it came in, which mounts itself again for the game) in
/// game mode with [`game_args`] and then `extra`, its output into a new
/// game log.
pub fn play(
    program: &Path,
    places: &Places,
    v: Option<Volume>,
    card: &Path,
    extra: &[String],
) -> std::io::Result<Playing> {
    let (log, file) = logs::fresh(&places.logs(), Kind::Game)?;
    let err = file.try_clone()?;
    let child = Command::new(program)
        .arg(GAME_MODE)
        .args(game_args(places, v, card))
        .args(extra)
        .stdin(Stdio::null())
        .stdout(file)
        .stderr(err)
        .spawn()?;
    Ok(Playing { volume: v, child, log })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_discs_share() {
        let p = |step, done, total| DiscProgress { step, done, total };
        assert_eq!(p(None, 0, 0).fraction(), 0.0);
        assert_eq!(p(Some(Step::Files), 50, 100).fraction(), 0.425);
        assert_eq!(p(Some(Step::Verify), 100, 100).fraction(), 1.0);
        assert_eq!(p(Some(Step::Files), 1_500_000_000, 4_000_000_000).text(), "Reading the disc: 1.5 of 4.0 GB");
        assert_eq!(p(Some(Step::PortData), 1, 1).text(), "Waiting to check");
    }

    /// The lock is seen while held, by another handle as another process
    /// would, and is free once dropped.
    #[test]
    fn the_game_lock() {
        let dir = std::env::current_exe().unwrap().with_file_name("piney-launcher-lock-test");
        let _ = std::fs::remove_dir_all(&dir);
        let places = Places::new(dir.clone());
        assert!(!GameLock::held(&places));
        let lock = GameLock::take(&places).expect("the lock");
        assert!(GameLock::held(&places));
        assert!(GameLock::take(&places).is_none());
        drop(lock);
        assert!(!GameLock::held(&places));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_games_arguments() {
        let places = Places::new(PathBuf::from("/p"));
        let build = places.build().display().to_string();
        let card = Path::new("/saves");
        let args = game_args(&places, Some(Volume::Out), card);
        assert_eq!(args, ["--game", &build, "--volume", "3", "--card", "/saves"]);
        // The selector: no volume.
        assert_eq!(game_args(&places, None, card), ["--game", &build, "--card", "/saves"]);
    }
}
