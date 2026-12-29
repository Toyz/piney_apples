//! A mod's `models` folder: shapes for the game's models to be drawn as
//! (docs/port/models.md). Each is called by its file's name without the
//! ending: a `.glb` is one as it is, a `.toml` says what one is made of.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use piney_rules::ground::{Gap, Ground};
use serde::Deserialize;

use crate::manifest::LARGEST;
use crate::shipped::{Given, text};
use crate::{Fault, MODELS};

/// The ending of a model made in another program, and of a recipe.
const MADE: &str = ".glb";
const SAID: &str = ".toml";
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
    Own(OwnFile),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picture {
    /// By its name, in the shape's file or, with one before a `+`, in another.
    Named(String),
    /// A PNG of the mod's own.
    Own(OwnFile),
}

/// A file beside the recipes.
#[derive(Clone, PartialEq, Eq)]
pub enum OwnFile {
    At(PathBuf),
    /// In the program itself, by its name in the mod.
    Given(&'static str, &'static [u8]),
}

impl OwnFile {
    /// All that is in it, or why it cannot be read.
    pub fn read(&self) -> Result<Cow<'static, [u8]>, String> {
        match self {
            OwnFile::At(path) => std::fs::read(path).map(Cow::Owned).map_err(|e| format!("{self}: {e}")),
            OwnFile::Given(_, bytes) => Ok(Cow::Borrowed(bytes)),
        }
    }
}

impl From<PathBuf> for OwnFile {
    fn from(path: PathBuf) -> OwnFile {
        OwnFile::At(path)
    }
}

impl fmt::Display for OwnFile {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            OwnFile::At(path) => path.display().fmt(f),
            OwnFile::Given(name, _) => f.write_str(name),
        }
    }
}

impl fmt::Debug for OwnFile {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:?}", self.to_string())
    }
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

/// Where a mod's models are.
enum Place<'a> {
    Folder(&'a Path),
    Given(Given),
}

/// The shapes in the folder `dir`; none if it is not there.
pub(crate) fn read(dir: &Path) -> Result<Models, Fault> {
    if !dir.is_dir() {
        return Ok(Models::new());
    }
    let fault = |file: &str, why| Fault::File { file: format!("{MODELS}/{file}"), why };
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| fault("", e))? {
        let entry = entry.map_err(|e| fault("", e))?;
        let Ok(file) = entry.file_name().into_string() else { continue };
        let mut said = String::new();
        if name_of(&file, SAID).is_some() {
            if entry.metadata().map_err(|e| fault(&file, e))?.len() > LARGEST {
                return Err(Fault::Large { file: format!("{MODELS}/{file}") });
            }
            said = std::fs::read_to_string(entry.path()).map_err(|e| fault(&file, e))?;
        }
        files.push((file, said));
    }
    all(files.iter().map(|(file, said)| (file.as_str(), said.as_str())), &Place::Folder(dir))
}

/// Those among the files of a mod that is in the program itself.
pub(crate) fn given(files: Given) -> Result<Models, Fault> {
    let own = files.iter().filter_map(|&(path, bytes)| Some((path.strip_prefix(MODELS)?.strip_prefix('/')?, bytes)));
    all(own.map(|(file, bytes)| (file, text(bytes))), &Place::Given(files))
}

/// The shapes of these files in `place`, each with its text if it is one.
fn all<'a>(files: impl Iterator<Item = (&'a str, &'a str)>, place: &Place) -> Result<Models, Fault> {
    let (mut said, mut made) = (Models::new(), Models::new());
    for (file, text) in files {
        if let Some(name) = name_of(file, MADE) {
            made.insert(name.to_string(), Recipe::of(Shape::Own(place.own(file)?)));
        }
        if let Some(name) = name_of(file, SAID) {
            said.insert(name.to_string(), parsed(file, text, place)?);
        }
    }
    // One of both kinds is what its recipe says.
    made.append(&mut said);
    Ok(made)
}

fn name_of<'a>(file: &'a str, ending: &str) -> Option<&'a str> {
    file.strip_suffix(ending).filter(|name| !name.is_empty() && !name.starts_with('.'))
}

impl Place<'_> {
    /// The file `name` beside the recipes.
    fn own(&self, name: &str) -> Result<OwnFile, Fault> {
        let file = format!("{MODELS}/{name}");
        if name.contains(['/', '\\']) {
            return Err(Fault::Model(format!("{file} is not beside its recipe")));
        }
        match self {
            Place::Folder(dir) => {
                let path = dir.join(name);
                match path.metadata() {
                    Ok(m) if m.len() > LARGEST_MADE => Err(Fault::Large { file }),
                    Ok(_) => Ok(OwnFile::At(path)),
                    Err(why) => Err(Fault::File { file, why }),
                }
            }
            Place::Given(files) => match files.iter().find(|f| f.0 == file) {
                Some(&(name, bytes)) => Ok(OwnFile::Given(name, bytes)),
                None => Err(Fault::File { file, why: std::io::ErrorKind::NotFound.into() }),
            },
        }
    }
}

/// What the recipe `text` in `place` says.
fn parsed(file: &str, text: &str, place: &Place) -> Result<Recipe, Fault> {
    let fault = |line: usize, what: &str| Fault::Model(format!("{MODELS}/{file}:{line}: {what}"));
    let said: Said = toml::from_str(text).map_err(|e: toml::de::Error| {
        let line = e.span().map_or(1, |s| text[..s.start.min(text.len())].matches('\n').count() + 1);
        fault(line, e.message())
    })?;
    let made = said.file.ends_with(MADE);
    let shape = match (made, said.models.is_empty()) {
        (true, true) => Shape::Own(place.own(&said.file)?),
        (true, false) => return Err(fault(1, "a .glb is drawn whole, and has no models to name")),
        (false, true) => return Err(fault(1, "it has no models")),
        (false, false) => Shape::Disc { file: said.file, models: said.models },
    };
    let picture = |(of, name): (String, String)| {
        let own = made && name.ends_with(".png");
        Ok((of, if own { Picture::Own(place.own(&name)?) } else { Picture::Named(name) }))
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
