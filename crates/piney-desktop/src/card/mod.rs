//! The memory card seam: what `ccSaveSys::MainProccess` asks of `ccMcard`
//! (INF SLUS_202.67, mcard.cpp), as a trait the runtime implements, and a card
//! kept as plain files (`docs/formats/save.md`). Every call completes at once,
//! so the "Saving...." frames the console shows while `ccMcard` waits on
//! `sceMcSync` do not happen here (see `savesys.rs`). Each call takes the card
//! port, 0 or 1; the game always passes slot 0 of the port's multitap.

mod error;
pub mod savesys;

use std::fs;
use std::path::{Path, PathBuf};

pub use error::CardError;
use piney_data::save::{Rows, SaveData};
use piney_data::volume::{Region, Volume};
pub use piney_rules::sidecar::Side;
use serde::{Deserialize, Serialize};

use crate::card::savesys::{INDEX_SIZE, INFO_COUNT, INFO_SIZE, SaveDataInfo, slot_size};

/// `mcDirName[vol - 1]` on the disc of `volume` (`INF SLUS_202.67:0x00306be0`)
/// without its leading `/`: volume `vol`'s (1-4) save directory, which is
/// also its index file's name.
pub fn dir_name(volume: Volume, vol: i32) -> &'static str {
    let names = &piney_data::tables::title::of(volume).mc_dir_names;
    let name = names[usize::try_from(vol - 1).unwrap_or(0).min(3)];
    name.strip_prefix('/').unwrap_or(name)
}

/// The disc's own save directory (`mcDirName[volumeNum - 1]`).
pub fn own_dir_name(volume: Volume) -> &'static str {
    dir_name(volume, volume.number())
}

/// `mcFname[slot + 1]` (0x00306d40): slot `slot`'s file, `dhdata01` to
/// `dhdata12`.
pub fn slot_file_name(slot: usize) -> String {
    format!("dhdata{:02}", slot + 1)
}

/// Not the game's: the rules' sidecar beside slot `slot`'s file,
/// `dhdataNN.rules` (`piney_rules::sidecar`).
pub fn beside_file_name(slot: usize) -> String {
    format!("{}.{}", slot_file_name(slot), piney_rules::sidecar::EXT)
}

/// 0.1.13's no-cheese sidecar beside slot `slot`'s file, `dhdataNN.nocheese`:
/// read and carried still, removed by the next save.
pub fn legacy_beside_file_name(slot: usize) -> String {
    format!("{}.{}", slot_file_name(slot), piney_rules::sidecar::LEGACY_EXT)
}

/// Every sidecar's name beside slot `slot`'s file, the newest first.
pub fn beside_file_names(slot: usize) -> [String; 2] {
    [beside_file_name(slot), legacy_beside_file_name(slot)]
}

/// The sidecars beside the slot file at `slot_path` (slot `slot`), the
/// newest first.
fn sides_at(slot_path: &Path, slot: usize) -> Vec<Side> {
    let read = |name: String| fs::read(slot_path.with_file_name(name)).ok();
    let rules = read(beside_file_name(slot)).map(Side::Rules);
    rules.into_iter().chain(read(legacy_beside_file_name(slot)).map(Side::NoCheese)).collect()
}

/// What `ccMcard::CheckPort(port, 0)` (0x00166c50) reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum PortState {
    /// -1: the save directory is there (or the card has room for the rest
    /// of a partial one).
    Ready,
    /// 0: no card in the port.
    NoCard,
    /// 1: not a PlayStation 2 memory card.
    NotPs2,
    /// 2: not formatted.
    Unformatted,
    /// 3: no save directory, and less than the 685 KB it needs free.
    Full,
    /// 4: no save directory, room for one.
    NoDirectory,
}

impl PortState {
    /// CheckPort's return value.
    pub fn code(self) -> i32 {
        match self {
            PortState::Ready => -1,
            PortState::NoCard => 0,
            PortState::NotPs2 => 1,
            PortState::Unformatted => 2,
            PortState::Full => 3,
            PortState::NoDirectory => 4,
        }
    }

    pub fn from_code(c: i32) -> Option<PortState> {
        Some(match c {
            -1 => PortState::Ready,
            0 => PortState::NoCard,
            1 => PortState::NotPs2,
            2 => PortState::Unformatted,
            3 => PortState::Full,
            4 => PortState::NoDirectory,
            _ => return None,
        })
    }
}

/// Why `ccMcard::MakeDir` failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MakeDirFault {
    /// 9: no directory, or `icon.sys` or an icon could not be written in it.
    NoDirectory,
    /// 6: the directory is there, a slot file or the index was not written.
    NotWritten,
}

/// The memory card calls `ccSaveSys` makes, one method each. A `false` or
/// `None` is the call's failure code, which `MainProccess` turns into its
/// message.
pub trait MemoryCard: CloneCard {
    /// `ccMcard::CheckPort(port, 0)`.
    fn check_port(&mut self, port: i32) -> PortState;

    /// `ccMcard::ReadSys(port, 0, buf, 336, vol)` (0x00166a10): volume
    /// `vol`'s (1-4) index file `<dir>/<dir>`, at most 336 bytes of it: the
    /// disc's own (`volumeNum`), or the previous volume's for CONVERT;
    /// `None` when it cannot be opened or read (ReadSys returns 5).
    fn read_index(&mut self, port: i32, vol: i32) -> Option<Vec<u8>>;

    /// `ccMcard::SaveSys(port, 0, info, 336)` (0x001664b0): write the index
    /// file; false when that fails (SaveSys returns 6).
    fn write_index(&mut self, port: i32, index: &[u8; INDEX_SIZE]) -> bool;

    /// `ccMcard::DataWrite(port, 0, slot, data, size)` (0x001661d0): write
    /// slot file `slot` (0-11), [`slot_size`] bytes; false when that fails
    /// (6).
    fn write_slot(&mut self, port: i32, slot: usize, data: &[u8]) -> bool;

    /// `ccMcard::Format(port, 0)` (0x00165930); false when it fails (8).
    fn format(&mut self, port: i32) -> bool;

    /// `ccMcard::MakeDir(port, 0)` (0x001659b0): the save directory with
    /// `icon.sys`, the three icons and all twelve slot files, then the
    /// index.
    fn make_dir(&mut self, port: i32) -> Result<(), MakeDirFault>;

    /// The card as a save state on disk holds it; None for a card no state
    /// can hold (the checks' simulated ones): such a state is not written.
    fn state(&self) -> Option<CardState> {
        None
    }

    /// `ccMcard::DataRead(port, 0, slot, buf, size, vol)` (0x00166750, the
    /// loads): slot file `slot` (0-11) of volume `vol`'s directory (1-4:
    /// the disc's own, or the previous volume's), the whole file when it
    /// holds at least `size` bytes (an Infection slot may be the later
    /// volumes' 0x8d84 on a card from PCSX2); `None` when it cannot be read
    /// (DataRead returns 5). A card that only saves need not have it.
    fn read_slot(&mut self, _port: i32, _slot: usize, _vol: i32, _size: usize) -> Option<Vec<u8>> {
        None
    }

    /// Not the game's: the rules' sidecar beside slot file `slot` of the
    /// disc's directory written, or with None removed ([`beside_file_name`]),
    /// and 0.1.13's no-cheese one removed either way (the save holds what
    /// it held now); false when that fails. A card that keeps none has
    /// nothing to do.
    fn write_beside(&mut self, _port: i32, _slot: usize, _data: Option<&[u8]>) -> bool {
        true
    }

    /// The sidecar beside slot file `slot` of volume `vol`'s directory: the
    /// rules', else 0.1.13's.
    fn read_beside(&mut self, _port: i32, _slot: usize, _vol: i32) -> Option<Side> {
        None
    }
}

/// A card as a save state on disk holds it: which kind, and what it holds.
#[derive(Serialize, Deserialize)]
pub enum CardState {
    None(NoCard),
    Files(FilesCard),
    Mem(Box<MemCard>),
}

impl Serialize for Box<dyn MemoryCard> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self.state() {
            Some(c) => c.serialize(s),
            None => Err(serde::ser::Error::custom("a state cannot hold this memory card")),
        }
    }
}

impl<'de> Deserialize<'de> for Box<dyn MemoryCard> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match CardState::deserialize(d)? {
            CardState::None(c) => Box::new(c),
            CardState::Files(c) => Box::new(c),
            CardState::Mem(c) => c,
        })
    }
}

/// A boxed card copied as it stands (a save state's snapshot holds the
/// screens that hold one): any card that is `Clone` is.
pub trait CloneCard {
    fn clone_card(&self) -> Box<dyn MemoryCard>;
}

impl<T: MemoryCard + Clone + 'static> CloneCard for T {
    fn clone_card(&self) -> Box<dyn MemoryCard> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn MemoryCard> {
    fn clone(&self) -> Self {
        self.clone_card()
    }
}

/// Neither port holds a card: every Data screen visit ends at "memory card
/// ... is not inserted".
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct NoCard;

impl MemoryCard for NoCard {
    fn state(&self) -> Option<CardState> {
        Some(CardState::None(*self))
    }

    fn check_port(&mut self, _port: i32) -> PortState {
        PortState::NoCard
    }

    fn read_index(&mut self, _port: i32, _vol: i32) -> Option<Vec<u8>> {
        None
    }

    fn write_index(&mut self, _port: i32, _index: &[u8; INDEX_SIZE]) -> bool {
        false
    }

    fn write_slot(&mut self, _port: i32, _slot: usize, _data: &[u8]) -> bool {
        false
    }

    fn format(&mut self, _port: i32) -> bool {
        false
    }

    fn make_dir(&mut self, _port: i32) -> Result<(), MakeDirFault> {
        Err(MakeDirFault::NoDirectory)
    }
}

/// Memory cards kept as directories, one per port, each holding what the
/// card's file system would for the disc's volume: the index and the twelve
/// `dhdata` slots (`docs/formats/save.md`). A port with no directory has no
/// card; a card is always formatted and roomy, so `check_port` answers `Ready`
/// when the save directory exists and `NoDirectory` otherwise. `make_dir`
/// writes the slots and the index zeroed, without `icon.sys` and the icons;
/// `format` changes nothing (it is asked only of an unformatted card).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct FilesCard {
    /// The disc's volume: its directory and slot size.
    volume: Volume,
    ports: [Option<PathBuf>; 2],
}

