//! One game from the .hack discs: every file of every disc cut into
//! content-defined chunks (FastCDC), each kept once however many discs hold
//! it, zstd-compressed into the build's `chunks.pak`, with a `.disc`
//! manifest per volume (the format is `piney_data::pack`'s) and the port's
//! data made from each disc under its `PINEY/`. What happens is told to a
//! [`Report`]: its account line by line, the progress as numbers, and
//! whether to stop. piney-build prints the account; piney-apples draws it.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use piney_data::iso::{Entry, Iso};
use piney_data::pack::{self, Chunk, Manifest, PackEntry};
use piney_data::volume::{Region, Volume};

use crate::Gen;
use crate::disc::{self, DiscId};
use crate::stamp::Stamp;

/// FastCDC's sizes: a cut is looked for from 16 KiB, around 64 KiB, and
/// forced at 256 KiB.
const MIN_CHUNK: u32 = 16 * 1024;
const AVG_CHUNK: u32 = 64 * 1024;
const MAX_CHUNK: u32 = pack::MAX_CHUNK;
/// Bytes read from a disc at a time.
const READ_BLOCK: usize = 8 << 20;

/// Where a build is told what happens.
pub trait Report {
    /// One line of the build's account, as piney-build prints it.
    fn say(&mut self, line: &str);
    /// How far a disc is.
    fn progress(&mut self, _p: Progress) {}
    /// Whether to stop: asked between chunks and files.
    fn cancelled(&self) -> bool {
        false
    }
}

/// How far one disc is in one step: `done` of `total` bytes (or files).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub volume: Volume,
    pub step: Step,
    pub done: u64,
    pub total: u64,
}

/// A disc's steps, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    /// Its files chunked into the build.
    Files,
    /// The port's data made from it (`PINEY/`).
    PortData,
    /// Every file read back through the build.
    Verify,
}

/// Why a build stopped short.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    /// [`Report::cancelled`] said so; the build in place is as it was.
    Cancelled,
    /// Something failed, said in a line.
    Failed(String),
}

impl From<String> for Stop {
    fn from(e: String) -> Stop {
        Stop::Failed(e)
    }
}

impl std::fmt::Display for Stop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Stop::Cancelled => f.write_str("cancelled"),
            Stop::Failed(e) => f.write_str(e),
        }
    }
}

/// What to build.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Disc images, or folders of them; one to four discs in any order.
    pub inputs: Vec<PathBuf>,
    /// The build's folder; an earlier build's discs there not given again
    /// are kept.
    pub out: PathBuf,
    /// Every file read back and its hash compared.
    pub verify: bool,
    /// Each disc's executable's names into this folder too.
    pub export: Option<PathBuf>,
}

/// `--export-symbols`: each disc's executable's names into `dir`.
fn export_symbols(cx: &Gen, sources: &[Source], dir: &Path, report: &mut dyn Report) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let has_inf = sources.iter().any(|s| s.volume == Volume::Inf);
    for s in sources {
        if s.volume.later() && !has_inf {
            report
                .say(&format!("{}: no names (the carried names need Infection's disc in the build)", s.volume.title()));
            continue;
        }
        let text = cx.symbols_text(s.volume)?;
        let path = dir.join(format!("{}.syms", s.volume.executable()));
        std::fs::write(&path, &text).map_err(|e| format!("{}: {e}", path.display()))?;
        let n = text.lines().filter(|l| !l.starts_with('#')).count();
        report.say(&format!("{} names of {} -> {}", n, s.volume.title(), path.display()));
    }
    Ok(())
}

/// A disc to put in the build: an image, or a disc of the earlier build.
struct Source {
    path: PathBuf,
    volume: Volume,
    from_build: bool,
}

/// The build `o` asks for, made in place of the old one only once whole;
/// a cancelled or failed build leaves the old one as it was.
pub fn run(o: &Options, report: &mut dyn Report) -> Result<(), Stop> {
    let pak_part = o.out.join(format!("{}.part", pack::PAK_NAME));
    let r = build(o, &pak_part, report);
    if r.is_err() {
        let _ = std::fs::remove_file(&pak_part);
    }
    r
}

