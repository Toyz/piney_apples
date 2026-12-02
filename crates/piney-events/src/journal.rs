//! The journal: what happened in play as JSON lines in `recent.jsonl` in
//! the port's folder ([`piney_data::home::Places::recent`]), newest last.
//! The game's [`Journal`] appends a frame's events in one write; past
//! [`KEEP`] lines (and a quarter more) it writes the newest [`KEEP`] anew,
//! the oldest dropped. Only the game writes it; the launcher reads it
//! with a [`Tail`], which takes what was added since its last look.

use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::{Event, Frame, Observer, View, Volume};

/// The entries kept.
pub const KEEP: usize = 2000;

/// A journal line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub volume: Volume,
    pub at: Frame,
    /// When, in seconds since 1970 (the clock's, not the game's).
    pub time: u64,
    pub event: Event,
}

/// The game's writer: an [`Observer`] of one volume's session.
pub struct Journal {
    path: PathBuf,
    volume: Volume,
    keep: usize,
    /// The lines in the file.
    lines: usize,
    /// The frame's lines, written at its flush.
    held: String,
    /// The last write failed (said once).
    failed: bool,
}

impl Journal {
    /// The journal at `path` for a session of `volume`, its lines counted.
    pub fn open(path: PathBuf, volume: Volume) -> Journal {
        Journal::keeping(path, volume, KEEP)
    }

    fn keeping(path: PathBuf, volume: Volume, keep: usize) -> Journal {
        let lines = fs::read(&path).map_or(0, |b| b.iter().filter(|&&c| c == b'\n').count());
        Journal { path, volume, keep, lines, held: String::new(), failed: false }
    }

    /// The newest `keep` lines written anew, through a file beside it.
    fn trim(&mut self) -> io::Result<()> {
        let text = fs::read_to_string(&self.path)?;
        let all: Vec<&str> = text.lines().collect();
        let kept = &all[all.len().saturating_sub(self.keep)..];
        let tmp = self.path.with_extension("jsonl.new");
        let mut body = kept.join("\n");
        body.push('\n');
        fs::write(&tmp, body)?;
        fs::rename(&tmp, &self.path)?;
        self.lines = kept.len();
        Ok(())
    }

    fn write_held(&mut self) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut f = OpenOptions::new().create(true).append(true).open(&self.path)?;
        f.write_all(self.held.as_bytes())?;
        f.flush()?;
        self.lines += self.held.matches('\n').count();
        self.held.clear();
        if self.lines > self.keep + self.keep / 4 {
            self.trim()?;
        }
        Ok(())
    }
}

impl Observer for Journal {
    fn event(&mut self, at: Frame, event: &Event, _: &View<'_>) {
        let time = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let e = Entry { volume: self.volume, at, time, event: event.clone() };
        if let Ok(line) = serde_json::to_string(&e) {
            self.held.push_str(&line);
            self.held.push('\n');
        }
    }

    fn flush(&mut self, _: Frame) {
        if self.held.is_empty() {
            return;
        }
        if let Err(e) = self.write_held() {
            self.held.clear();
            if !std::mem::replace(&mut self.failed, true) {
                tracing::warn!("{}: {e}", self.path.display());
            }
        }
    }
}

/// The launcher's reader: the newest [`KEEP`] entries, and what each
/// [`Tail::poll`] finds added since.
pub struct Tail {
    path: PathBuf,
    /// How far into the file was read, and the start of a line not yet
    /// ended (the game's write half done).
    read: u64,
    partial: Vec<u8>,
    /// The file's first line as last read: another means it was written
    /// anew (trimmed), whatever its length.
    first: Vec<u8>,
    entries: VecDeque<Entry>,
}

