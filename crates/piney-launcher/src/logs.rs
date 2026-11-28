//! The log files in the data folder's `logs/`: one per game run and per
//! build, named by kind and the time it began (`game-20261128-041500.log`,
//! UTC), the oldest of a kind removed beyond [`KEEP`]. A game run's output
//! (everything it prints and logs, a panic too) goes to its file; a build's
//! account goes to its file and stays after a failure.

use std::fs::File;
use std::io::{BufRead, BufReader};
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
}

impl Kind {
    fn prefix(self) -> &'static str {
        match self {
            Kind::Game => "game",
            Kind::Build => "build",
            Kind::Launcher => "launcher",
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

/// The last `n` lines of the file at `path`.
pub fn last_lines(path: &Path, n: usize) -> Vec<String> {
    let Ok(f) = File::open(path) else { return Vec::new() };
    let lines: Vec<String> = BufReader::new(f).lines().map_while(Result::ok).collect();
    lines[lines.len().saturating_sub(n)..].to_vec()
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
}
