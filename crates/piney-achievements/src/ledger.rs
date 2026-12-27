//! The player's list of what is earned, `achievements.json` in the port's
//! folder ([`piney_data::home::Places::achievements`]). The game writes it,
//! through a file beside it; the launcher reads it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

use piney_events::Volume;
use serde::{Deserialize, Serialize};

/// The file's layout.
const FORMAT: u32 = 1;

/// When and where an achievement was earned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub volume: Volume,
    /// In seconds since 1970, by the clock.
    pub time: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct File {
    format: u32,
    /// By [`crate::Set::key`].
    #[serde(default)]
    earned: BTreeMap<String, Entry>,
    /// What an achievement counts that is not earned yet, in the order it
    /// names the patterns.
    #[serde(default)]
    counts: BTreeMap<String, Vec<u32>>,
}

impl File {
    fn take_in(&mut self, other: File) {
        self.earned.extend(other.earned);
        for (key, theirs) in other.counts {
            let ours = self.counts.entry(key).or_default();
            ours.resize(ours.len().max(theirs.len()), 0);
            ours.iter_mut().zip(theirs).for_each(|(o, t)| *o = t.max(*o));
        }
        self.counts.retain(|key, _| !self.earned.contains_key(key));
    }
}

#[derive(Clone, Debug)]
pub struct Ledger {
    path: PathBuf,
    file: File,
    changed: bool,
    /// A file that could not be read is there: nothing is written over it.
    kept_off: bool,
}

impl Ledger {
    /// The list at `path`, empty when there is none yet.
    pub fn open(path: PathBuf) -> Ledger {
        let mut ledger = Ledger { path, file: File::default(), changed: false, kept_off: false };
        match read(&ledger.path) {
            Ok(file) => ledger.file = file.unwrap_or_default(),
            Err(e) => {
                tracing::warn!("{}: {e}; what is earned now is not written down", ledger.path.display());
                ledger.kept_off = true;
            }
        }
        ledger
    }

    /// A list is there that could not be read: it is left alone.
    pub fn is_kept_off(&self) -> bool {
        self.kept_off
    }

    pub fn earned(&self, key: &str) -> Option<Entry> {
        self.file.earned.get(key).copied()
    }

    pub fn count(&self, key: &str, i: usize) -> u32 {
        self.file.counts.get(key).and_then(|c| c.get(i)).copied().unwrap_or(0)
    }

    pub(crate) fn add_one(&mut self, key: &str, i: usize) {
        let counts = self.file.counts.entry(key.to_string()).or_default();
        if counts.len() <= i {
            counts.resize(i + 1, 0);
        }
        counts[i] = counts[i].saturating_add(1);
        self.changed = true;
    }

    pub(crate) fn earn(&mut self, key: &str, entry: Entry) {
        self.file.counts.remove(key);
        self.file.earned.insert(key.to_string(), entry);
        self.changed = true;
    }

    /// The list written, if anything in it is new, with what another window
    /// of the game has put there since.
    pub(crate) fn write(&mut self) -> io::Result<()> {
        if !std::mem::take(&mut self.changed) || self.kept_off {
            return Ok(());
        }
        if let Some(there) = read(&self.path).map_err(io::Error::other)? {
            self.file.take_in(there);
        }
        self.file.format = FORMAT;
        let text = serde_json::to_string_pretty(&self.file).map_err(io::Error::other)?;
        let tmp = self.path.with_extension("json.new");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, &self.path)
    }
}

fn read(path: &Path) -> Result<Option<File>, String> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let file: File = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if file.format > FORMAT {
        return Err("a newer version of the port wrote it".into());
    }
    Ok(Some(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("piney-achievements-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn it_reads_back() {
        let dir = folder("ledger");
        let path = dir.join("achievements.json");
        let mut l = Ledger::open(path.clone());
        l.write().unwrap();
        assert!(!path.exists(), "nothing earned, nothing written");
        l.add_one("world/a", 1);
        l.add_one("world/a", 1);
        l.add_one("world/b", 0);
        l.earn("world/b", Entry { volume: Volume::MutJp, time: 5 });
        l.write().unwrap();

        let l = Ledger::open(path);
        assert_eq!((l.count("world/a", 0), l.count("world/a", 1)), (0, 2));
        assert_eq!(l.earned("world/b"), Some(Entry { volume: Volume::MutJp, time: 5 }));
        assert_eq!((l.count("world/b", 0), l.earned("world/a")), (0, None), "an earned one counts no more");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn two_windows_keep_each_others() {
        let dir = folder("two");
        let path = dir.join("achievements.json");
        let (mut a, mut b) = (Ledger::open(path.clone()), Ledger::open(path.clone()));
        a.add_one("world/a", 0);
        a.earn("world/b", Entry { volume: Volume::Inf, time: 1 });
        a.write().unwrap();
        b.add_one("world/b", 0);
        b.earn("world/c", Entry { volume: Volume::Qua, time: 2 });
        b.write().unwrap();
        let l = Ledger::open(path);
        assert!(l.earned("world/b").is_some() && l.earned("world/c").is_some());
        assert_eq!((l.count("world/a", 0), l.count("world/b", 0)), (1, 0));
        fs::remove_dir_all(dir).unwrap();
    }

    /// A list this version cannot read, damaged or a newer one's, stays as
    /// it is.
    #[test]
    fn it_writes_over_nothing_it_cannot_read() {
        let dir = folder("kept");
        let path = dir.join("achievements.json");
        for text in ["{ \"format\": 1, \"earned\"", "{ \"format\": 9, \"earned\": {} }"] {
            fs::write(&path, text).unwrap();
            let mut l = Ledger::open(path.clone());
            l.earn("world/a", Entry { volume: Volume::Inf, time: 1 });
            l.write().unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
            assert!(l.earned("world/a").is_some(), "but it holds while the game runs");
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
