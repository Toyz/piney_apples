//! A mod's own versions of the disc's files: found in its folder, and read in
//! place of the game's where they will do.

use piney_data::archive::{Archive, Origin};
use piney_data::ccs::{CLUMP, Ccs, HEADER, INDEX, MATERIAL, OBJ};
use piney_data::iso::Iso;
use piney_data::store::work_image;

use super::*;
use crate::disc::{All, in_place_of};
use crate::patch;

const PLAIN: &str = "api = 1\nname = \"Files\"\n";

/// A scene file of the objects `names`, with `chunks` after them: each a
/// kind and its words.
fn scene(names: &[&str], chunks: &[(u16, &[u32])]) -> Vec<u8> {
    let mut out = Vec::new();
    let text = |name: &str, long: usize| {
        let mut s = name.as_bytes().to_vec();
        s.resize(long, 0);
        s
    };
    let mut chunk = |kind: u16, body: &[u8]| {
        out.extend((0xcccc_0000 | u32::from(kind)).to_le_bytes());
        out.extend((body.len() as u32 / 4).to_le_bytes());
        out.extend_from_slice(body);
    };
    let words = |words: &[u32]| words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
    chunk(HEADER, &[text("CCSF", 4), text("test", 32), words(&[0x110, 1, 0])].concat());
    let named = names.iter().flat_map(|n| text(n, 32));
    chunk(INDEX, &[words(&[1, names.len() as u32]), text(" test.max", 32), named.collect()].concat());
    chunks.iter().for_each(|(kind, body)| chunk(*kind, &words(body)));
    out
}

const NAMES: [&str; 4] = ["", "OBJ_a", "OBJ_b", "MAT_c"];
const CHUNKS: [(u16, &[u32]); 3] = [(OBJ, &[1, 0, 0, 0]), (OBJ, &[2, 1, 0, 0]), (MATERIAL, &[3, 0, 0, 0])];

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    out.write_all(bytes).unwrap();
    out.finish().unwrap()
}

impl Folder {
    fn file(&self, file: &str, bytes: &[u8]) -> &Folder {
        self.put(file, "");
        std::fs::write(self.0.join(file), bytes).unwrap();
        self
    }
}

/// A version is the game's file with other numbers in it and more at its end;
/// whatever would leave the game without something it asks for is told.
#[test]
fn a_version_has_all_of_the_games() {
    let game = scene(&NAMES, &CHUNKS);
    let own = |names: &[&str], chunks: &[(u16, &[u32])]| {
        let own = scene(names, chunks);
        in_place_of(own.clone(), &game).map(|read| assert_eq!(read, own))
    };
    let more = ["", "OBJ_a", "OBJ_b", "MAT_c", "OBJ_d"];
    let [a, b, c] = CHUNKS;
    assert_eq!(own(&NAMES, &CHUNKS), Ok(()));
    assert_eq!(own(&more, &[c, b, (OBJ, &[4, 1, 0, 0]), (OBJ, &[1, 0, 0, 7])]), Ok(()));

    let told = |of: Result<(), String>| of.unwrap_err();
    assert_eq!(told(own(&NAMES[..3], &CHUNKS)), "it has no object 3, the game's MAT_c");
    let turned = ["", "OBJ_b", "OBJ_a", "MAT_c"];
    assert_eq!(told(own(&turned, &CHUNKS)), "its object 1 is OBJ_b, and the game's OBJ_a");
    assert_eq!(told(own(&NAMES, &[a, c])), "it lacks the Obj OBJ_b");
    assert_eq!(told(own(&NAMES, &[a, (OBJ, &[2, 2, 0, 0]), c])), "its object OBJ_b hangs on itself");
    assert_eq!(
        told(own(&NAMES, &[a, b, c, (CLUMP, &[1])])),
        "it is no sound scene file: read of 2 bytes at 0x13c runs past the end (0x13c)"
    );
    let cut = told(in_place_of(game[..game.len() - 4].to_vec(), &game).map(drop));
    assert_eq!(cut, format!("it is no sound scene file: there is no chunk at 0x{:x}", game.len() - 24));
    assert!(told(in_place_of(b"PNG".to_vec(), &game).map(drop)).starts_with("it is no sound scene file: "));
}

