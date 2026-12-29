//! The mods' shapes for the game's models (docs/port/models.md), made of what
//! is on the player's own disc as the renderer first draws each.

use std::collections::BTreeMap;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::ccs::Ccs;
use piney_data::keyed::Source;
use piney_data::save::SaveData;
use piney_data::scene::Scene;
use piney_data::volume::Volume;
use piney_mods::{Models, OwnFile, Picture, Recipe, Shape};
use piney_render::assets::File;
use piney_render::{Figure, Figures, Likeness, Places, Worn};
use piney_rules::ground::Ground;
use piney_rules::hook::{Draw, Stage};
use piney_rules::{Action, Book, Config, Hook, Look};
use piney_world::shape::{Face, Solids};

use crate::settings::Display;

/// What of a scene's frames holds its first: under 130 KB in those looked at.
const FIRST_FRAME: usize = 1 << 20;

/// The disc the shapes are read from.
struct Disc<A> {
    /// None where only the members of `DATA.BIN` are at hand.
    iso: Option<PathBuf>,
    archive: A,
    volume: Volume,
}

/// What `screen` asks for in place of the models of the game on the disc at
/// `iso`. A shot `waits` for each, a window draws on.
pub(crate) fn figures(screen: &Display, waits: bool, iso: &Path, archive: &Arc<Archive>, volume: Volume) -> Figures {
    if !screen.mod_models {
        return Figures::default();
    }
    // A player's own mods after the program's: theirs hold.
    let mods = piney_mods::shipped().iter().chain(piney_mods::loaded());
    of(mods.flat_map(|m| m.models.clone()).collect(), waits, iso, archive, volume)
}

/// `models` in place of those of the game on the disc at `iso`.
pub(crate) fn of(models: Models, waits: bool, iso: &Path, archive: &Arc<Archive>, volume: Volume) -> Figures {
    Disc { iso: Some(iso.to_path_buf()), archive: archive.clone(), volume }.figures(models, waits)
}

/// The finer models of the disc at `iso` that the program's own mods draw in
/// place of its bodies, as shapes to do so: each by the body's file.
pub(crate) fn finer(iso: &Path, archive: &Arc<Archive>, volume: Volume) -> Vec<(String, piney_glb::Shape)> {
    let mods = piney_mods::load_shipped().iter().chain(piney_mods::loaded());
    let models: Models = mods.flat_map(|m| m.models.clone()).collect();
    // Which is for which is for their rules to say, all of them on.
    let on = piney_rules::all().iter().map(|r| (r.manifest().id.to_string(), true)).collect();
    let mut rules = Book::default();
    rules.configure(&Config { on, ..Config::default() });
    let hook = Hook::Draw(Draw { stage: Stage::Area, at: None });
    let looks = rules.hook(volume, &hook, &mut SaveData::new());
    let disc = Disc { iso: Some(iso.to_path_buf()), archive: archive.clone(), volume };
    let shape = |body: &str, name: &str| {
        let figure = disc.figure(&models, name)?;
        figure.shape(&disc.file(body)?).ok_or_else(|| format!("it is not on the bones of {body}"))
    };
    let finer = looks.into_iter().filter_map(|a| {
        let Action::Look(Look::Model { name: body, instead: Some(instead) }) = a else { return None };
        let made = shape(&body, &instead).map_err(|why| tracing::warn!("the model {instead}: {why}"));
        made.ok().map(|shape| (body, shape))
    });
    finer.collect()
}

/// What of the model the mods call `name` is solid.
pub(crate) fn solids(name: &str, from: &Source) -> Result<Solids, String> {
    let mods = piney_mods::shipped().iter().chain(piney_mods::loaded());
    let recipe = mods.rev().find_map(|m| m.models.get_key_value(name));
    let (name, recipe) = recipe.ok_or("no mod has it")?;
    solids_of(name, recipe, from)
}

/// What of `recipe`, called `name`, is solid.
pub(crate) fn solids_of(name: &str, recipe: &Recipe, from: &Source) -> Result<Solids, String> {
    let shape = match &recipe.shape {
        Shape::Own(file) => read_shape(file)?,
        Shape::Disc { .. } => {
            let disc = Disc { iso: from.disc.map(Path::to_path_buf), archive: from.archive, volume: from.volume };
            // How it looks is nothing to this.
            let bare = Recipe { pictures: BTreeMap::new(), ..recipe.clone() };
            let figure = disc.figure(&[(name.to_string(), bare)].into(), name)?;
            figure.by_itself().ok_or("it draws nothing")?
        }
    };
    let ground = |of: Option<&piney_glb::Material>| {
        let name = match &recipe.shape {
            Shape::Own(_) => of.map(|m| &m.name),
            // The disc's have numbers for names, so theirs is their picture's.
            Shape::Disc { .. } => of.and_then(|m| Some(&shape.pictures.get(m.picture?)?.name)),
        };
        let name = name.map_or("", String::as_str);
        recipe.ground.get(name).copied().unwrap_or_else(|| Ground::named(name))
    };
    let faces = piney_render::triangles(&shape).filter_map(|(at, of)| Some(Face { at, ground: ground(of)? }));
    Ok(Solids { faces: faces.collect(), fenced: recipe.fenced, gaps: recipe.gaps.clone() })
}