impl FilesCard {
    /// Cards at `port1` and `port2` (MEMORY CARD slots 1 and 2), either
    /// absent, as the disc of `volume` uses them.
    pub fn new(volume: Volume, port1: Option<PathBuf>, port2: Option<PathBuf>) -> Self {
        FilesCard { volume, ports: [port1, port2] }
    }

    /// One card, in MEMORY CARD slot 1.
    pub fn slot1(volume: Volume, dir: impl Into<PathBuf>) -> Self {
        FilesCard::new(volume, Some(dir.into()), None)
    }

    /// The card directory of `port`, if it holds one.
    pub fn card(&self, port: i32) -> Option<&Path> {
        let p = self.ports.get(usize::try_from(port).ok()?)?.as_deref()?;
        p.is_dir().then_some(p)
    }

    /// `<card>/BASLUS-20267DOTHACK` (the disc's directory).
    pub fn save_dir(&self, port: i32) -> Option<PathBuf> {
        Some(self.card(port)?.join(own_dir_name(self.volume)))
    }

    /// The index file of `port`'s card.
    pub fn index_path(&self, port: i32) -> Option<PathBuf> {
        self.index_path_of(port, self.volume.number())
    }

    /// Volume `vol`'s (1-4) index file on `port`'s card.
    pub fn index_path_of(&self, port: i32, vol: i32) -> Option<PathBuf> {
        let dir = dir_name(self.volume, vol);
        Some(self.card(port)?.join(dir).join(dir))
    }

    /// Slot file `slot` (0-11) of `port`'s card in volume `vol`'s
    /// directory.
    pub fn slot_path(&self, port: i32, slot: usize, vol: i32) -> Option<PathBuf> {
        Some(self.card(port)?.join(dir_name(self.volume, vol)).join(slot_file_name(slot)))
    }
}

impl MemoryCard for FilesCard {
    fn state(&self) -> Option<CardState> {
        Some(CardState::Files(self.clone()))
    }

    fn check_port(&mut self, port: i32) -> PortState {
        match self.save_dir(port) {
            None => PortState::NoCard,
            Some(d) if d.is_dir() => PortState::Ready,
            Some(_) => PortState::NoDirectory,
        }
    }

    fn read_index(&mut self, port: i32, vol: i32) -> Option<Vec<u8>> {
        let mut b = fs::read(self.index_path_of(port, vol)?).ok()?;
        b.truncate(INDEX_SIZE);
        Some(b)
    }

    fn write_index(&mut self, port: i32, index: &[u8; INDEX_SIZE]) -> bool {
        match self.save_dir(port) {
            Some(d) if d.is_dir() => fs::write(d.join(own_dir_name(self.volume)), index).is_ok(),
            _ => false,
        }
    }

    fn write_slot(&mut self, port: i32, slot: usize, data: &[u8]) -> bool {
        match self.save_dir(port) {
            Some(d) if d.is_dir() && slot < INFO_COUNT => fs::write(d.join(slot_file_name(slot)), data).is_ok(),
            _ => false,
        }
    }

    fn format(&mut self, port: i32) -> bool {
        self.card(port).is_some()
    }

    fn read_slot(&mut self, port: i32, slot: usize, vol: i32, size: usize) -> Option<Vec<u8>> {
        if slot >= INFO_COUNT {
            return None;
        }
        let b = fs::read(self.slot_path(port, slot, vol)?).ok()?;
        (b.len() >= size).then_some(b)
    }

    fn write_beside(&mut self, port: i32, slot: usize, data: Option<&[u8]>) -> bool {
        let Some(d) = self.save_dir(port).filter(|d| d.is_dir() && slot < INFO_COUNT) else { return false };
        let gone = |p: &Path| fs::remove_file(p).is_ok() || !p.exists();
        let (path, legacy) = (d.join(beside_file_name(slot)), d.join(legacy_beside_file_name(slot)));
        let written = match data {
            Some(b) => fs::write(&path, b).is_ok(),
            None => gone(&path),
        };
        written && gone(&legacy)
    }

    fn read_beside(&mut self, port: i32, slot: usize, vol: i32) -> Option<Side> {
        if slot >= INFO_COUNT {
            return None;
        }
        sides_at(&self.slot_path(port, slot, vol)?, slot).into_iter().next()
    }

    fn make_dir(&mut self, port: i32) -> Result<(), MakeDirFault> {
        let d = self.save_dir(port).ok_or(MakeDirFault::NoDirectory)?;
        fs::create_dir_all(&d).map_err(|_| MakeDirFault::NoDirectory)?;
        let zero = vec![0u8; slot_size(self.volume)];
        (0..INFO_COUNT)
            .try_for_each(|s| fs::write(d.join(slot_file_name(s)), &zero))
            .and_then(|()| fs::write(d.join(own_dir_name(self.volume)), [0u8; INDEX_SIZE]))
            .map_err(|_| MakeDirFault::NotWritten)
    }
}

/// The volumes whose tables can be had (a build of one disc has one).
fn had() -> impl Iterator<Item = Volume> {
    Volume::PLAYED.into_iter().filter(|&v| piney_data::store::has_tables(v))
}

/// The save directories of the volumes whose discs are had.
fn dothack_dirs() -> Vec<&'static str> {
    had().map(own_dir_name).collect()
}

/// The files of the card at `card` the games read and write, by their path
/// under it: each save directory a disc had names (`mcDirName`, volumes 1-4)
/// with its index and its slots, where they exist. Nothing else in the
/// folder is the games', however much a player keeps there.
pub fn save_files(card: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<&str> = had().flat_map(|v| (1..=4).map(move |n| dir_name(v, n))).collect();
    dirs.sort_unstable();
    dirs.dedup();
    dirs.into_iter()
        .flat_map(|d| {
            let dir = Path::new(d);
            let slots = (0..INFO_COUNT).flat_map(|s| std::iter::once(slot_file_name(s)).chain(beside_file_names(s)));
            std::iter::once(dir.join(d)).chain(slots.map(move |f| dir.join(f)))
        })
        .filter(|rel| card.join(rel).is_file())
        .collect()
}

/// Which of a source's saves an import takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Take {
    /// Every part's save directory; a lone slot of a later part's size is
    /// `hint`'s (the disc being played), and refused without one.
    All { hint: Option<Volume> },
    /// One part's: its save directory, or a lone slot file taken as its.
    Part(Volume),
}

impl Take {
    fn hint(self) -> Option<Volume> {
        match self {
            Take::All { hint } => hint,
            Take::Part(v) => Some(v),
        }
    }

    fn wants(self, v: Volume) -> bool {
        match self {
            Take::All { .. } => true,
            Take::Part(p) => p == v,
        }
    }
}

/// One save an import may bring: part `part`'s slot `slot` (0-11) in the
/// source, and the index record the port writes for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Offered {
    pub part: Volume,
    pub slot: usize,
    pub info: SaveDataInfo,
}

/// One save moved: part `part`'s slot `from` in the source into slot `to`
/// of the port's card (both 0-11).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Move {
    pub part: Volume,
    pub from: usize,
    pub to: usize,
}

/// A slot an import writes: where from and to, the save's record, and the
/// card's save it replaces when that slot was used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Moved {
    pub from: usize,
    pub to: usize,
    pub save: SaveDataInfo,
    pub over: Option<SaveDataInfo>,
}

/// A save's name and level as a player reads them: "Kite (level 34)".
pub fn named(info: &SaveDataInfo) -> String {
    let name = piney_data::tables::sjis::decode(info.name());
    let name = if name.trim().is_empty() { "No name".to_string() } else { name };
    format!("{name} (level {})", info.level)
}

/// A save directory or a slot an import brings, and how many of the
/// card's saves it replaces (the slots their indexes mark used).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Brought {
    pub part: Volume,
    /// The slot written; None: the directory whole.
    pub slot: Option<Moved>,
    pub saves: usize,
    pub replaces: usize,
}

impl Brought {
    /// Said for a player: "Infection: 3 saves", "Kite (level 34) in
    /// Mutation slot 12", "Kite (level 34) from slot 3 into Infection
    /// slot 5".
    pub fn said(&self) -> String {
        let part = self.part.name();
        match (self.slot, self.saves) {
            (Some(m), _) if m.from == m.to => format!("{} in {part} slot {}", named(&m.save), m.to + 1),
            (Some(m), _) => format!("{} from slot {} into {part} slot {}", named(&m.save), m.from + 1, m.to + 1),
            (None, 1) => format!("{part}: 1 save"),
            (None, n) => format!("{part}: {n} saves"),
        }
    }
}

/// What an import wrote, and where the saves it replaced were kept.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Imported {
    pub brought: Vec<Brought>,
    /// The `backup-<secs>` folder beside the card, when anything was there.
    pub backup: Option<PathBuf>,
}

/// The slots an index marks used.
fn used(index: &[u8]) -> usize {
    index.as_chunks::<INFO_SIZE>().0.iter().take(INFO_COUNT).filter(|r| r[0] != 0).count()
}

/// Slot `slot`'s record in an index, when the index marks it used.
fn record(index: &[u8], slot: usize) -> Option<SaveDataInfo> {
    let r = index.get(slot * INFO_SIZE..(slot + 1) * INFO_SIZE)?;
    (r[0] != 0).then(|| SaveDataInfo::from_bytes(r))
}

/// The twelve slots of part `part` on the card directory `card`: each
/// used one's index record.
pub fn slots(card: &Path, part: Volume) -> [Option<SaveDataInfo>; INFO_COUNT] {
    let index = card_index(card, part);
    std::array::from_fn(|s| record(&index, s))
}

/// Part `v`'s index on the card at `card`, empty when it has none.
fn card_index(card: &Path, v: Volume) -> Vec<u8> {
    let dir = own_dir_name(v);
    fs::read(card.join(dir).join(dir)).unwrap_or_default()
}

/// A save directory's files, as found in an import's source.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Found {
    part: Volume,
    dir: String,
    files: Vec<(String, Vec<u8>)>,
}

impl Found {
    fn index(&self) -> Option<&[u8]> {
        self.files.iter().find(|(n, _)| *n == self.dir).map(|(_, index)| index.as_slice())
    }

    /// The saves its index marks used (none without an index).
    fn saves(&self) -> usize {
        self.index().map_or(0, used)
    }

    /// Its saves slot by slot: each slot its index marks used whose file
    /// is there.
    fn slots(&self) -> impl Iterator<Item = Lone> + '_ {
        let index = self.index().unwrap_or_default();
        (0..INFO_COUNT).filter(move |&s| record(index, s).is_some()).filter_map(move |slot| {
            let file = |name: String| self.files.iter().find(|(n, _)| *n == name).map(|(_, b)| b.clone());
            let rules = file(beside_file_name(slot)).map(Side::Rules);
            let beside = rules.into_iter().chain(file(legacy_beside_file_name(slot)).map(Side::NoCheese)).collect();
            Some(Lone { part: self.part, slot, bytes: file(slot_file_name(slot))?, beside })
        })
    }
}

