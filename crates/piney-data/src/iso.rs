//! ISO 9660 images, read directly. PS2 DVDs are plain ISO 9660 (no Joliet,
//! no Rock Ridge) with 2048-byte sectors (`docs/disc/layout.md`).

// A disc or file reader: its data may be any length and any bytes.
#![deny(clippy::cast_possible_truncation, clippy::unwrap_used, clippy::expect_used)]

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::le::Le;
use crate::{Error, Result, format_err};

pub const SECTOR: u64 = 2048;
/// [`SECTOR`] as a length.
const SECTOR_LEN: usize = 2048;

#[derive(Clone, Debug)]
pub struct Entry {
    /// The path with `/` separators and the `;1` version stripped.
    pub path: String,
    pub lba: u32,
    pub size: u32,
    pub dir: bool,
}

/// Where a disc's files come from.
enum Source {
    /// A disc image.
    Image(File),
    /// A disc of a build ([`crate::pack`]): its `.disc` file and the build's
    /// `chunks.pak`.
    Pack(crate::pack::PackDisc),
}

/// `len` bytes of `entry` from `ofs` on, out of a disc image. The image's
/// end is looked at first: an entry can say 4 GB, which is not to be made
/// room for when the image is cut short.
fn read_image(f: &mut File, entry: &Entry, ofs: u64, len: usize) -> Result<Vec<u8>> {
    let at = u64::from(entry.lba) * SECTOR + ofs;
    let end = f.seek(SeekFrom::End(0))?;
    if at + len as u64 > end {
        let name = if entry.path.is_empty() { "the root directory" } else { &entry.path };
        return format_err(format!("{name} runs past the image's end (0x{:x} of 0x{end:x})", at + len as u64));
    }
    let mut out = vec![0u8; len];
    f.seek(SeekFrom::Start(at))?;
    f.read_exact(&mut out)?;
    Ok(out)
}

pub struct Iso {
    source: Source,
    /// A disc image's port data ([`crate::home::image_data`]), served
    /// as its `PINEY/` files.
    data: Option<PathBuf>,
    root: Entry,
    /// Which volume the disc is, once asked ([`Iso::volume`]).
    volume: Option<crate::volume::Volume>,
    /// Whether a read of the boot executable fails ([`Iso::without_executable`]).
    deny_executable: bool,
}

