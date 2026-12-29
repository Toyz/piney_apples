//! The log files in the data folder's `logs/`: one per game run and per
//! build, named by kind and the time it began (`game-20261128-041500.log`,
//! UTC), the oldest of a kind removed beyond [`KEEP`]. A game run's output
//! (everything it prints and logs, a panic too) goes to its file; a build's
//! account goes to its file and stays after a failure.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Files kept of each kind.
pub const KEEP: usize = 10;

/// What a log is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Game,
    Build,
    Launcher,
    Toolset,
}

impl Kind {
    fn prefix(self) -> &'static str {
        match self {
            Kind::Game => "game",
            Kind::Build => "build",
            Kind::Launcher => "launcher",
            Kind::Toolset => "toolset",
        }
    }
}

/// A new log of `kind` in `dir`, the oldest beyond [`KEEP`] removed.
pub fn fresh(dir: &Path, kind: Kind) -> std::io::Result<(PathBuf, File)> {
    std::fs::create_dir_all(dir)?;
    let stamp = utc_stamp(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()));
    // Two runs in one second: the second gets a suffix.
    let path = (0..)
        .map(|n| match n {
            0 => dir.join(format!("{}-{stamp}.log", kind.prefix())),
            n => dir.join(format!("{}-{stamp}-{n}.log", kind.prefix())),
        })
        .find(|p| !p.exists())
        .unwrap_or_else(|| dir.join(format!("{}-{stamp}.log", kind.prefix())));
    let file = File::create(&path)?;
    prune(dir, kind, KEEP);
    Ok((path, file))
}

/// The logs of `kind` in `dir`, oldest first.
pub fn all(dir: &Path, kind: Kind) -> Vec<PathBuf> {
    let head = format!("{}-", kind.prefix());
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&head) && n.ends_with(".log")))
        .collect();
    found.sort();
    found
}

/// The newest log of `kind`.
pub fn latest(dir: &Path, kind: Kind) -> Option<PathBuf> {
    all(dir, kind).pop()
}

/// Removes the oldest logs of `kind` beyond `keep`.
fn prune(dir: &Path, kind: Kind, keep: usize) {
    let found = all(dir, kind);
    for old in &found[..found.len().saturating_sub(keep)] {
        let _ = std::fs::remove_file(old);
    }
}

/// Bytes read at a time from a log's end by [`last_lines`].
const TAIL_STEP: u64 = 16 * 1024;

/// The last `n` lines of the file at `path`, read from its end: a game's
/// log can be long, and the Help page asks for its tail on every redraw.
pub fn last_lines(path: &Path, n: usize) -> Vec<String> {
    let Ok(mut f) = File::open(path) else { return Vec::new() };
    let Ok(len) = f.seek(SeekFrom::End(0)) else { return Vec::new() };
    // Back from the end a step at a time until the bytes hold `n` whole
    // lines (n + 1 newlines, the last ending the file) or the file's start.
    let mut start = len;
    let mut tail = Vec::new();
    while start > 0 && tail.iter().filter(|&&b| b == b'\n').count() <= n {
        let from = start.saturating_sub(TAIL_STEP);
        let mut step = vec![0; (start - from) as usize];
        if f.seek(SeekFrom::Start(from)).and_then(|_| f.read_exact(&mut step)).is_err() {
            return Vec::new();
        }
        step.extend_from_slice(&tail);
        (tail, start) = (step, from);
    }
    let text = String::from_utf8_lossy(&tail);
    // A line cut where the read began is not one of them.
    let lines: Vec<&str> = text.lines().skip(usize::from(start > 0)).collect();
    lines[lines.len().saturating_sub(n)..].iter().map(|l| l.to_string()).collect()
}

/// `YYYYMMDD-HHMMSS` of a Unix time, in UTC.
fn utc_stamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rest = secs % 86_400;
    let (y, m, d) = civil(days);
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", rest / 3600, rest / 60 % 60, rest % 60)
}

/// The proleptic Gregorian date `days` after 1970-01-01.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_in_utc() {
        assert_eq!(utc_stamp(0), "19700101-000000");
        assert_eq!(utc_stamp(951_782_400), "20000229-000000");
        assert_eq!(utc_stamp(1_795_863_479), "20261128-105759");
    }

    /// Each kind keeps its newest [`KEEP`]; the others are not touched.
    #[test]
    fn keeps_the_newest_of_each_kind() {
        let dir = std::env::current_exe().unwrap().with_file_name("piney-launcher-logs-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..15 {
            std::fs::write(dir.join(format!("game-20260101-0000{i:02}.log")), "x").unwrap();
        }
        std::fs::write(dir.join("build-20260101-000000.log"), "a\nb\nc\n").unwrap();
        let (path, _) = fresh(&dir, Kind::Game).unwrap();
        let games = all(&dir, Kind::Game);
        assert_eq!(games.len(), KEEP);
        assert_eq!(games.last(), Some(&path));
        assert!(!dir.join("game-20260101-000000.log").exists());
        let build = latest(&dir, Kind::Build).unwrap();
        assert_eq!(last_lines(&build, 2), ["b", "c"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A long log's tail read from its end: the same lines as reading it
    /// all, whether or not a read step ends mid-line, with and without a
    /// last newline, and a file shorter than asked for whole.
    #[test]
    fn the_tail_of_a_long_log() {
        let dir = std::env::current_exe().unwrap().with_file_name("piney-launcher-tail-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("game.log");
        let lines: Vec<String> = (0..20_000).map(|i| format!("line {i} {}", "x".repeat(i % 97))).collect();
        for end in ["\n", ""] {
            std::fs::write(&path, lines.join("\n") + end).unwrap();
            for n in [1, 60, 500] {
                assert_eq!(last_lines(&path, n), lines[lines.len() - n..], "{n} lines, end {end:?}");
            }
        }
        std::fs::write(&path, "a\nb\n").unwrap();
        assert_eq!(last_lines(&path, 60), ["a", "b"]);
        std::fs::write(&path, "").unwrap();
        assert!(last_lines(&path, 60).is_empty());
        assert!(last_lines(&dir.join("none.log"), 60).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