/// The `.hack` save directories of `src`: a PCSX2 card image (`.ps2`), a
/// PCSX2 folder card (its save directories inside), or one save directory
/// exported on its own. PCSX2's own files (`_pcsx2_*`) are left out.
fn find_saves(src: &Path) -> Result<Vec<Found>, CardError> {
    let parts: Vec<(Volume, &str)> = had().map(|v| (v, own_dir_name(v))).collect();
    let part = |name: &str| parts.iter().find(|(_, d)| *d == name).map(|&(v, _)| v);
    let err = |e: std::io::Error| CardError::file(src, e);
    if src.is_file() {
        let card =
            piney_data::ps2card::Card::open(fs::read(src).map_err(err)?).map_err(|e| CardError::image(src, e))?;
        let mut out = Vec::new();
        for d in card.root().map_err(|e| CardError::image(src, e))? {
            let Some(v) = part(&d.name).filter(|_| d.is_dir()) else { continue };
            let mut files = Vec::new();
            for f in card.dir(&d).map_err(|e| CardError::image(src, e))?.into_iter().filter(|f| f.is_file()) {
                files.push((
                    f.name.clone(),
                    card.file(&f).map_err(|e| CardError::image(&src.join(&d.name).join(&f.name), e))?,
                ));
            }
            out.push(Found { part: v, dir: d.name, files });
        }
        return Ok(out);
    }
    let read_dir = |dir: &Path| -> Result<Vec<(String, Vec<u8>)>, CardError> {
        let mut files = Vec::new();
        for e in fs::read_dir(dir).map_err(err)? {
            let p = e.map_err(err)?.path();
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if p.is_file() && !name.starts_with("_pcsx2") {
                files.push((name, fs::read(&p).map_err(err)?));
            }
        }
        files.sort();
        Ok(files)
    };
    let own = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some(v) = part(&own) {
        return Ok(vec![Found { part: v, dir: own, files: read_dir(src)? }]);
    }
    let mut out = Vec::new();
    for &(v, name) in &parts {
        let d = src.join(name);
        if d.is_dir() {
            out.push(Found { part: v, dir: name.to_string(), files: read_dir(&d)? });
        }
    }
    Ok(out)
}

/// The slot of a file named `dhdata01` to `dhdata12`.
fn slot_of(name: &str) -> Option<usize> {
    (0..INFO_COUNT).find(|&s| slot_file_name(s) == name)
}

/// A lone slot file: its slot, its bytes, and the rules' sidecars beside it.
type SlotFile = (usize, Vec<u8>, Vec<Side>);

/// Slot files given without their directory's index: `src` itself, or the
/// `dhdataNN` files of the directory `src`, each with the rules' sidecars
/// beside it (the port's, 0.1.13's no-cheese one). Empty when there are
/// none.
fn lone_slots(src: &Path) -> Result<Vec<SlotFile>, CardError> {
    let err = |e: std::io::Error| CardError::file(src, e);
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if src.is_file() {
        return Ok(match slot_of(&name(src)) {
            Some(s) => vec![(s, fs::read(src).map_err(err)?, sides_at(src, s))],
            None => Vec::new(),
        });
    }
    let mut out = Vec::new();
    for e in fs::read_dir(src).map_err(err)? {
        let p = e.map_err(err)?.path();
        if let (true, Some(s)) = (p.is_file(), slot_of(&name(&p))) {
            out.push((s, fs::read(&p).map_err(err)?, sides_at(&p, s)));
        }
    }
    out.sort();
    Ok(out)
}

/// The volume a lone slot file is of: the first volume's size (0x8530) is
/// Infection's, or when the player's name is in Shift-JIS (Japan's name entry
/// has full-width letters alone, America's has none) the Japanese volume's
/// whose story it is in; the later volumes' (0x8d84, also an Infection slot as
/// a PCSX2 export can hold it) is `hint`'s, the disc being played.
fn slot_volume(bytes: &[u8], hint: Option<Volume>) -> Result<Volume, CardError> {
    match bytes.len() {
        n if n == piney_data::save::SIZE => {
            let save = piney_data::save::SaveData::from_bytes(bytes).map_err(CardError::Save)?;
            let wide = bytes[piney_data::save::offset::PL_NAME] >= 0x80;
            Ok(if wide { Region::Japan.volume(save.story()) } else { Volume::Inf })
        }
        n if n == piney_data::save::FULL => hint.ok_or(CardError::WhichPart),
        n => Err(CardError::Size(n)),
    }
}

/// The index record `ccSaveSys`'s save writes for a slot file's bytes
/// (`SaveDataInfo`: used, level, clear and parody flags, the player's
/// name, the sum of the file's bytes, the play time).
pub fn slot_record(bytes: &[u8]) -> Result<[u8; INFO_SIZE], CardError> {
    let save = piney_data::save::SaveData::from_bytes(bytes).map_err(CardError::Save)?;
    let mut name = [0u8; 18];
    let b = save.bytes();
    for (d, &c) in name.iter_mut().zip(b[piney_data::save::offset::PL_NAME..].iter().take(17).take_while(|&&c| c != 0))
    {
        *d = c;
    }
    let info = SaveDataInfo {
        status: 1,
        level: save.level(),
        clear_flag: save.clear_flag(),
        parody_flag: save.u8(piney_data::save::offset::PARODY_FLAG) as i8,
        name,
        sum: bytes.iter().fold(0u16, |s, &c| s.wrapping_add(u16::from(c))),
        playtime: save.play_time(),
    };
    Ok(info.to_bytes())
}

/// A slot's save: its part, its slot in the source, its bytes, and the
/// rules' sidecars beside it (bound to the bytes, so they go where they
/// go).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Lone {
    part: Volume,
    slot: usize,
    bytes: Vec<u8>,
    beside: Vec<Side>,
}

impl Lone {
    /// What a player is shown of it; None when its bytes are no save.
    fn offered(&self) -> Option<Offered> {
        let info = SaveDataInfo::from_bytes(&slot_record(&self.bytes).ok()?);
        Some(Offered { part: self.part, slot: self.slot, info })
    }
}

/// A source's saves an import takes: whole save directories, or lone slot
/// files when it has none.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
enum Saves {
    Dirs(Vec<Found>),
    Slots(Vec<Lone>),
}

impl Saves {
    /// The saves of `src` that `take` takes; an error when there are none.
    fn of(src: &Path, take: Take) -> Result<Saves, CardError> {
        let none = |wanted: String| CardError::NoSave { src: src.to_path_buf(), wanted };
        let wanted = |take: Take| match take {
            Take::All { .. } => format!(".hack save directory ({})", dothack_dirs().join(", ")),
            Take::Part(v) => format!("save of {}", v.title()),
        };
        let slots = lone_slots(src)?;
        let found = if src.is_file() && !slots.is_empty() { Vec::new() } else { find_saves(src)? };
        if !found.is_empty() {
            let mine: Vec<Found> = found.into_iter().filter(|f| take.wants(f.part)).collect();
            return if mine.is_empty() { Err(none(wanted(take))) } else { Ok(Saves::Dirs(mine)) };
        }
        let Some((_, first, _)) = slots.first() else { return Err(none(wanted(take))) };
        // Every slot refused: say why for the first.
        let first_part = slot_volume(first, take.hint())?;
        let lone: Vec<Lone> = slots
            .into_iter()
            .filter_map(|(slot, bytes, beside)| {
                let part = slot_volume(&bytes, take.hint()).ok().filter(|&v| take.wants(v))?;
                Some(Lone { part, slot, bytes, beside })
            })
            .collect();
        match (lone.is_empty(), take) {
            (false, _) => Ok(Saves::Slots(lone)),
            (true, Take::Part(v)) => Err(CardError::OtherPart { src: src.to_path_buf(), has: first_part, wanted: v }),
            (true, Take::All { .. }) => Err(none(wanted(take))),
        }
    }

    /// Its saves slot by slot: each directory's used slots, or the lone
    /// slot files.
    fn slots(&self) -> Vec<Lone> {
        match self {
            Saves::Dirs(found) => found.iter().flat_map(Found::slots).collect(),
            Saves::Slots(lone) => lone.clone(),
        }
    }

    /// What writing all of them onto the card at `card` brings and
    /// replaces: the directories whole, or lone files into their slots.
    fn brought(&self, card: &Path) -> Result<Vec<Brought>, CardError> {
        match self {
            Saves::Dirs(found) => Ok(found
                .iter()
                .map(|f| Brought {
                    part: f.part,
                    slot: None,
                    saves: f.saves(),
                    replaces: used(&card_index(card, f.part)),
                })
                .collect()),
            Saves::Slots(lone) => placed(card, &lone.iter().map(|l| (l, l.slot)).collect::<Vec<_>>()),
        }
    }
}

/// The saves `moves` take from `lone`, each with its target slot: every
/// move names a save the source has and a slot 0-11, no two the same
/// part's slot.
fn chosen<'a>(lone: &'a [Lone], moves: &[Move]) -> Result<Vec<(&'a Lone, usize)>, CardError> {
    if moves.is_empty() {
        return Err(CardError::NothingChosen);
    }
    let mut out: Vec<(&Lone, usize)> = Vec::with_capacity(moves.len());
    for m in moves {
        let save = lone
            .iter()
            .find(|l| l.part == m.part && l.slot == m.from)
            .ok_or(CardError::NotOffered { part: m.part, slot: m.from })?;
        if m.to >= INFO_COUNT {
            return Err(CardError::NoSlot { part: m.part, slot: m.to });
        }
        if out.iter().any(|(l, to)| l.part == m.part && *to == m.to) {
            return Err(CardError::Twice { part: m.part, slot: m.to });
        }
        out.push((save, m.to));
    }
    Ok(out)
}

/// What writing each save into its slot of the card at `card` brings, and
/// the card's save each replaces.
fn placed(card: &Path, writes: &[(&Lone, usize)]) -> Result<Vec<Brought>, CardError> {
    writes
        .iter()
        .map(|&(l, to)| {
            let save = SaveDataInfo::from_bytes(&slot_record(&l.bytes)?);
            let over = record(&card_index(card, l.part), to);
            let slot = Some(Moved { from: l.slot, to, save, over });
            Ok(Brought { part: l.part, slot, saves: 1, replaces: usize::from(over.is_some()) })
        })
        .collect()
}

