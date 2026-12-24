//! Every F_Obj record (0x0101) of a disc, as the port reads and applies it,
//! for `tools/test_fobj_rs.py`: `DATA.BIN`'s Anime chunks and every stream
//! file the tables (both languages) and Outbreak's `STREAM/STRT.BIN` name.
//! One line a record (a stream's only when no file before had the same):
//!
//!   rec FILE ANIM K FRAME PART W0..W10 M0..M15 LOCALTP DISP DISP_PART
//!
//! (ANIM `-` for a stream file; the record's words after the object,
//! `FObj::local`'s 16 words, `localtp`, `dispSW` as a plain object and as
//! a part), and `file FILE RECORDS` after a stream file. Then, for
//! `DATA.BIN`, what each user hands the draw where a record holds:
//!
//!   anm FILE ANIM K M0..M15     the desktop's `Anm::local_of` after a step
//!   bits FILE ANIM K M0..M15    `Animation::local_bits_at` (the bodies)
//!   entry FILE ANIM K M0..M15   `Animation::entry_locals_at` (the bodies)
//!
//! K is the record (its index in `Animation::objs`, or in the stream file)
//! the object holds then.

use std::collections::HashSet;
use std::rc::Rc;

use piney_data::anim::{Animation, FObj};
use piney_data::archive::Archive;
use piney_data::ccs::{self, Ccs};
use piney_data::iso::Iso;
use piney_data::le::Le;
use piney_data::vu0::M4;
use piney_desktop::assets::SceneFile;
use piney_desktop::draw::anm::Anm;
use piney_stream::{load, table};

/// Outbreak's archive no stream table lists.
const LOOSE: &str = "STREAM/STRT.BIN";
/// Obj2 flag bit 1, `partFlag`.
const OBJ2_PART: u32 = 2;

fn hex(m: &M4) -> String {
    m.iter().flatten().map(|w| format!("{w:08x}")).collect::<Vec<_>>().join(" ")
}

fn rec(tag: &str, k: usize, frame: u32, part: bool, s: &FObj) {
    let words: Vec<String> =
        [s.pos, s.rot, s.scale].concat().into_iter().chain([s.tp, s.flags]).map(|w| format!("{w:08x}")).collect();
    println!(
        "rec {tag} {k} {frame} {} {} {} {:08x} {} {}",
        part as u8,
        words.join(" "),
        hex(&s.local()),
        s.localtp(),
        s.disp_sw(false),
        s.disp_sw(true)
    );
}

/// The record `obj` holds at `frame`: its last one read by then.
fn held(a: &Animation, obj: u32, frame: u32) -> Option<usize> {
    a.objs.iter().rposition(|r| r.object == obj && (1..=frame).contains(&r.frame))
}

/// `DATA.BIN`'s records and where each holds.
fn data_bin(iso: &mut Iso) -> Result<(), Box<dyn std::error::Error>> {
    let archive = Archive::new(iso.read_path("DATA/DATA.BIN")?)?;
    let stems: Vec<String> = archive.members().iter().map(|m| m.name.clone()).collect();
    for stem in stems {
        let Ok(file) = SceneFile::read(&archive, &stem) else { continue };
        let file = Rc::new(file);
        for a in file.anims.iter().filter(|a| !a.objs.is_empty()) {
            let name = file.ccs.object_name(a.object).unwrap_or("?").to_string();
            let tag = format!("{stem} {name}");
            let untracked = |o: u32| a.tracks.iter().all(|tr| tr.target != o && tr.object != o);
            for (k, r) in a.objs.iter().enumerate() {
                rec(&tag, k, r.frame, file.scene.parts.contains(&r.object), &r.set);
                // The bodies: where this record holds and no track drives
                // its object.
                let t = r.frame << 8;
                if a.obj_records_at(t).iter().any(|h| std::ptr::eq(*h, r)) && untracked(r.target) {
                    println!("bits {tag} {k} {}", hex(&a.local_bits_at(t)[&r.target]));
                }
                if held(a, r.object, r.frame) == Some(k) && untracked(r.object) {
                    let at = a.objects.iter().position(|&(o, _)| o == r.object).ok_or("record object not indexed")?;
                    let local = a.entry_locals_at(t)[at].ok_or("record not held")?;
                    println!("entry {tag} {k} {}", hex(&local.matrix));
                }
            }
            // The desktop's ccAnm, one frame a step through one pass.
            let mut anm = Anm::new();
            anm.set(&file, &name);
            let mut last = 0;
            for _ in 0..a.frames {
                let ended = anm.forward();
                let now = anm.time() >> 8;
                if now < last {
                    break;
                }
                last = now;
                for (k, r) in a.objs.iter().enumerate() {
                    if held(a, r.object, now) == Some(k) {
                        println!("anm {tag} {k} {}", hex(&anm.local_of(r.object)));
                    }
                }
                if ended {
                    break;
                }
            }
        }
    }
    Ok(())
}