/// The whole file, packed as the disc's are or not, before a patch; a disc's
/// own folder before the others, a later mod before an earlier one; and the
/// next one, or the game's, where one will not do.
#[test]
fn a_file_is_read_in_the_last_mods_version() {
    let game = scene(&NAMES, &CHUNKS);
    let own = |n: u32| scene(&NAMES, &[CHUNKS[0], CHUNKS[1], (MATERIAL, &[3, 0, 0, n])]);
    let f = Folder::new();
    for id in ["a", "b", "c"] {
        f.put(&format!("{id}/mod.toml"), PLAIN);
    }
    f.file("a/disc/field.ccs", &own(1)).file("a/disc/Town.ccs", &gzip(&own(2)));
    f.file("a/disc/tower.ccs", b"not one").put("a/disc/.hidden.ccs", "").put("a/disc/notes.txt", "");
    f.file("b/disc/mutation/field.bps", &patch::make(&game, &own(3))).file("b/disc/field.bps", b"BPS1");
    f.file("c/disc/mutation/tower.ccs", &own(4)).file("c/disc/mutation/tower.bps", b"BPS1");
    f.file("c/disc/gate.ccs", &own(5)).file("c/disc/mutation/gate.bps", &patch::make(&game, &own(6)));
    let mods = f.sound();
    assert_eq!(mods[0].to_string(), "mod a: Files, files of the disc");

    let read = |of: &All, stem| piney_data::archive::Versions::of(of, stem, &game, &|_| None);
    let (inf, mut_) = (All::of(&mods, Volume::Inf), All::of(&mods, Volume::Mut));
    for _ in 0..2 {
        assert_eq!(read(&inf, "field"), Some(own(1)), "the patch is broken");
        assert_eq!(read(&mut_, "field"), Some(own(3)));
        assert_eq!((read(&inf, "town"), read(&mut_, "town")), (Some(own(2)), Some(own(2))));
        assert_eq!((read(&inf, "tower"), read(&mut_, "tower")), (None, Some(own(4))));
        assert_eq!((read(&inf, "gate"), read(&mut_, "gate")), (Some(own(5)), Some(own(5))), "it is of an older one");
        assert_eq!(read(&inf, "notes"), None);
    }
}

/// A folder in it that is no disc's is told, as with the tables.
#[test]
fn a_folder_of_no_disc_is_told() {
    let f = Folder::new();
    f.put("own/mod.toml", PLAIN).put("own/disc/infektion/field.ccs", "");
    assert!(f.fault().starts_with("disc/infektion: a folder in disc is a disc's: infection, mutation"));
}

/// Every file of every disc would do as a version of itself: nothing is asked
/// of one that the game's own do not have.
#[test]
fn every_file_of_the_disc_will_do() {
    for v in Volume::PLAYED {
        let Some(mut iso) = Iso::open(work_image(v)).ok() else {
            eprintln!("skipped: no disc of {v}");
            continue;
        };
        let archive = Archive::read(&mut iso, &Origin::Data).unwrap();
        let next = AtomicU32::new(0);
        let work = || {
            while let Some(m) = archive.members().get(next.fetch_add(1, Ordering::Relaxed) as usize) {
                let game = archive.inflate(m).unwrap();
                assert!(Ccs::parse(game.clone()).is_ok(), "{v} {}", m.name);
                in_place_of(game.clone(), &game).unwrap_or_else(|why| panic!("{v} {}: {why}", m.name));
            }
        };
        std::thread::scope(|s| (0..4).for_each(|_| drop(s.spawn(work))));
        eprintln!("{v}: {} files", archive.members().len());
        assert!(archive.members().len() > 900, "{v}");
    }
}