impl Iso {
    /// A disc image, or one disc of a build (its `.disc` file): the port
    /// reads both the same way.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if crate::pack::is_disc(path) {
            let pack = crate::pack::PackDisc::open(path)?;
            let volume = Some(pack.manifest.volume);
            let root = Entry { path: String::new(), lba: 0, size: 0, dir: true };
            return Ok(Iso { source: Source::Pack(pack), data: None, root, volume, deny_executable: false });
        }
        let mut file = File::open(path)?;
        let mut pvd = vec![0u8; SECTOR_LEN];
        file.seek(SeekFrom::Start(16 * SECTOR))?;
        file.read_exact(&mut pvd)?;
        if pvd[0] != 1 || &pvd[1..6] != b"CD001" {
            return format_err("no primary volume descriptor at sector 16");
        }
        let root = record(&pvd[156..190], "")?.ok_or_else(|| Error::Format("empty root record".into()))?;
        Ok(Iso {
            source: Source::Image(file),
            data: crate::home::image_data(path),
            root,
            volume: None,
            deny_executable: false,
        })
    }

    /// The disc with every read of its boot executable (`SLUS_*`) failing:
    /// the game opens its discs so, so a reader that still wants the
    /// executable fails loudly (`plans/volumes.md`). The tools and the
    /// checks, which compare with the executable, open them as they are.
    pub fn without_executable(mut self) -> Iso {
        self.deny_executable = true;
        self
    }

    /// Whether the disc is one of a build rather than an image.
    pub fn is_pack(&self) -> bool {
        matches!(self.source, Source::Pack(_))
    }

    /// A build's disc's manifest: its files and their hashes.
    pub fn manifest(&self) -> Option<&crate::pack::Manifest> {
        match &self.source {
            Source::Pack(p) => Some(&p.manifest),
            Source::Image(_) => None,
        }
    }

    /// The image's volume identifier (`HACK_VOL1` and the like).
    pub fn label(&mut self) -> Result<String> {
        match &mut self.source {
            Source::Pack(p) => Ok(p.manifest.label.clone()),
            Source::Image(f) => {
                let mut pvd = vec![0u8; SECTOR_LEN];
                f.seek(SeekFrom::Start(16 * SECTOR))?;
                f.read_exact(&mut pvd)?;
                Ok(String::from_utf8_lossy(&pvd[40..72]).trim_end().to_string())
            }
        }
    }

    /// Which of the four discs this is, from its `DATA/GCMN.PRG`
    /// ([`crate::volume`]); read once.
    pub fn volume(&mut self) -> Result<crate::volume::Volume> {
        if let Some(v) = self.volume {
            return Ok(v);
        }
        let gcmn = self.read_path(crate::volume::GCMN_PATH)?;
        let v = crate::volume::Volume::detect(&gcmn).map_err(|e| Error::Format(e.to_string()))?;
        self.volume = Some(v);
        Ok(v)
    }

    pub fn read(&mut self, entry: &Entry) -> Result<Vec<u8>> {
        self.read_at(entry, 0, entry.size as usize)
    }

    /// `len` bytes of a file from `ofs` on, fewer where the file ends.
    pub fn read_at(&mut self, entry: &Entry, ofs: u64, len: usize) -> Result<Vec<u8>> {
        let left = u64::from(entry.size).saturating_sub(ofs);
        let len = len.min(usize::try_from(left).unwrap_or(usize::MAX));
        match &mut self.source {
            Source::Pack(p) => p.read_at(&entry.path, ofs, len),
            Source::Image(f) => read_image(f, entry, ofs, len),
        }
    }

    fn children(&mut self, dir: &Entry) -> Result<Vec<Entry>> {
        if let Source::Pack(p) = &self.source {
            return Ok(p
                .manifest
                .entries
                .iter()
                .filter(|e| e.entry.path.rsplit_once('/').map_or("", |(parent, _)| parent) == dir.path)
                .map(|e| e.entry.clone())
                .collect());
        }
        // A directory's records: read as the image stores it.
        let data = match &mut self.source {
            Source::Image(f) => read_image(f, dir, 0, dir.size as usize)?,
            Source::Pack(_) => Vec::new(),
        };
        let mut out = Vec::new();
        let mut p = 0usize;
        while p < data.len() {
            let len = data[p] as usize;
            if len == 0 {
                // Records never cross a sector; the rest of this one is padding.
                p = (p / SECTOR_LEN + 1) * SECTOR_LEN;
                continue;
            }
            let rec = data.try_slice(p, len)?;
            // The root's `.` record comes back as the root itself: not a
            // child (a walk would enter it again and again).
            if let Some(e) = record(rec, &dir.path)?.filter(|e| !e.path.is_empty()) {
                out.push(e);
            }
            p += len;
        }
        Ok(out)
    }

    /// Every file and directory, depth first.
    pub fn list(&mut self) -> Result<Vec<Entry>> {
        let mut out = Vec::new();
        let mut stack = vec![self.root.clone()];
        while let Some(dir) = stack.pop() {
            for e in self.children(&dir)? {
                if e.dir {
                    stack.push(e.clone());
                }
                out.push(e);
            }
        }
        Ok(out)
    }

    /// A path such as `DATA/DATA.BIN`, compared without case.
    pub fn find(&mut self, path: &str) -> Result<Entry> {
        if let Source::Pack(p) = &self.source {
            if path.split(['/', '\\']).all(|s| s.is_empty()) {
                return Ok(self.root.clone());
            }
            return p.manifest.find(path).map(|e| e.entry.clone()).ok_or_else(|| Error::NotFound(path.to_string()));
        }
        let mut cur = self.root.clone();
        for part in path.split(['/', '\\']).filter(|s| !s.is_empty()) {
            let next = self
                .children(&cur)?
                .into_iter()
                .find(|e| e.path.rsplit('/').next().unwrap_or("").eq_ignore_ascii_case(part));
            cur = next.ok_or_else(|| Error::NotFound(path.to_string()))?;
        }
        Ok(cur)
    }

    pub fn read_path(&mut self, path: &str) -> Result<Vec<u8>> {
        if self.deny_executable && path.to_ascii_uppercase().starts_with("SLUS_") {
            return Err(Error::NotFound(format!("{path}: the port does not read the boot executable")));
        }
        // A disc image's port files come from its data folder.
        if let (Source::Image(_), Some(rest)) = (&self.source, port_path(path)) {
            let Some(dir) = &self.data else { return Err(Error::NotFound(path.to_string())) };
            return std::fs::read(dir.join(rest)).map_err(|_| Error::NotFound(path.to_string()));
        }
        let e = self.find(path)?;
        self.read(&e)
    }

    /// Where a disc image's port files are kept (None for a build's disc,
    /// whose `PINEY/` is its own).
    pub fn data_dir(&self) -> Option<&Path> {
        match self.source {
            Source::Image(_) => self.data.as_deref(),
            Source::Pack(_) => None,
        }
    }
}

