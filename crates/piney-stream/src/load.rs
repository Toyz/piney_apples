//! Reading a stream's files off the disc as `ReadThread` does: each record's
//! gzip member at the header's offset plus its own (both rounded up to a
//! sector) in the archive the header names, `size` bytes of it, inflated
//! whole. A record's `gzip` is only a flag to the game (`ReadThread` and
//! `GzipDecodeThread`, OUT 0x001a3264 and 0x001a34a0): no length bounds the
//! inflate (`docs/engine/stream.md`).
//!
//! Only the members a stream names are read, not the whole archive: `STR1.BIN`
//! is 354 MB.

use std::io::Read;

use flate2::read::GzDecoder;
use piney_data::archive::{Archive, MemberAt, SECTOR, gzip_name, renamed};
use piney_data::iso::Iso;
use piney_data::volume::Volume;
use piney_data::{Error, Result};

use crate::table::{Def, Entry, Version, count};

/// One file of a stream, as read.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Member {
    pub entry: Entry,
    /// The disc's archive it was read from (`STREAM/STR1.BIN`).
    pub path: String,
    /// Byte offset in the archive.
    pub offset: u64,
    /// The gzip member, `entry.size` bytes.
    pub raw: Vec<u8>,
    /// Its gzip FNAME (`str0001e.tmp`).
    pub fname: String,
}

impl Member {
    /// The stem the renderer's archive knows it by: the FNAME without its
    /// extension, lower case.
    pub fn stem(&self) -> String {
        let n = self.fname.to_ascii_lowercase();
        n.rsplit_once('.').map_or(n.clone(), |(s, _)| s.to_string())
    }

    /// Where it was read from, and the name it goes by.
    pub fn at(&self) -> MemberAt {
        let size = u32::try_from(self.entry.size.max(0)).unwrap_or(0);
        MemberAt { path: self.path.clone(), offset: self.offset, size, name: self.fname.clone() }
    }

    /// What a stream keeps of it once its bytes are in the stream's
    /// [`archive`]: its record and stem.
    pub fn placed(&self) -> Placed {
        Placed { entry: self.entry.clone(), stem: self.stem() }
    }
}

/// A member whose bytes are in its stream's archive ([`Member::placed`]).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Placed {
    pub entry: Entry,
    pub stem: String,
}

/// The gzip FNAME every member of Outbreak's and Quarantine's archives
/// carries, whatever the file.
const GENERIC_FNAME: &str = "tmp.ccs";

/// The file whose name Japan's Vol. 4 misspells in its table (stream 89's
/// second), and the FNAME it has: the game goes by the place alone.
const MISSPELT: (&str, &str) = ("str206xe", "str2062xe.tmp");

/// Read record `e` of `def` from the disc and check that the member there
/// is the one the record names.
pub fn read(iso: &mut Iso, def: &Def, e: &Entry) -> Result<Member> {
    let path = def.archive().ok_or_else(|| {
        Error::NotFound(format!("stream {}: archive {} is not on this disc", def.num, def.header.kind))
    })?;
    read_in(iso, path, def, e)
}

/// [`read`] from the archive at `path` on the disc, whatever the header's
/// `type` names.
pub fn read_in(iso: &mut Iso, path: &str, def: &Def, e: &Entry) -> Result<Member> {
    let arc = iso.find(path)?;
    let offset = def.offset(e);
    let raw = iso.read_at(&arc, offset, e.size.max(0) as usize)?;
    let name = gzip_name(&raw).ok_or_else(|| Error::Format(format!("{path}+0x{offset:x}: no gzip member")))?;
    let want = format!("{}.tmp", e.name);
    // Outbreak's and Quarantine's archives name every member `tmp.ccs`, and
    // Parody Mode's end most names in a `p` its table leaves out; the member
    // then goes by the table's name, as the others' do.
    let parody = def.version == Version::Parody && name.eq_ignore_ascii_case(&format!("{}p.tmp", e.name));
    let misspelt = (e.name.as_str(), name.as_str()) == MISSPELT;
    if parody || misspelt || name.eq_ignore_ascii_case(GENERIC_FNAME) {
        let raw = renamed(&raw, &want)
            .ok_or_else(|| Error::Format(format!("{path}+0x{offset:x}: cannot rename {name} to {want}")))?;
        return Ok(Member { entry: e.clone(), path: path.to_string(), offset, raw, fname: want });
    }
    if !name.eq_ignore_ascii_case(&want) {
        return Err(Error::Format(format!("{path}+0x{offset:x}: {name}, the table says {want}")));
    }
    Ok(Member { entry: e.clone(), path: path.to_string(), offset, raw, fname: name })
}

/// Not the game's: the file `name` of whichever stream reads it, inflated, or
/// its first `most` bytes: a scene's frames are 50 MB and more.
pub fn by_name(iso: &mut Iso, volume: Volume, name: &str, most: Option<usize>) -> Result<Vec<u8>> {
    let versions = [Version::Japanese, Version::English];
    let all = versions.into_iter().flat_map(|v| (0..count(volume)).filter_map(move |n| Def::read(volume, n, v).ok()));
    let mut why = Error::NotFound(format!("no file {name}"));
    for def in all {
        let Some(e) = def.entries.iter().find(|e| e.name == name) else { continue };
        match start_of(iso, &def, e, most) {
            Ok(bytes) => return Ok(bytes),
            Err(e) => why = e,
        }
    }
    Err(why)
}

