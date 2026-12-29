//! A mod in one file: a zip in the mods folder, as it is handed round. It is
//! unpacked beside it as the program starts, into `.unpacked/NAME`, and again
//! once the zip is another; from there on it is a folder like any.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use zip::ZipArchive;

use crate::{Fault, MANIFEST};

/// Where they are unpacked, in the mods folder. All in it is this module's.
const UNPACKED: &str = ".unpacked";

/// The file in an unpacked one that says which zip it is of.
const OF: &str = ".of";

/// The most a zip may hold: files, and bytes in all.
const FILES: usize = 200_000;
const BYTES: u64 = 16 << 30;

/// The packed mods among the `names` in `dir`, each by its name without the
/// ending, and the folder it is in now.
pub(crate) fn unpacked(dir: &Path, names: &[String]) -> Vec<(String, Result<PathBuf, Fault>)> {
    let all: Vec<(&str, PathBuf)> = names
        .iter()
        .filter_map(|n| Some((n.strip_suffix(".zip")?, dir.join(n))))
        .filter(|(_, zip)| zip.is_file())
        .collect();
    let under = dir.join(UNPACKED);
    clear(&under, &all);
    all.into_iter()
        .map(|(name, zip)| {
            let to = under.join(name);
            let done = unpack(&zip, &to).map_err(|e| Fault::Packed(e.to_string()));
            (name.to_string(), done.map(|()| to))
        })
        .collect()
}

/// What is unpacked of zips no longer there, taken away.
fn clear(under: &Path, all: &[(&str, PathBuf)]) {
    let Ok(entries) = fs::read_dir(under) else { return };
    for e in entries.flatten() {
        if !all.iter().any(|(name, _)| e.file_name() == *name)
            && let Err(why) = fs::remove_dir_all(e.path())
        {
            tracing::warn!("{}: {why}", e.path().display());
        }
    }
}

fn unpack(zip: &Path, to: &Path) -> io::Result<()> {
    let about = fs::metadata(zip)?;
    let when = about.modified()?.duration_since(UNIX_EPOCH).unwrap_or_default();
    let of = format!("{} {}", about.len(), when.as_nanos());
    if fs::read_to_string(to.join(OF)).is_ok_and(|had| had == of) {
        return Ok(());
    }
    let mut zip = ZipArchive::new(File::open(zip)?)?;
    let top = top(&zip).ok_or_else(|| io::Error::other(format!("it has no {MANIFEST}")))?;
    // Whole or not at all: the mark comes last.
    if to.exists() {
        fs::remove_dir_all(to)?;
    }
    if zip.len() > FILES {
        return Err(io::Error::other(format!("more than {FILES} files")));
    }
    let mut room = BYTES;
    for i in 0..zip.len() {
        let entry = zip.by_index(i)?;
        // A name that leads out of the folder, and a link, are passed over.
        let Some(name) = entry.enclosed_name().filter(|_| entry.is_file()) else { continue };
        let Ok(name) = name.strip_prefix(&top) else { continue };
        let path = to.join(name);
        fs::create_dir_all(path.parent().unwrap_or(to))?;
        // What is read, not what the zip says of it.
        let read = io::copy(&mut entry.take(room + 1), &mut File::create(&path)?)?;
        room = room.checked_sub(read).ok_or_else(|| io::Error::other("it is too large"))?;
    }
    File::create(to.join(OF))?.write_all(of.as_bytes())
}

/// The folder in the zip that is the mod's: the one its manifest is in, at the
/// top or a folder down as when a folder was packed.
fn top(zip: &ZipArchive<File>) -> Option<PathBuf> {
    let names = zip.file_names().filter_map(|n| Some(PathBuf::from(&*n.ok()?)));
    let manifests = names.filter(|n| n.file_name().is_some_and(|f| f == MANIFEST));
    manifests.min_by_key(|n| n.components().count())?.parent().map(Path::to_path_buf)
}
