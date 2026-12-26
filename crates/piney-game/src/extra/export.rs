//! `--export-textures`: every texture of the discs as a PNG, named as a mod
//! names a picture of its own (docs/port/textures.md), for its author to
//! begin from.

use std::collections::HashSet;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use piney_data::archive::Archive;
use piney_data::ccs::Ccs;
use piney_render::{Shown, pictures_of};

/// How many files are read at a time.
const THREADS: usize = 4;

/// What an export did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Exported {
    pub written: usize,
    /// Files of those names there before, left as they were: they may have
    /// been worked on.
    pub kept: usize,
}

impl std::fmt::Display for Exported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} textures written", self.written)?;
        if self.kept > 0 {
            write!(f, ", {} there already and left alone", self.kept)?;
        }
        Ok(())
    }
}

/// The textures of `discs` into `dir`: the game's files' and the cut scenes'
/// own, each picture once.
pub fn textures(discs: &[PathBuf], dir: &Path) -> Result<Exported, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let (mut seen, mut all) = (HashSet::new(), Exported::default());
    for path in discs {
        let fault = |e: piney_data::Error| format!("{}: {e}", path.display());
        let mut disc = crate::open_disc(path).map_err(|e| format!("{}: {e}", path.display()))?;
        for entry in disc.list().map_err(fault)? {
            let name = entry.path.to_ascii_uppercase();
            if name.ends_with("DATA/DATA.BIN") || name.contains("STREAM/") && name.ends_with(".BIN") {
                let archive = Archive::new(disc.read(&entry).map_err(fault)?).map_err(fault)?;
                one(&archive, dir, &mut seen, &mut all)?;
            }
        }
    }
    Ok(all)
}

/// Those of `archive` alone.
#[cfg(test)]
pub fn archive(archive: &Archive, dir: &Path) -> Result<Exported, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut all = Exported::default();
    one(archive, dir, &mut HashSet::new(), &mut all)?;
    Ok(all)
}

/// What is known of a picture: one of these is written once.
type Seen = HashSet<(String, u32)>;

/// `archive`'s, but for the `seen`.
fn one(archive: &Archive, dir: &Path, seen: &mut Seen, all: &mut Exported) -> Result<(), String> {
    let (next, shared) = (AtomicUsize::new(0), Mutex::new((seen, all)));
    let work = || -> Result<(), String> {
        while let Some(m) = archive.members().get(next.fetch_add(1, Ordering::Relaxed)) {
            // What is no scene file, or does not read, has no textures.
            let read = archive.inflate(m).and_then(Ccs::parse).and_then(|c| pictures_of(&c));
            for p in read.unwrap_or_default() {
                let new = shared.lock().unwrap_or_else(PoisonError::into_inner).0.insert((p.name.clone(), p.crc));
                if new {
                    let wrote = write(dir, &p)?;
                    let all = &mut shared.lock().unwrap_or_else(PoisonError::into_inner).1;
                    *(if wrote { &mut all.written } else { &mut all.kept }) += 1;
                }
            }
        }
        Ok(())
    };
    std::thread::scope(|s| {
        let threads: Vec<_> = (0..THREADS).map(|_| s.spawn(work)).collect();
        threads.into_iter().try_for_each(|t| t.join().unwrap_or_else(|_| Err("a file could not be read".into())))
    })
}

/// `p` into its file, unless there is one.
fn write(dir: &Path, p: &Shown) -> Result<bool, String> {
    let path = dir.join(p.file_name());
    let fault = |e: std::io::Error| format!("{}: {e}", path.display());
    match std::fs::File::create_new(&path) {
        Ok(mut f) => f.write_all(&p.png()).map(|()| true).map_err(fault),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(fault(e)),
    }
}
