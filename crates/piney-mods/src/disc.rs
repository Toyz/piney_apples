//! A mod's own versions of the scene files in the disc's `DATA.BIN`
//! (docs/port/files.md): in its `disc` folder, each called as the game's file
//! is. A `.ccs` is the whole file, a `.bps` a patch to the game's. One in a
//! folder with a disc's name in it (`disc/infection`) is for that disc alone.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use flate2::read::GzDecoder;
use piney_data::anim::Animation;
use piney_data::archive::{Archive, Others, Versions};
use piney_data::ccs::{Ccs, FRAME, HEADER, INDEX, SETUP};
use piney_data::scene::Scene;
use piney_data::volume::Volume;
use piney_data::{Error, model, texture};

use crate::{DISC, Fault, Mod, patch};

/// The largest a file may be, unpacked too. The disc's own end at 7 MB.
const LARGEST: usize = 128 << 20;

/// The endings a version may have, the first of two that a name has both of.
const ENDINGS: [(&str, Kind); 2] = [(".ccs", Kind::Whole), (".bps", Kind::Patch)];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    /// The file, as it is or gzipped as on the disc.
    Whole,
    /// What it differs from the game's by ([`patch`]).
    Patch,
}

/// One file of a mod's.
#[derive(Clone, Debug)]
pub struct Own {
    /// Its one disc; None for all.
    pub volume: Option<Volume>,
    /// The game's file it is for, in small letters: `xasc00`.
    pub stem: String,
    kind: Kind,
    /// As it is told of: `disc/xasc00.ccs`.
    pub name: String,
    pub path: PathBuf,
}

/// The versions a mod has: whole ones before patches, which are made from such
/// and may be of an older one, and a disc's own before those for all.
#[derive(Clone, Debug, Default)]
pub struct Disc(Vec<Own>);

impl Disc {
    /// Those of the folder `dir`.
    pub fn read(dir: &Path) -> Result<Disc, Fault> {
        let mut all = Disc::default();
        all.folder(dir, DISC, None)?;
        for v in Volume::PLAYED {
            let own = dir.join(v.dir());
            if own.is_dir() {
                all.folder(&own, &format!("{DISC}/{}", v.dir()), Some(v))?;
            }
        }
        all.0.sort_by_key(|own| (own.kind, own.volume.is_none(), own.name.clone()));
        Ok(all)
    }

