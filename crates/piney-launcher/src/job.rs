//! The two things the launcher starts, each the same program again: a
//! build in build mode ([`BUILD_MODE`]), its account in a log file and its
//! progress where the window reads it, and a game in game mode
//! ([`GAME_MODE`]), its output in a log file. The game outlives the
//! window: it holds [`Lock`] while it runs, so a window opened later
//! sees it too. A build does not: it stops when the window is gone.

use std::collections::VecDeque;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use piney_build::build::Step;
use piney_data::home::Places;
use piney_data::volume::{PerVolume, Region, Volume};

use crate::builder::{Message, Order};
use crate::logs::{self, Kind};

/// The argument that runs the executable as the game: the game's own
/// arguments follow it.
pub const GAME_MODE: &str = "--play";

/// The argument that runs the executable as a build's process, private to
/// the launcher ([`crate::builder`]): the build's folder and the discs
/// follow it.
pub const BUILD_MODE: &str = "--build-job";

/// How long a cancelled build may go without a line before its process is
/// ended. The builder asks between chunks and files and tells its progress
/// all the while; making a disc's port data is its one quiet stretch (up to
/// 57 s, Outbreak's, worklog 623), before the old build is replaced, so
/// ending it there leaves the old build too.
const QUIET_AFTER_CANCEL: Duration = Duration::from_secs(120);
/// How often the build's process is looked at.
const WATCH_EVERY: Duration = Duration::from_millis(50);
/// The stderr lines kept for a build that ends without an outcome.
const STDERR_TAIL: usize = 12;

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
    pub discs: PerVolume<DiscProgress>,
    /// The account's last line.
    pub line: String,
    pub outcome: Option<Outcome>,
}

/// A build running in a process of its own ([`crate::builder`]).
pub struct BuildJob {
    shared: Arc<Mutex<Shared>>,
    cancel: Arc<AtomicBool>,
    /// The process's stdin, for [`Order::Cancel`]; its end is a cancel too.
    orders: Mutex<Option<ChildStdin>>,
    thread: Option<JoinHandle<()>>,
    /// Its account.
    pub log: PathBuf,
}

impl BuildJob {
    /// A build of `inputs` into region `r`'s in the data folder, started: `program`
    /// (the executable, or the `.AppImage` it came in, as Play runs it) in
    /// [`BUILD_MODE`].
    pub fn start(program: &Path, places: &Places, r: Region, inputs: Vec<PathBuf>) -> io::Result<BuildJob> {
        let (log, file) = logs::fresh(&places.logs(), Kind::Build)?;
        let mut command = Command::new(program);
        command.arg(BUILD_MODE).arg(places.build(r)).args(inputs);
        BuildJob::spawn(command, places.build(r), log, file, QUIET_AFTER_CANCEL)
    }

    /// `command` started as the build of `build`, its account into `file`
    /// (at `log`), ended after `quiet` without a word once cancelled.
    fn spawn(mut command: Command, build: PathBuf, log: PathBuf, file: File, quiet: Duration) -> io::Result<BuildJob> {
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        no_console(&mut command);
        let mut child = command.spawn()?;
        let (Some(orders), Some(stdout), Some(stderr)) = (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            let _ = child.kill();
            return Err(io::Error::other("the build's process came without its pipes"));
        };
        let shared = Arc::new(Mutex::new(Shared::default()));
        let cancel = Arc::new(AtomicBool::new(false));
        let file = Arc::new(Mutex::new(file));
        let heard = Arc::new(Mutex::new(Instant::now()));
        // Should a thread not start, the process is left with its stdin
        // closed, and stops on its own.
        let said = {
            let (shared, file, heard) = (shared.clone(), file.clone(), heard.clone());
            named("build-out", move || read_messages(stdout, &shared, &file, &heard))?
        };
        let stderr_tail = {
            let (file, heard) = (file.clone(), heard.clone());
            named("build-err", move || read_errors(stderr, &file, &heard))?
        };
        let watch = Watch { child, build, cancel: cancel.clone(), heard, quiet, shared: shared.clone(), log: file };
        let thread = named("build", move || watch.run(said, stderr_tail))?;
        Ok(BuildJob { shared, cancel, orders: Mutex::new(Some(orders)), thread: Some(thread), log })
    }

