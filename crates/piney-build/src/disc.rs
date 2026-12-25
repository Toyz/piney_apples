//! What a disc image is, told by its own data and said plainly: the boot
//! file `SYSTEM.CNF` names (`BOOT2 = cdrom0:\SLUS_205.62;1`), the engine's
//! files, the image's length against what its file system claims, and for
//! the eight discs the port knows the `DATA/GCMN.PRG` hash
//! ([`Volume::identify`]). piney-apples shows [`Verdict::message`].

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use piney_data::iso::{Iso, SECTOR};
use piney_data::le::Le;
use piney_data::volume::{GCMN_PATH, Region, Volume, fnv1a64};

/// A disc the port knows, as the build and its stamp name it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscId {
    pub volume: Volume,
    /// The boot file's name (`SLUS_205.62`).
    pub boot: String,
    /// The image's length in bytes.
    pub size: u64,
    /// `DATA/GCMN.PRG`'s FNV-1a hash.
    pub gcmn: u64,
}

/// What an image is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// A disc the port plays ([`Volume::PLAYED`]).
    Hack(DiscId),
    /// A disc the port knows and does not play yet: a Japanese one.
    NotPlayed(DiscId),
    /// .hack//fragment, on the same engine, not played yet.
    Fragment { boot: String },
    /// A .hack disc of no region the port knows (PAL), or another pressing.
    OtherRegion { boot: String },
    /// No PS2 disc, or another game's.
    NotHack,
    /// A .hack disc, or a disc image, that does not read whole; why.
    Damaged(String),
}

/// .hack//fragment's boot file (its Japanese disc, the only one).
const FRAGMENT: &str = "SLPS_255.27";

impl Verdict {
    /// The line the player reads.
    pub fn message(&self) -> String {
        match self {
            Verdict::Hack(id) => format!("This is {} ({}).", id.volume.name(), id.boot),
            Verdict::Fragment { boot } => format!("This is .hack//fragment ({boot}), which is not supported yet."),
            Verdict::NotPlayed(DiscId { volume: v, boot, .. }) => {
                let american = Region::America.volume(v.game()).name();
                format!("This is {}, the {} {american} ({boot}), which is not supported yet.", v.name(), v.region())
            }
            Verdict::OtherRegion { boot } => {
                format!(
                    "This is a .hack disc of another region ({boot}); only North American and Japanese discs work for now."
                )
            }
            Verdict::NotHack => "This is not a .hack disc.".to_string(),
            Verdict::Damaged(_) => "The image looks damaged or incomplete.".to_string(),
        }
    }

    /// The disc, when the port plays it.
    pub fn id(&self) -> Option<&DiscId> {
        match self {
            Verdict::Hack(id) => Some(id),
            _ => None,
        }
    }
}

/// What the image at `path` is.
pub fn identify(path: &Path) -> Verdict {
    match look(path) {
        Ok(v) => v,
        Err(e) => Verdict::Damaged(e),
    }
}

fn look(path: &Path) -> Result<Verdict, String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    let Some(claimed) = claimed_size(path)? else { return Ok(Verdict::NotHack) };
    if size < claimed {
        return Err(format!("the image is {size} bytes; its file system says {claimed}"));
    }
    let mut iso = Iso::open(path).map_err(|e| e.to_string())?;
    let Ok(cnf) = iso.read_path("SYSTEM.CNF") else { return Ok(Verdict::NotHack) };
    let Some(boot) = boot_name(&cnf) else { return Ok(Verdict::NotHack) };
    if let Some(&v) = Volume::ALL.iter().find(|v| v.executable().eq_ignore_ascii_case(&boot)) {
        let gcmn = iso.read_path(GCMN_PATH).map_err(|e| format!("{GCMN_PATH}: {e}"))?;
        return match Volume::identify(&gcmn) {
            Ok(found) if found == v => {
                let id = DiscId { volume: v, boot, size, gcmn: fnv1a64(&gcmn) };
                Ok(if v.taken() { Verdict::Hack(id) } else { Verdict::NotPlayed(id) })
            }
            Ok(found) => Err(format!("{boot} boots {}, but {GCMN_PATH} is {}'s", v.name(), found.name())),
            Err(e) => Err(e.to_string()),
        };
    }
    if boot.eq_ignore_ascii_case(FRAGMENT) {
        return Ok(Verdict::Fragment { boot });
    }
    if !north_american(&boot) && engine_files(&mut iso) {
        return Ok(Verdict::OtherRegion { boot });
    }
    Ok(Verdict::NotHack)
}

