//! Sector-aligned gzip archives: `DATA/DATA.BIN` and `STREAM/*.BIN`.
//!
//! Neither has a directory of its own. Each is gzip members laid end to end,
//! every member starting on a 2048-byte boundary and named by its gzip FNAME
//! field (`xasc00.cmp`). The game finds members through an index compiled
//! into the executable (`docs/formats/data-bin.md`); walking the sectors
//! finds the same 1,023 members in Infection's archive without it, which
//! works the same on every volume.

// A disc or file reader: its data may be any length and any bytes.
#![deny(clippy::cast_possible_truncation, clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Read;
use std::sync::Arc;

use flate2::read::GzDecoder;

use crate::le::Le;
use crate::{Error, Result};

pub const SECTOR: usize = 2048;

#[derive(Clone, Debug)]
pub struct Member {
    pub index: usize,
    pub offset: usize,
    /// Up to the next member, padding included.
    pub length: usize,
    /// The gzip FNAME, e.g. `xasc00.cmp`.
    pub name: String,
    pub mtime: u32,
}

impl Member {
    /// The name without its extension, lower case: `xasc00`.
    pub fn stem(&self) -> String {
        let n = self.name.to_ascii_lowercase();
        match n.rsplit_once('.') {
            Some((stem, _)) => stem.to_string(),
            None => n,
        }
    }
}

thread_local! {
    /// The members this thread inflated while a recording is on, by name,
    /// with their offset and length in the archive: what a scene's set-up
    /// read, for the game's `--dvd` estimate of the original's load time.
    static RECORDING: RefCell<Option<BTreeMap<String, (usize, usize)>>> = const { RefCell::new(None) };
}

/// Start noting the members this thread inflates, from none.
pub fn record() {
    RECORDING.with(|r| *r.borrow_mut() = Some(BTreeMap::new()));
}

/// The members inflated since [`record`], by name, with their offset and
/// length in the archive; the recording stops.
pub fn recorded() -> BTreeMap<String, (usize, usize)> {
    RECORDING.with(|r| r.borrow_mut().take()).unwrap_or_default()
}

/// Where an archive's bytes were read from: a save state names it, and a
/// load reads the same bytes again ([`Archive::read`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Origin {
    /// `DATA/DATA.BIN`.
    #[default]
    Data,
    /// Members of the disc's archives laid end to end ([`Archive::of_members`]):
    /// a stream's files.
    Members(Vec<MemberAt>),
}

/// A file of an archive by stem: what a save state names a file read from
/// one by.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FileKey {
    pub from: Origin,
    pub stem: String,
}

impl FileKey {
    /// `stem` of `archive`.
    pub fn of(archive: &Archive, stem: &str) -> FileKey {
        FileKey { from: archive.origin().clone(), stem: stem.to_string() }
    }
}

/// A gzip member as read off the disc: `size` bytes at `offset` in the file
/// at `path`, its FNAME made `name` when it was another.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MemberAt {
    pub path: String,
    pub offset: u64,
    pub size: u32,
    pub name: String,
}

/// Files read in place of an archive's own: a mod's.
pub trait Versions: Send + Sync {
    /// What the file `stem` is read as, `game` the disc's own of it or what
    /// the versions before made of that; None where it is that. `disc` reads
    /// another as the disc has it.
    fn of(&self, stem: &str, game: &[u8], disc: &Others) -> Option<Vec<u8>>;

    /// `file`, what the file `stem` is read as, with some of its movements made
    /// again, once for each set there is, by the sets' names. They are the whole
    /// file each, with as many movements as it has, in its order.
    fn sets(&self, _stem: &str, _file: &[u8], _disc: &Others) -> Vec<(String, Vec<u8>)> {
        Vec::new()
    }
}

/// An archive's files by their names, as they are on the disc.
pub type Others<'a> = dyn Fn(&str) -> Option<Vec<u8>> + 'a;

#[derive(Clone)]
pub struct Archive {
    data: Vec<u8>,
    members: Vec<Member>,
    origin: Origin,
    versions: Vec<Arc<dyn Versions>>,
}

impl Archive {
    /// `DATA/DATA.BIN`'s bytes.
    pub fn new(data: Vec<u8>) -> Result<Self> {
        Archive::with_origin(data, Origin::Data)
    }

    /// `members`, each padded to a sector, the first of each name only.
    pub fn of_members(members: &[(MemberAt, &[u8])]) -> Result<Self> {
        let mut unique: Vec<&(MemberAt, &[u8])> = Vec::with_capacity(members.len());
        for m in members {
            if !unique.iter().any(|u| u.0.name == m.0.name) {
                unique.push(m);
            }
        }
        // Made at its size: a stream's members run to some 80 MB, which
        // growing the buffer by doubling held twice over while it was made.
        let mut data = Vec::with_capacity(unique.iter().map(|m| m.1.len().div_ceil(SECTOR) * SECTOR).sum());
        for (_, raw) in &unique {
            data.extend_from_slice(raw);
            data.resize(data.len().div_ceil(SECTOR) * SECTOR, 0);
        }
        Archive::with_origin(data, Origin::Members(unique.into_iter().map(|m| m.0.clone()).collect()))
    }