/// The part of a path under `PINEY/`, if it is one of the port's files.
fn port_path(path: &str) -> Option<&str> {
    let (dir, rest) = path.split_once(['/', '\\'])?;
    dir.eq_ignore_ascii_case(crate::pack::PORT_DIR).then_some(rest)
}

/// A directory record; None for the `.` and `..` entries.
fn record(rec: &[u8], parent: &str) -> Result<Option<Entry>> {
    let lba = rec.try_le::<u32>(2)?;
    let size = rec.try_le::<u32>(10)?;
    let flags = rec.try_le::<u8>(25)?;
    let nlen = rec.try_le::<u8>(32)? as usize;
    let raw = rec.try_slice(33, nlen)?;
    if nlen == 1 && (raw[0] == 0 || raw[0] == 1) {
        return Ok(if parent.is_empty() && raw[0] == 0 {
            // The root's own record.
            Some(Entry { path: String::new(), lba, size, dir: true })
        } else {
            None
        });
    }
    let mut name: String = raw.iter().map(|&b| b as char).collect();
    if let Some(i) = name.find(';') {
        name.truncate(i);
    }
    let path = if parent.is_empty() { name } else { format!("{parent}/{name}") };
    Ok(Some(Entry { path, lba, size, dir: flags & 2 != 0 }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `list` walks the disc once: the root's own record is not taken for
    /// a directory to enter (it was, and the walk never ended).
    #[test]
    fn list_walks_infection_once() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/infection/infection.iso");
        let Ok(mut iso) = Iso::open(&path) else {
            eprintln!("infection.iso not present; skipped");
            return;
        };
        let all = iso.list().unwrap();
        assert!(all.len() < 1000, "{} entries", all.len());
        assert!(all.iter().all(|e| !e.path.is_empty()));
        assert!(all.iter().any(|e| e.path == "DATA/DATA.BIN" && !e.dir));
        let mut paths: Vec<&str> = all.iter().map(|e| e.path.as_str()).collect();
        paths.sort();
        paths.dedup();
        assert_eq!(paths.len(), all.len());
    }

    /// An entry past the image's end is an error, and asks for no room.
    #[test]
    fn an_entry_past_the_end_is_an_error() {
        let path = std::env::temp_dir().join(format!("piney-iso-{}.iso", std::process::id()));
        let mut image = vec![0u8; 20 * SECTOR_LEN];
        image[16 * SECTOR_LEN] = 1;
        image[16 * SECTOR_LEN + 1..][..5].copy_from_slice(b"CD001");
        let root = &mut image[16 * SECTOR_LEN + 156..][..34];
        (root[0], root[25], root[32]) = (34, 2, 1);
        root[2..6].copy_from_slice(&18u32.to_le_bytes());
        root[10..14].copy_from_slice(&u32::MAX.to_le_bytes());
        std::fs::write(&path, &image).unwrap();
        let mut iso = Iso::open(&path).unwrap();
        let e = iso.list().unwrap_err().to_string();
        let whole = iso.read(&Entry { path: "A".into(), lba: 19, size: 2048, dir: false }).map(|b| b.len());
        let past = iso.read(&Entry { path: "A".into(), lba: 19, size: 2049, dir: false }).is_err();
        std::fs::remove_file(&path).unwrap();
        assert!(e.contains("the root directory runs past the image's end"), "{e}");
        assert_eq!((whole.unwrap(), past), (2048, true));
    }
}
