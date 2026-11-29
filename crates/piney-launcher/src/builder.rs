//! The build in a process of its own: the same program in build mode
//! ([`crate::job::BUILD_MODE`]), private to the launcher, which reads its
//! stdout. One [`Message`] a line: the build's account, its progress and
//! how it ended. The window writes [`Order`]s on its stdin; a cancel, or
//! stdin closing because the window is gone, sets the flag the builder
//! polls, so the build before it stays as it was. Its memory goes back to
//! the system when it ends, and a crash in it leaves the window standing.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use piney_build::build::{self, Options, Progress, Report, Step, Stop};
use piney_data::volume::Volume;

use crate::job::Outcome;

/// The least time between two progress lines of one step of one disc: the
/// builder tells every 64 KiB chunk, the window draws a few times a second.
const PROGRESS_EVERY: Duration = Duration::from_millis(50);

/// What the build's process tells the window, one line each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// A line of the build's account: `say TEXT`.
    Say(String),
    /// `progress VOLUME STEP DONE TOTAL`, the volume 1 to 4.
    Progress(Progress),
    /// `done`, `cancelled` or `failed TEXT`: the last line.
    End(Outcome),
}

impl Message {
    pub fn line(&self) -> String {
        match self {
            Message::Say(t) => format!("say {}", escape(t)),
            Message::Progress(p) => {
                format!("progress {} {} {} {}", p.volume.number(), step_name(p.step), p.done, p.total)
            }
            Message::End(Outcome::Done) => "done".into(),
            Message::End(Outcome::Cancelled) => "cancelled".into(),
            Message::End(Outcome::Failed(e)) => format!("failed {}", escape(e)),
        }
    }

    /// The message a line is, or None for a line that is none.
    pub fn parse(line: &str) -> Option<Message> {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let (word, rest) = line.split_once(' ').map_or((line, None), |(w, r)| (w, Some(r)));
        match (word, rest) {
            ("say", Some(t)) => Some(Message::Say(unescape(t)?)),
            ("progress", Some(r)) => {
                let mut f = r.split(' ');
                let volume = Volume::from_number(f.next()?.parse().ok()?)?;
                let step = step_named(f.next()?)?;
                let done = f.next()?.parse().ok()?;
                let total = f.next()?.parse().ok()?;
                f.next().is_none().then_some(Message::Progress(Progress { volume, step, done, total }))
            }
            ("done", None) => Some(Message::End(Outcome::Done)),
            ("cancelled", None) => Some(Message::End(Outcome::Cancelled)),
            ("failed", Some(t)) => Some(Message::End(Outcome::Failed(unescape(t)?))),
            _ => None,
        }
    }
}

/// What the window tells the build's process, one line each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Stop at the next chance, the build before it left as it was.
    Cancel,
}

impl Order {
    pub fn line(self) -> &'static str {
        match self {
            Order::Cancel => "cancel",
        }
    }

    pub fn parse(line: &str) -> Option<Order> {
        match line.strip_suffix('\r').unwrap_or(line) {
            "cancel" => Some(Order::Cancel),
            _ => None,
        }
    }
}

fn step_name(s: Step) -> &'static str {
    match s {
        Step::Files => "files",
        Step::PortData => "port-data",
        Step::Verify => "verify",
    }
}

fn step_named(name: &str) -> Option<Step> {
    match name {
        "files" => Some(Step::Files),
        "port-data" => Some(Step::PortData),
        "verify" => Some(Step::Verify),
        _ => None,
    }
}

/// A text on one line: `\` as `\\`, line ends as `\n` and `\r`.
fn escape(t: &str) -> String {
    t.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r")
}

fn unescape(t: &str) -> Option<String> {
    let mut out = String::with_capacity(t.len());
    let mut chars = t.chars();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next()? {
                '\\' => '\\',
                'n' => '\n',
                'r' => '\r',
                _ => return None,
            },
            c => c,
        });
    }
    Some(out)
}

/// The build's [`Report`] in its process: each message a line on `out`,
/// progress no oftener than [`PROGRESS_EVERY`] but for a new step or a
/// step's end, the cancel flag read.
struct Wire<W: Write> {
    out: W,
    cancel: Arc<AtomicBool>,
    sent: Option<(Volume, Step, Instant)>,
}