    /// The build as it stands.
    pub fn snapshot(&self) -> Shared {
        lock(&self.shared).clone()
    }

    /// The build told to stop at its next chance; ended if it then goes
    /// quiet for too long ([`QUIET_AFTER_CANCEL`]).
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
        if let Some(stdin) = lock(&self.orders).as_mut() {
            let _ = writeln!(stdin, "{}", Order::Cancel.line()).and_then(|()| stdin.flush());
        }
    }

    /// The outcome once the build's process has ended, its threads joined.
    pub fn finished(&mut self) -> Option<Outcome> {
        let outcome = self.snapshot().outcome?;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        Some(outcome)
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn named<T: Send + 'static>(name: &str, f: impl FnOnce() -> T + Send + 'static) -> io::Result<JoinHandle<T>> {
    std::thread::Builder::new().name(name.into()).spawn(f)
}

fn write_log(log: &Mutex<File>, line: &str) {
    let mut f = lock(log);
    let _ = writeln!(f, "{line}").and_then(|()| f.flush());
}

/// Each line `from` gives until it ends, as text however it is encoded.
fn each_line(from: impl Read, mut f: impl FnMut(String)) {
    let mut from = BufReader::new(from);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match from.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                if buf.last() == Some(&b'\n') {
                    buf.pop();
                }
                f(String::from_utf8_lossy(&buf).into_owned());
            }
        }
    }
}

/// The process's stdout to its end: its account into the log, its numbers
/// into [`Shared`], a line that is no [`Message`] logged as one. The
/// outcome it said, if it said one.
fn read_messages(
    stdout: impl Read,
    shared: &Mutex<Shared>,
    log: &Mutex<File>,
    heard: &Mutex<Instant>,
) -> Option<Outcome> {
    let mut outcome = None;
    each_line(stdout, |line| {
        *lock(heard) = Instant::now();
        match Message::parse(&line) {
            Some(Message::Say(t)) => {
                write_log(log, &t);
                lock(shared).line = t.trim().to_string();
            }
            Some(Message::Progress(p)) => {
                lock(shared).discs[p.volume] = DiscProgress { step: Some(p.step), done: p.done, total: p.total };
            }
            Some(Message::End(o)) => outcome = Some(o),
            None => write_log(log, &format!("(not a message from the builder) {line}")),
        }
    });
    outcome
}

/// The process's stderr to its end, into the log: the generator's notes,
/// a panic. Its last lines, for a process that ends without an outcome.
fn read_errors(stderr: impl Read, log: &Mutex<File>, heard: &Mutex<Instant>) -> Vec<String> {
    let mut tail = VecDeque::new();
    each_line(stderr, |line| {
        *lock(heard) = Instant::now();
        write_log(log, &line);
        if tail.len() == STDERR_TAIL {
            tail.pop_front();
        }
        tail.push_back(line);
    });
    tail.into()
}

/// The build's process watched to its end, ended if a cancel goes
/// unanswered, and its outcome made the window's.
struct Watch {
    child: Child,
    build: PathBuf,
    cancel: Arc<AtomicBool>,
    heard: Arc<Mutex<Instant>>,
    quiet: Duration,
    shared: Arc<Mutex<Shared>>,
    log: Arc<Mutex<File>>,
}

