//! A PS2 memory card image, as PCSX2 keeps one (`Mcd001.ps2`, 8 MB): the
//! card's own file system, read so that a game's save directory can be
//! taken off it. Little-endian throughout.
//!
//! ```text
//! page          page_len bytes of data (512), then 16 of ECC when the
//!               image carries it (528 a page on the disc of an 8 MB card)
//! cluster       pages_per_cluster pages (2): 1024 bytes of data
//! superblock    cluster 0: "Sony PS2 Memory Card Format ", page_len +0x28,
//!               pages_per_cluster +0x2a, alloc_offset +0x34,
//!               rootdir_cluster +0x3c, ifc_list[32] +0x50
//! FAT           ifc_list: indirect clusters of FAT cluster numbers; the
//!               FAT's entries, by cluster relative to alloc_offset: bit 31
//!               in use, the low 31 bits the next cluster, 0x7fffffff the end
//! dir entry     512 bytes: mode +0x00 (0x8000 exists, 0x20 a directory,
//!               0x10 a file), length +0x04 (a directory's entries or a
//!               file's bytes), cluster +0x10 (relative), name +0x40 (32)
//! ```

// A disc or file reader: its data may be any length and any bytes.
#![deny(clippy::cast_possible_truncation, clippy::unwrap_used, clippy::expect_used)]

use crate::le::Le;
use crate::{Error, Result};

const MAGIC: &[u8] = b"Sony PS2 Memory Card Format ";
const ENTRY: usize = 512;
const EXISTS: u16 = 0x8000;
const DIRECTORY: u16 = 0x20;
const FILE: u16 = 0x10;
const CHAIN_END: u32 = 0x7fff_ffff;

/// An entry of a directory on the card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub mode: u16,
    /// A directory's entries ("." and ".." included), or a file's bytes.
    pub length: u32,
    /// The first cluster, relative to the allocatable area.
    pub cluster: u32,
}

impl Entry {
    pub fn is_dir(&self) -> bool {
        self.mode & DIRECTORY != 0
    }
    pub fn is_file(&self) -> bool {
        self.mode & FILE != 0
    }
    fn parse(raw: &[u8]) -> Entry {
        let name = &raw[0x40..0x60];
        let name = &name[..name.iter().position(|&b| b == 0).unwrap_or(name.len())];
        Entry {
            name: String::from_utf8_lossy(name).into_owned(),
            mode: raw.read_le::<u16>(0),
            length: raw.read_le::<u32>(4),
            cluster: raw.read_le::<u32>(0x10),
        }
    }
}

/// A card image, opened.
#[derive(Clone)]
pub struct Card {
    data: Vec<u8>,
    raw_page: usize,
    page_len: usize,
    pages_per_cluster: usize,
    alloc_offset: u32,
    root: u32,
    fat: Vec<u32>,
}

impl Card {
    /// The image's superblock and FAT read.
    pub fn open(data: Vec<u8>) -> Result<Card> {
        if data.len() < 0x154 || !data.starts_with(MAGIC) {
            return Err(Error::Format("not a PS2 memory card image (no superblock)".into()));
        }
        let page_len = usize::from(data.read_le::<u16>(0x28));
        let pages_per_cluster = usize::from(data.read_le::<u16>(0x2a));
        if page_len == 0 || pages_per_cluster == 0 {
            return Err(Error::Format("the superblock's page sizes are 0".into()));
        }
        if page_len * pages_per_cluster > data.len() {
            return Err(Error::Format("the superblock's clusters are larger than the card".into()));
        }
        // 16 bytes of ECC a 512-byte page: an 8 MB card is 16384 pages of
        // 528 (8,650,752 bytes) with it, of 512 without.
        let with_ecc = page_len + page_len / 32;
        let raw_page = if data.len().is_multiple_of(with_ecc) && (data.len() / with_ecc).is_power_of_two() {
            with_ecc
        } else {
            page_len
        };
        let mut card = Card {
            alloc_offset: data.read_le::<u32>(0x34),
            root: data.read_le::<u32>(0x3c),
            data,
            raw_page,
            page_len,
            pages_per_cluster,
            fat: Vec::new(),
        };
        card.fat = card.read_fat()?;
        Ok(card)
    }

    fn cluster_len(&self) -> usize {
        self.page_len * self.pages_per_cluster
    }

