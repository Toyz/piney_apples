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
use piney_desktop::assets::read_fonts;
use piney_desktop::draw::kanji::Fonts;
use piney_render::assets::{Image, upload_image};
use piney_render::{Shown, pictures_of};

/// How many files are read at a time.
pub(super) const THREADS: usize = 4;

/// What an export did.
#[derive(Debug, PartialEq, Eq)]
pub struct Exported {
    /// Of what: "textures".
    pub what: &'static str,
    pub written: usize,
    /// Files of those names there before, left as they were: they may have
    /// been worked on.
    pub kept: usize,
}

impl std::fmt::Display for Exported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {} written", self.written, self.what)?;
        if self.kept > 0 {
            write!(f, ", {} there already and left alone", self.kept)?;
        }
        Ok(())
    }
}

/// The textures of `discs` into `dir`: the game's files' and the cut scenes'
/// own, each picture once.
pub fn textures(discs: &[PathBuf], dir: &Path) -> Result<Exported, String> {
    let mut done = into(dir, |put| each(discs, put))?;
    let mut regions = Vec::new();
    for path in discs {
        let fault = |e: piney_data::Error| format!("{}: {e}", path.display());
        let mut disc = crate::open_disc(path).map_err(fault)?;
        let volume = disc.volume().map_err(fault)?;
        // Every disc of a region has the same letters.
        if !regions.contains(&volume.region()) {
            regions.push(volume.region());
            let archive = Archive::new(disc.read_path("DATA/DATA.BIN").map_err(fault)?).map_err(fault)?;
            let new = letters(&read_fonts(volume, &archive).map_err(fault)?, dir)?;
            (done.written, done.kept) = (done.written + new.written, done.kept + new.kept);
        }
    }
    Ok(done)
}

/// The sheets of `fonts` into `dir`. They are no textures of the disc's, so
/// that they are known by their names alone.
pub fn letters(fonts: &Fonts, dir: &Path) -> Result<Exported, String> {
    let mut done = Exported { what: "textures", written: 0, kept: 0 };
    for (name, sheet) in fonts.sheets() {
        let path = dir.join(format!("{name}.png"));
        let Image { width, height, rgba, .. } = upload_image(&sheet);
        let new = put(&path, || Shown { name, width, height, rgba, crc: 0 }.png())?;
        *(if new { &mut done.written } else { &mut done.kept }) += 1;
    }
    Ok(done)
}

/// Those of `archive` alone.
#[cfg(test)]
pub fn archive(archive: &Archive, dir: &Path) -> Result<Exported, String> {
    into(dir, |put| each_of(archive, &Mutex::default(), put))
}

/// What is done with a picture, on several threads at a time.
pub(super) type Do<'a> = &'a (dyn Fn(Shown) -> Result<(), String> + Sync);

/// `all` the pictures, whichever they are, into `dir`.
fn into(dir: &Path, all: impl FnOnce(Do) -> Result<(), String>) -> Result<Exported, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let (written, kept) = (AtomicUsize::new(0), AtomicUsize::new(0));
    all(&|p| {
        (if write(dir, &p)? { &written } else { &kept }).fetch_add(1, Ordering::Relaxed);
        Ok(())
    })?;
    Ok(Exported { what: "textures", written: written.into_inner(), kept: kept.into_inner() })
}

/// The pictures of `discs`, each once.
pub(super) fn each(discs: &[PathBuf], what: Do) -> Result<(), String> {
    let seen = Mutex::default();
    for path in discs {
        let fault = |e: piney_data::Error| format!("{}: {e}", path.display());
        let mut disc = crate::open_disc(path).map_err(|e| format!("{}: {e}", path.display()))?;
        for entry in disc.list().map_err(fault)? {
            let name = entry.path.to_ascii_uppercase();
            if name.ends_with("DATA/DATA.BIN") || name.contains("STREAM/") && name.ends_with(".BIN") {
                let archive = Archive::new(disc.read(&entry).map_err(fault)?).map_err(fault)?;
                each_of(&archive, &seen, what)?;
            }
        }
    }
    Ok(())
}

/// The pictures there have been, by their names and sums.
pub(super) type Seen = HashSet<(String, u32)>;

/// `archive`'s, but for the `seen`.
pub(crate) fn each_of(archive: &Archive, seen: &Mutex<Seen>, what: Do) -> Result<(), String> {
    let next = AtomicUsize::new(0);
    let work = || -> Result<(), String> {
        while let Some(m) = archive.members().get(next.fetch_add(1, Ordering::Relaxed)) {
            // What is no scene file, or does not read, has no textures.
            let read = archive.inflate(m).and_then(Ccs::parse).and_then(|c| pictures_of(&c));
            for p in read.unwrap_or_default() {
                let new = seen.lock().unwrap_or_else(PoisonError::into_inner).insert((p.name.clone(), p.crc));
                if new {
                    what(p)?;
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
    put(&dir.join(p.file_name()), || p.png())
}

/// What `made` gives into the file at `path`, unless there is one.
pub(super) fn put(path: &Path, made: impl FnOnce() -> Vec<u8>) -> Result<bool, String> {
    let fault = |e: std::io::Error| format!("{}: {e}", path.display());
    match std::fs::File::create_new(path) {
        Ok(mut f) => f.write_all(&made()).map(|()| true).map_err(fault),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(fault(e)),
    }
}