/// The length the primary volume descriptor claims (its volume space size
/// times its block size); None when there is no ISO 9660 file system.
fn claimed_size(path: &Path) -> Result<Option<u64>, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let mut pvd = [0u8; 2048];
    if f.seek(SeekFrom::Start(16 * SECTOR)).is_err() || f.read_exact(&mut pvd).is_err() {
        return Ok(None);
    }
    if pvd[0] != 1 || &pvd[1..6] != b"CD001" {
        return Ok(None);
    }
    let blocks = pvd.read_le::<u32>(80);
    let block = pvd.read_le::<u16>(128);
    Ok(Some(u64::from(blocks) * u64::from(block)))
}

/// A boot file of the North American releases (`SLUS_`, `SCUS_`).
fn north_american(boot: &str) -> bool {
    let p = boot.get(..4).unwrap_or("").to_ascii_uppercase();
    p == "SLUS" || p == "SCUS"
}

/// The engine's files every .hack disc has: `DATA/DATA.BIN` and a
/// `DATA/GCMN*.PRG`.
fn engine_files(iso: &mut Iso) -> bool {
    let Ok(list) = iso.list() else { return false };
    let names: Vec<String> = list.iter().filter(|e| !e.dir).map(|e| e.path.to_ascii_uppercase()).collect();
    names.iter().any(|n| n == "DATA/DATA.BIN")
        && names.iter().any(|n| n.starts_with("DATA/GCMN") && n.ends_with(".PRG"))
}