    /// Cluster `c` (absolute): its pages' data, without the ECC.
    fn cluster(&self, c: u32) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(self.cluster_len());
        for p in 0..self.pages_per_cluster {
            let at =
                (c as usize).saturating_mul(self.pages_per_cluster).saturating_add(p).saturating_mul(self.raw_page);
            let page = self
                .data
                .get(at..)
                .and_then(|d| d.get(..self.page_len))
                .ok_or_else(|| Error::Format(format!("cluster {c} past the image's end")))?;
            out.extend_from_slice(page);
        }
        Ok(out)
    }

    /// The FAT, as far as the image has clusters for it to speak of.
    fn read_fat(&self) -> Result<Vec<u32>> {
        let clusters = self.data.len() / self.cluster_len();
        let mut fat = Vec::new();
        for k in 0..32 {
            let ifc = self.data.read_le::<u32>(0x50 + 4 * k);
            if ifc == 0 || ifc == u32::MAX {
                break;
            }
            let ind = self.cluster(ifc)?;
            for fc in ind.le_iter::<u32>() {
                if fc == 0 || fc == u32::MAX || fat.len() >= clusters {
                    break;
                }
                let words = self.cluster(fc)?;
                fat.extend(words.le_iter::<u32>());
            }
        }
        if fat.is_empty() {
            return Err(Error::Format("the card has no FAT".into()));
        }
        Ok(fat)
    }

    /// `len` bytes from the chain that starts at relative cluster `first`.
    fn read_chain(&self, first: u32, len: usize) -> Result<Vec<u8>> {
        if len > self.data.len() {
            return Err(Error::Format(format!("a chain of {len} bytes on a card of {}", self.data.len())));
        }
        let mut out = Vec::with_capacity(len);
        let mut c = first;
        while out.len() < len {
            out.extend(self.cluster(self.alloc_offset.saturating_add(c))?);
            let next = *self.fat.get(c as usize).ok_or_else(|| Error::Format(format!("cluster {c} past the FAT")))?;
            if next & 0x8000_0000 == 0 {
                return Err(Error::Format(format!("cluster {c} is free in the FAT")));
            }
            c = next & 0x7fff_ffff;
            if c == CHAIN_END {
                break;
            }
        }
        if out.len() < len {
            return Err(Error::Format(format!("a chain ends {} bytes short", len - out.len())));
        }
        out.truncate(len);
        Ok(out)
    }

    /// The entries of the directory whose first cluster is `cluster`, "."
    /// and ".." and the deleted ones left out.
    fn dir_at(&self, cluster: u32, count: u32) -> Result<Vec<Entry>> {
        let raw = self.read_chain(cluster, count as usize * ENTRY)?;
        Ok(raw
            .as_chunks::<ENTRY>()
            .0
            .iter()
            .map(|e| Entry::parse(e))
            .filter(|e| e.mode & EXISTS != 0 && e.name != "." && e.name != "..")
            .collect())
    }

    /// The root directory: its own "." entry gives its count.
    pub fn root(&self) -> Result<Vec<Entry>> {
        let dot = Entry::parse(&self.read_chain(self.root, ENTRY)?);
        self.dir_at(self.root, dot.length)
    }

    /// A directory's entries.
    pub fn dir(&self, e: &Entry) -> Result<Vec<Entry>> {
        if !e.is_dir() {
            return Err(Error::Format(format!("{} is not a directory", e.name)));
        }
        self.dir_at(e.cluster, e.length)
    }

    /// A file's bytes.
    pub fn file(&self, e: &Entry) -> Result<Vec<u8>> {
        if !e.is_file() {
            return Err(Error::Format(format!("{} is not a file", e.name)));
        }
        if e.length == 0 {
            return Ok(Vec::new());
        }
        self.read_chain(e.cluster, e.length as usize)
    }
}