impl Watch {
    fn run(mut self, said: JoinHandle<Option<Outcome>>, stderr_tail: JoinHandle<Vec<String>>) {
        let mut asked: Option<Instant> = None;
        let mut ended = false;
        let status = loop {
            match self.child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) => {}
                Err(_) => {
                    let _ = self.child.kill();
                    break self.child.wait().ok();
                }
            }
            if self.cancel.load(Ordering::Relaxed) && !ended {
                let asked = *asked.get_or_insert_with(Instant::now);
                if (*lock(&self.heard)).max(asked).elapsed() >= self.quiet {
                    let _ = self.child.kill();
                    ended = true;
                }
            }
            std::thread::sleep(WATCH_EVERY);
        };
        let said = said.join().ok().flatten();
        let tail = stderr_tail.join().unwrap_or_default();
        let outcome = match said {
            Some(o) => o,
            None => {
                // Cut short before it could tidy up: its part files go.
                remove_partial_build(&self.build);
                if ended {
                    let s = self.quiet.as_secs();
                    write_log(&self.log, &format!("the builder said nothing for {s} s after Cancel and was ended"));
                    Outcome::Cancelled
                } else {
                    Outcome::Failed(stopped_without_outcome(status, &tail))
                }
            }
        };
        let line = match &outcome {
            Outcome::Done => "build finished".to_string(),
            Outcome::Cancelled => "build cancelled; the build before it is as it was".to_string(),
            Outcome::Failed(e) => format!("build failed: {e}"),
        };
        write_log(&self.log, &line);
        let mut s = lock(&self.shared);
        s.line = line;
        s.outcome = Some(outcome);
    }
}

/// A process that ended without saying how the build went, said.
fn stopped_without_outcome(status: Option<ExitStatus>, tail: &[String]) -> String {
    let how = status.map_or_else(|| "its end unknown".to_string(), |s| s.to_string());
    match tail.iter().rev().find(|l| !l.trim().is_empty()) {
        Some(_) => format!("the builder stopped ({how}): {}", tail.join(" | ")),
        None => format!("the builder stopped ({how}) without a word"),
    }
}