/// Saves into their slots of the card (each `(save, slot)`): into their
/// volume's directory (made as a card's `make_dir` makes it when missing),
/// each with its index record rebuilt from it, so the load screens see it
/// used. Each used slot written over, and the index, are copied to
/// `backup` first; the other slots are left as they were. Every record is
/// made before anything is written.
fn import_slots(card: &Path, writes: &[(&Lone, usize)], backup: &Path) -> Result<(), CardError> {
    let err = CardError::file;
    let records = writes.iter().map(|(l, _)| slot_record(&l.bytes)).collect::<Result<Vec<_>, _>>()?;
    for volume in Volume::PLAYED {
        let mine: Vec<(&Lone, usize, &[u8; INFO_SIZE])> = writes
            .iter()
            .zip(&records)
            .filter(|((l, _), _)| l.part == volume)
            .map(|(&(l, to), r)| (l, to, r))
            .collect();
        if mine.is_empty() {
            continue;
        }
        let dir_name = own_dir_name(volume);
        let dir = card.join(dir_name);
        let index_path = dir.join(dir_name);
        if !dir.is_dir() {
            fs::create_dir_all(&dir).map_err(|e| err(&dir, e))?;
            let zero = vec![0u8; slot_size(volume)];
            for s in 0..INFO_COUNT {
                let p = dir.join(slot_file_name(s));
                fs::write(&p, &zero).map_err(|e| err(&p, e))?;
            }
        }
        let mut index = fs::read(&index_path).unwrap_or_default();
        index.resize(INDEX_SIZE, 0);
        let over: Vec<String> = mine
            .iter()
            .filter(|&&(_, to, _)| record(&index, to).is_some())
            .flat_map(|&(_, to, _)| std::iter::once(slot_file_name(to)).chain(beside_file_names(to)))
            .collect();
        if !over.is_empty() {
            let to = backup.join(dir_name);
            fs::create_dir_all(&to).map_err(|e| err(&to, e))?;
            for name in over.into_iter().chain([dir_name.to_string()]) {
                let p = dir.join(&name);
                if p.is_file() {
                    fs::copy(&p, to.join(&name)).map_err(|e| err(&p, e))?;
                }
            }
        }
        for (l, to, rec) in mine {
            let p = dir.join(slot_file_name(to));
            fs::write(&p, &l.bytes).map_err(|e| err(&p, e))?;
            // The slot's sidecars are the save's that came, or none.
            for name in beside_file_names(to) {
                let side = dir.join(&name);
                match l.beside.iter().find(|b| name.ends_with(b.ext())) {
                    Some(b) => fs::write(&side, b.bytes()).map_err(|e| err(&side, e))?,
                    None if side.is_file() => fs::remove_file(&side).map_err(|e| err(&side, e))?,
                    None => {}
                }
            }
            index[to * INFO_SIZE..(to + 1) * INFO_SIZE].copy_from_slice(rec);
        }
        fs::write(&index_path, &index).map_err(|e| err(&index_path, e))?;
    }
    Ok(())
}

/// Whole save directories onto the card, each one it replaces moved to
/// `backup` first.
fn import_dirs(card: &Path, found: &[Found], backup: &Path) -> Result<(), CardError> {
    let err = CardError::file;
    for f in found {
        let dst = card.join(&f.dir);
        if dst.exists() {
            fs::create_dir_all(backup).map_err(|e| err(backup, e))?;
            fs::rename(&dst, backup.join(&f.dir)).map_err(|e| err(&dst, e))?;
        }
        fs::create_dir_all(&dst).map_err(|e| err(&dst, e))?;
        for (name, bytes) in &f.files {
            let p = dst.join(name);
            fs::write(&p, bytes).map_err(|e| err(&p, e))?;
        }
    }
    Ok(())
}

/// A `backup-<secs>` folder beside the card directory `card` not yet
/// there, for what an import replaces.
fn backup_beside(card: &Path) -> PathBuf {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let beside = card.parent().unwrap_or(card);
    (0..)
        .map(|k| beside.join(if k == 0 { format!("backup-{secs}") } else { format!("backup-{secs}-{k}") }))
        .find(|p| !p.exists())
        .unwrap_or_else(|| beside.join("backup"))
}

/// The parts whose save directories `src` holds (a card image, a folder
/// card or one save directory), each with the saves its index marks used;
/// empty when it holds none of the parts whose tables are had.
pub fn holds(src: &Path) -> Result<Vec<(Volume, usize)>, CardError> {
    Ok(find_saves(src)?.iter().map(|f| (f.part, f.saves())).collect())
}

/// The saves of `src` that `take` takes, slot by slot: each slot a save
/// directory's index marks used, or each lone slot file, with the record
/// the port would write for it. Slots whose bytes are no save are left out.
pub fn offered(src: &Path, take: Take) -> Result<Vec<Offered>, CardError> {
    Ok(Saves::of(src, take)?.slots().iter().filter_map(Lone::offered).collect())
}

/// What [`import`] would bring from `src` onto the card directory `card`
/// and what of the card's it would replace, nothing written.
pub fn preview(src: &Path, card: &Path, take: Take) -> Result<Vec<Brought>, CardError> {
    Saves::of(src, take)?.brought(card)
}

/// What [`import_moves`] would write, each move's save and the card's save
/// it replaces, nothing written.
pub fn preview_moves(src: &Path, card: &Path, take: Take, moves: &[Move]) -> Result<Vec<Brought>, CardError> {
    let lone = Saves::of(src, take)?.slots();
    placed(card, &chosen(&lone, moves)?)
}

/// Copy the `.hack` saves of `src` (see [`find_saves`]) that `take` takes
/// onto the card directory `card`, each save directory whole; one it
/// replaces is moved to `card`'s sibling `backup-<secs>` first. With no
/// save directory, lone slot files (`dhdata01`-`12`, the file or a
/// directory of them) go into their own slots ([`import_slots`]).
pub fn import(src: &Path, card: &Path, take: Take) -> Result<Imported, CardError> {
    let saves = Saves::of(src, take)?;
    let brought = saves.brought(card)?;
    let backup = backup_beside(card);
    match &saves {
        Saves::Dirs(found) => import_dirs(card, found, &backup)?,
        Saves::Slots(lone) => import_slots(card, &lone.iter().map(|l| (l, l.slot)).collect::<Vec<_>>(), &backup)?,
    }
    Ok(Imported { brought, backup: backup.is_dir().then_some(backup) })
}

/// The chosen saves of `src` into the chosen slots of the card directory
/// `card` ([`Move`]: part, source slot, target slot), their index records
/// rebuilt; each used slot written over is copied to a `backup-<secs>`
/// beside the card first, with the index, and every slot not chosen is
/// left as it was.
pub fn import_moves(src: &Path, card: &Path, take: Take, moves: &[Move]) -> Result<Imported, CardError> {
    let lone = Saves::of(src, take)?.slots();
    let writes = chosen(&lone, moves)?;
    let brought = placed(card, &writes)?;
    let backup = backup_beside(card);
    import_slots(card, &writes, &backup)?;
    Ok(Imported { brought, backup: backup.is_dir().then_some(backup) })
}

/// The 16-bit sum of a slot file's bytes, as its index record keeps it.
fn byte_sum(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0u16, |s, &c| s.wrapping_add(u16::from(c)))
}

/// Not the game's: how many kinds of item Elf's Haven keeps past the places
/// of the save in slot `slot` (`piney_rules::haven`).
pub fn kept_beside(card: &Path, part: Volume, slot: usize) -> usize {
    let path = card.join(own_dir_name(part)).join(slot_file_name(slot));
    let read = fs::read(&path).ok().and_then(|b| piney_rules::sidecar::read(sides_at(&path, slot).first()?, &b));
    read.map_or(0, |r| r.beside.kinds())
}

/// The slot file `bytes` with the mods' own rows by the numbers they have
/// now, and those that are not there (`piney_data::save::Rows`); `side` is
/// what lies beside it.
fn put_right(part: Volume, side: Option<&Side>, mut bytes: Vec<u8>) -> Vec<u8> {
    let read = side.and_then(|s| piney_rules::sidecar::read(s, &bytes)).filter(|r| !r.rows.is_empty());
    if let Some((read, mut save)) = read.zip(SaveData::from_bytes(&bytes).ok()) {
        read.put_right(&mut save, piney_data::edits::names(part));
        for (to, from) in bytes.iter_mut().zip(save.record()) {
            *to = *from;
        }
    }
    bytes
}

/// Slot `slot` (0-11) of part `part` on the card directory `card`, read to
/// be edited: the slot file, when the index marks it used and its sum is the
/// one the load checks (over the part's size, or over a longer Infection file
/// whole, as `ccSaveSys`'s load in `savesys` takes it). It is as it was
/// written but for the rows of mods, which have the numbers of the mods in
/// use now, as a load gives them.
pub fn read_save(card: &Path, part: Volume, slot: usize) -> Result<Vec<u8>, CardError> {
    let rec = record(&card_index(card, part), slot).ok_or(CardError::Empty { part, slot })?;
    let path = card.join(own_dir_name(part)).join(slot_file_name(slot));
    let bytes = fs::read(&path).map_err(|e| CardError::file(&path, e))?;
    let size = slot_size(part);
    if bytes.len() < size {
        return Err(CardError::Short { part, slot, len: bytes.len() });
    }
    let full = piney_data::save::FULL;
    let sums = byte_sum(&bytes[..size]) == rec.sum || (bytes.len() >= full && byte_sum(&bytes[..full]) == rec.sum);
    if !sums {
        return Err(CardError::Sum { part, slot });
    }
    Ok(put_right(part, sides_at(&path, slot).first(), bytes))
}

/// What [`rewrite_slot`] wrote: the slot's new index record, and the
/// `backup-<secs>` folder holding the slot file and the index as they were.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rewritten {
    pub record: SaveDataInfo,
    pub backup: PathBuf,
}