fn build(o: &Options, pak_part: &Path, report: &mut dyn Report) -> Result<(), Stop> {
    let out = o.out.as_path();
    let mut sources = find_discs(&o.inputs, report)?;
    // The earlier build's discs that were not given again.
    for (v, path) in pack::volumes_in(out) {
        if !sources.iter().any(|s| s.volume == v) {
            report.say(&format!("keeping {} from the build in {}", v.title(), out.display()));
            sources.push(Source { path, volume: v, from_build: true });
        }
    }
    if sources.is_empty() {
        return Err(Stop::Failed("no .hack disc given (--help)".into()));
    }
    one_region(sources.iter().map(|s| s.volume)).map_err(Stop::Failed)?;
    sources.sort_by_key(|s| s.volume.id());
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;

    // Written beside the old build and put in its place at the end, so an
    // old build being read from stays whole until then.
    let mut pak = Pak::create(pak_part)?;
    let started = Instant::now();
    // The generator reads each volume's files from its own disc, and
    // Infection's for the later volumes' carried names and the tables'
    // layouts.
    let mut cx = Gen::new();
    for s in &sources {
        cx.use_disc(s.volume, s.path.clone());
    }
    // A later volume made fresh needs Infection's disc: said here, before
    // anything is written, rather than by the generator ending the run.
    for s in sources.iter().filter(|s| !s.from_build) {
        crate::infection_beside(&cx, s.volume)?;
    }
    if let Some(dir) = &o.export {
        export_symbols(&cx, &sources, dir, report)?;
        // With no disc given, only the names: the build stays as it is.
        if o.inputs.is_empty() {
            return Ok(());
        }
    }
    let mut pending = Vec::new();
    for s in &sources {
        pending.push(add_disc(&cx, &mut pak, s, report)?);
    }
    pak.finish()?;
    let manifests: Vec<Manifest> = pending.into_iter().map(|p| p.manifest(&pak)).collect();
    // The last chance to stop before the old build is replaced.
    if report.cancelled() {
        return Err(Stop::Cancelled);
    }

    // The new build in place: chunks.pak, then each .disc.
    let pak_path = out.join(pack::PAK_NAME);
    std::fs::rename(pak_part, &pak_path).map_err(|e| format!("{}: {e}", pak_path.display()))?;
    for m in &manifests {
        let path = out.join(pack::disc_name(m.volume));
        let part = path.with_extension("disc.part");
        std::fs::write(&part, m.encode().map_err(|e| e.to_string())?)
            .map_err(|e| format!("{}: {e}", part.display()))?;
        std::fs::rename(&part, &path).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    let total: u64 = manifests.iter().flat_map(|m| &m.entries).map(|e| u64::from(e.entry.size)).sum();
    let summary = format!(
        "{} disc(s): {}\n{} of files: {} of distinct chunks, {} stored ({:.1}%), {} chunks, built in {:.0} s\n",
        manifests.len(),
        manifests.iter().map(|m| format!("{} ({})", m.volume.title(), m.label)).collect::<Vec<_>>().join(", "),
        mib(total),
        mib(pak.raw),
        mib(pak.bytes),
        100.0 * pak.bytes as f64 / total.max(1) as f64,
        pak.chunks.len(),
        started.elapsed().as_secs_f64(),
    );
    for line in summary.lines() {
        report.say(line);
    }
    let _ = std::fs::write(out.join("build.txt"), &summary);

    if o.verify {
        let mut report = Committed { report, told: false };
        for m in &manifests {
            verify_disc(&out.join(pack::disc_name(m.volume)), m, &mut report)?;
        }
    }
    write_stamp(out, &sources)?;
    report.say(&format!("the build is in {}; piney-game finds it there", out.display()));
    Ok(())
}

/// The build's [`Report`] once the new build is in place: a cancel could
/// no longer leave the old one as it was, so it is not heard, and the
/// check runs to its end. Said once in the account when asked.
struct Committed<'a> {
    report: &'a mut dyn Report,
    told: bool,
}