fn read_shape(file: &OwnFile) -> Result<piney_glb::Shape, String> {
    piney_glb::read(&file.read()?).map_err(|e| format!("{file}: {e}"))
}

impl Disc<Arc<Archive>> {
    fn figures(self, models: Models, waits: bool) -> Figures {
        let names = Arc::new(models.iter().filter(|(_, r)| r.on.is_empty()).map(|(name, _)| name.clone()).collect());
        let mut beside: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (name, recipe) in &models {
            recipe.on.iter().for_each(|on| beside.entry(on.clone()).or_default().push(name.clone()));
        }
        let make = move |name: &str| {
            let made = self.figure(&models, name);
            made.map_err(|why| tracing::warn!("the model {name}: {why}")).ok()
        };
        Figures { names, beside: Arc::new(beside), make: Some(Arc::new(make)), waits }
    }
}

impl<A: Deref<Target = Archive>> Disc<A> {
    fn figure(&self, models: &Models, name: &str) -> Result<Figure, String> {
        let Recipe { shape, pictures, in_place, .. } = models.get(name).ok_or("no mod has it")?;
        let (file, models) = match shape {
            Shape::Disc { file, models } => (file, models),
            Shape::Own(own) => return made(name, own, pictures, |file| self.file(file)),
        };
        let pictures = pictures.iter().filter_map(|(of, picture)| match picture {
            Picture::Named(name) => Some((of, name)),
            Picture::Own(_) => None,
        });
        let pictures = pictures.map(|(of, picture)| {
            let (file, picture) = match picture.split_once('+') {
                Some((file, picture)) => (Some(Arc::new(self.file(file)?)), picture),
                None => (None, picture.as_str()),
            };
            Ok(Likeness { of: of.clone(), picture: picture.to_string(), file })
        });
        let pictures = pictures.collect::<Result<Vec<_>, String>>()?;
        let read = self.file(file)?;
        let places = self.places(file, &read)?;
        let figure = Figure::new(name, read, &places, models, pictures)?;
        Ok(if *in_place { figure.in_place() } else { figure })
    }

    fn scene_file(&self, name: &str, most: Option<usize>) -> Result<Vec<u8>, String> {
        let iso = self.iso.as_ref().ok_or("it is in no file a solid thing can be of")?;
        let mut iso = crate::open_disc(iso).map_err(|e| e.to_string())?;
        piney_stream::load::by_name(&mut iso, self.volume, name, most).map_err(|e| e.to_string())
    }

    /// The file `name`: a member of `DATA.BIN`, or a scene's.
    fn file(&self, name: &str) -> Result<File, String> {
        let bytes = self.archive.inflate_named(name).or_else(|_| self.scene_file(name, None))?;
        File::read(bytes).map_err(|e| format!("{name}: {e}"))
    }

    /// Where the objects of `file` stand: as the scene begins, whose frames
    /// are the file of the same name without the `e`, or as the file's own
    /// first animation does.
    fn places(&self, name: &str, file: &File) -> Result<Places, String> {
        let frames = name.strip_suffix('e').and_then(|n| self.scene_file(n, Some(FIRST_FRAME)).ok());
        let Some(frames) = frames else {
            let first = file.scene.animes.first().and_then(|a| file.scene.anime_frame0(&file.ccs, a).ok());
            return Ok(first.map_or_else(Places::default, |f| Places::of(&file.ccs, &f)));
        };
        let of = |e: piney_data::Error| format!("the frames of {name}: {e}");
        let ccs = Ccs::parse(frames).map_err(of)?;
        let places = Scene::read(&ccs).map_err(of)?.first_places(&ccs);
        Ok(Places::of(&ccs, &places))
    }
}

