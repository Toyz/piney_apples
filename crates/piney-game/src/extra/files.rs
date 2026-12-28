//! `--export-files`: the scene files of the discs' `DATA.BIN` as they are read,
//! each where a mod has its own version of it (docs/port/files.md), and
//! `--make-patches`: the patches a mod's versions are handed on as.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use piney_data::archive::{Archive, Member, Origin};
use piney_data::volume::Volume;
use piney_mods::disc::Disc;
use piney_mods::{DISC, patch};

use super::export::{Exported, THREADS, put};

fn opened(disc: &Path) -> Result<(Volume, Archive), String> {
    let read = crate::open_disc(disc).and_then(|mut d| Ok((d.volume()?, Archive::read(&mut d, &Origin::Data)?)));
    read.map_err(|e| format!("{}: {e}", disc.display()))
}

/// What `f` gives of each of `archive`'s files, on several threads.
fn each<T: Send>(
    archive: &Archive,
    f: impl Fn(&Member, Vec<u8>) -> Result<T, String> + Sync,
) -> Result<Vec<T>, String> {
    let next = AtomicUsize::new(0);
    let work = || -> Result<Vec<T>, String> {
        let mut out = Vec::new();
        while let Some(m) = archive.members().get(next.fetch_add(1, Ordering::Relaxed)) {
            out.push(f(m, archive.inflate(m).map_err(|e| e.to_string())?)?);
        }
        Ok(out)
    };
    std::thread::scope(|s| {
        let threads: Vec<_> = (0..THREADS).map(|_| s.spawn(work)).collect();
        let mut out = Vec::new();
        for t in threads {
            out.append(&mut t.join().unwrap_or_else(|_| Err("a file could not be read".into()))?);
        }
        Ok(out)
    })
}

/// How a disc's archive is opened.
type Open<'a> = &'a dyn Fn(&Path) -> Result<(Volume, Archive), String>;

/// The files of `discs` into `dir`: one that is the same on all that have it
/// there, the others in a folder for each disc.
pub fn export(discs: &[PathBuf], dir: &Path) -> Result<Exported, String> {
    export_of(discs, &opened, dir)
}

fn export_of(discs: &[PathBuf], open: Open, dir: &Path) -> Result<Exported, String> {
    // What each is on every disc that has it; None once two are not the same.
    let mut sums: HashMap<String, Option<(usize, u32)>> = HashMap::new();
    if discs.len() > 1 {
        for disc in discs {
            for (stem, sum) in each(&open(disc)?.1, |m, file| Ok((m.stem(), (file.len(), patch::sum(&file)))))? {
                let all = sums.entry(stem).or_insert(Some(sum));
                *all = all.filter(|&first| first == sum);
            }
        }
    }
    let differs = |m: &Member| sums.get(&m.stem()).is_some_and(Option::is_none);
    let made = |dir: &Path| std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()));
    made(dir)?;
    let (written, kept) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let mut done = HashSet::new();
    for disc in discs {
        let (volume, archive) = open(disc)?;
        let own = dir.join(volume.dir());
        if archive.members().iter().any(differs) {
            made(&own)?;
        }
        done.extend(each(&archive, |m, file| {
            let name = format!("{}.ccs", m.stem());
            let to = if differs(m) { own.join(name) } else { dir.join(name) };
            if !done.contains(&to) {
                (if put(&to, || file)? { &written } else { &kept }).fetch_add(1, Ordering::Relaxed);
            }
            Ok(to)
        })?);
    }
    Ok(Exported { what: "files", written: written.into_inner(), kept: kept.into_inner() })
}

/// For each whole file in the `disc` folder of the mod in the folder `of`, the
/// patch that makes it of the game's, beside it. For one that is for all discs
/// that is the first's; a disc whose file is another has one in its folder.
pub fn patches(discs: &[PathBuf], of: &Path) -> Result<Exported, String> {
    patches_of(discs, &opened, of)
}

fn patches_of(discs: &[PathBuf], open: Open, of: &Path) -> Result<Exported, String> {
    let dir = of.join(DISC);
    let disc = Disc::read(&dir).map_err(|e| format!("{}: {e}", of.display()))?;
    // The sum of the game's file that the patch for all discs is made from.
    let mut first = HashMap::new();
    let (mut found, mut written) = (HashSet::new(), 0);
    for path in discs {
        let (volume, archive) = open(path)?;
        let mut had = HashSet::new();
        for own in disc.whole().filter(|f| f.volume.is_none_or(|v| v == volume)) {
            // One of the disc's own stands before the one for all.
            if archive.find(&own.stem).is_none() || !had.insert(&own.stem) {
                continue;
            }
            found.insert(&own.path);
            let game = archive.inflate_named(&own.stem).map_err(|e| e.to_string())?;
            let new = own.of(&game).map_err(|why| format!("{}: {why}", own.path.display()))?;
            let mut to = own.path.with_extension("bps");
            if own.volume.is_none() {
                let sum = patch::sum(&game);
                match *first.entry(&own.stem).or_insert((sum, volume)) {
                    (_, of) if of == volume => {}
                    (of, _) if of == sum => continue,
                    _ => to = dir.join(volume.dir()).join(to.file_name().unwrap_or_default()),
                }
            }
            if new == game {
                tracing::warn!("{}: it is the game's own, and needs no patch", own.path.display());
                continue;
            }
            write(&to, &patch::make(&game, &new))?;
            written += 1;
        }
    }
    for own in disc.whole().filter(|own| !found.contains(&own.path)) {
        tracing::warn!("{}: no disc here has a file of that name", own.path.display());
    }
    Ok(Exported { what: if written == 1 { "patch" } else { "patches" }, written, kept: 0 })
}

