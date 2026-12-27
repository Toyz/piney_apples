//! The mods' shapes for the game's models (docs/port/models.md), made of what
//! is on the player's own disc as the renderer first draws each.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::ccs::Ccs;
use piney_data::scene::Scene;
use piney_data::volume::Volume;
use piney_mods::Models;
use piney_render::assets::File;
use piney_render::{Figure, Figures, Likeness, Places};

use crate::settings::Display;

/// What of a scene's frames holds its first: under 130 KB in those looked at.
const FIRST_FRAME: usize = 1 << 20;

/// The disc the shapes are read from.
pub(crate) struct Disc {
    iso: PathBuf,
    archive: Arc<Archive>,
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
    let models: Models = mods.flat_map(|m| m.models.clone()).collect();
    let disc = Disc { iso: iso.to_path_buf(), archive: archive.clone(), volume };
    disc.figures(models, waits)
}

impl Disc {
    fn figures(self, models: Models, waits: bool) -> Figures {
        let names = Arc::new(models.keys().cloned().collect());
        let make = move |name: &str| {
            let made = self.figure(&models, name);
            made.map_err(|why| tracing::warn!("the model {name}: {why}")).ok()
        };
        Figures { names, make: Some(Arc::new(make)), waits }
    }

    fn figure(&self, models: &Models, name: &str) -> Result<Figure, String> {
        let recipe = models.get(name).ok_or("no mod has it")?;
        let pictures = recipe.pictures.iter().map(|(of, picture)| {
            let (file, picture) = match picture.split_once('+') {
                Some((file, picture)) => (Some(Arc::new(self.file(file)?)), picture),
                None => (None, picture.as_str()),
            };
            Ok(Likeness { of: of.clone(), picture: picture.to_string(), file })
        });
        let pictures = pictures.collect::<Result<Vec<_>, String>>()?;
        let file = self.file(&recipe.file)?;
        let places = self.places(&recipe.file, &file)?;
        Figure::new(name, file, &places, &recipe.models, pictures)
    }

    fn scene_file(&self, name: &str, most: Option<usize>) -> Result<Vec<u8>, String> {
        let mut iso = crate::open_disc(&self.iso).map_err(|e| e.to_string())?;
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