/// An edited save written back into slot `slot` of part `part`: the slot
/// file and the index first copied to a `backup-<secs>` beside the card,
/// then the slot written and its index record rebuilt from the new bytes
/// ([`slot_record`]), so the load screens show its new name, level and play
/// time and the load's sum check passes. The other records are kept; the
/// slot's rules sidecar (or 0.1.13's) is backed up too and bound to the
/// new bytes.
pub fn rewrite_slot(card: &Path, part: Volume, slot: usize, bytes: &[u8]) -> Result<Rewritten, CardError> {
    let err = CardError::file;
    if slot >= INFO_COUNT {
        return Err(CardError::NoSlot { part, slot });
    }
    let rec = slot_record(bytes)?;
    let dir_name = own_dir_name(part);
    let dir = card.join(dir_name);
    let (slot_path, index_path) = (dir.join(slot_file_name(slot)), dir.join(dir_name));
    let mut index = fs::read(&index_path).map_err(|e| err(&index_path, e))?;
    index.resize(INDEX_SIZE, 0);
    let side_paths = beside_file_names(slot).map(|n| dir.join(n));
    let backup = backup_beside(card);
    let kept = backup.join(dir_name);
    fs::create_dir_all(&kept).map_err(|e| err(&kept, e))?;
    for p in [&slot_path, &index_path].into_iter().chain(&side_paths).filter(|p| p.is_file()) {
        let to = kept.join(p.file_name().unwrap_or_default());
        fs::copy(p, &to).map_err(|e| err(p, e))?;
    }
    // The sidecars stay the save's: bound to the new bytes.
    let old = fs::read(&slot_path).map_err(|e| err(&slot_path, e))?;
    let sides = sides_at(&slot_path, slot);
    let now = piney_data::edits::names(part);
    fs::write(&slot_path, bytes).map_err(|e| err(&slot_path, e))?;
    let mut stamped = false;
    for p in &side_paths {
        let side = sides.iter().find(|s| p.extension().is_some_and(|e| e == s.ext()));
        match side.and_then(|s| piney_rules::sidecar::restamp(s, &old, bytes, now)) {
            Some(s) => {
                fs::write(p, s.bytes()).map_err(|e| err(p, e))?;
                stamped = true;
            }
            None if p.is_file() => fs::remove_file(p).map_err(|e| err(p, e))?,
            None => {}
        }
    }
    // One of a mod's things can have been put in where there was none.
    let new = || piney_rules::sidecar::write(&Default::default(), &Default::default(), &Rows::default(), now, bytes);
    if let Some(side) = (!stamped).then(new).flatten() {
        let p = dir.join(beside_file_name(slot));
        fs::write(&p, side).map_err(|e| err(&p, e))?;
    }
    index[slot * INFO_SIZE..(slot + 1) * INFO_SIZE].copy_from_slice(&rec);
    fs::write(&index_path, &index).map_err(|e| err(&index_path, e))?;
    Ok(Rewritten { record: SaveDataInfo::from_bytes(&rec), backup })
}

/// Slot `slot` of part `part` put back as [`rewrite_slot`] found it, from
/// its `backup` folder: the slot file, its sidecars (none if it had none)
/// and the slot's index record as they were; the other records as they
/// are now.
pub fn restore_slot(card: &Path, part: Volume, slot: usize, backup: &Path) -> Result<SaveDataInfo, CardError> {
    let err = CardError::file;
    let dir_name = own_dir_name(part);
    let (kept, dir) = (backup.join(dir_name), card.join(dir_name));
    let old_slot = kept.join(slot_file_name(slot));
    let bytes = fs::read(&old_slot).map_err(|e| err(&old_slot, e))?;
    let old_index = fs::read(kept.join(dir_name)).map_err(|e| err(&kept.join(dir_name), e))?;
    let old = old_index
        .get(slot * INFO_SIZE..(slot + 1) * INFO_SIZE)
        .ok_or_else(|| CardError::ShortBackup(backup.to_path_buf()))?;
    let index_path = dir.join(dir_name);
    let mut index = fs::read(&index_path).map_err(|e| err(&index_path, e))?;
    index.resize(INDEX_SIZE, 0);
    let slot_path = dir.join(slot_file_name(slot));
    fs::write(&slot_path, &bytes).map_err(|e| err(&slot_path, e))?;
    for name in beside_file_names(slot) {
        let (old_side, side_path) = (kept.join(&name), dir.join(&name));
        if old_side.is_file() {
            fs::copy(&old_side, &side_path).map_err(|e| err(&old_side, e))?;
        } else if side_path.is_file() {
            fs::remove_file(&side_path).map_err(|e| err(&side_path, e))?;
        }
    }
    index[slot * INFO_SIZE..(slot + 1) * INFO_SIZE].copy_from_slice(old);
    fs::write(&index_path, &index).map_err(|e| err(&index_path, e))?;
    Ok(SaveDataInfo::from_bytes(old))
}

/// A memory card kept in memory, in MEMORY CARD slot 1 (slot 2 empty):
/// formatted, with room, and the game's save directory (its index and the
/// twelve slot files) when `dir` is set. The default is such a card with no
/// Infection save: the boot check passes, the load screen says there is no
/// saved data. The runtime gives the title the card the desktop saves to
/// ([`FilesCard`]) instead.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct MemCard {
    pub dir: bool,
    #[serde(with = "piney_data::keyed::array")]
    pub index: [u8; INDEX_SIZE],
    pub slots: Vec<Vec<u8>>,
    /// The slot files' size `make_dir` writes (Infection's by default).
    pub slot_size: usize,
    /// Not the game's: the rules' sidecars, by slot.
    #[serde(default)]
    pub beside: std::collections::BTreeMap<usize, Vec<u8>>,
}

impl Default for MemCard {
    fn default() -> Self {
        let slot_size = piney_data::save::SIZE;
        MemCard {
            dir: false,
            index: [0; INDEX_SIZE],
            slots: vec![vec![0; slot_size]; INFO_COUNT],
            slot_size,
            beside: Default::default(),
        }
    }
}

impl MemoryCard for MemCard {
    fn state(&self) -> Option<CardState> {
        Some(CardState::Mem(Box::new(self.clone())))
    }

    fn check_port(&mut self, port: i32) -> PortState {
        match (port, self.dir) {
            (0, true) => PortState::Ready,
            (0, false) => PortState::NoDirectory,
            _ => PortState::NoCard,
        }
    }

    /// One directory: `vol` is not told apart.
    fn read_index(&mut self, port: i32, _vol: i32) -> Option<Vec<u8>> {
        (port == 0 && self.dir).then(|| self.index.to_vec())
    }

    fn write_index(&mut self, port: i32, index: &[u8; INDEX_SIZE]) -> bool {
        let ok = port == 0 && self.dir;
        if ok {
            self.index = *index;
        }
        ok
    }

    fn write_slot(&mut self, port: i32, slot: usize, data: &[u8]) -> bool {
        let ok = port == 0 && self.dir && slot < INFO_COUNT;
        if ok {
            self.slots[slot] = data.to_vec();
        }
        ok
    }

    fn format(&mut self, port: i32) -> bool {
        port == 0
    }

    fn make_dir(&mut self, port: i32) -> Result<(), MakeDirFault> {
        if port != 0 {
            return Err(MakeDirFault::NoDirectory);
        }
        self.dir = true;
        self.index = [0; INDEX_SIZE];
        self.slots = vec![vec![0; self.slot_size]; INFO_COUNT];
        Ok(())
    }

    /// One directory: `vol` is not told apart.
    fn read_slot(&mut self, port: i32, slot: usize, _vol: i32, size: usize) -> Option<Vec<u8>> {
        if port != 0 || !self.dir {
            return None;
        }
        self.slots.get(slot).filter(|b| b.len() >= size).map(|b| b[..size].to_vec())
    }

    fn write_beside(&mut self, port: i32, slot: usize, data: Option<&[u8]>) -> bool {
        let ok = port == 0 && self.dir && slot < INFO_COUNT;
        if ok {
            match data {
                Some(b) => self.beside.insert(slot, b.to_vec()),
                None => self.beside.remove(&slot),
            };
        }
        ok
    }