impl<W: Write> Wire<W> {
    fn send(&mut self, m: &Message) {
        let sent = writeln!(self.out, "{}", m.line()).and_then(|()| self.out.flush());
        // Nobody reads it any more: the window is gone, so stop.
        if sent.is_err() {
            self.cancel.store(true, Ordering::Relaxed);
        }
    }
}

impl<W: Write> Report for Wire<W> {
    fn say(&mut self, line: &str) {
        self.send(&Message::Say(line.to_string()));
    }

    fn progress(&mut self, p: Progress) {
        let now = Instant::now();
        let due = match self.sent {
            Some((v, s, at)) => v != p.volume || s != p.step || p.done >= p.total || now - at >= PROGRESS_EVERY,
            None => true,
        };
        if due {
            self.sent = Some((p.volume, p.step, now));
            self.send(&Message::Progress(p));
        }
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

/// `build` run with its account and progress written to `out` and
/// `orders` read on a thread of its own: a cancel, or their end, stops
/// it. The outcome is the last line written, and returned.
pub fn serve<R, W>(orders: R, out: W, build: impl FnOnce(&mut dyn Report) -> Result<(), Stop>) -> Outcome
where
    R: Read + Send + 'static,
    W: Write,
{
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    // Not joined: it waits on the window and ends with the process.
    let listening = std::thread::Builder::new().name("orders".into()).spawn(move || listen(orders, &flag));
    if let Err(e) = listening {
        eprintln!("builder: no thread to hear a cancel on ({e})");
    }
    let mut wire = Wire { out, cancel, sent: None };
    // A panic in the generator is a failed build, said as one.
    let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build(&mut wire)));
    let outcome = match ran {
        Ok(Ok(())) => Outcome::Done,
        Ok(Err(Stop::Cancelled)) => Outcome::Cancelled,
        Ok(Err(Stop::Failed(e))) => Outcome::Failed(e),
        Err(panic) => Outcome::Failed(panic_text(panic.as_ref())),
    };
    wire.send(&Message::End(outcome.clone()));
    outcome
}

/// The window's orders until it closes its end, which is a cancel too: a
/// window that closed or crashed leaves no build running on its own.
fn listen(orders: impl Read, cancel: &AtomicBool) {
    for line in BufReader::new(orders).lines() {
        let Ok(line) = line else { break };
        match Order::parse(&line) {
            Some(Order::Cancel) => cancel.store(true, Ordering::Relaxed),
            None => eprintln!("builder: not an order: {line:?}"),
        }
    }
    cancel.store(true, Ordering::Relaxed);
}

fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "the builder stopped unexpectedly".into())
}