    fn folder(&mut self, dir: &Path, name: &str, volume: Option<Volume>) -> Result<(), Fault> {
        let fault = |why| Fault::File { file: name.into(), why };
        for entry in std::fs::read_dir(dir).map_err(fault)? {
            let entry = entry.map_err(fault)?;
            let Ok(own) = entry.file_name().into_string() else { continue };
            if own.starts_with('.') {
                continue;
            }
            let path = entry.path();
            if path.is_dir() {
                if volume.is_some() || !Volume::PLAYED.iter().any(|v| v.dir() == own) {
                    let all: Vec<&str> = Volume::PLAYED.iter().map(|v| v.dir()).collect();
                    return Err(Fault::Disc(format!(
                        "{name}/{own}: a folder in {DISC} is a disc's: {}",
                        all.join(", ")
                    )));
                }
                continue;
            }
            let small = own.to_ascii_lowercase();
            let of = |&(ending, kind): &(&str, Kind)| Some((small.strip_suffix(ending)?.to_string(), kind));
            if let Some((stem, kind)) = ENDINGS.iter().find_map(of) {
                self.0.push(Own { volume, stem, kind, name: format!("{name}/{own}"), path });
            }
        }
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Those that are whole files, a disc's own before those for all.
    pub fn whole(&self) -> impl Iterator<Item = &Own> {
        self.0.iter().filter(|own| own.kind == Kind::Whole)
    }
}

impl Own {
    /// This version of the game's file `game`, or why it is not one.
    pub fn of(&self, game: &[u8]) -> Result<Vec<u8>, String> {
        let large = || patch::Unfit::Large.to_string();
        if self.path.metadata().is_ok_and(|m| m.len() > LARGEST as u64) {
            return Err(large());
        }
        let bytes = std::fs::read(&self.path).map_err(|e| e.to_string())?;
        let bytes = match self.kind {
            Kind::Patch => patch::apply(&bytes, game, LARGEST).map_err(|e| e.to_string())?,
            Kind::Whole if bytes.starts_with(&[0x1f, 0x8b]) => {
                let mut unpacked = Vec::new();
                let mut packed = GzDecoder::new(&bytes[..]).take(LARGEST as u64 + 1);
                packed.read_to_end(&mut unpacked).map_err(|e| e.to_string())?;
                unpacked
            }
            Kind::Whole => bytes,
        };
        if bytes.len() > LARGEST {
            return Err(large());
        }
        in_place_of(bytes, game)
    }
}

/// `own`, if it can be read wherever the game reads `game`: it is a sound
/// scene file, and has all that the game's has under the same numbers, for the
/// game looks things up by their names and a save state keeps the numbers.
/// More may follow.
pub(crate) fn in_place_of(own: Vec<u8>, game: &[u8]) -> Result<Vec<u8>, String> {
    let told = |e| match e {
        Error::Format(why) => format!("it is no sound scene file: {why}"),
        other => other.to_string(),
    };
    let own = Ccs::parse(own).map_err(told)?;
    let walk = own.walk();
    if !walk.clean(own.data.len()) {
        let at = walk.lost_at.or(walk.chunks.last().map(|c| c.end)).unwrap_or(0);
        return Err(format!("it is no sound scene file: there is no chunk at 0x{at:x}"));
    }
    let scene = Scene::read(&own).map_err(told)?;
    model::models(&own).map_err(told)?;
    texture::read(&own).map_err(told)?;
    Animation::all(&own, &scene).map_err(told)?;

    let on_itself = |of: &&u32| {
        let up = std::iter::successors(Some(**of), |o| scene.parent.get(o).copied().filter(|&p| p != 0));
        up.take(scene.parent.len() + 1).count() > scene.parent.len()
    };
    if let Some(&of) = scene.parent.keys().filter(on_itself).min() {
        return Err(format!("its object {} hangs on itself", own.object_name(of).unwrap_or("0")));
    }

    let game = Ccs::parse(game.to_vec()).map_err(|e| format!("the game's is no scene file: {e}"))?;
    for (at, of) in game.objects.iter().enumerate() {
        match own.objects.get(at) {
            Some(own) if own.name == of.name => {}
            Some(own) => return Err(format!("its object {at} is {}, and the game's {}", own.name, of.name)),
            None => return Err(format!("it has no object {at}, the game's {}", of.name)),
        }
    }
    let have = defined(&own);
    match defined(&game).into_iter().filter(|d| !have.contains(d)).min() {
        Some((kind, object)) => {
            let name = game.object_name(object).unwrap_or("nothing");
            Err(format!("it lacks the {} {name}", piney_data::ccs::kind_name(kind)))
        }
        None => Ok(own.data),
    }
}

/// What a file says something of: each chunk's kind, and the object it is for.
fn defined(ccs: &Ccs) -> HashSet<(u16, u32)> {
    let chunks = ccs.walk().chunks.into_iter().take_while(|c| !c.in_frames);
    let said = chunks.filter(|c| ![HEADER, INDEX, SETUP, FRAME].contains(&c.kind));
    let object = |at: usize| ccs.data.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    said.filter_map(|c| Some((c.kind, object(c.payload())?))).collect()
}

/// The mods' versions for one disc: of each file those that may be read in its
/// place, the first that will do.
#[derive(Default)]
pub(crate) struct All(HashMap<String, Vec<Version>>);

struct Version {
    of: Own,
    /// The mod's folder.
    whose: String,
    /// It would not do once, and is not tried again.
    refused: AtomicBool,
}

impl All {
    /// Those of `mods` for `v`: the last mod's go before the others'.
    pub fn of(mods: &[Mod], v: Volume) -> All {
        let mut all = All::default();
        for m in mods.iter().rev() {
            for own in m.disc.0.iter().filter(|own| own.volume.is_none_or(|of| of == v)) {
                let version = Version { of: own.clone(), whose: m.folder.clone(), refused: AtomicBool::new(false) };
                all.0.entry(own.stem.clone()).or_default().push(version);
            }
        }
        all
    }
}

impl Versions for All {
    fn of(&self, stem: &str, game: &[u8], _: &Others) -> Option<Vec<u8>> {
        self.0.get(stem)?.iter().filter(|v| !v.refused.load(Ordering::Relaxed)).find_map(|v| match v.of.of(game) {
            Ok(own) => Some(own),
            Err(why) => {
                tracing::warn!("mod {}, {}: {why}; it is left out", v.whose, v.of.name);
                v.refused.store(true, Ordering::Relaxed);
                None
            }
        })
    }
}

/// `archive`, the `DATA.BIN` of the disc `v`, with the versions `mods` have in
/// place of its files.
pub fn with_versions(archive: Archive, mods: &[Mod], v: Volume) -> Archive {
    let all = All::of(mods, v);
    if all.0.is_empty() {
        return archive;
    }
    let (there, not): (Vec<_>, Vec<_>) = all.0.iter().partition(|(stem, _)| archive.find(stem).is_some());
    tracing::info!("files of the disc in a mod's version: {}", there.len());
    for v in not.into_iter().flat_map(|(_, all)| all) {
        tracing::info!("mod {}, {}: this disc has no file of that name", v.whose, v.of.name);
    }
    archive.with_versions(Arc::new(all))
}