    fn read_beside(&mut self, port: i32, slot: usize, _vol: i32) -> Option<Side> {
        (port == 0 && self.dir).then(|| self.beside.get(&slot).cloned().map(Side::Rules)).flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An edited slot written back: the slot and the index kept in a
    /// backup first, the slot's record rebuilt from the new bytes (the
    /// game's index check passes), the other records kept; a Revert puts
    /// the slot and its record back. A slot whose sum is wrong is not read.
    #[test]
    fn an_edited_slot_is_written_with_its_record() {
        if !tables(&[Volume::Inf]) {
            return;
        }
        let root = scratch("piney-rewrite");
        let card = root.join("memcard").join("slot1");
        let dir = own_dir_name(Volume::Inf);
        let (kite, mia) = (inf_save("Kite", 34, 60), inf_save("Mia", 12, 60));
        inf_dir(&card.join(dir), &[(0, &kite), (4, &mia)]);
        let index_before = fs::read(card.join(dir).join(dir)).unwrap();
        assert_eq!(read_save(&card, Volume::Inf, 0).unwrap(), kite);
        assert!(matches!(read_save(&card, Volume::Inf, 1), Err(CardError::Empty { slot: 1, .. })));
        let edited = inf_save("Haseo", 99, 7200);
        let done = rewrite_slot(&card, Volume::Inf, 0, &edited).unwrap();
        assert_eq!(done.record, SaveDataInfo::from_bytes(&slot_record(&edited).unwrap()));
        assert_eq!(fs::read(done.backup.join(dir).join("dhdata01")).unwrap(), kite);
        assert_eq!(fs::read(done.backup.join(dir).join(dir)).unwrap(), index_before);
        assert_eq!(read_save(&card, Volume::Inf, 0).unwrap(), edited);
        let index: [u8; INDEX_SIZE] = fs::read(card.join(dir).join(dir)).unwrap().try_into().unwrap();
        assert!(crate::card::savesys::check_right_info(&index));
        assert_eq!(index[INFO_SIZE..], index_before[INFO_SIZE..], "the other records kept");
        assert_eq!(slots(&card, Volume::Inf)[0].map(|r| named(&r)), Some("Haseo (level 99)".into()));
        assert_eq!(named(&restore_slot(&card, Volume::Inf, 0, &done.backup).unwrap()), "Kite (level 34)");
        assert_eq!(fs::read(card.join(dir).join(dir)).unwrap(), index_before);
        assert_eq!(read_save(&card, Volume::Inf, 0).unwrap(), kite);
        fs::write(card.join(dir).join("dhdata05"), inf_save("Mia", 13, 60)).unwrap();
        assert!(matches!(read_save(&card, Volume::Inf, 4), Err(CardError::Sum { slot: 4, .. })));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn port_state_codes_round_trip() {
        for c in -1..=4 {
            assert_eq!(PortState::from_code(c).map(PortState::code), Some(c));
        }
        assert_eq!(PortState::from_code(5), None);
        assert_eq!(slot_file_name(0), "dhdata01");
        assert_eq!(slot_file_name(11), "dhdata12");
    }

    /// A disc names its own save directory as every later disc of its
    /// region does (Infection's names for the later ones are
    /// placeholders), so the discs had name every save the volumes played
    /// can read.
    #[test]
    fn later_discs_name_each_save_directory_alike() {
        // The save folder names are in the parts' tables: none without them (CI).
        if !Volume::AMERICAN.into_iter().all(piney_data::store::has_tables) {
            return;
        }
        assert_eq!(dir_name(Volume::Inf, 2), "BASLUS-00001DOTHACK");
        for v in Volume::PLAYED {
            for w in v.region().played().filter(|&w| w.number() >= v.number()) {
                assert_eq!(dir_name(w, v.number()), own_dir_name(v), "{w} on {v}");
            }
        }
    }

    #[test]
    fn files_card_layout() {
        // The save folder names are in the parts' tables: none without them (CI).
        if ![Volume::Inf].into_iter().all(piney_data::store::has_tables) {
            return;
        }
        let root = std::env::temp_dir().join(format!("piney-card-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mut c = FilesCard::slot1(Volume::Inf, &root);
        assert_eq!(c.check_port(0), PortState::NoCard);
        assert_eq!(c.check_port(1), PortState::NoCard);
        fs::create_dir_all(&root).unwrap();
        assert_eq!(c.check_port(0), PortState::NoDirectory);
        assert!(c.read_index(0, 1).is_none());
        assert!(!c.write_index(0, &[0; INDEX_SIZE]));
        assert!(c.make_dir(0).is_ok());
        assert_eq!(c.check_port(0), PortState::Ready);
        assert_eq!(c.read_index(0, 1), Some(vec![0; INDEX_SIZE]));
        let size = slot_size(Volume::Inf);
        assert!(c.write_slot(0, 11, &vec![7; size]));
        assert_eq!(fs::read(root.join("BASLUS-20267DOTHACK").join("dhdata12")).unwrap(), vec![7; size]);
        assert_eq!(c.read_slot(0, 11, 1, size), Some(vec![7; size]));
        assert_eq!(c.read_slot(1, 11, 1, size), None);
        fs::remove_dir_all(&root).unwrap();
    }

    /// A scratch folder under the target directory, made empty.
    fn scratch(name: &str) -> PathBuf {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    /// The backup folder beside `card`, if one was made.
    fn backup_of(card: &Path) -> Option<PathBuf> {
        fs::read_dir(card.parent()?)
            .ok()?
            .filter_map(Result::ok)
            .find(|e| e.file_name().to_string_lossy().starts_with("backup-"))
            .map(|e| e.path())
    }

    /// A PCSX2 save imported onto the port's card: a folder card's save
    /// directory copied whole but for PCSX2's own `_pcsx2_index`, the
    /// directory it replaces moved to a `backup-` beside the card; one
    /// exported save directory given on its own works the same; a folder
    /// with no .hack save is refused.
    #[test]
    fn a_pcsx2_save_imports() {
        // The save folder names are in the parts' tables: none without them (CI).
        if ![Volume::Inf].into_iter().all(piney_data::store::has_tables) {
            return;
        }
        let root = scratch("piney-import");
        let (src, card) = (root.join("pcsx2"), root.join("memcard").join("slot1"));
        let dir = own_dir_name(Volume::Inf);
        fs::create_dir_all(src.join(dir)).unwrap();
        fs::write(src.join(dir).join("dhdata01"), [1u8; 64]).unwrap();
        fs::write(src.join(dir).join("_pcsx2_index"), b"{}").unwrap();
        fs::create_dir_all(card.join(dir)).unwrap();
        fs::write(card.join(dir).join("dhdata01"), [9u8; 8]).unwrap();
        let all = Take::All { hint: None };
        let done = import(&src, &card, all).unwrap();
        let inf = Brought { part: Volume::Inf, slot: None, saves: 0, replaces: 0 };
        assert_eq!(done.brought, std::slice::from_ref(&inf));
        assert_eq!(fs::read(card.join(dir).join("dhdata01")).unwrap(), vec![1u8; 64]);
        assert!(!card.join(dir).join("_pcsx2_index").exists());
        let backup = backup_of(&card).expect("the replaced save kept");
        assert_eq!(done.backup.as_deref(), Some(backup.as_path()));
        assert_eq!(fs::read(backup.join(dir).join("dhdata01")).unwrap(), vec![9u8; 8]);
        assert_eq!(import(&src.join(dir), &card, all).unwrap().brought, [inf]);
        assert!(import(&root.join("memcard"), &root.join("other"), all).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    /// A save directory's index with `slots` marked used.
    fn index_with(slots: &[usize]) -> Vec<u8> {
        let mut index = vec![0u8; INDEX_SIZE];
        for &s in slots {
            index[s * INFO_SIZE] = 1;
        }
        index
    }

    /// A `.ps2` card holding Infection's and Mutation's saves: the preview
    /// counts each part's saves and those of the card's it replaces, nothing
    /// written; one part taken alone leaves the other as it was; a part the
    /// card does not hold is refused; nothing is backed up when nothing was
    /// there.
    #[test]
    fn a_card_image_imports_by_part() {
        // The save folder names are in the parts' tables: none without them (CI).
        if ![Volume::Inf, Volume::Mut].into_iter().all(piney_data::store::has_tables) {
            return;
        }
        let root = scratch("piney-image");
        let card = root.join("memcard").join("slot1");
        let (inf, mutation) = (own_dir_name(Volume::Inf), own_dir_name(Volume::Mut));
        let dir = |name: &'static str, used: &[usize], fill: u8| {
            (name, vec![(name, index_with(used)), ("dhdata01", vec![fill; 0x8d84]), ("icon.sys", vec![fill; 964])])
        };
        let image = piney_data::ps2card::image(&[dir(inf, &[0, 2, 5], 1), dir(mutation, &[0], 2)], true).unwrap();
        let src = root.join("Mcd001.ps2");
        fs::write(&src, image).unwrap();
        let all = Take::All { hint: None };
        let held = preview(&src, &card, all).unwrap();
        let b = |part, saves, replaces| Brought { part, slot: None, saves, replaces };
        assert_eq!(held, [b(Volume::Inf, 3, 0), b(Volume::Mut, 1, 0)]);
        assert!(!card.exists(), "a preview writes nothing");
        let done = import(&src, &card, Take::Part(Volume::Inf)).unwrap();
        assert_eq!((done.brought, done.backup), (vec![b(Volume::Inf, 3, 0)], None));
        assert_eq!(fs::read(card.join(inf).join("dhdata01")).unwrap(), vec![1u8; 0x8d84]);
        assert!(!card.join(mutation).exists());
        assert_eq!(preview(&src, &card, all).unwrap(), [b(Volume::Inf, 3, 3), b(Volume::Mut, 1, 0)]);
        let e = preview(&src, &card, Take::Part(Volume::Out)).unwrap_err();
        assert!(e.to_string().ends_with("no save of .hack//Outbreak"), "{e}");
        let done = import(&src, &card, Take::Part(Volume::Inf)).unwrap();
        assert!(done.backup.is_some_and(|b| b.join(inf).join(inf).is_file()));
        let _ = fs::remove_dir_all(&root);
    }

    /// A slot file given alone (a player's `dhdata12`): written into its
    /// volume's directory with its index record rebuilt as the save writes
    /// it, so the load screen sees it used; the other slots' records kept.
    /// A later part's size needs the volume (a hint, or the part taken);
    /// one of no save's size is refused; an Infection slot is not taken as
    /// a later part's.
    #[test]
    fn a_lone_slot_imports_with_its_record() {
        // The save folder names are in the parts' tables: none without them (CI).
        if ![Volume::Inf, Volume::Mut, Volume::Out].into_iter().all(piney_data::store::has_tables) {
            return;
        }
        let root = scratch("piney-lone");
        let card = root.join("memcard").join("slot1");
        let mut save = piney_data::save::SaveData::new();
        save.bytes_mut()[..5].copy_from_slice(b"Kite\0");
        let lone = root.join("dhdata12");
        fs::write(&lone, save.bytes()).unwrap();
        let all = Take::All { hint: None };
        let slot = |part, replaces| vec![(part, Some((11, 11)), 1, replaces)];
        assert_eq!(seen(&import(&lone, &card, all).unwrap().brought), slot(Volume::Inf, 0));
        let mut c = FilesCard::slot1(Volume::Inf, &card);
        let index: [u8; INDEX_SIZE] = c.read_index(0, 1).unwrap().try_into().unwrap();
        assert!(crate::card::savesys::check_right_info(&index));
        let r = SaveDataInfo::from_bytes(&index[11 * INFO_SIZE..]);
        assert_eq!((r.status, r.name(), r.sum), (1, &b"Kite"[..], save.sum()));
        assert!((0..11).all(|s| index[s * INFO_SIZE] == 0), "the other slots empty");
        assert_eq!(c.read_slot(0, 11, 1, piney_data::save::SIZE).unwrap(), save.bytes().to_vec());
        assert_eq!(seen(&preview(&lone, &card, all).unwrap()), slot(Volume::Inf, 1));
        assert!(import(&lone, &card, Take::Part(Volume::Mut)).is_err(), "Infection's slot is not Mutation's");
        let later = root.join("dhdata01");
        fs::write(&later, save.record()).unwrap();
        assert!(import(&later, &card, all).is_err(), "a later part's slot needs its volume");
        let s1 = |part| vec![(part, Some((0, 0)), 1, 0)];
        let hinted = import(&later, &card, Take::All { hint: Some(Volume::Mut) }).unwrap();
        assert_eq!(seen(&hinted.brought), s1(Volume::Mut));
        assert_eq!(seen(&import(&later, &card, Take::Part(Volume::Out)).unwrap().brought), s1(Volume::Out));
        fs::write(&later, [0u8; 100]).unwrap();
        assert!(import(&later, &card, all).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    /// A Japanese card and slot file go to their own volume: a card of both
    /// regions' saves brings each to its own directory, and a lone slot is
    /// told from Infection's, of the same size, by its name's letters, and
    /// the later volumes' from Vol. 1's by their story.
    #[test]
    fn a_japanese_save_imports_as_its_own() {
        if !tables(&[Volume::Inf, Volume::InfJp, Volume::MutJp, Volume::OutJp, Volume::QuaJp]) {
            return;
        }
        let root = scratch("piney-japan");
        let card = root.join("memcard").join("slot1");
        let (inf, jp) = (own_dir_name(Volume::Inf), own_dir_name(Volume::InfJp));
        let mut save = piney_data::save::SaveData::new();
        let name = piney_data::tables::sjis::encode("カイト");
        save.bytes_mut()[..name.len()].copy_from_slice(&name);
        let dir = |name: &'static str| (name, vec![(name, index_with(&[0])), ("dhdata01", save.bytes().to_vec())]);
        let src = root.join("Mcd001.ps2");
        fs::write(&src, piney_data::ps2card::image(&[dir(inf), dir(jp)], true).unwrap()).unwrap();
        let all = Take::All { hint: None };
        let b = |part| (part, None, 1, 0);
        assert_eq!(seen(&import(&src, &card, all).unwrap().brought), [b(Volume::Inf), b(Volume::InfJp)]);
        assert_eq!(fs::read(card.join(jp).join("dhdata01")).unwrap(), save.bytes());
        let lone = root.join("dhdata03");
        fs::write(&lone, save.bytes()).unwrap();
        let done = import(&lone, &card, all).unwrap();
        assert_eq!(seen(&done.brought), [(Volume::InfJp, Some((2, 2)), 1, 0)]);
        let mut c = FilesCard::slot1(Volume::InfJp, &card);
        let index = c.read_index(0, 1).unwrap();
        let r = SaveDataInfo::from_bytes(&index[2 * INFO_SIZE..]);
        assert_eq!((r.status, piney_data::tables::sjis::decode(r.name())), (1, "カイト".to_string()));
        // A later volume's first event begun: that one's, whatever row asks
        // for it.
        for (event, volume) in [(101, Volume::MutJp), (201, Volume::OutJp), (301, Volume::QuaJp)] {
            save.set_event_flag(event, 1);
            fs::write(&lone, save.bytes()).unwrap();
            assert_eq!(seen(&import(&lone, &card, all).unwrap().brought), [(volume, Some((2, 2)), 1, 0)]);
            assert!(import(&lone, &card, Take::Part(Volume::InfJp)).is_err());
        }
        let _ = fs::remove_dir_all(&root);
    }

    /// What brought lists, in a form a check spells: part, (from, to),
    /// saves, replaces.
    type Seen = (Volume, Option<(usize, usize)>, usize, usize);

    fn seen(brought: &[Brought]) -> Vec<Seen> {
        brought.iter().map(|b| (b.part, b.slot.map(|m| (m.from, m.to)), b.saves, b.replaces)).collect()
    }

    /// Whether the parts' tables (their save directories' names) are had:
    /// without them (CI) a check that names the directories returns early.
    fn tables(parts: &[Volume]) -> bool {
        parts.iter().all(|&v| piney_data::store::has_tables(v))
    }

    /// Infection's save of `name` at `level`, played `secs` seconds.
    fn inf_save(name: &str, level: u8, secs: i32) -> Vec<u8> {
        use piney_data::save::offset;
        let mut save = piney_data::save::SaveData::new();
        save.bytes_mut()[..name.len() + 1].copy_from_slice(format!("{name}\0").as_bytes());
        save.set_u8(offset::SPC_PARAM + offset::SPC_LEVEL, level);
        save.set_i32(offset::PLAY_TIME, secs * 60);
        save.bytes().to_vec()
    }

    /// An Infection save directory at `dir` holding `saves` by slot, its
    /// index made as the game makes it.
    fn inf_dir(dir: &Path, saves: &[(usize, &[u8])]) {
        fs::create_dir_all(dir).unwrap();
        let mut index = vec![0u8; INDEX_SIZE];
        for s in 0..INFO_COUNT {
            fs::write(dir.join(slot_file_name(s)), vec![0u8; piney_data::save::SIZE]).unwrap();
        }
        for &(s, bytes) in saves {
            fs::write(dir.join(slot_file_name(s)), bytes).unwrap();
            index[s * INFO_SIZE..(s + 1) * INFO_SIZE].copy_from_slice(&slot_record(bytes).unwrap());
        }
        let name = own_dir_name(Volume::Inf);
        fs::write(dir.join(name), index).unwrap();
    }

    /// A PCSX2 folder card with Kite in slot 1 and Orca in slot 3: both
    /// offered with their names, levels and play times; Orca brought into
    /// the port's empty card at slot 3 makes the save directory, writes
    /// dhdata03 as it was and rebuilds its record, leaves the other slots
    /// empty and backs nothing up; Kite brought into slot 8, a different
    /// number, lands there with its own record and Orca kept.
    #[test]
    fn saves_move_into_empty_slots() {
        if !tables(&[Volume::Inf]) {
            return;
        }
        let root = scratch("piney-move-empty");
        let (src, card) = (root.join("pcsx2"), root.join("memcard").join("slot1"));
        let dir = own_dir_name(Volume::Inf);
        let (kite, orca) = (inf_save("Kite", 34, 3600), inf_save("Orca", 50, 7200));
        inf_dir(&src.join(dir), &[(0, &kite), (2, &orca)]);
        let offered = offered(&src, Take::Part(Volume::Inf)).unwrap();
        let shown: Vec<_> = offered.iter().map(|o| (o.slot, named(&o.info), o.info.playtime)).collect();
        assert_eq!(shown, [(0, "Kite (level 34)".into(), 216_000), (2, "Orca (level 50)".into(), 432_000)]);
        assert_eq!(slots(&card, Volume::Inf), [None; INFO_COUNT]);
        let orca_in = [Move { part: Volume::Inf, from: 2, to: 2 }];
        let seen_orca = vec![(Volume::Inf, Some((2, 2)), 1, 0)];
        assert_eq!(seen(&preview_moves(&src, &card, Take::Part(Volume::Inf), &orca_in).unwrap()), seen_orca);
        assert!(!card.exists(), "a preview writes nothing");
        let done = import_moves(&src, &card, Take::Part(Volume::Inf), &orca_in).unwrap();
        assert_eq!((seen(&done.brought), done.backup), (seen_orca, None));
        assert_eq!(done.brought[0].said(), "Orca (level 50) in Infection slot 3");
        assert_eq!(fs::read(card.join(dir).join("dhdata03")).unwrap(), orca);
        let port = slots(&card, Volume::Inf);
        assert_eq!(port[2], Some(SaveDataInfo::from_bytes(&slot_record(&orca).unwrap())));
        assert_eq!(port.iter().filter(|r| r.is_some()).count(), 1, "only the slot chosen");
        let kite_in = [Move { part: Volume::Inf, from: 0, to: 7 }];
        let done = import_moves(&src, &card, Take::Part(Volume::Inf), &kite_in).unwrap();
        assert_eq!(done.brought[0].said(), "Kite (level 34) from slot 1 into Infection slot 8");
        assert_eq!(done.backup, None);
        assert_eq!(fs::read(card.join(dir).join("dhdata08")).unwrap(), kite);
        assert_eq!(fs::read(card.join(dir).join("dhdata01")).unwrap(), vec![0u8; piney_data::save::SIZE]);
        let port = slots(&card, Volume::Inf);
        assert_eq!(
            port.map(|r| r.map(|r| r.name().to_vec())),
            std::array::from_fn(|s| match s {
                2 => Some(b"Orca".to_vec()),
                7 => Some(b"Kite".to_vec()),
                _ => None,
            })
        );
        let mut c = FilesCard::slot1(Volume::Inf, &card);
        let index: [u8; INDEX_SIZE] = c.read_index(0, 1).unwrap().try_into().unwrap();
        assert!(crate::card::savesys::check_right_info(&index), "the game reads the index");
        let _ = fs::remove_dir_all(&root);
    }

    /// The port's card holding BlackRose in slot 1 and Mia in slot 5: Kite
    /// brought over slot 1 is said to replace BlackRose, her slot file and
    /// the index are copied to a backup beside the card first, Mia's slot
    /// and record stay as they were, and slot 1's record is Kite's. Moves
    /// naming no save, no slot, or one slot twice are refused, nothing
    /// written. The whole-directory import still moves the folder aside.
    #[test]
    fn a_move_over_a_used_slot_keeps_the_old_save() {
        if !tables(&[Volume::Inf]) {
            return;
        }
        let root = scratch("piney-move-over");
        let (src, card) = (root.join("pcsx2"), root.join("memcard").join("slot1"));
        let dir = own_dir_name(Volume::Inf);
        let (kite, orca) = (inf_save("Kite", 34, 60), inf_save("Orca", 50, 60));
        let (rose, mia) = (inf_save("BlackRose", 20, 60), inf_save("Mia", 12, 60));
        inf_dir(&src.join(dir), &[(0, &kite), (2, &orca)]);
        inf_dir(&card.join(dir), &[(0, &rose), (4, &mia)]);
        let index_before = fs::read(card.join(dir).join(dir)).unwrap();
        let take = Take::Part(Volume::Inf);
        let over = [Move { part: Volume::Inf, from: 0, to: 0 }];
        let said = preview_moves(&src, &card, take, &over).unwrap();
        assert_eq!(seen(&said), [(Volume::Inf, Some((0, 0)), 1, 1)]);
        assert_eq!(said[0].slot.and_then(|m| m.over).map(|r| named(&r)), Some("BlackRose (level 20)".into()));
        for bad in [
            vec![Move { part: Volume::Inf, from: 1, to: 1 }],
            vec![Move { part: Volume::Inf, from: 0, to: 12 }],
            vec![Move { part: Volume::Inf, from: 0, to: 3 }, Move { part: Volume::Inf, from: 2, to: 3 }],
            vec![],
        ] {
            assert!(import_moves(&src, &card, take, &bad).is_err(), "{bad:?}");
        }
        assert!(backup_of(&card).is_none(), "nothing written for a refused move");
        let done = import_moves(&src, &card, take, &over).unwrap();
        let backup = done.backup.expect("BlackRose kept");
        assert_eq!(fs::read(backup.join(dir).join("dhdata01")).unwrap(), rose);
        assert_eq!(fs::read(backup.join(dir).join(dir)).unwrap(), index_before);
        assert!(!backup.join(dir).join("dhdata05").exists(), "only the slot written over");
        assert_eq!(fs::read(card.join(dir).join("dhdata01")).unwrap(), kite);
        assert_eq!(fs::read(card.join(dir).join("dhdata05")).unwrap(), mia);
        let index_after = fs::read(card.join(dir).join(dir)).unwrap();
        assert_eq!(index_after[INFO_SIZE..], index_before[INFO_SIZE..], "the other records kept");
        assert_eq!(slots(&card, Volume::Inf)[0].map(|r| named(&r)), Some("Kite (level 34)".into()));
        // Everything: the port's folder moved aside whole, the card's in its place.
        let all = import(&src, &card, take).unwrap();
        assert_eq!(seen(&all.brought), [(Volume::Inf, None, 2, 2)]);
        let aside = all.backup.expect("the folder kept");
        assert_ne!(aside, backup);
        assert_eq!(fs::read(aside.join(dir).join("dhdata05")).unwrap(), mia);
        assert_eq!(slots(&card, Volume::Inf).map(|r| r.is_some()), std::array::from_fn(|s| s == 0 || s == 2));
        let _ = fs::remove_dir_all(&root);
    }

    /// 0.1.13's no-cheese memory of one dungeon and its sidecar beside
    /// `bytes`' slot, as 0.1.13 wrote it.
    fn sidecar(seed: u32, bytes: &[u8]) -> Vec<u8> {
        let key = serde_json::json!({"server": 0, "words": [1, 2, 3], "dungeon": 0, "seed": seed});
        let dungeons = serde_json::json!([{"key": key, "standing": null, "rooms": []}]);
        piney_rules::sidecar::legacy(dungeons, bytes)
    }

    /// The no-cheese sidecar goes where its save goes: a lone slot brought
    /// in carries the source's (into whatever slot), a slot written over
    /// has its own kept in the backup and removed, the save editor binds it
    /// to the edited bytes and its undo puts the old one back, and a pad
    /// log's card holds it. (0.1.13's `.nocheese`, as cards keep them.)
    #[test]
    fn a_sidecar_goes_with_its_save() {
        if !tables(&[Volume::Inf]) {
            return;
        }
        let root = scratch("piney-sidecar");
        let (src, card) = (root.join("pcsx2"), root.join("memcard").join("slot1"));
        let dir = own_dir_name(Volume::Inf);
        let (kite, orca) = (inf_save("Kite", 34, 60), inf_save("Orca", 50, 60));
        let (rose, mia) = (inf_save("BlackRose", 20, 60), inf_save("Mia", 12, 60));
        inf_dir(&src.join(dir), &[(0, &kite), (2, &orca)]);
        inf_dir(&card.join(dir), &[(0, &rose), (4, &mia)]);
        let side = |at: &Path, slot: usize| at.join(dir).join(legacy_beside_file_name(slot));
        fs::write(side(&src, 0), sidecar(1, &kite)).unwrap();
        fs::write(side(&card, 0), sidecar(2, &rose)).unwrap();
        fs::write(side(&card, 4), sidecar(3, &mia)).unwrap();
        assert!(save_files(&card).contains(&Path::new(dir).join("dhdata01.nocheese")), "a pad log's card");
        let take = Take::Part(Volume::Inf);
        let moves = [Move { part: Volume::Inf, from: 0, to: 0 }, Move { part: Volume::Inf, from: 2, to: 4 }];
        let done = import_moves(&src, &card, take, &moves).unwrap();
        let backup = done.backup.expect("the saves written over kept");
        assert_eq!(fs::read(side(&card, 0)).unwrap(), sidecar(1, &kite), "Kite's came with him");
        assert!(!side(&card, 4).exists(), "Orca had none: Mia's is not his");
        assert_eq!(fs::read(side(&backup, 0)).unwrap(), sidecar(2, &rose));
        assert_eq!(fs::read(side(&backup, 4)).unwrap(), sidecar(3, &mia));
        let mut c = FilesCard::slot1(Volume::Inf, &card);
        let read = c.read_beside(0, 0, 1).unwrap();
        assert!(piney_rules::sidecar::read(&read, &kite).is_some(), "the load takes it");
        // The editor: bound to the new bytes, the old one backed up; undone.
        let edited = inf_save("Haseo", 99, 7200);
        let done = rewrite_slot(&card, Volume::Inf, 0, &edited).unwrap();
        assert_eq!(fs::read(side(&card, 0)).unwrap(), sidecar(1, &edited));
        assert_eq!(fs::read(side(&done.backup, 0)).unwrap(), sidecar(1, &kite));
        restore_slot(&card, Volume::Inf, 0, &done.backup).unwrap();
        assert_eq!(fs::read(side(&card, 0)).unwrap(), sidecar(1, &kite));
        // A slot with none edited and undone: still none.
        let done = rewrite_slot(&card, Volume::Inf, 4, &inf_save("Orca", 51, 60)).unwrap();
        assert!(!side(&card, 4).exists() && !side(&done.backup, 4).exists());
        restore_slot(&card, Volume::Inf, 4, &done.backup).unwrap();
        assert!(!side(&card, 4).exists());
        let _ = fs::remove_dir_all(&root);
    }

    /// The port's own `.rules` goes the same ways, and a save writes it in
    /// place of 0.1.13's (which goes).
    #[test]
    fn a_rules_sidecar_goes_with_its_save() {
        if !tables(&[Volume::Inf]) {
            return;
        }
        let root = scratch("piney-rules-sidecar");
        let (src, card) = (root.join("pcsx2"), root.join("memcard").join("slot1"));
        let dir = own_dir_name(Volume::Inf);
        let (kite, rose) = (inf_save("Kite", 34, 60), inf_save("BlackRose", 20, 60));
        inf_dir(&src.join(dir), &[(0, &kite)]);
        inf_dir(&card.join(dir), &[(0, &rose)]);
        let rules = |bytes: &[u8], n: u32| {
            let mut s = piney_rules::State::default();
            s.set_saved(&n);
            piney_rules::sidecar::write(
                &std::collections::BTreeMap::from([("toy", &s)]),
                &Default::default(),
                &Default::default(),
                &Default::default(),
                bytes,
            )
            .unwrap()
        };
        let side = |at: &Path, name: String| at.join(dir).join(name);
        fs::write(side(&src, beside_file_name(0)), rules(&kite, 1)).unwrap();
        fs::write(side(&card, legacy_beside_file_name(0)), sidecar(2, &rose)).unwrap();
        assert!(save_files(&src).contains(&Path::new(dir).join("dhdata01.rules")), "a pad log's card");
        let take = Take::Part(Volume::Inf);
        let done = import_moves(&src, &card, take, &[Move { part: Volume::Inf, from: 0, to: 0 }]).unwrap();
        let backup = done.backup.expect("kept");
        assert_eq!(fs::read(side(&card, beside_file_name(0))).unwrap(), rules(&kite, 1), "Kite's came");
        assert!(!side(&card, legacy_beside_file_name(0)).exists(), "BlackRose's old one went");
        assert!(side(&backup, legacy_beside_file_name(0)).is_file(), "and is kept");
        let mut c = FilesCard::slot1(Volume::Inf, &card);
        assert_eq!(c.read_beside(0, 0, 1), Some(Side::Rules(rules(&kite, 1))));
        let edited = inf_save("Haseo", 99, 7200);
        let done = rewrite_slot(&card, Volume::Inf, 0, &edited).unwrap();
        assert_eq!(fs::read(side(&card, beside_file_name(0))).unwrap(), rules(&edited, 1));
        restore_slot(&card, Volume::Inf, 0, &done.backup).unwrap();
        assert_eq!(fs::read(side(&card, beside_file_name(0))).unwrap(), rules(&kite, 1));
        // A save over a slot with 0.1.13's: the new one written, the old gone.
        fs::write(side(&card, legacy_beside_file_name(0)), sidecar(2, &kite)).unwrap();
        assert!(c.write_beside(0, 0, Some(&rules(&kite, 3))));
        assert!(!side(&card, legacy_beside_file_name(0)).exists());
        assert!(c.write_beside(0, 0, None) && !side(&card, beside_file_name(0)).exists());
        let _ = fs::remove_dir_all(&root);
    }

    /// A mod's drink that has another number than as the slot was written: the
    /// editor has it by the one of now, and so has the slot it writes, with a
    /// sidecar beside it where there was none.
    #[test]
    fn the_editor_has_a_mods_rows_as_a_load_has_them() {
        use piney_data::edits::{Edit, Said, names, use_edits};
        use piney_data::save::by_id;
        const DRINK: &str = "battle.item_r.cold-drink";
        // Of its own, since every test here has the tables of its volume.
        const V: Volume = Volume::InfJp;
        if !tables(&[V]) {
            return;
        }
        let mut edit = Edit::default();
        let row = DRINK.split('.').fold(&mut edit, |e, key| e.at(key));
        row.at("price").set(Said::Whole(1), String::new(), String::new());
        use_edits(V, edit);
        let now = names(V)[DRINK];
        let root = scratch("piney-editor-rows");
        let card = root.join("memcard").join("slot1");
        let dir = card.join(own_dir_name(V));
        let with = |id: usize, count| {
            let mut save = SaveData::from_bytes(&inf_save("Kite", 34, 60)).unwrap();
            save.set_i16(by_id::item_list(0), id as i16);
            save.set_u8(by_id::item_list(0) + 2, 10);
            save.set_u8(by_id::item_list(0) + 3, count);
            save.bytes().to_vec()
        };
        let old = with(now + 5, 3);
        inf_dir(&dir, &[(0, &old), (4, &with(now, 1))]);
        fs::rename(dir.join(own_dir_name(Volume::Inf)), dir.join(own_dir_name(V))).unwrap();
        let side = |n: usize, slot: &[u8]| {
            let names = [(DRINK.to_string(), n), ("battle.item_r.not-his".to_string(), n + 1)].into();
            piney_rules::sidecar::write(&Default::default(), &Default::default(), &Rows::default(), &names, slot)
        };
        fs::write(dir.join(beside_file_name(0)), side(now + 5, &old).unwrap()).unwrap();
        for (slot, count) in [(0, 3), (4, 1)] {
            assert!(read_save(&card, V, slot).unwrap() == with(now, count), "slot {slot}");
            let edited = with(now, 9);
            rewrite_slot(&card, V, slot, &edited).unwrap();
            assert!(
                read_save(&card, V, slot).unwrap() == edited
                    && fs::read(dir.join(slot_file_name(slot))).unwrap() == edited
            );
            let written = fs::read(dir.join(beside_file_name(slot))).ok();
            assert!(written == side(now, &edited), "slot {slot}");
            // Without the drink there is nothing more to tell.
            rewrite_slot(&card, V, slot, &with(3, 1)).unwrap();
            assert!(!dir.join(beside_file_name(slot)).exists(), "slot {slot}");
        }
        use_edits(V, Edit::default());
        let _ = fs::remove_dir_all(&root);
    }
}