fn write(to: &Path, bytes: &[u8]) -> Result<(), String> {
    let fault = |e: std::io::Error| format!("{}: {e}", to.display());
    to.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(fault)?;
    std::fs::write(to, bytes).map_err(fault)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use piney_data::archive::MemberAt;

    use super::*;

    /// A scene file of one object, its material's transparency `n`.
    fn scene(n: u32) -> Vec<u8> {
        let text = |name: &str, long: usize| {
            let mut s = name.as_bytes().to_vec();
            s.resize(long, 0);
            s
        };
        let words = |words: &[u32]| words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
        let parts = [
            [words(&[0xcccc_0001, 12]), text("CCSF", 4), text("test", 32), words(&[0x110, 1, 0])].concat(),
            [words(&[0xcccc_0002, 26, 1, 2]), text(" test.max", 32), text("", 32), text("MAT_a", 32)].concat(),
            words(&[0xcccc_0200, 4, 1, 0, n, 0]),
        ];
        parts.concat()
    }

    fn archive(files: &[(&str, Vec<u8>)]) -> Archive {
        let packed = files.iter().map(|(name, file)| {
            let mut out = flate2::GzBuilder::new().filename(*name).write(Vec::new(), flate2::Compression::fast());
            out.write_all(file).unwrap();
            let at = MemberAt { path: String::new(), offset: 0, size: 0, name: (*name).into() };
            (at, out.finish().unwrap())
        });
        let packed: Vec<_> = packed.collect();
        Archive::of_members(&packed.iter().map(|(at, raw)| (at.clone(), raw.as_slice())).collect::<Vec<_>>()).unwrap()
    }

    /// Two discs: `same` the same on both, `town` not, `field` on the second
    /// alone.
    fn open(disc: &Path) -> Result<(Volume, Archive), String> {
        Ok(if disc == Path::new("1") {
            (Volume::Inf, archive(&[("same.cmp", scene(1)), ("town.cmp", scene(2))]))
        } else {
            (Volume::Mut, archive(&[("same.cmp", scene(1)), ("town.cmp", scene(3)), ("field.cmp", scene(4))]))
        })
    }

    /// The files under `dir` and what is in them, by their names from it on.
    fn all_in(dir: &Path) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let (path, name) = entry.map(|e| (e.path(), e.file_name().into_string().unwrap())).unwrap();
            if path.is_dir() {
                out.extend(all_in(&path).into_iter().map(|(n, file)| (format!("{name}/{n}"), file)));
            } else {
                out.push((name, std::fs::read(path).unwrap()));
            }
        }
        out.sort();
        out
    }

    /// What is written out is where a mod has its own; the patches of what was
    /// made of it are for the discs they are needed for, and each gives the
    /// file it was made from.
    #[test]
    fn a_files_patches_are_for_every_disc() {
        let dir = std::env::temp_dir().join(format!("piney-files-{}", std::process::id()));
        let discs: Vec<PathBuf> = ["1", "2"].map(PathBuf::from).into();
        let out = dir.join("out");
        let done = export_of(&discs, &open, &out).unwrap();
        assert_eq!((done.written, done.kept), (4, 0));
        let names = ["field.ccs", "infection/town.ccs", "mutation/town.ccs", "same.ccs"].map(String::from);
        assert_eq!(all_in(&out).into_iter().map(|f| f.0).collect::<Vec<_>>(), names);
        assert_eq!(std::fs::read(out.join("mutation/town.ccs")).unwrap(), scene(3));
        assert_eq!(
            export_of(&discs, &open, &out).unwrap().to_string(),
            "0 files written, 4 there already and left alone"
        );

        let own = dir.join("mod/disc");
        std::fs::create_dir_all(own.join("mutation")).unwrap();
        for (name, n) in [("same", 10), ("town", 20), ("field", 4), ("nowhere", 5), ("mutation/field", 40)] {
            std::fs::write(own.join(format!("{name}.ccs")), scene(n)).unwrap();
        }
        assert_eq!(patches_of(&discs, &open, &dir.join("mod")).unwrap().to_string(), "4 patches written");
        let made = all_in(&own).into_iter().filter(|f| f.0.ends_with(".bps"));
        let give = [(4, 40), (3, 20), (1, 10), (2, 20)];
        let wanted = ["mutation/field.bps", "mutation/town.bps", "same.bps", "town.bps"].into_iter().zip(give);
        for ((name, made), (wanted, (old, new))) in made.zip(wanted) {
            assert_eq!(name, wanted);
            assert_eq!(patch::apply(&made, &scene(old), 1 << 20), Ok(scene(new)), "{name}");
        }

        std::fs::write(own.join("same.ccs"), b"not one").unwrap();
        let why = patches_of(&discs, &open, &dir.join("mod")).unwrap_err();
        assert!(why.contains("same.ccs: it is no sound scene file"), "{why}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