impl Report for Committed<'_> {
    fn say(&mut self, line: &str) {
        self.report.say(line);
    }

    fn progress(&mut self, p: Progress) {
        if !self.told && self.report.cancelled() {
            self.told = true;
            self.report.say("cancel asked after the new build replaced the old one; checking it to the end");
        }
        self.report.progress(p);
    }
}

/// The build's stamp ([`Stamp`]): this builder's formats and each disc
/// it was made from. A disc kept from the build keeps its entry of the
/// earlier stamp, when there was one.
fn write_stamp(out: &Path, sources: &[Source]) -> Result<(), String> {
    let old = Stamp::read(out);
    let discs: Vec<DiscId> = sources
        .iter()
        .filter_map(|s| {
            if s.from_build {
                old.as_ref().and_then(|o| o.disc(s.volume).cloned())
            } else {
                disc::identify(&s.path).id().cloned()
            }
        })
        .collect();
    Stamp::current(discs).write(out)
}

/// Whether the discs are all of one region, as a build's are; the first
/// two that are not, in words, when they mix.
fn one_region(volumes: impl IntoIterator<Item = Volume>) -> Result<(), String> {
    let mut volumes = volumes.into_iter();
    let Some(first) = volumes.next() else { return Ok(()) };
    match volumes.find(|v| v.region() != first.region()) {
        None => Ok(()),
        Some(other) => Err(format!(
            "{} is a {} disc and {} a {} one; a build is of one region, so give each its own folder",
            first.name(),
            first.region(),
            other.name(),
            other.region()
        )),
    }
}

/// The images among `inputs`: files, and folders' `.iso` files by name.
fn images(inputs: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut paths = Vec::new();
    for p in inputs {
        if p.is_dir() {
            let mut found: Vec<PathBuf> = std::fs::read_dir(p)
                .map_err(|e| format!("{}: {e}", p.display()))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|f| f.extension().is_some_and(|x| x.eq_ignore_ascii_case("iso")))
                .collect();
            found.sort();
            if found.is_empty() {
                return Err(format!("{}: no .iso in it", p.display()));
            }
            paths.extend(found);
        } else {
            paths.push(p.clone());
        }
    }
    Ok(paths)
}

/// The region of the first .hack disc among `inputs`: whose build it is.
pub fn region_of(inputs: &[PathBuf]) -> Option<Region> {
    images(inputs).ok()?.iter().find_map(|p| Some(Iso::open(p).ok()?.volume().ok()?.region()))
}

/// The discs among `inputs`, each told apart by its `DATA/GCMN.PRG`.
fn find_discs(inputs: &[PathBuf], report: &mut dyn Report) -> Result<Vec<Source>, String> {
    let mut out: Vec<Source> = Vec::new();
    for path in images(inputs)? {
        let mut disc = Iso::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let volume = disc.volume().map_err(|e| format!("{}: not a disc this port plays ({e})", path.display()))?;
        if let Some(prev) = out.iter().find(|s| s.volume == volume) {
            return Err(format!("{} and {} are both {}", prev.path.display(), path.display(), volume.title()));
        }
        report.say(&format!("{}: {}", path.display(), volume.title()));
        out.push(Source { path, volume, from_build: false });
    }
    Ok(out)
}

/// The chunk file being written, and every chunk in it by its hash.
///
/// A new chunk waits in a batch; a full batch is compressed on up to
/// [`THREADS`] threads and written. Files name their chunks by index until
/// the end, when every chunk has its place.
struct Pak {
    file: BufWriter<File>,
    path: PathBuf,
    /// Where the next chunk goes.
    at: u64,
    /// Chunk bytes written (without the header), and their files' bytes.
    bytes: u64,
    raw: u64,
    /// Every chunk by index, its place once written.
    chunks: Vec<Chunk>,
    index: HashMap<[u8; 32], usize>,
    /// New chunks not written yet: (index, bytes).
    batch: Vec<(usize, Vec<u8>)>,
    batch_bytes: usize,
}

/// zstd's level: about the size of keeping the archives' members inflated
/// and deduplicated, which the port could not read without new code.
const ZSTD_LEVEL: i32 = 15;
/// Threads compressing a batch.
const THREADS: usize = 8;
/// Bytes of new chunks gathered before they are compressed.
const BATCH: usize = 32 << 20;

