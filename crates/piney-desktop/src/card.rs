//! The memory card seam: what `ccSaveSys::MainProccess` asks of `ccMcard`
//! (INF SLUS_202.67, mcard.cpp), as a trait the runtime implements, and a card
//! kept as plain files (`docs/formats/save.md`). Every call completes at once,
//! so the "Saving...." frames the console shows while `ccMcard` waits on
//! `sceMcSync` do not happen here (see `savesys.rs`). Each call takes the card
//! port, 0 or 1; the game always passes slot 0 of the port's multitap.

use std::fs;
use std::path::{Path, PathBuf};

use piney_data::volume::Volume;

use crate::savesys::{INDEX_SIZE, INFO_COUNT, INFO_SIZE, SaveDataInfo, slot_size};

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

/// What `ccMcard::CheckPort(port, 0)` (0x00166c50) reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

/// The memory card calls `ccSaveSys` makes, one method each. A `false` or
/// `None` is the call's failure code, which `MainProccess` turns into its
/// message.
pub trait MemoryCard {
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
    /// index; false when any of it fails (9 or 6).
    fn make_dir(&mut self, port: i32) -> bool;

    /// `ccMcard::DataRead(port, 0, slot, buf, size, vol)` (0x00166750, the
    /// loads): slot file `slot` (0-11) of volume `vol`'s directory (1-4:
    /// the disc's own, or the previous volume's), the whole file when it
    /// holds at least `size` bytes (an Infection slot may be the later
    /// volumes' 0x8d84 on a card from PCSX2); `None` when it cannot be read
    /// (DataRead returns 5). A card that only saves need not have it.
    fn read_slot(&mut self, _port: i32, _slot: usize, _vol: i32, _size: usize) -> Option<Vec<u8>> {
        None
    }
}

/// Neither port holds a card: every Data screen visit ends at "memory card
/// ... is not inserted".
#[derive(Clone, Copy, Debug, Default)]
pub struct NoCard;

impl MemoryCard for NoCard {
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

    fn make_dir(&mut self, _port: i32) -> bool {
        false
    }
}

/// Memory cards kept as directories, one per port, each holding what the
/// card's file system would for the disc's volume: the index and the twelve
/// `dhdata` slots (`docs/formats/save.md`). A port with no directory has no
/// card; a card is always formatted and roomy, so `check_port` answers `Ready`
/// when the save directory exists and `NoDirectory` otherwise. `make_dir`
/// writes the slots and the index zeroed, without `icon.sys` and the icons;
/// `format` changes nothing (it is asked only of an unformatted card).
#[derive(Clone, Debug)]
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

    fn make_dir(&mut self, port: i32) -> bool {
        let Some(d) = self.save_dir(port) else { return false };
        if fs::create_dir_all(&d).is_err() {
            return false;
        }
        let zero = vec![0u8; slot_size(self.volume)];
        (0..INFO_COUNT).all(|s| fs::write(d.join(slot_file_name(s)), &zero).is_ok())
            && fs::write(d.join(own_dir_name(self.volume)), [0u8; INDEX_SIZE]).is_ok()
    }
}

/// The volumes whose tables can be had (a build of one disc has one).
fn had() -> impl Iterator<Item = Volume> {
    Volume::ALL.into_iter().filter(|&v| piney_data::store::has_tables(v))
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
            std::iter::once(dir.join(d)).chain((0..INFO_COUNT).map(move |s| dir.join(slot_file_name(s))))
        })
        .filter(|rel| card.join(rel).is_file())
        .collect()
}

/// Which of a source's saves an import takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

/// A save directory or a lone slot an import brings, and how many of the
/// card's saves it replaces (the slots their indexes mark used).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Brought {
    pub part: Volume,
    /// The slot (0-11) of a slot file given alone; None: the directory whole.
    pub slot: Option<usize>,
    pub saves: usize,
    pub replaces: usize,
}

impl Brought {
    /// Said for a player: "Infection: 3 saves", "Mutation: slot 12".
    pub fn said(&self) -> String {
        match (self.slot, self.saves) {
            (Some(s), _) => format!("{}: slot {}", self.part.name(), s + 1),
            (None, 1) => format!("{}: 1 save", self.part.name()),
            (None, n) => format!("{}: {n} saves", self.part.name()),
        }
    }
}

/// What an import wrote, and where the saves it replaced were kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    pub brought: Vec<Brought>,
    /// The `backup-<secs>` folder beside the card, when anything was there.
    pub backup: Option<PathBuf>,
}

/// The slots an index marks used.
fn used(index: &[u8]) -> usize {
    index.as_chunks::<INFO_SIZE>().0.iter().take(INFO_COUNT).filter(|r| r[0] != 0).count()
}