    /// The archive `origin` names, read off `disc` again.
    pub fn read(disc: &mut crate::iso::Iso, origin: &Origin) -> Result<Self> {
        match origin {
            Origin::Data => Archive::new(disc.read_path("DATA/DATA.BIN")?),
            Origin::Members(at) => {
                let mut raws = Vec::with_capacity(at.len());
                for m in at {
                    let entry = disc.find(&m.path)?;
                    let raw = disc.read_at(&entry, m.offset, m.size as usize)?;
                    let raw = match gzip_name(&raw) {
                        Some(n) if n == m.name => raw,
                        _ => renamed(&raw, &m.name)
                            .ok_or_else(|| Error::Format(format!("{}+0x{:x}: no gzip member", m.path, m.offset)))?,
                    };
                    raws.push(raw);
                }
                let members: Vec<(MemberAt, &[u8])> = at.iter().cloned().zip(raws.iter().map(Vec::as_slice)).collect();
                Archive::of_members(&members)
            }
        }
    }

    /// Where its bytes were read from.
    pub fn origin(&self) -> &Origin {
        &self.origin
    }

    fn with_origin(data: Vec<u8>, origin: Origin) -> Result<Self> {
        let starts: Vec<usize> =
            (0..data.len()).step_by(SECTOR).filter(|&o| data.get(o..o + 3) == Some(&[0x1f, 0x8b, 0x08][..])).collect();
        let mut members = Vec::with_capacity(starts.len());
        for (i, &o) in starts.iter().enumerate() {
            let end = starts.get(i + 1).copied().unwrap_or(data.len());
            let flags = data.try_le::<u8>(o + 3)?;
            let mtime = data.try_le::<u32>(o + 4)?;
            let mut p = o + 10;
            if flags & 4 != 0 {
                p += 2 + data.try_le::<u16>(p)? as usize;
            }
            let mut name = String::new();
            if flags & 8 != 0 {
                let rest = data.get(p..end).unwrap_or(&[]);
                let nul = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
                name = rest[..nul].iter().map(|&b| b as char).collect();
            }
            members.push(Member { index: i, offset: o, length: end - o, name, mtime });
        }
        Ok(Archive { data, members, origin, versions: Vec::new() })
    }

    /// The archive with `versions` in place of its files from here on, after
    /// those it has.
    pub fn with_versions(mut self, versions: Arc<dyn Versions>) -> Archive {
        self.versions.push(versions);
        self
    }

    pub fn members(&self) -> &[Member] {
        &self.members
    }

    /// By name, without case, with or without the extension.
    pub fn find(&self, name: &str) -> Option<&Member> {
        let want = name.to_ascii_lowercase();
        self.members.iter().find(|m| m.name.eq_ignore_ascii_case(&want) || m.stem() == want)
    }

    /// The file `m`, as it is on the disc or in the version that stands for it.
    pub fn inflate(&self, m: &Member) -> Result<Vec<u8>> {
        RECORDING.with(|r| {
            if let Some(r) = r.borrow_mut().as_mut() {
                r.insert(m.name.clone(), (m.offset, m.length));
            }
        });
        let mut out = self.unpacked(m)?;
        let disc = |name: &str| self.unpacked(self.find(name)?).ok();
        for versions in &self.versions {
            out = versions.of(&m.stem(), &out, &disc).unwrap_or(out);
        }
        Ok(out)
    }

    /// The sets of movements there are for the file `stem`, which is read as
    /// `file` ([`Versions::sets`]).
    pub fn sets(&self, stem: &str, file: &[u8]) -> Vec<(String, Vec<u8>)> {
        let disc = |name: &str| self.unpacked(self.find(name)?).ok();
        self.versions.iter().flat_map(|versions| versions.sets(stem, file, &disc)).collect()
    }

    /// The file `m` as it is on the disc.
    fn unpacked(&self, m: &Member) -> Result<Vec<u8>> {
        let raw = self.data.try_slice(m.offset, m.length)?;
        let mut out = Vec::new();
        GzDecoder::new(raw).read_to_end(&mut out).map_err(|e| Error::Format(format!("{}: {e}", m.name)))?;
        // The reader grows the buffer by doubling; what it is kept as (a
        // CCSF file's bytes, a stream's scene of 70 MB) holds only the file.
        out.shrink_to_fit();
        Ok(out)
    }

    pub fn inflate_named(&self, name: &str) -> Result<Vec<u8>> {
        let m = self.find(name).ok_or_else(|| Error::NotFound(name.to_string()))?;
        self.inflate(m)
    }
}

/// The gzip FNAME of the member starting at `raw`.
pub fn gzip_name(raw: &[u8]) -> Option<String> {
    if raw.len() < 10 || raw[..3] != [0x1f, 0x8b, 0x08] || raw[3] & 8 == 0 {
        return None;
    }
    let mut p = 10;
    if raw[3] & 4 != 0 {
        p += 2 + raw.read_le::<u16>(10) as usize;
    }
    let rest = raw.get(p..)?;
    let nul = rest.iter().position(|&b| b == 0)?;
    Some(rest[..nul].iter().map(|&b| b as char).collect())
}

/// The gzip member at `raw` with its FNAME replaced by `name` (the CRC
/// covers the inflated data only); None without an FNAME, or with a header
/// CRC (FHCRC) the new name would break.
pub fn renamed(raw: &[u8], name: &str) -> Option<Vec<u8>> {
    if raw.len() < 10 || raw[..3] != [0x1f, 0x8b, 0x08] || raw[3] & 8 == 0 || raw[3] & 2 != 0 {
        return None;
    }
    let mut p = 10;
    if raw[3] & 4 != 0 {
        p += 2 + raw.get_le::<u16>(10)? as usize;
    }
    let nul = p + raw.get(p..)?.iter().position(|&b| b == 0)?;
    let mut out = Vec::with_capacity(raw.len() + name.len());
    out.extend_from_slice(&raw[..p]);
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(&raw[nul..]);
    Some(out)
}