/// A stream file's records not seen before, in file order, with the frame
/// each follows.
fn stream_file(stem: &str, c: &Ccs, seen: &mut HashSet<(FObj, bool)>) {
    let d = &c.data;
    let chunks = c.walk().chunks;
    let parts: HashSet<u32> = chunks
        .iter()
        .filter(|ch| {
            !ch.in_frames && ch.kind == ccs::OBJ2 && d.get_le::<u32>(ch.payload() + 4).unwrap_or(0) & OBJ2_PART != 0
        })
        .map(|ch| d.get_le::<u32>(ch.payload()).unwrap_or(0))
        .collect();
    let mut frame = 0;
    let mut k = 0;
    for ch in chunks.iter().filter(|ch| ch.in_frames) {
        let q = ch.payload();
        match ch.kind {
            ccs::TOP => frame = d.get_le::<u32>(q).unwrap_or(0),
            ccs::F_OBJ => {
                let set = FObj::from_words(std::array::from_fn(|i| d.get_le::<u32>(q + 8 + 4 * i).unwrap_or(0)));
                let part = parts.contains(&d.get_le::<u32>(q).unwrap_or(0));
                if seen.insert((set, part)) {
                    rec(&format!("{stem} -"), k, frame, part, &set);
                }
                k += 1;
            }
            _ => {}
        }
    }
    println!("file {stem} {k}");
}

/// Every stream file the tables name, in both languages, and the loose
/// archive's, each once.
fn streams(iso: &mut Iso) -> Result<(), Box<dyn std::error::Error>> {
    let volume = iso.volume()?;
    let mut defs = Vec::new();
    for num in 0..table::count(volume) {
        for version in [table::Version::Japanese, table::Version::English] {
            if let Ok(def) = table::Def::read(volume, num, version) {
                defs.push((None, def));
            }
        }
    }
    if let Ok(raw) = iso.read_path(LOOSE) {
        let header = table::Entry { name: "loose".into(), ofs: 0, size: 0, kind: 0, flag: 0, gzip: 0 };
        defs.push((
            Some(LOOSE),
            table::Def { num: 0, version: table::Version::Japanese, header, entries: load::scan(&raw)? },
        ));
    }
    let (mut seen, mut records) = (HashSet::new(), HashSet::new());
    for (path, def) in defs {
        let Some(archive) = path.or_else(|| def.archive()) else { continue };
        for e in &def.entries {
            if !seen.insert((archive, def.offset(e))) {
                continue;
            }
            let member = match path {
                Some(p) => load::read_in(iso, p, &def, e),
                None => load::read(iso, &def, e),
            };
            // A table row whose archive is not on this disc.
            let Ok(member) = member else { continue };
            // As the streams read it: the member in an archive of its own,
            // inflated whole (the game's `GzipDecodeThread` takes a row's
            // `gzip` as a flag, so Outbreak's and Quarantine's English rows
            // for streams 2-11, whose lengths are Infection's, still play).
            let stem = member.stem();
            let data = load::archive(&[&member])?.inflate_named(&stem)?;
            stream_file(&stem, &Ccs::parse(data)?, &mut records);
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let iso_path = std::env::args().nth(1).ok_or("usage: fobj_probe ISO")?;
    let mut iso = Iso::open(&iso_path)?;
    data_bin(&mut iso)?;
    streams(&mut iso)
}