/// Part `v`'s index on the card at `card`, empty when it has none.
fn card_index(card: &Path, v: Volume) -> Vec<u8> {
    let dir = own_dir_name(v);
    fs::read(card.join(dir).join(dir)).unwrap_or_default()
}

/// A save directory's files, as found in an import's source.
struct Found {
    part: Volume,
    dir: String,
    files: Vec<(String, Vec<u8>)>,
}

impl Found {
    /// The saves its index marks used (none without an index).
    fn saves(&self) -> usize {
        self.files.iter().find(|(n, _)| *n == self.dir).map_or(0, |(_, index)| used(index))
    }
}

/// The `.hack` save directories of `src`: a PCSX2 card image (`.ps2`), a
/// PCSX2 folder card (its save directories inside), or one save directory
/// exported on its own. PCSX2's own files (`_pcsx2_*`) are left out.
fn find_saves(src: &Path) -> Result<Vec<Found>, String> {
    let parts: Vec<(Volume, &str)> = had().map(|v| (v, own_dir_name(v))).collect();
    let part = |name: &str| parts.iter().find(|(_, d)| *d == name).map(|&(v, _)| v);
    let err = |e: std::io::Error| format!("{}: {e}", src.display());
    if src.is_file() {
        let card = piney_data::ps2card::Card::open(fs::read(src).map_err(err)?)
            .map_err(|e| format!("{}: {e}", src.display()))?;
        let mut out = Vec::new();
        for d in card.root().map_err(|e| e.to_string())? {
            let Some(v) = part(&d.name).filter(|_| d.is_dir()) else { continue };
            let mut files = Vec::new();
            for f in card.dir(&d).map_err(|e| e.to_string())?.into_iter().filter(|f| f.is_file()) {
                files.push((f.name.clone(), card.file(&f).map_err(|e| format!("{}/{}: {e}", d.name, f.name))?));
            }
            out.push(Found { part: v, dir: d.name, files });
        }
        return Ok(out);
    }
    let read_dir = |dir: &Path| -> Result<Vec<(String, Vec<u8>)>, String> {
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

/// Slot files given without their directory's index: `src` itself, or the
/// `dhdataNN` files of the directory `src`. Empty when there are none.
fn lone_slots(src: &Path) -> Result<Vec<(usize, Vec<u8>)>, String> {
    let err = |e: std::io::Error| format!("{}: {e}", src.display());
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if src.is_file() {
        return Ok(match slot_of(&name(src)) {
            Some(s) => vec![(s, fs::read(src).map_err(err)?)],
            None => Vec::new(),
        });
    }
    let mut out = Vec::new();
    for e in fs::read_dir(src).map_err(err)? {
        let p = e.map_err(err)?.path();
        if let (true, Some(s)) = (p.is_file(), slot_of(&name(&p))) {
            out.push((s, fs::read(&p).map_err(err)?));
        }
    }
    out.sort();
    Ok(out)
}

/// The volume a lone slot file is of: Infection's size (0x8530) is
/// Infection's; the later volumes' (0x8d84, also an Infection slot as a
/// PCSX2 export can hold it) is `hint`'s, the disc being played.
fn slot_volume(len: usize, hint: Option<Volume>) -> Result<Volume, String> {
    match len {
        n if n == piney_data::save::SIZE => Ok(Volume::Inf),
        n if n == piney_data::save::FULL => {
            hint.ok_or_else(|| "a slot of 0x8d84 bytes is a later part's: say which part's it is".to_string())
        }
        n => Err(format!("a slot of {n:#x} bytes is no .hack save")),
    }
}

/// The index record `ccSaveSys`'s save writes for a slot file's bytes
/// (`SaveDataInfo`: used, level, clear and parody flags, the player's
/// name, the sum of the file's bytes, the play time).
fn slot_record(bytes: &[u8]) -> Result<[u8; INFO_SIZE], String> {
    let save = piney_data::save::SaveData::from_bytes(bytes).map_err(|e| e.to_string())?;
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

/// A lone slot file: its part, its slot, its bytes.
struct Lone {
    part: Volume,
    slot: usize,
    bytes: Vec<u8>,
}

/// A source's saves an import takes: whole save directories, or lone slot
/// files when it has none.
enum Saves {
    Dirs(Vec<Found>),
    Slots(Vec<Lone>),
}

impl Saves {
    /// The saves of `src` that `take` takes; an error when there are none.
    fn of(src: &Path, take: Take) -> Result<Saves, String> {
        let none = |what: String| format!("{}: no {what}", src.display());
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
        let Some((_, first)) = slots.first() else { return Err(none(wanted(take))) };
        // Every slot refused: say why for the first.
        let first_part = slot_volume(first.len(), take.hint())?;
        let lone: Vec<Lone> = slots
            .into_iter()
            .filter_map(|(slot, bytes)| {
                let part = slot_volume(bytes.len(), take.hint()).ok().filter(|&v| take.wants(v))?;
                Some(Lone { part, slot, bytes })
            })
            .collect();
        match (lone.is_empty(), take) {
            (false, _) => Ok(Saves::Slots(lone)),
            (true, Take::Part(v)) => {
                Err(format!("{}: a save of {}, not of {}", src.display(), first_part.title(), v.title()))
            }
            (true, Take::All { .. }) => Err(none(wanted(take))),
        }
    }

    /// What writing them onto the card at `card` brings and replaces.
    fn brought(&self, card: &Path) -> Vec<Brought> {
        match self {
            Saves::Dirs(found) => found
                .iter()
                .map(|f| Brought {
                    part: f.part,
                    slot: None,
                    saves: f.saves(),
                    replaces: used(&card_index(card, f.part)),
                })
                .collect(),
            Saves::Slots(lone) => lone
                .iter()
                .map(|l| {
                    let was = card_index(card, l.part).get(l.slot * INFO_SIZE).is_some_and(|&s| s != 0);
                    Brought { part: l.part, slot: Some(l.slot), saves: 1, replaces: usize::from(was) }
                })
                .collect(),
        }
    }
}

/// Lone slot files onto the card: into their volume's directory (made as
/// a card's `make_dir` makes it when missing), each with its index record
/// rebuilt from it, so the load screens see them used. The directory as it
/// was is copied to `backup` first.
fn import_slots(card: &Path, lone: &[Lone], backup: &Path) -> Result<(), String> {
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    for volume in Volume::ALL {
        let mine: Vec<&Lone> = lone.iter().filter(|l| l.part == volume).collect();
        if mine.is_empty() {
            continue;
        }
        let dir_name = own_dir_name(volume);
        let dir = card.join(dir_name);
        let index_path = dir.join(dir_name);
        if dir.is_dir() {
            let to = backup.join(dir_name);
            fs::create_dir_all(&to).map_err(|e| err(&to, e))?;
            for e in fs::read_dir(&dir).map_err(|e| err(&dir, e))? {
                let p = e.map_err(|e| err(&dir, e))?.path();
                if p.is_file() {
                    fs::copy(&p, to.join(p.file_name().unwrap_or_default())).map_err(|e| err(&p, e))?;
                }
            }
        } else {
            fs::create_dir_all(&dir).map_err(|e| err(&dir, e))?;
            let zero = vec![0u8; slot_size(volume)];
            for s in 0..INFO_COUNT {
                let p = dir.join(slot_file_name(s));
                fs::write(&p, &zero).map_err(|e| err(&p, e))?;
            }
        }
        let mut index = fs::read(&index_path).unwrap_or_default();
        index.resize(INDEX_SIZE, 0);
        for l in mine {
            let p = dir.join(slot_file_name(l.slot));
            fs::write(&p, &l.bytes).map_err(|e| err(&p, e))?;
            index[l.slot * INFO_SIZE..(l.slot + 1) * INFO_SIZE].copy_from_slice(&slot_record(&l.bytes)?);
        }
        fs::write(&index_path, &index).map_err(|e| err(&index_path, e))?;
    }
    Ok(())
}

/// Whole save directories onto the card, each one it replaces moved to
/// `backup` first.
fn import_dirs(card: &Path, found: &[Found], backup: &Path) -> Result<(), String> {
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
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

/// The parts whose save directories `src` holds (a card image, a folder
/// card or one save directory), each with the saves its index marks used;
/// empty when it holds none of the parts whose tables are had.
pub fn holds(src: &Path) -> Result<Vec<(Volume, usize)>, String> {
    Ok(find_saves(src)?.iter().map(|f| (f.part, f.saves())).collect())
}

/// What [`import`] would bring from `src` onto the card directory `card`
/// and what of the card's it would replace, nothing written.
pub fn preview(src: &Path, card: &Path, take: Take) -> Result<Vec<Brought>, String> {
    Ok(Saves::of(src, take)?.brought(card))
}

/// Copy the `.hack` saves of `src` (see [`find_saves`]) that `take` takes
/// onto the card directory `card`, each save directory whole; one it
/// replaces is moved to `card`'s sibling `backup-<secs>` first. With no
/// save directory, lone slot files (`dhdata01`-`12`, the file or a
/// directory of them) go into their volume's directory, their index
/// records rebuilt ([`import_slots`]), the directory copied to the backup.
pub fn import(src: &Path, card: &Path, take: Take) -> Result<Imported, String> {
    let saves = Saves::of(src, take)?;
    let brought = saves.brought(card);
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let beside = card.parent().unwrap_or(card);
    let backup = (0..)
        .map(|k| beside.join(if k == 0 { format!("backup-{secs}") } else { format!("backup-{secs}-{k}") }))
        .find(|p| !p.exists())
        .unwrap_or_else(|| beside.join("backup"));
    match &saves {
        Saves::Dirs(found) => import_dirs(card, found, &backup)?,
        Saves::Slots(lone) => import_slots(card, lone, &backup)?,
    }
    Ok(Imported { brought, backup: backup.is_dir().then_some(backup) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_state_codes_round_trip() {
        for c in -1..=4 {
            assert_eq!(PortState::from_code(c).map(PortState::code), Some(c));
        }
        assert_eq!(PortState::from_code(5), None);
        assert_eq!(slot_file_name(0), "dhdata01");
        assert_eq!(slot_file_name(11), "dhdata12");
    }

    /// A disc names its own save directory as every later disc does
    /// (Infection's names for the later ones are placeholders), so the
    /// discs had name every save the volumes played can read.
    #[test]
    fn later_discs_name_each_save_directory_alike() {
        assert_eq!(dir_name(Volume::Inf, 2), "BASLUS-00001DOTHACK");
        for v in Volume::ALL {
            for w in Volume::ALL.into_iter().filter(|&w| w >= v) {
                assert_eq!(dir_name(w, v.number()), own_dir_name(v), "{w} on {v}");
            }
        }
    }

    #[test]
    fn files_card_layout() {
        let root = std::env::temp_dir().join(format!("piney-card-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mut c = FilesCard::slot1(Volume::Inf, &root);
        assert_eq!(c.check_port(0), PortState::NoCard);
        assert_eq!(c.check_port(1), PortState::NoCard);
        fs::create_dir_all(&root).unwrap();
        assert_eq!(c.check_port(0), PortState::NoDirectory);
        assert!(c.read_index(0, 1).is_none());
        assert!(!c.write_index(0, &[0; INDEX_SIZE]));
        assert!(c.make_dir(0));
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
        assert!(e.ends_with("no save of .hack//Outbreak"), "{e}");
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
        let root = scratch("piney-lone");
        let card = root.join("memcard").join("slot1");
        let mut save = piney_data::save::SaveData::new();
        save.bytes_mut()[..5].copy_from_slice(b"Kite\0");
        let lone = root.join("dhdata12");
        fs::write(&lone, save.bytes()).unwrap();
        let all = Take::All { hint: None };
        let slot = |part, replaces| Brought { part, slot: Some(11), saves: 1, replaces };
        assert_eq!(import(&lone, &card, all).unwrap().brought, [slot(Volume::Inf, 0)]);
        let mut c = FilesCard::slot1(Volume::Inf, &card);
        let index: [u8; INDEX_SIZE] = c.read_index(0, 1).unwrap().try_into().unwrap();
        assert!(crate::savesys::check_right_info(&index));
        let r = SaveDataInfo::from_bytes(&index[11 * INFO_SIZE..]);
        assert_eq!((r.status, r.name(), r.sum), (1, &b"Kite"[..], save.sum()));
        assert!((0..11).all(|s| index[s * INFO_SIZE] == 0), "the other slots empty");
        assert_eq!(c.read_slot(0, 11, 1, piney_data::save::SIZE).unwrap(), save.bytes().to_vec());
        assert_eq!(preview(&lone, &card, all).unwrap(), [slot(Volume::Inf, 1)]);
        assert!(import(&lone, &card, Take::Part(Volume::Mut)).is_err(), "Infection's slot is not Mutation's");
        let later = root.join("dhdata01");
        fs::write(&later, save.record()).unwrap();
        assert!(import(&later, &card, all).is_err(), "a later part's slot needs its volume");
        let s1 = |part| Brought { part, slot: Some(0), saves: 1, replaces: 0 };
        let hinted = import(&later, &card, Take::All { hint: Some(Volume::Mut) }).unwrap();
        assert_eq!(hinted.brought, [s1(Volume::Mut)]);
        assert_eq!(import(&later, &card, Take::Part(Volume::Out)).unwrap().brought, [s1(Volume::Out)]);
        fs::write(&later, [0u8; 100]).unwrap();
        assert!(import(&later, &card, all).is_err());
        let _ = fs::remove_dir_all(&root);
    }
}
