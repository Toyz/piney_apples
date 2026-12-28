//! A mod's `models` folder: shapes for the game's models to be drawn as
//! (docs/port/models.md). Each is called by its file's name without the
//! ending: a `.glb` is one as it is, a `.toml` says what one is made of.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use piney_rules::ground::{Gap, Ground};
use serde::Deserialize;

use crate::manifest::LARGEST;
use crate::{Fault, MODELS};

/// The ending of a model made in another program.
const MADE: &str = ".glb";
/// The largest file such a one, or a picture beside it, may be.
const LARGEST_MADE: u64 = 64 << 20;

/// The shapes of a mod, by their names.
pub type Models = BTreeMap<String, Recipe>;

/// What a shape is made of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub shape: Shape,
    /// Its pictures by those of the game's they stand for: where the game's
    /// model changes its own, and where a rule paints one. Another file's is
    /// `str0130e+TEX_ckitbodh2`.
    pub pictures: BTreeMap<String, Picture>,
    /// What is solid of it that is of the material called so, None for nothing
    /// ([`Ground`]); what is not said, the material's name says.
    pub ground: BTreeMap<String, Option<Ground>>,
    /// Where it is solid, nobody goes over an edge of it into nothing.
    pub fenced: bool,
    /// Where it is not fenced for all that.
    pub gaps: Vec<Gap>,
    /// One of the disc's, by itself, is where its own map has it, seen from
    /// where it is put, and not with its middle there.
    pub in_place: bool,
    /// What it is drawn beside, not in the place of anything: the game's files
    /// and models by the names a shape in their place would have.
    pub on: Vec<String>,
}

impl Recipe {
    /// `shape` as it is.
    pub fn of(shape: Shape) -> Recipe {
        let (pictures, ground) = (BTreeMap::new(), BTreeMap::new());
        Recipe { shape, pictures, ground, fenced: false, gaps: Vec::new(), in_place: false, on: Vec::new() }
    }
}

/// Where a shape's models are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    /// In the file of the disc called so, one of `DATA.BIN` or a scene's: these
    /// of it, `MDL_` and all, at most one body, and rigid ones.
    Disc { file: String, models: Vec<String> },
    /// The mod's own, a `.glb`, all of it.
    Own(PathBuf),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picture {
    /// By its name, in the shape's file or, with one before a `+`, in another.
    Named(String),
    /// A PNG of the mod's own.
    Own(PathBuf),
}

/// A recipe as its file says it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Said {
    file: String,
    #[serde(default)]
    models: Vec<String>,
    #[serde(default)]
    pictures: BTreeMap<String, String>,
    #[serde(default)]
    ground: BTreeMap<String, String>,
    #[serde(default)]
    fenced: bool,
    #[serde(default)]
    gaps: Vec<Gap>,
    #[serde(default)]
    in_place: bool,
    #[serde(default)]
    on: Vec<String>,
}

/// The shapes in the folder `dir`.
pub(crate) fn read(dir: &Path) -> Result<Models, Fault> {
    let fault = |file: &str, why| Fault::File { file: format!("{MODELS}/{file}"), why };
    let (mut models, mut made) = (Models::new(), Models::new());
    for entry in std::fs::read_dir(dir).map_err(|e| fault("", e))? {
        let entry = entry.map_err(|e| fault("", e))?;
        let Ok(file) = entry.file_name().into_string() else { continue };
        if let Some(name) = name_of(&file, MADE) {
            let recipe = Recipe::of(Shape::Own(own(dir, &file)?));
            made.insert(name.to_string(), recipe);
        }
        let Some(name) = name_of(&file, ".toml") else { continue };
        if entry.metadata().map_err(|e| fault(&file, e))?.len() > LARGEST {
            return Err(Fault::Large { file: format!("{MODELS}/{file}") });
        }
        let text = std::fs::read_to_string(entry.path()).map_err(|e| fault(&file, e))?;
        models.insert(name.to_string(), parsed(&file, &text, Some(dir))?);
    }
    // One of both kinds is what its recipe says.
    made.append(&mut models);
    Ok(made)
}

/// Those among the files of a mod that is in the program itself.
pub(crate) fn given(files: crate::shipped::Given) -> Result<Models, Fault> {
    let of = files.iter().filter_map(|&(path, text)| {
        let file = path.strip_prefix(MODELS)?.strip_prefix('/')?;
        Some((name_of(file, ".toml")?, file, text))
    });
    of.map(|(name, file, text)| Ok((name.to_string(), parsed(file, text, None)?))).collect()
}

fn name_of<'a>(file: &'a str, ending: &str) -> Option<&'a str> {
    file.strip_suffix(ending).filter(|name| !name.is_empty() && !name.starts_with('.'))
}

/// The file `name` beside the recipes in `dir`.
fn own(dir: &Path, name: &str) -> Result<PathBuf, Fault> {
    let file = format!("{MODELS}/{name}");
    if name.contains(['/', '\\']) {
        return Err(Fault::Model(format!("{file} is not beside its recipe")));
    }
    let path = dir.join(name);
    match path.metadata() {
        Ok(m) if m.len() > LARGEST_MADE => Err(Fault::Large { file }),
        Ok(_) => Ok(path),
        Err(why) => Err(Fault::File { file, why }),
    }
}

/// What the recipe `text` says, `dir` the folder it is in; None in the
/// program itself, which has no models of its own making.
fn parsed(file: &str, text: &str, dir: Option<&Path>) -> Result<Recipe, Fault> {
    let fault = |line: usize, what: &str| Fault::Model(format!("{MODELS}/{file}:{line}: {what}"));
    let said: Said = toml::from_str(text).map_err(|e: toml::de::Error| {
        let line = e.span().map_or(1, |s| text[..s.start.min(text.len())].matches('\n').count() + 1);
        fault(line, e.message())
    })?;
    let made = dir.filter(|_| said.file.ends_with(MADE));
    let shape = match made {
        Some(_) if !said.models.is_empty() => return Err(fault(1, "a .glb is drawn whole, and has no models to name")),
        Some(dir) => Shape::Own(own(dir, &said.file)?),
        None if said.models.is_empty() => return Err(fault(1, "it has no models")),
        None => Shape::Disc { file: said.file, models: said.models },
    };
    let picture = |(of, name): (String, String)| {
        let picture = match made.filter(|_| name.ends_with(".png")) {
            Some(dir) => Picture::Own(own(dir, &name)?),
            None => Picture::Named(name),
        };
        Ok((of, picture))
    };
    let pictures = said.pictures.into_iter().map(picture).collect::<Result<_, Fault>>()?;
    let ground = said.ground.into_iter().map(|(of, text)| Ok((of, Ground::said(&text).map_err(|why| fault(1, &why))?)));
    let ground = ground.collect::<Result<_, Fault>>()?;
    if !said.fenced && !said.gaps.is_empty() {
        return Err(fault(1, "its gaps are in a fence, and it has none: fenced = true"));
    }
    let Said { fenced, gaps, in_place, on, .. } = said;
    Ok(Recipe { shape, pictures, ground, fenced, gaps, in_place, on })
}