/// Build mode: `inputs` built into `out`, verified, told on stdout.
pub fn run(out: PathBuf, inputs: Vec<PathBuf>) -> ExitCode {
    let options = Options { inputs, out, verify: true, export: None };
    match serve(std::io::stdin(), std::io::stdout().lock(), |r| build::run(&options, r)) {
        Outcome::Done => ExitCode::SUCCESS,
        Outcome::Cancelled | Outcome::Failed(_) => ExitCode::FAILURE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(out: &[u8]) -> Vec<Message> {
        let text = std::str::from_utf8(out).unwrap();
        text.lines().map(|l| Message::parse(l).unwrap_or_else(|| panic!("unreadable {l:?}"))).collect()
    }

    /// A build that tells a little and then waits to be cancelled.
    fn until_cancelled(r: &mut dyn Report) -> Result<(), Stop> {
        r.say("working");
        let stop = Instant::now() + Duration::from_secs(30);
        while Instant::now() < stop {
            if r.cancelled() {
                return Err(Stop::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Err(Stop::Failed("never cancelled".into()))
    }

    #[test]
    fn every_message_round_trips() {
        let p = |volume, step, done, total| Message::Progress(Progress { volume, step, done, total });
        let all = [
            Message::Say("Infection (SLUS_202.67), 2190 files from the image".into()),
            Message::Say(String::new()),
            Message::Say("two\nlines, a \\ and\r\ta tab, ünïcode".into()),
            p(Volume::Inf, Step::Files, 0, 2_598_567_936),
            p(Volume::Mut, Step::PortData, 1, 1),
            p(Volume::Qua, Step::Verify, u64::MAX, u64::MAX),
            p(Volume::Out, Step::Files, 7, 9),
            Message::End(Outcome::Done),
            Message::End(Outcome::Cancelled),
            Message::End(Outcome::Failed("C:\\discs\\a.iso: read 3 bytes of 9\nand more".into())),
            Message::End(Outcome::Failed(String::new())),
        ];
        for m in all {
            let line = m.line();
            assert!(!line.contains('\n') && !line.contains('\r'), "{line:?}");
            assert_eq!(Message::parse(&line), Some(m), "{line:?}");
        }
        assert_eq!(Message::parse("progress 3 verify 5 10\r"), Some(p(Volume::Out, Step::Verify, 5, 10)));
        assert_eq!(Order::parse(Order::Cancel.line()), Some(Order::Cancel));
    }

    #[test]
    fn an_unreadable_line_is_none() {
        for line in [
            "",
            "running 1 test",
            "say",
            "done now",
            "cancelled ",
            "failed",
            "say a \\q escape",
            "say a lone \\",
            "progress 5 files 1 2",
            "progress 0 files 1 2",
            "progress 1 chunks 1 2",
            "progress 1 files x 2",
            "progress 1 files -1 2",
            "progress 1 files 1",
            "progress 1 files 1 2 3",
            "SAY hello",
        ] {
            assert_eq!(Message::parse(line), None, "{line:?}");
        }
        assert_eq!(Order::parse("stop"), None);
    }

    /// The account and progress go out as lines, progress thinned but a
    /// step's start and end always told, and the outcome last.
    #[test]
    fn the_child_tells_its_build() {
        let mut out = Vec::new();
        let outcome = serve(std::io::empty(), &mut out, |r| {
            r.say("a line");
            for done in 0..=1000 {
                r.progress(Progress { volume: Volume::Inf, step: Step::Files, done, total: 1000 });
            }
            r.progress(Progress { volume: Volume::Inf, step: Step::PortData, done: 0, total: 1 });
            Ok(())
        });
        assert_eq!(outcome, Outcome::Done);
        let got = lines(&out);
        assert_eq!(got.first(), Some(&Message::Say("a line".into())));
        assert_eq!(got.last(), Some(&Message::End(Outcome::Done)));
        let progress: Vec<Progress> =
            got.iter().filter_map(|m| if let Message::Progress(p) = m { Some(*p) } else { None }).collect();
        assert!(progress.len() < 100, "{} progress lines", progress.len());
        assert_eq!(progress[0].done, 0);
        assert_eq!(progress[progress.len() - 2].done, 1000);
        assert_eq!(progress[progress.len() - 1].step, Step::PortData);
    }

    /// The window's end of stdin closing (it closed, or crashed) cancels.
    #[test]
    fn the_end_of_stdin_cancels() {
        let mut out = Vec::new();
        assert_eq!(serve(std::io::empty(), &mut out, until_cancelled), Outcome::Cancelled);
        assert_eq!(lines(&out).last(), Some(&Message::End(Outcome::Cancelled)));
    }

    /// A cancel line stops the build while stdin stays open; another line
    /// is said on stderr and changes nothing.
    #[test]
    fn a_cancel_line_cancels() {
        let (reader, mut writer) = std::io::pipe().unwrap();
        let mut out = Vec::new();
        let outcome = serve(reader, &mut out, |r| {
            writeln!(writer, "hurry").unwrap();
            std::thread::sleep(Duration::from_millis(50));
            assert!(!r.cancelled(), "a line that is no order");
            writeln!(writer, "{}", Order::Cancel.line()).unwrap();
            until_cancelled(r)
        });
        assert_eq!(outcome, Outcome::Cancelled);
        assert_eq!(lines(&out), [Message::Say("working".into()), Message::End(Outcome::Cancelled)]);
    }

    #[test]
    fn a_panic_is_a_failed_build() {
        let mut out = Vec::new();
        let outcome = serve(std::io::empty(), &mut out, |_| panic!("the generator fell over"));
        assert_eq!(outcome, Outcome::Failed("the generator fell over".into()));
        assert_eq!(lines(&out), [Message::End(outcome)]);
    }
}