impl Tail {
    pub fn new(path: PathBuf) -> Tail {
        Tail { path, read: 0, partial: Vec::new(), first: Vec::new(), entries: VecDeque::new() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Oldest first.
    pub fn entries(&self) -> &VecDeque<Entry> {
        &self.entries
    }

    /// What was added since the last look taken; true when anything
    /// changed. A file shorter than what was read, or with another first
    /// line, was written anew (trimmed) or removed: it is read again from
    /// its start.
    pub fn poll(&mut self) -> bool {
        let len = fs::metadata(&self.path).map_or(0, |m| m.len());
        if len == self.read {
            return false;
        }
        let Ok(mut f) = File::open(&self.path) else { return self.restart() };
        let first = first_line(&mut f);
        if len < self.read || first != self.first {
            let dropped = self.restart();
            self.first = first;
            return self.read_on(&mut f, len) || dropped;
        }
        self.read_on(&mut f, len)
    }

    /// Back to nothing read; true when entries were dropped.
    fn restart(&mut self) -> bool {
        self.partial.clear();
        self.first.clear();
        self.read = 0;
        let had = !self.entries.is_empty();
        self.entries.clear();
        had
    }

    /// The lines from what was read to `len`; true when any was taken.
    fn read_on(&mut self, f: &mut File, len: u64) -> bool {
        let mut more = Vec::new();
        let read = f.seek(SeekFrom::Start(self.read)).and_then(|_| f.take(len - self.read).read_to_end(&mut more));
        let Ok(n) = read else { return false };
        self.read += n as u64;
        self.partial.extend_from_slice(&more);
        let Some(end) = self.partial.iter().rposition(|&c| c == b'\n') else { return false };
        let done: Vec<u8> = self.partial.drain(..=end).collect();
        // A line of a later build's event this one does not know is
        // skipped, as a broken one is.
        let new = done.split(|&c| c == b'\n').filter_map(|l| serde_json::from_slice::<Entry>(l).ok());
        let before = self.entries.len();
        self.entries.extend(new);
        let changed = self.entries.len() != before;
        while self.entries.len() > KEEP {
            self.entries.pop_front();
        }
        changed
    }
}

/// The file's first line, if it ends within its first 512 bytes.
fn first_line(f: &mut File) -> Vec<u8> {
    let mut b = vec![0; 512];
    let n = f.seek(SeekFrom::Start(0)).and_then(|_| f.read(&mut b)).unwrap_or(0);
    b.truncate(n);
    b.iter().position(|&c| c == b'\n').map_or(Vec::new(), |e| b[..e].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Foe, Item, Source};

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("piney-events-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        let _ = fs::remove_file(&p);
        p
    }

    fn frame(j: &mut Journal, at: u64, events: &[Event]) {
        let view = View::new(Volume::Qua, None);
        for e in events {
            j.event(Frame(at), e, &view);
        }
        j.flush(Frame(at));
    }

    /// The game's lines are read back by the launcher's tail as they come,
    /// a half-written line waiting for its end; past the cap the oldest
    /// go, and the tail reads the trimmed file again.
    #[test]
    fn written_then_tailed_then_trimmed() {
        let path = scratch("recent.jsonl");
        let mut j = Journal::keeping(path.clone(), Volume::Qua, 8);
        let mut tail = Tail::new(path.clone());
        assert!(!tail.poll());
        let got = Event::GotItem { item: Item { category: 10, id: 1 }, n: 2, from: Source::Shop };
        frame(&mut j, 5, &[Event::Fought { foe: Foe::Enemy(3) }, got.clone()]);
        assert!(tail.poll());
        let e: Vec<_> = tail.entries().iter().map(|e| (e.at, e.event.clone())).collect();
        assert_eq!(e, vec![(Frame(5), Event::Fought { foe: Foe::Enemy(3) }), (Frame(5), got)]);
        assert!(tail.entries().iter().all(|e| e.volume == Volume::Qua));
        // Half a line: not taken until its end comes.
        let mut f = OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all(b"{\"volume\":\"Qua\",\"at\":6,").unwrap();
        assert!(!tail.poll());
        f.write_all(b"\"time\":0,\"event\":{\"kind\":\"Saved\",\"slot\":2}}\n").unwrap();
        assert!(tail.poll());
        assert_eq!(tail.entries().back().unwrap().event, Event::Saved { slot: 2 });
        j.lines += 1;
        for k in 0..20 {
            frame(&mut j, 10 + k, &[Event::Defeated { foe: Foe::Enemy(k as u16) }]);
            tail.poll();
        }
        let lines = fs::read_to_string(&path).unwrap().lines().count();
        assert!((8..=10).contains(&lines), "{lines}");
        assert_eq!(tail.entries().len(), lines);
        assert_eq!(tail.entries().back().unwrap().event, Event::Defeated { foe: Foe::Enemy(19) });
    }

    /// A journal opened again counts the lines already there.
    #[test]
    fn reopened_counts_its_lines() {
        let path = scratch("reopened.jsonl");
        let mut j = Journal::keeping(path.clone(), Volume::Inf, 100);
        frame(&mut j, 1, &[Event::Saved { slot: 0 }, Event::Saved { slot: 1 }]);
        assert_eq!(Journal::keeping(path, Volume::Inf, 100).lines, 2);
    }
}