/// The figure `name` of a mod's `own` model, whose materials may have
/// pictures of the disc's: `file` reads one of its files.
fn made(
    name: &str,
    own: &OwnFile,
    pictures: &BTreeMap<String, Picture>,
    file: impl Fn(&str) -> Result<File, String>,
) -> Result<Figure, String> {
    let mut shape = read_shape(own)?;
    let mut alike = Vec::new();
    for (of, picture) in pictures {
        let picture = match picture {
            Picture::Named(name) => name.clone(),
            Picture::Own(png) => {
                // Called as no picture in the file is.
                let name = png.to_string();
                shape.pictures.push(piney_glb::Picture {
                    name: name.clone(),
                    kind: piney_glb::Kind::Png,
                    data: png.read()?.into_owned(),
                });
                name
            }
        };
        alike.push(Likeness { of: of.clone(), picture, file: None });
    }
    let mut files: BTreeMap<&str, Option<Arc<File>>> = BTreeMap::new();
    let mut worn = Vec::new();
    for m in &shape.materials {
        let Some((of, picture)) = piney_render::disc_picture(&m.name) else { continue };
        let from = files.entry(of).or_insert_with(|| {
            // Another volume's disc may not have it.
            let read = file(of).map_err(|why| tracing::warn!("the model {name}, its material {}: {why}", m.name));
            read.ok().map(Arc::new)
        });
        let worn_by = |file| Worn { material: m.name.clone(), picture: picture.to_string(), file };
        worn.extend(from.clone().map(worn_by));
    }
    Figure::of(name, &shape, &alike, &worn)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mod's own file as a figure, with a picture beside it; and what is
    /// wrong with one that is none.
    #[test]
    fn a_model_of_ones_own_is_read() {
        let dir = std::env::temp_dir().join(format!("piney-own-model-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let glb = dir.join("ctu1body.glb");
        let vertex = |x: f32, y: f32| piney_glb::Vertex {
            place: glam::vec3(x, y, 0.0),
            normal: glam::Vec3::Z,
            st: [x, y],
            on: Vec::new(),
        };
        let mesh = piney_glb::Mesh {
            name: "sign".into(),
            vertices: vec![vertex(0.0, 0.0), vertex(1.0, 0.0), vertex(0.0, 1.0)],
            triangles: vec![[0, 1, 2]],
            ..piney_glb::Mesh::default()
        };
        let shape = piney_glb::Shape { meshes: vec![mesh], ..piney_glb::Shape::default() };
        std::fs::write(&glb, piney_glb::write(&shape)).unwrap();
        let png = dir.join("green.png");
        std::fs::write(&png, piney_data::png::encode(1, 1, &[0, 255, 0, 255])).unwrap();
        let none = |file: &str| Err(format!("no file {file}"));
        let own = OwnFile::At(glb.clone());
        let why = |picture: Picture| made("ctu1body", &own, &[("TEX_a".to_string(), picture)].into(), none).err();
        assert_eq!(why(Picture::Own(png.into())), None);
        // One in the program itself is the same.
        let bytes: &'static [u8] = std::fs::read(&glb).unwrap().leak();
        let given = OwnFile::Given("models/ctu1body.glb", bytes);
        assert!(made("ctu1body", &given, &BTreeMap::new(), none).is_ok());
        assert_eq!(why(Picture::Named("TEX_b".into())).unwrap(), "no picture TEX_b");
        std::fs::write(&glb, "none").unwrap();
        let broken = made("ctu1body", &own, &BTreeMap::new(), none).err().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(broken, format!("{}: it is no .glb file", glb.display()));
    }

    /// The hill of Lia Fail is solid where the town draws it: behind the gate,
    /// which is at 0, and the plaza round that.
    #[test]
    fn the_ground_of_lia_fail_is_where_it_is_drawn() {
        let Some(iso) = crate::testing::check_disc(Volume::Qua) else { return };
        crate::test_mods::load();
        let archive = piney_data::iso::Iso::open(&iso).unwrap().read_path("DATA/DATA.BIN").unwrap();
        let archive = Archive::new(archive).unwrap();
        let made = solids("lia-fail", &Source::new(&archive, Volume::Qua)).unwrap();
        let all = || made.faces.iter().flat_map(|f| f.at);
        let (low, high) = (all().reduce(glam::Vec3::min).unwrap(), all().reduce(glam::Vec3::max).unwrap());
        let is = |p: glam::Vec3, x: f32, y: f32| (p.x - x).abs() < 5.0 && (p.y - y).abs() < 5.0;
        assert!(is(low, -2359.0, -1200.0) && is(high, 2625.0, 4299.0), "{low} to {high}");
        assert!(made.fenced && low.z.abs() < 0.1 && high.z > 1200.0, "{low} to {high}");
        // The leaves of its trees are `TEX_sr6obj_7`, of 2,176 triangles.
        assert!(made.faces.len() < 3000, "{} faces", made.faces.len());
    }
}