fn start_of(iso: &mut Iso, def: &Def, e: &Entry, most: Option<usize>) -> Result<Vec<u8>> {
    let bad = |what: &dyn std::fmt::Display| Error::Format(format!("{}: {what}", e.name));
    let archive = iso.find(def.archive().ok_or_else(|| bad(&"its archive is not on this disc"))?)?;
    let size = e.size.max(0) as usize;
    let raw = iso.read_at(&archive, def.offset(e), most.map_or(size, |m| m.min(size)))?;
    let mut bytes = Vec::new();
    match GzDecoder::new(&raw[..]).take(most.map_or(u64::MAX, |m| m as u64)).read_to_end(&mut bytes) {
        // Read in part, it ends where its bytes do.
        Err(e) if most.is_none() || bytes.is_empty() => Err(bad(&e)),
        _ => Ok(bytes),
    }
}

/// Not the game's: the records of an archive no stream table lists
/// (Outbreak's `STREAM/STRT.BIN`), read off the archive itself. A member
/// starts on a sector with a gzip header; its record takes the CCSF file's
/// own name (after `CCSF` at +0x0c), its bytes to the next member (the
/// padding after the gzip trailer is not read), and its inflated length.
/// Every record is a last scene (`type` -1) until [`loose_streams`] groups
/// them.
pub fn scan(raw: &[u8]) -> Result<Vec<Entry>> {
    let starts: Vec<usize> =
        (0..raw.len()).step_by(SECTOR).filter(|&o| raw.get(o..o + 3) == Some(&[0x1f, 0x8b, 0x08][..])).collect();
    let mut out = Vec::new();
    for (k, &o) in starts.iter().enumerate() {
        let end = starts.get(k + 1).copied().unwrap_or(raw.len());
        let mut ccsf = Vec::new();
        GzDecoder::new(&raw[o..end])
            .read_to_end(&mut ccsf)
            .map_err(|e| Error::Format(format!("the member at 0x{o:x}: {e}")))?;
        let name = ccsf.get(12..44).and_then(|n| {
            let n = &n[..n.iter().position(|&b| b == 0).unwrap_or(n.len())];
            (ccsf.get(8..12) == Some(b"CCSF") && !n.is_empty()).then(|| String::from_utf8_lossy(n).into_owned())
        });
        let name = name.ok_or_else(|| Error::Format(format!("the member at 0x{o:x} is no CCSF file")))?;
        out.push(Entry { name, ofs: o as i32, size: (end - o) as i32, kind: -1, flag: 0, gzip: ccsf.len() as u32 });
    }
    Ok(out)
}

/// The streams a table-less archive's records make ([`scan`]), in order: a
/// setup file (a name ending in `e`: `type` 0, `flag` 16, read whole first,
/// as the tables' `strNNNNe` records are) with the scene after it whose
/// name is that stem, or a record alone as its stream's last scene.
pub fn loose_streams(entries: &[Entry]) -> Vec<Vec<Entry>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < entries.len() {
        let e = &entries[i];
        let pairs = e.name.strip_suffix('e').is_some_and(|stem| entries.get(i + 1).is_some_and(|n| n.name == stem));
        if pairs {
            out.push(vec![Entry { kind: 0, flag: crate::table::FLAG_PRELOAD, ..e.clone() }, entries[i + 1].clone()]);
            i += 2;
        } else {
            out.push(vec![e.clone()]);
            i += 1;
        }
    }
    out
}

/// An archive of `members`, each padded to a sector, which
/// `piney_data::archive::Archive` (and so `piney_desktop::assets::SceneFile`
/// and the renderers) reads by stem.
pub fn archive(members: &[&Member]) -> Result<Archive> {
    let at: Vec<(MemberAt, &[u8])> = members.iter().map(|m| (m.at(), m.raw.as_slice())).collect();
    Archive::of_members(&at)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Outbreak's `STREAM/STRT.BIN`, which no stream table lists: six
    /// members, five streams (`str9999e` sets `str9999` up).
    #[test]
    fn outbreak_strt_scans_into_five_streams() {
        let iso = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../work/outbreak/outbreak.iso");
        let Ok(mut disc) = Iso::open(&iso) else { return };
        let raw = disc.read_path("STREAM/STRT.BIN").unwrap();
        let entries = scan(&raw).unwrap();
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["title1_st1t", "title1_st1t2", "title2_st1", "str9999e", "str9999", "trial_v2st"]);
        assert_eq!(entries[4].gzip, 7_703_772);
        let streams = loose_streams(&entries);
        assert_eq!(streams.len(), 5);
        assert_eq!((streams[3][0].kind, streams[3][0].flag, streams[3][1].kind), (0, crate::table::FLAG_PRELOAD, -1));
    }

    #[test]
    fn fname_of_a_member() {
        let mut raw = vec![0x1f, 0x8b, 0x08, 0x08, 0, 0, 0, 0, 0, 0];
        raw.extend_from_slice(b"str6100.tmp\0rest");
        assert_eq!(gzip_name(&raw).as_deref(), Some("str6100.tmp"));
        raw[3] = 0;
        assert_eq!(gzip_name(&raw), None);
    }
}