/// A build cut short leaves its part files behind (`chunks.pak.part`, a
/// `.disc.part`, `stamp.txt.part`); the files they would have replaced are
/// as they were.
pub fn remove_partial_build(build: &Path) {
    for e in std::fs::read_dir(build).into_iter().flatten().flatten() {
        if e.path().extension().is_some_and(|x| x == "part") {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// No console window for the build's process on Windows. The program is a
/// GUI-subsystem one, which opens none, but this says so where it counts;
/// its piped stdin and stdout are its standard handles either way.
#[cfg(windows)]
pub(crate) fn no_console(c: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    c.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub(crate) fn no_console(_: &mut Command) {}

/// A game being played: the child process and its log.
pub struct Playing {
    /// The volume, or None for the game's own four-part selector.
    pub volume: Option<Volume>,
    pub child: Child,
    pub log: PathBuf,
}

/// What a data folder's lock says is running: a game in game mode, or a
/// build in build mode, each for as long as its process runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    Playing,
    Building,
}

impl Busy {
    fn path(self, places: &Places) -> PathBuf {
        match self {
            Busy::Playing => places.game_lock(),
            Busy::Building => places.build_lock(),
        }
    }
}

/// A data folder's lock (the lock goes with the process, however it ends).
/// A window reads it to know a game or build it did not start, or started
/// before it was closed and opened again, is still running.
pub struct Lock {
    _file: File,
}

impl Lock {
    /// The lock taken; None when another process holds it or the folder
    /// cannot be written (the game or build runs either way).
    pub fn take(places: &Places, busy: Busy) -> Option<Lock> {
        let file = open_lock(places, busy)?;
        file.try_lock().ok()?;
        Some(Lock { _file: file })
    }

    /// Whether a process holds the lock now.
    pub fn held(places: &Places, busy: Busy) -> bool {
        let Some(file) = open_lock(places, busy) else { return false };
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

fn open_lock(places: &Places, busy: Busy) -> Option<File> {
    std::fs::create_dir_all(&places.root).ok()?;
    OpenOptions::new().read(true).write(true).create(true).truncate(false).open(busy.path(places)).ok()
}

/// The game's arguments: region `r`'s build in `places`, its volume `v`
/// (None: the game's four-part selector, for a build of several), the save
/// folder.
pub fn game_args(places: &Places, r: Region, v: Option<Volume>, card: &Path) -> Vec<String> {
    let mut args = vec!["--game".to_string(), places.build(r).display().to_string()];
    if let Some(v) = v {
        args.extend(["--volume".to_string(), v.id().to_string()]);
    }
    args.extend(["--card".to_string(), card.display().to_string()]);
    args
}

/// Region `r`'s volume `v` (None: the selector) started: `program` (the executable, or
/// the `.AppImage` it came in, which mounts itself again for the game) in
/// game mode with [`game_args`] and then `extra`, its output into a new
/// game log.
pub fn play(
    program: &Path,
    places: &Places,
    r: Region,
    v: Option<Volume>,
    card: &Path,
    extra: &[String],
) -> std::io::Result<Playing> {
    let (log, file) = logs::fresh(&places.logs(), Kind::Game)?;
    let err = file.try_clone()?;
    let child = Command::new(program)
        .arg(GAME_MODE)
        .args(game_args(places, r, v, card))
        .args(extra)
        .stdin(Stdio::null())
        .stdout(file)
        .stderr(err)
        .spawn()?;
    Ok(Playing { volume: v, child, log })
}

/// A texture pack being made a mod of, by region `r`'s build in game mode
/// (docs/port/textures.md): the child process and its log.
pub struct Converting {
    /// The pack's folder's name, and the mod's.
    pub name: String,
    run: Playing,
}

impl Converting {
    pub fn start(program: &Path, places: &Places, r: Region, card: &Path, pack: &Path) -> std::io::Result<Converting> {
        let extra = ["--convert-textures".to_string(), pack.display().to_string()];
        let run = play(program, places, r, None, card, &extra)?;
        let name = pack.file_name().map_or_else(|| "the pack".into(), |n| n.to_string_lossy().into_owned());
        Ok(Converting { name, run })
    }

    /// How far it is, once it has said so.
    pub fn progress(&self) -> Option<String> {
        progress(&logs::last_lines(&self.run.log, 20))
    }

    /// What it did, or why it did not, once it has ended.
    pub fn ended(&mut self) -> Option<Result<String, String>> {
        let status = self.run.child.try_wait().ok()??;
        let lines = logs::last_lines(&self.run.log, 20);
        Some(match status.success() {
            true => Ok(result(&lines)),
            false => Err(fault(&lines).unwrap_or_else(|| format!("its log is {}", self.run.log.display()))),
        })
    }
}

/// `looked at 300 of 4800`, behind the word `pictures` in the last line that
/// begins with it.
fn progress(lines: &[String]) -> Option<String> {
    lines.iter().rev().find_map(|l| l.strip_prefix("pictures ")).map(str::to_string)
}

/// Behind the mod's folder in the last line.
fn result(lines: &[String]) -> String {
    let last = lines.last().map_or("", String::as_str);
    last.rsplit_once(": ").map_or(last, |(_, done)| done).to_string()
}

/// The last error's text, behind its time and the part it is from.
fn fault(lines: &[String]) -> Option<String> {
    let error = |l: &String| Some(l.split_once("ERROR ")?.1.split_once(": ")?.1.to_string());
    lines.iter().rev().find_map(error)
}

/// Held by a test while a process starts, and by `the_game_lock`: a process
/// shares the test's open files from its fork to its exec, a lock too.
#[cfg(test)]
pub(crate) static SPAWNING: Mutex<()> = Mutex::new(());

#[cfg(test)]
mod tests {
    use piney_build::build::{Progress, Report, Stop};

    use super::*;
    use crate::builder;

    /// What the game says of a texture pack, as its log has it.
    #[test]
    fn a_conversions_log_is_read() {
        let lines = |all: &[&str]| all.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        let going = lines(&["piney-game build 0", "pictures looked at 100 of 250", "pictures looked at 200 of 250"]);
        assert_eq!(progress(&going).as_deref(), Some("looked at 200 of 250"));
        assert_eq!(progress(&going[..1]), None);
        let done = lines(&["pictures written 200 of 240", "/a: b/mods/HD: 9 textures written, from 9 pictures"]);
        assert_eq!(result(&done), "9 textures written, from 9 pictures");
        let failed = lines(&["2026-12-26T13:00:00.1Z ERROR piney_game: /a/HD: no PNG or DDS files"]);
        assert_eq!(fault(&failed).as_deref(), Some("/a/HD: no PNG or DDS files"));
        assert_eq!(fault(&going), None);
    }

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
        let _no_process_starts = lock(&SPAWNING);
        let dir = std::env::current_exe().unwrap().with_file_name("piney-launcher-lock-test");
        let _ = std::fs::remove_dir_all(&dir);
        let places = Places::new(dir.clone());
        assert!(!Lock::held(&places, Busy::Playing));
        let lock = Lock::take(&places, Busy::Playing).expect("the lock");
        assert!(Lock::held(&places, Busy::Playing));
        assert!(Lock::take(&places, Busy::Playing).is_none());
        drop(lock);
        assert!(!Lock::held(&places, Busy::Playing));
        // The build's lock is its own.
        let build = Lock::take(&places, Busy::Building).expect("the build's lock");
        assert!(Lock::held(&places, Busy::Building) && !Lock::held(&places, Busy::Playing));
        drop(build);
        assert!(!Lock::held(&places, Busy::Building));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_games_arguments() {
        let places = Places::new(PathBuf::from("/p"));
        let build = |r| places.build(r).display().to_string();
        let card = Path::new("/saves");
        let args = game_args(&places, Region::America, Some(Volume::Out), card);
        assert_eq!(args, ["--game", &build(Region::America), "--volume", "3", "--card", "/saves"]);
        let args = game_args(&places, Region::Japan, Some(Volume::InfJp), card);
        assert_eq!(args, ["--game", &build(Region::Japan), "--volume", "5", "--card", "/saves"]);
        // The selector: no volume.
        let args = game_args(&places, Region::America, None, card);
        assert_eq!(args, ["--game", &build(Region::America), "--card", "/saves"]);
    }

    /// The variable that makes [`fake_builder`] a build's process.
    const FAKE: &str = "PINEY_FAKE_BUILDER";

    /// A build's process played by this test binary: run alone with
    /// [`FAKE`] set, [`fake_builder`] is the child; libtest's own lines
    /// on its stdout are lines that are no message.
    fn fake(mode: &str, dir: &Path, quiet: Duration) -> BuildJob {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).unwrap();
        let mut c = Command::new(std::env::current_exe().unwrap());
        // Quiet, so libtest's "test NAME ... " does not run into the first message.
        c.args(["--exact", "job::tests::fake_builder", "--nocapture", "--quiet"]).env(FAKE, mode);
        let log = dir.join("build.log");
        let file = File::create(&log).unwrap();
        let _spawning = lock(&SPAWNING);
        BuildJob::spawn(c, dir.to_path_buf(), log, file, quiet).unwrap()
    }

    use super::SPAWNING;

    fn scratch(name: &str) -> PathBuf {
        std::env::current_exe().unwrap().with_file_name(format!("piney-launcher-job-{name}"))
    }

    fn wait(job: &mut BuildJob, what: impl Fn(&Shared) -> bool) {
        let until = Instant::now() + Duration::from_secs(30);
        while !what(&job.snapshot()) {
            assert!(Instant::now() < until, "waited 30 s; the build: {:?}", job.snapshot());
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn outcome(job: &mut BuildJob) -> Outcome {
        wait(job, |s| s.outcome.is_some());
        job.finished().unwrap()
    }

    /// Nothing without [`FAKE`]; with it, a build's process as a test
    /// needs one.
    #[test]
    fn fake_builder() {
        let Ok(mode) = std::env::var(FAKE) else { return };
        let progress = Progress { volume: Volume::Mut, step: Step::Files, done: 5, total: 10 };
        let wait_for_cancel = |r: &mut dyn Report| {
            r.say("working");
            r.progress(progress);
            let until = Instant::now() + Duration::from_secs(30);
            while !r.cancelled() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            if r.cancelled() { Err(Stop::Cancelled) } else { Err(Stop::Failed("never cancelled".into())) }
        };
        match mode.as_str() {
            "cancel" => {
                builder::serve(io::stdin(), io::stdout(), wait_for_cancel);
            }
            "crash" => {
                let mut out = io::stdout();
                writeln!(out, "{}", Message::Say("hello".into()).line()).unwrap();
                writeln!(out, "progress 9 chunks").unwrap();
                out.flush().unwrap();
                eprintln!("boom on stderr");
                panic!("the fake builder fell over");
            }
            // Deaf to the cancel and silent.
            "deaf" => std::thread::sleep(Duration::from_secs(60)),
            other => panic!("no fake builder {other}"),
        }
    }

    /// Cancel reaches the process on its stdin; it stops and says so.
    #[test]
    fn a_cancelled_build() {
        let dir = scratch("cancel");
        let mut job = fake("cancel", &dir, QUIET_AFTER_CANCEL);
        wait(&mut job, |s| s.line == "working" && s.discs[Volume::Mut].done == 5);
        assert_eq!(job.snapshot().discs[Volume::Mut], DiscProgress { step: Some(Step::Files), done: 5, total: 10 });
        job.cancel();
        assert_eq!(outcome(&mut job), Outcome::Cancelled);
        assert_eq!(job.snapshot().line, "build cancelled; the build before it is as it was");
        let log = std::fs::read_to_string(&job.log).unwrap();
        assert!(log.contains("working\n"), "{log}");
        assert!(log.contains("(not a message from the builder) running 1 test\n"), "{log}");
        assert!(log.ends_with("build cancelled; the build before it is as it was\n"), "{log}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The window gone (its end of the process's stdin closed) is a cancel.
    #[test]
    fn the_window_gone_cancels() {
        let dir = scratch("eof");
        let mut job = fake("cancel", &dir, QUIET_AFTER_CANCEL);
        wait(&mut job, |s| s.line == "working");
        drop(lock(&job.orders).take());
        assert_eq!(outcome(&mut job), Outcome::Cancelled);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A process that ends without an outcome is a failed build, said with
    /// its stderr's last lines; a line that is no message is logged.
    #[test]
    fn a_builder_that_crashed() {
        let dir = scratch("crash");
        std::fs::create_dir_all(&dir).unwrap();
        let mut job = fake("crash", &dir, QUIET_AFTER_CANCEL);
        std::fs::write(dir.join("chunks.pak.part"), b"half").unwrap();
        let Outcome::Failed(e) = outcome(&mut job) else { panic!("{:?}", job.snapshot()) };
        assert!(e.starts_with("the builder stopped (exit status: 101): "), "{e}");
        assert!(e.contains("boom on stderr") && e.contains("the fake builder fell over"), "{e}");
        let log = std::fs::read_to_string(&job.log).unwrap();
        for want in
            ["hello\n", "(not a message from the builder) progress 9 chunks\n", "boom on stderr\n", "build failed: "]
        {
            assert!(log.contains(want), "{want} in {log}");
        }
        assert!(!dir.join("chunks.pak.part").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A process that does not answer a cancel is ended once it has been
    /// quiet too long, and its part files go.
    #[test]
    fn a_builder_deaf_to_cancel_is_ended() {
        let dir = scratch("deaf");
        let mut job = fake("deaf", &dir, Duration::from_millis(300));
        std::fs::write(dir.join("chunks.pak.part"), b"half").unwrap();
        std::fs::write(dir.join("chunks.pak"), b"the build before").unwrap();
        let asked = Instant::now();
        job.cancel();
        assert_eq!(outcome(&mut job), Outcome::Cancelled);
        assert!(asked.elapsed() < Duration::from_secs(10));
        assert!(!dir.join("chunks.pak.part").exists());
        assert_eq!(std::fs::read(dir.join("chunks.pak")).unwrap(), b"the build before");
        let log = std::fs::read_to_string(&job.log).unwrap();
        assert!(log.contains("the builder said nothing for 0 s after Cancel and was ended"), "{log}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