/// A directory of a card [`image`] makes: its name, its files' names and
/// bytes.
pub type DirFiles<'a> = (&'a str, Vec<(&'a str, Vec<u8>)>);

/// A card image whose root holds `dirs`, each a directory of its files, in
/// the layout [`Card::open`] reads: an 8 MB card of 512-byte pages, two a
/// cluster, with or without ECC (left zero). For checks and fixtures that
/// need a PCSX2 card; it is not a full formatter (no bad-block list).
pub fn image(dirs: &[DirFiles], ecc: bool) -> Result<Vec<u8>> {
    const CL: usize = 1024;
    const CLUSTERS: usize = 8192;
    const IFC: usize = 8;
    const FAT: usize = IFC + 1;
    const ALLOC: usize = FAT + CLUSTERS / (CL / 4);
    let word = |n: usize| u32::try_from(n).map_err(|_| Error::Format(format!("{n} does not fit the card")));
    let mut w = Writer { cl: vec![[0u8; CL]; CLUSTERS], fat: vec![0; CLUSTERS - ALLOC], next: 0, alloc: ALLOC };
    let mut root = Vec::new();
    for (dir, files) in dirs {
        let mut entries = Vec::new();
        for (name, bytes) in files {
            let c = if bytes.is_empty() { 0 } else { w.put(bytes)? };
            entries.push(entry(name, EXISTS | FILE | 7, word(bytes.len())?, c)?);
        }
        // Its "." names the cluster it starts at: the next one put.
        let (n, at) = (word(entries.len() + 2)?, word(w.next)?);
        let mut bytes = entry(".", EXISTS | DIRECTORY | 7, n, at)?;
        bytes.extend(entry("..", EXISTS | DIRECTORY | 7, 0, 0)?);
        bytes.extend(entries.concat());
        let c = w.put(&bytes)?;
        root.push(entry(dir, EXISTS | DIRECTORY | 7, n, c)?);
    }
    let at = word(w.next)?;
    let mut bytes = entry(".", EXISTS | DIRECTORY | 7, word(root.len() + 2)?, at)?;
    bytes.extend(entry("..", EXISTS | DIRECTORY | 7, 0, 0)?);
    bytes.extend(root.concat());
    let root_c = w.put(&bytes)?;
    let Writer { mut cl, fat, .. } = w;
    for (k, words) in fat.chunks(CL / 4).enumerate() {
        for (i, v) in words.iter().enumerate() {
            cl[FAT + k][4 * i..4 * i + 4].copy_from_slice(&v.to_le_bytes());
        }
        cl[IFC][4 * k..4 * k + 4].copy_from_slice(&word(FAT + k)?.to_le_bytes());
    }
    let sb = &mut cl[0];
    sb[..MAGIC.len()].copy_from_slice(MAGIC);
    sb[0x28..0x2a].copy_from_slice(&512u16.to_le_bytes());
    sb[0x2a..0x2c].copy_from_slice(&2u16.to_le_bytes());
    sb[0x34..0x38].copy_from_slice(&word(ALLOC)?.to_le_bytes());
    sb[0x3c..0x40].copy_from_slice(&root_c.to_le_bytes());
    sb[0x50..0x54].copy_from_slice(&word(IFC)?.to_le_bytes());
    let raw_page = if ecc { 528 } else { 512 };
    let mut out = Vec::with_capacity(CLUSTERS * 2 * raw_page);
    for page in cl.iter().flat_map(|c| c.as_chunks::<512>().0) {
        out.extend_from_slice(page);
        out.resize(out.len() + raw_page - 512, 0);
    }
    Ok(out)
}

/// The clusters of a card being written, its FAT, the next free cluster
/// (relative to `alloc`).
#[derive(Clone)]
struct Writer {
    cl: Vec<[u8; 1024]>,
    fat: Vec<u32>,
    next: usize,
    alloc: usize,
}

impl Writer {
    /// `bytes` in a chain of free clusters: its first, relative.
    fn put(&mut self, bytes: &[u8]) -> Result<u32> {
        let n = bytes.len().div_ceil(1024).max(1);
        if self.next + n > self.fat.len() {
            return Err(Error::Format("the files do not fit an 8 MB card".into()));
        }
        let first = self.next;
        for (i, chunk) in bytes.chunks(1024).enumerate() {
            self.cl[self.alloc + first + i][..chunk.len()].copy_from_slice(chunk);
        }
        for i in 0..n {
            let next = if i + 1 == n { CHAIN_END } else { cluster(first + i + 1)? };
            self.fat[first + i] = 0x8000_0000 | next;
        }
        self.next += n;
        cluster(first)
    }
}

/// A cluster number as the card holds it.
fn cluster(n: usize) -> Result<u32> {
    u32::try_from(n).map_err(|_| Error::Format(format!("cluster {n} past the card's end")))
}

/// A directory entry: its mode, length, first cluster and name.
fn entry(name: &str, mode: u16, length: u32, cluster: u32) -> Result<Vec<u8>> {
    if name.len() >= 32 {
        return Err(Error::Format(format!("{name}: a card's names are under 32 bytes")));
    }
    let mut e = vec![0u8; ENTRY];
    e[0..2].copy_from_slice(&mode.to_le_bytes());
    e[4..8].copy_from_slice(&length.to_le_bytes());
    e[0x10..0x14].copy_from_slice(&cluster.to_le_bytes());
    e[0x40..0x40 + name.len()].copy_from_slice(name.as_bytes());
    Ok(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory and a file longer than the card, clusters larger than it
    /// and a FAT that names itself over and over are errors, not room made.
    #[test]
    fn a_card_that_lies_is_an_error() {
        let whole = image(&[("BASLUS-20267DOTHACK", vec![("dhdata01", vec![5u8; 3000])])], false).unwrap();
        let card = Card::open(whole.clone()).unwrap();
        let dir = card.root().unwrap().remove(0);
        assert!(card.dir(&Entry { length: u32::MAX, ..dir.clone() }).is_err());
        let file = card.dir(&dir).unwrap().remove(0);
        let e = card.file(&Entry { length: u32::MAX, ..file.clone() }).unwrap_err();
        assert!(e.to_string().contains("on a card of 8388608"), "{e}");
        assert!(card.file(&Entry { cluster: u32::MAX, ..file }).is_err());
        let mut b = whole.clone();
        b[0x28..0x2c].fill(0xff);
        assert!(Card::open(b).is_err());
        // Every indirect word the same FAT cluster.
        let mut b = whole;
        for k in 0..32 {
            b.copy_within(0x50..0x54, 0x50 + 4 * k);
        }
        let ifc = 1024 * b.read_le::<u32>(0x50) as usize;
        for k in 1..256 {
            b.copy_within(ifc..ifc + 4, ifc + 4 * k);
        }
        let fat = Card::open(b).unwrap().fat.len();
        assert!(fat <= 8192 + 256, "{fat}");
    }

    /// Save directories read back off a written card, with and without
    /// ECC: their files' names and bytes, one over many clusters, one
    /// empty; a second directory beside the first.
    #[test]
    fn a_save_directory_reads_back() {
        let big: Vec<u8> = (0..0x8530u32).map(|i| (i * 7).to_le_bytes()[0]).collect();
        let files = vec![("icon.sys", vec![1u8; 964]), ("dhdata01", big), ("dhdata02", Vec::new())];
        let other = vec![("dhdata01", vec![5u8; 0x8d84])];
        for ecc in [false, true] {
            let raw =
                image(&[("BASLUS-20267DOTHACK", files.clone()), ("BASLUS-20562DOTHACK", other.clone())], ecc).unwrap();
            assert_eq!(raw.len(), if ecc { 8_650_752 } else { 8 << 20 });
            let card = Card::open(raw).unwrap();
            let root = card.root().unwrap();
            let names: Vec<&str> = root.iter().map(|e| e.name.as_str()).collect();
            assert_eq!(names, ["BASLUS-20267DOTHACK", "BASLUS-20562DOTHACK"]);
            let entries = card.dir(&root[0]).unwrap();
            assert_eq!(entries.len(), 3);
            for (e, (name, bytes)) in entries.iter().zip(&files) {
                assert_eq!(&e.name, name);
                assert_eq!(&card.file(e).unwrap(), bytes, "{name} (ecc {ecc})");
            }
            assert_eq!(card.file(&card.dir(&root[1]).unwrap()[0]).unwrap(), other[0].1);
        }
    }

    /// Twelve slots of the later parts' size for each of four parts fit.
    #[test]
    fn four_parts_fit() {
        let names: Vec<String> = (1..=12).map(|s| format!("dhdata{s:02}")).collect();
        let dir = |n: u8| names.iter().map(|s| (s.as_str(), vec![n; 0x8d84])).collect::<Vec<_>>();
        let dirs = [("A", dir(1)), ("B", dir(2)), ("C", dir(3)), ("D", dir(4))];
        let card = Card::open(image(&dirs, true).unwrap()).unwrap();
        assert_eq!(card.root().unwrap().len(), 4);
    }

    #[test]
    fn not_a_card() {
        assert!(Card::open(vec![0; 4096]).is_err());
    }
}