impl Pak {
    fn create(path: &Path) -> Result<Pak, String> {
        let f = File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut file = BufWriter::with_capacity(4 << 20, f);
        let mut head = Vec::from(&pack::PAK_MAGIC[..]);
        head.extend_from_slice(&pack::VERSION.to_le_bytes());
        head.extend_from_slice(&0u32.to_le_bytes());
        file.write_all(&head).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Pak {
            file,
            path: path.to_path_buf(),
            at: pack::PAK_HEADER,
            bytes: 0,
            raw: 0,
            chunks: Vec::new(),
            index: HashMap::new(),
            batch: Vec::new(),
            batch_bytes: 0,
        })
    }

    /// The chunk's index; new chunks are kept, an equal one's index reused.
    fn put(&mut self, data: Vec<u8>) -> Result<usize, String> {
        let h = *blake3::hash(&data).as_bytes();
        if let Some(&i) = self.index.get(&h) {
            return Ok(i);
        }
        let i = self.chunks.len();
        self.chunks.push(Chunk { offset: 0, stored: 0, len: length(data.len())?, zstd: false });
        self.index.insert(h, i);
        self.batch_bytes += data.len();
        self.batch.push((i, data));
        if self.batch_bytes >= BATCH {
            self.flush_batch()?;
        }
        Ok(i)
    }

    /// The batch compressed (kept as it is where zstd does not shrink it)
    /// and written in order.
    fn flush_batch(&mut self) -> Result<(), String> {
        let batch = std::mem::take(&mut self.batch);
        self.batch_bytes = 0;
        let per = batch.len().div_ceil(THREADS).max(1);
        let packed: Vec<Vec<Option<Vec<u8>>>> = std::thread::scope(|s| {
            let jobs: Vec<_> = batch
                .chunks(per)
                .map(|part| {
                    s.spawn(move || {
                        part.iter()
                            .map(|(_, d)| zstd::bulk::compress(d, ZSTD_LEVEL).ok().filter(|z| z.len() < d.len()))
                            .collect()
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        for ((i, data), z) in batch.iter().zip(packed.into_iter().flatten()) {
            let (bytes, zstd) = match &z {
                Some(z) => (&z[..], true),
                None => (&data[..], false),
            };
            self.file.write_all(bytes).map_err(|e| format!("{}: {e}", self.path.display()))?;
            self.chunks[*i] = Chunk { offset: self.at, stored: length(bytes.len())?, len: length(data.len())?, zstd };
            self.at += bytes.len() as u64;
            self.bytes += bytes.len() as u64;
            self.raw += data.len() as u64;
        }
        Ok(())
    }

    fn finish(&mut self) -> Result<(), String> {
        self.flush_batch()?;
        self.file.flush().map_err(|e| format!("{}: {e}", self.path.display()))?;
        self.file.get_ref().sync_all().map_err(|e| format!("{}: {e}", self.path.display()))
    }
}

/// A length as a `.disc` holds it.
fn length(n: usize) -> Result<u32, String> {
    u32::try_from(n).map_err(|_| format!("{n} bytes, more than a build's file can hold"))
}

/// A disc's file read in blocks, for the chunker.
struct FileReader<'a> {
    disc: &'a mut Iso,
    entry: piney_data::iso::Entry,
    at: u64,
    buf: Vec<u8>,
    pos: usize,
}

impl Read for FileReader<'_> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.pos == self.buf.len() {
            self.buf = self.disc.read_at(&self.entry, self.at, READ_BLOCK).map_err(std::io::Error::other)?;
            self.at += self.buf.len() as u64;
            self.pos = 0;
        }
        let n = out.len().min(self.buf.len() - self.pos);
        out[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

/// Every file and directory of the disc into the build.
fn add_disc(cx: &Gen, pak: &mut Pak, s: &Source, report: &mut dyn Report) -> Result<Pending, Stop> {
    let err = |e: &dyn std::fmt::Display| format!("{}: {e}", s.path.display());
    let mut disc = Iso::open(&s.path).map_err(|e| err(&e))?;
    // The images' volume identifiers are blank: the boot file's name
    // (SYSTEM.CNF's BOOT2, `SLUS_202.67`) names the disc instead.
    let mut label = disc.label().map_err(|e| err(&e))?;
    if label.is_empty() {
        label = disc.read_path("SYSTEM.CNF").ok().and_then(|cnf| disc::boot_name(&cnf)).unwrap_or_default();
    }
    let mut entries = disc.list().map_err(|e| err(&e))?;
    // An earlier build's port data is made again below, from the disc.
    entries.retain(|e| !is_port(&e.path));
    entries.sort_by_key(|e| (e.lba, e.path.clone()));
    let from = if s.from_build { "the build" } else { "the image" };
    report.say(&format!(
        "{} ({label}), {} files from {from}",
        s.volume.title(),
        entries.iter().filter(|e| !e.dir).count()
    ));
    let disc_bytes: u64 = entries.iter().filter(|e| !e.dir).map(|e| u64::from(e.size)).sum();
    let tell = |report: &mut dyn Report, step: Step, done: u64, total: u64| {
        report.progress(Progress { volume: s.volume, step, done, total });
    };
    tell(report, Step::Files, 0, disc_bytes);
    let before = pak.chunks.len();
    let mut total = 0u64;
    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        if entry.dir {
            out.push((entry, [0; 32], Vec::new()));
            continue;
        }
        let t = Instant::now();
        let fresh = pak.chunks.len();
        let mut hasher = blake3::Hasher::new();
        let mut ids = Vec::new();
        let mut got = 0u64;
        let reader = FileReader { disc: &mut disc, entry: entry.clone(), at: 0, buf: Vec::new(), pos: 0 };
        for c in fastcdc::v2020::StreamCDC::new(reader, MIN_CHUNK, AVG_CHUNK, MAX_CHUNK) {
            if report.cancelled() {
                return Err(Stop::Cancelled);
            }
            let c = c.map_err(|e| err(&format!("{}: {e}", entry.path)))?;
            hasher.update(&c.data);
            got += c.data.len() as u64;
            ids.push(pak.put(c.data)?);
            tell(report, Step::Files, total + got, disc_bytes);
        }
        if got != u64::from(entry.size) {
            return Err(Stop::Failed(err(&format!("{}: read {got} bytes of {}", entry.path, entry.size))));
        }
        total += got;
        if entry.size >= 32 << 20 {
            let new: u64 = pak.chunks[fresh..].iter().map(|c| u64::from(c.len)).sum();
            report.say(&format!(
                "  {:<24} {:>10}  {:>10} new  {:.1} s",
                entry.path,
                mib(u64::from(entry.size)),
                mib(new),
                t.elapsed().as_secs_f64()
            ));
        }
        out.push((entry, *hasher.finalize().as_bytes(), ids));
    }
    // The port's own files (`PINEY/`), chunked as the disc's are. They sit
    // at no place on the disc: their LBA is out of its range.
    let t = Instant::now();
    tell(report, Step::PortData, 0, 1);
    let files = crate::port_files(cx, &mut disc).map_err(|e| err(&e))?;
    out.push((Entry { path: pack::PORT_DIR.to_string(), lba: u32::MAX, size: 0, dir: true }, [0; 32], Vec::new()));
    let mut port = 0u64;
    for (path, bytes) in files {
        let mut ids = Vec::new();
        for c in fastcdc::v2020::FastCDC::new(&bytes, MIN_CHUNK, AVG_CHUNK, MAX_CHUNK) {
            ids.push(pak.put(bytes[c.offset..c.offset + c.length].to_vec())?);
        }
        port += bytes.len() as u64;
        let hash = *blake3::hash(&bytes).as_bytes();
        let size = length(bytes.len()).map_err(|e| format!("{path}: {e}"))?;
        out.push((Entry { path, lba: u32::MAX, size, dir: false }, hash, ids));
    }
    tell(report, Step::PortData, 1, 1);
    report.say(&format!("  the port's data ({}): {} in {:.1} s", pack::PORT_DIR, mib(port), t.elapsed().as_secs_f64()));
    let new: u64 = pak.chunks[before..].iter().map(|c| u64::from(c.len)).sum();
    report.say(&format!("  {} of files, {} of it new to the build", mib(total + port), mib(new)));
    Ok(Pending { volume: s.volume, label, files: out })
}

/// Whether a path is one of the port's own files (`PINEY/` and under).
fn is_port(path: &str) -> bool {
    let top = path.split(['/', '\\']).next().unwrap_or("");
    top.eq_ignore_ascii_case(pack::PORT_DIR)
}

/// A disc's files as chunk indices, until every chunk has its place.
struct Pending {
    volume: Volume,
    label: String,
    files: Vec<(piney_data::iso::Entry, [u8; 32], Vec<usize>)>,
}

impl Pending {
    fn manifest(self, pak: &Pak) -> Manifest {
        let entries = self
            .files
            .into_iter()
            .map(|(entry, hash, ids)| PackEntry::new(entry, hash, ids.iter().map(|&i| pak.chunks[i]).collect()))
            .collect();
        Manifest::new(self.volume, self.label, entries)
    }
}

/// Each file read back through the build and its hash compared.
fn verify_disc(path: &Path, m: &Manifest, report: &mut dyn Report) -> Result<(), Stop> {
    let mut disc = Iso::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let files: Vec<&PackEntry> = m.entries.iter().filter(|e| !e.entry.dir).collect();
    let total: u64 = files.iter().map(|e| u64::from(e.entry.size)).sum();
    let mut done = 0u64;
    report.progress(Progress { volume: m.volume, step: Step::Verify, done, total });
    for e in files {
        let mut hasher = blake3::Hasher::new();
        let mut at = 0u64;
        while at < u64::from(e.entry.size) {
            if report.cancelled() {
                return Err(Stop::Cancelled);
            }
            let b = disc.read_at(&e.entry, at, READ_BLOCK).map_err(|x| format!("{}: {x}", e.entry.path))?;
            if b.is_empty() {
                break;
            }
            at += b.len() as u64;
            hasher.update(&b);
            report.progress(Progress { volume: m.volume, step: Step::Verify, done: done + at, total });
        }
        done += at;
        if *hasher.finalize().as_bytes() != e.hash {
            return Err(Stop::Failed(format!(
                "{}: {} reads back wrong from the build",
                m.volume.title(),
                e.entry.path
            )));
        }
    }
    report.say(&format!("{}: every file reads back as it was", m.volume.title()));
    Ok(())
}

fn mib(n: u64) -> String {
    format!("{:.1} MiB", n as f64 / (1 << 20) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use piney_data::volume::Region;

    /// Every disc of a build is of one region; a mix is refused by name.
    #[test]
    fn a_build_is_of_one_region() {
        assert_eq!(one_region([]), Ok(()));
        for region in [Region::America, Region::Japan] {
            assert_eq!(one_region(region.volumes()), Ok(()));
        }
        let mixed = one_region([Volume::Inf, Volume::Mut, Volume::InfJp]).unwrap_err();
        assert!(mixed.starts_with("Infection is a North American disc and Kansen Kakudai a Japanese one"), "{mixed}");
    }

    /// A report whose window asked to cancel.
    #[derive(Default)]
    struct Asked {
        lines: Vec<String>,
        progress: usize,
    }

    impl Report for Asked {
        fn say(&mut self, line: &str) {
            self.lines.push(line.to_string());
        }

        fn progress(&mut self, _p: Progress) {
            self.progress += 1;
        }

        fn cancelled(&self) -> bool {
            true
        }
    }

    /// Once the new build is in place the check is not cut short: the
    /// cancel is said once and not heard.
    #[test]
    fn a_cancel_after_the_replace_is_not_heard() {
        let mut asked = Asked::default();
        let mut report = Committed { report: &mut asked, told: false };
        assert!(!report.cancelled());
        for done in 0..3 {
            report.progress(Progress { volume: Volume::Inf, step: Step::Verify, done, total: 3 });
        }
        assert_eq!(asked.progress, 3);
        assert_eq!(asked.lines, ["cancel asked after the new build replaced the old one; checking it to the end"]);
    }
}