/// `BOOT2 = cdrom0:\\SLUS_202.67;1` -> `SLUS_202.67`.
pub fn boot_name(cnf: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(cnf);
    let line = text.lines().find(|l| l.trim_start().starts_with("BOOT2"))?;
    let name = line.rsplit(['\\', ':']).next()?.split(';').next()?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A small ISO 9660 image: `files` (path, bytes) in the root and one
    /// level of folders, each file a sector or more of its own.
    pub(crate) fn image(files: &[(&str, &[u8])]) -> Vec<u8> {
        let sec = 2048usize;
        let mut dirs: Vec<&str> = files.iter().filter_map(|(p, _)| p.split_once('/').map(|(d, _)| d)).collect();
        dirs.dedup();
        // Sectors: 0-15 system, 16 PVD, 17 terminator, 18 root, then a
        // sector per folder, then the files.
        let mut next = 19 + dirs.len();
        let mut placed = Vec::new();
        for (p, b) in files {
            placed.push((*p, next, *b));
            next += b.len().div_ceil(sec).max(1);
        }
        let mut img = vec![0u8; next * sec];
        let rec = |name: &[u8], lba: usize, size: usize, dir: bool| -> Vec<u8> {
            let len = 33 + name.len() + (name.len() + 1) % 2;
            let mut r = vec![0u8; len];
            r[0] = len as u8;
            r[2..6].copy_from_slice(&(lba as u32).to_le_bytes());
            r[10..14].copy_from_slice(&(size as u32).to_le_bytes());
            r[25] = if dir { 2 } else { 0 };
            r[32] = name.len() as u8;
            r[33..33 + name.len()].copy_from_slice(name);
            r
        };
        let put_dir = |img: &mut Vec<u8>, at: usize, self_lba: usize, entries: Vec<Vec<u8>>| {
            let mut all = vec![rec(&[0], self_lba, sec, true), rec(&[1], 18, sec, true)];
            all.extend(entries);
            let mut o = at * sec;
            for r in all {
                img[o..o + r.len()].copy_from_slice(&r);
                o += r.len();
            }
        };
        let mut root = Vec::new();
        for (i, d) in dirs.iter().enumerate() {
            root.push(rec(d.as_bytes(), 19 + i, sec, true));
        }
        for (p, lba, b) in &placed {
            if !p.contains('/') {
                root.push(rec(format!("{p};1").as_bytes(), *lba, b.len(), false));
            }
        }
        put_dir(&mut img, 18, 18, root);
        for (i, d) in dirs.iter().enumerate() {
            let inner = placed
                .iter()
                .filter_map(|(p, lba, b)| {
                    let (pd, name) = p.split_once('/')?;
                    (pd == *d).then(|| rec(format!("{name};1").as_bytes(), *lba, b.len(), false))
                })
                .collect();
            put_dir(&mut img, 19 + i, 19 + i, inner);
        }
        for (_, lba, b) in &placed {
            img[lba * sec..lba * sec + b.len()].copy_from_slice(b);
        }
        let pvd = &mut img[16 * sec..17 * sec];
        pvd[0] = 1;
        pvd[1..6].copy_from_slice(b"CD001");
        pvd[80..84].copy_from_slice(&(next as u32).to_le_bytes());
        pvd[128..130].copy_from_slice(&2048u16.to_le_bytes());
        pvd[156..156 + 34].copy_from_slice(&rec(&[0], 18, sec, true));
        img[17 * sec] = 255;
        img[17 * sec + 1..17 * sec + 6].copy_from_slice(b"CD001");
        img
    }

    /// The image written to a file beside the test binary.
    pub(crate) fn write(name: &str, bytes: &[u8]) -> PathBuf {
        let dir = std::env::current_exe().unwrap().with_file_name("piney-build-disc-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn cnf(boot: &str) -> Vec<u8> {
        format!("BOOT2 = cdrom0:\\{boot};1\r\nVER = 1.00\r\nVMODE = NTSC\r\n").into_bytes()
    }

    #[test]
    fn the_boot_file() {
        assert_eq!(boot_name(&cnf("SLUS_205.62")).as_deref(), Some("SLUS_205.62"));
        assert_eq!(boot_name(b"VER = 1.00\n"), None);
    }

    #[test]
    fn not_a_disc_or_another_game() {
        let junk = write("junk.iso", &[7u8; 100_000]);
        assert_eq!(identify(&junk), Verdict::NotHack);
        assert_eq!(identify(&junk).message(), "This is not a .hack disc.");
        let other = write("other.iso", &image(&[("SYSTEM.CNF", &cnf("SLUS_200.01")), ("DATA/DATA.BIN", b"x")]));
        assert_eq!(identify(&other), Verdict::NotHack);
        let no_cnf = write("nocnf.iso", &image(&[("README.TXT", b"hello")]));
        assert_eq!(identify(&no_cnf), Verdict::NotHack);
    }

    #[test]
    fn another_region_or_fragment() {
        let engine: [(&str, &[u8]); 2] = [("DATA/DATA.BIN", b"d"), ("DATA/GCMN.PRG", b"g")];
        let pal = cnf("SLES_512.34");
        let files = [("SYSTEM.CNF", pal.as_slice()), engine[0], engine[1]];
        let v = identify(&write("pal.iso", &image(&files)));
        assert_eq!(v, Verdict::OtherRegion { boot: "SLES_512.34".into() });
        assert_eq!(
            v.message(),
            "This is a .hack disc of another region (SLES_512.34); only North American and Japanese discs work for now."
        );
        // Another region's disc without the engine is another game.
        let alone = write("pal-other.iso", &image(&[("SYSTEM.CNF", &pal)]));
        assert_eq!(identify(&alone), Verdict::NotHack);
        let frag = cnf("SLPS_255.27");
        let v = identify(&write("frag.iso", &image(&[("SYSTEM.CNF", &frag), ("DATA/GCMNF.PRG", b"f")])));
        assert_eq!(v.message(), "This is .hack//fragment (SLPS_255.27), which is not supported yet.");
    }

    #[test]
    fn a_short_image_or_a_wrong_overlay_is_damaged() {
        let full = image(&[("SYSTEM.CNF", &cnf("SLUS_202.67")), ("DATA/GCMN.PRG", &[0u8; 5000])]);
        let cut = write("cut.iso", &full[..full.len() - 2048]);
        assert!(matches!(identify(&cut), Verdict::Damaged(e) if e.contains("its file system says")));
        // Infection's boot file with an overlay that is not Infection's.
        let v = identify(&write("bad-gcmn.iso", &full));
        assert!(matches!(v, Verdict::Damaged(_)), "{v:?}");
        assert_eq!(v.message(), "The image looks damaged or incomplete.");
    }

    /// A disc the port knows and does not play is named and refused. None is
    /// now; one of a region to come will be, until its story is played.
    #[test]
    fn a_disc_not_played_is_named() {
        let id = DiscId { volume: Volume::QuaJp, boot: "SLPS_252.02".into(), size: 0, gcmn: 0 };
        let v = Verdict::NotPlayed(id);
        assert_eq!(v.id(), None);
        let says = "This is Zettai Houi, the Japanese Quarantine (SLPS_252.02), which is not supported yet.";
        assert_eq!(v.message(), says);
    }

    /// The Japanese discs as they came, each itself by its boot file.
    #[test]
    fn the_japanese_discs() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../originals/jp");
        let Ok(images) = std::fs::read_dir(&dir) else {
            eprintln!("skipped: no {}", dir.display());
            return;
        };
        for path in images.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "iso")) {
            let Verdict::Hack(id) = identify(&path) else { panic!("{}", path.display()) };
            assert_eq!((id.volume.region(), id.boot.as_str()), (Region::Japan, id.volume.executable()));
        }
    }

    /// Each disc present under `work/` is itself, by its boot file.
    #[test]
    fn the_four_discs() {
        let work = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../work");
        for v in Volume::PLAYED {
            let dir = v.dir();
            let path = work.join(dir).join(format!("{dir}.iso"));
            if !path.exists() {
                continue;
            }
            let got = identify(&path);
            assert_eq!(got.id().map(|d| d.volume), Some(v), "{dir}");
            assert_eq!(got.message(), format!("This is {} ({}).", v.name(), v.executable()));
        }
    }
}
