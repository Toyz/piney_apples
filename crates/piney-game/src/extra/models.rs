//! `--export-models`: the models of the discs as `.glb` files, which Blender
//! opens, each called as a mod calls the one to be drawn in its place
//! (docs/port/models.md).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use piney_data::archive::Archive;
use piney_render::assets::File;
use piney_render::{Body, shape_of};

use super::export::{Exported, THREADS, put};

/// Where in the folder all go that are no body: there are thousands.
const PARTS: &str = "parts";

/// Where the finer models of the cut scenes go, each called as the body it can
/// be drawn in place of.
const FINER: &str = "cutscenes";

/// The models of the files of `discs` into `dir`: of a file more than one has
/// the first's.
pub fn export(discs: &[PathBuf], dir: &Path) -> Result<Exported, String> {
    let (parts, finer) = (dir.join(PARTS), dir.join(FINER));
    for dir in [&parts, &finer] {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let (written, kept) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let write = |dir: &Path, name: &str, glb: &dyn Fn() -> Vec<u8>| {
        let new = put(&dir.join(format!("{name}.glb")), glb)?;
        (if new { &written } else { &kept }).fetch_add(1, Ordering::Relaxed);
        Ok::<(), String>(())
    };
    let what = |name: &str, glb: &dyn Fn() -> Vec<u8>| write(if name.contains('+') { &parts } else { dir }, name, glb);
    let seen = Mutex::default();
    for path in discs {
        let disc = crate::open_disc(path)
            .and_then(|mut d| Ok((d.volume()?, Archive::read(&mut d, &piney_data::archive::Origin::Data)?)));
        let (volume, archive) = disc.map_err(|e| format!("{}: {e}", path.display()))?;
        each_of(&archive, &seen, &what)?;
        for (body, shape) in crate::figures::finer(path, &Arc::new(archive), volume) {
            write(&finer, &body, &|| piney_glb::write(&shape))?;
        }
    }
    Ok(Exported { what: "models", written: written.into_inner(), kept: kept.into_inner() })
}

/// What is done with a model: its name, and how its file is made.
type Do<'a> = &'a (dyn Fn(&str, &dyn Fn() -> Vec<u8>) -> Result<(), String> + Sync);

/// The models of `archive`'s files, but for those of the names `seen`.
fn each_of(archive: &Archive, seen: &Mutex<HashSet<String>>, what: Do) -> Result<(), String> {
    let next = AtomicUsize::new(0);
    let work = || -> Result<(), String> {
        while let Some(m) = archive.members().get(next.fetch_add(1, Ordering::Relaxed)) {
            let stem = m.stem();
            if !seen.lock().unwrap_or_else(PoisonError::into_inner).insert(stem.clone()) {
                continue;
            }
            // What is no scene file, or does not read, has no models.
            let Ok(file) = archive.inflate(m).and_then(File::read) else { continue };
            for (name, model) in named(&file, &stem) {
                if let Some(shape) = shape_of(&file, model) {
                    what(&name, &|| written(&file, model, &shape))?;
                }
            }
        }
        Ok(())
    };
    std::thread::scope(|s| {
        let threads: Vec<_> = (0..THREADS).map(|_| s.spawn(work)).collect();
        threads.into_iter().try_for_each(|t| t.join().unwrap_or_else(|_| Err("a file could not be read".into())))
    })
}

/// `shape`, the model `model` of `file`, as a `.glb`: a body with how it moves.
fn written(file: &File, model: u32, shape: &piney_glb::Shape) -> Vec<u8> {
    let body = Body::of(file).filter(|body| body.model() == model);
    piney_glb::write_moving(shape, &body.map(|body| body.moves()).unwrap_or_default())
}

/// The models of the file `stem` that go by a name of their own: its body by
/// the file's, and each that is not on that body by both.
fn named(file: &File, stem: &str) -> Vec<(String, u32)> {
    let mut models: Vec<u32> = file.models.keys().copied().collect();
    models.sort_unstable();
    let body = models.iter().copied().find(|m| file.models[m].bends());
    let clump = |m: &u32| file.scene.model_owner.get(m).and_then(|&o| file.scene.clump_of(o));
    let of_body = body.as_ref().and_then(clump);
    let apart = models.into_iter().filter(|m| Some(*m) != body && (of_body.is_none() || clump(m) != of_body));
    let apart = apart.filter_map(|m| Some((format!("{stem}+{}", file.ccs.object_name(m)?), m)));
    body.map(|b| (stem.to_string(), b)).into_iter().chain(apart).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On every disc: a body goes by its file's name with what is on it,
    /// Balmung's shoulder plates; a sword by the file's and its own; and each
    /// reads back as it was written.
    #[test]
    fn a_model_is_called_as_a_mod_calls_it() {
        for volume in piney_data::volume::Volume::PLAYED {
            let iso = crate::check_image(volume.dir());
            let Ok(mut disc) = crate::open_disc(&iso) else { continue };
            let archive = Archive::read(&mut disc, &piney_data::archive::Origin::Data).unwrap();
            for (stem, name, meshes) in
                [("ctu1body", "ctu1body", 1), ("cbu1body", "cbu1body", 4), ("cw1hsw00", "cw1hsw00+MDL_cw1hsw00", 1)]
            {
                let file = File::read(archive.inflate_named(stem).unwrap()).unwrap();
                // The sword's shadow is a model too, with nothing to show.
                let all = named(&file, stem).into_iter().filter_map(|(name, m)| Some((name, shape_of(&file, m)?)));
                let [(called, shape)] = <[_; 1]>::try_from(all.collect::<Vec<_>>()).unwrap();
                assert_eq!(called, name, "{volume:?}");
                let back = piney_glb::read(&piney_glb::write(&shape)).unwrap();
                let of = |s: &piney_glb::Shape| {
                    let m: Vec<_> =
                        s.meshes.iter().map(|m| (m.name.clone(), m.vertices.len(), m.triangles.len())).collect();
                    (s.bones.len(), m, s.pictures.iter().map(|p| p.name.clone()).collect::<Vec<_>>())
                };
                assert_eq!(of(&shape), of(&back), "{volume:?} {stem}");
                assert_eq!(shape.meshes.len(), meshes, "{volume:?} {stem}: {:?}", of(&shape));
            }
        }
    }
}
