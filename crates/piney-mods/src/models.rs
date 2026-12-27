//! A mod's `models` folder: shapes for the game's models to be drawn as
//! (docs/port/models.md). Each file is one, called by its name without the
//! ending, and says which models of the player's disc it is made of.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::manifest::LARGEST;
use crate::{Fault, MODELS};

/// The shapes of a mod, by their names.
pub type Models = BTreeMap<String, Recipe>;

/// What a shape is made of.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    /// The file of the disc its models are in: one of `DATA.BIN`, or a
    /// scene's.
    pub file: String,
    /// Their names, `MDL_` and all: at most one body, and rigid ones.
    pub models: Vec<String>,
    /// Its pictures by those of the game's they stand for: where the game's
    /// model changes its own, and where a rule paints one. Another file's is
    /// `str0130e+TEX_ckitbodh2`.
    #[serde(default)]
    pub pictures: BTreeMap<String, String>,
}

/// The shapes in the folder `dir`.
pub(crate) fn read(dir: &Path) -> Result<Models, Fault> {
    let fault = |file: &str, why| Fault::File { file: format!("{MODELS}/{file}"), why };
    let mut models = Models::new();
    for entry in std::fs::read_dir(dir).map_err(|e| fault("", e))? {
        let entry = entry.map_err(|e| fault("", e))?;
        let Ok(file) = entry.file_name().into_string() else { continue };
        let Some(name) = name_of(&file) else { continue };
        if entry.metadata().map_err(|e| fault(&file, e))?.len() > LARGEST {
            return Err(Fault::Large { file: format!("{MODELS}/{file}") });
        }
        let text = std::fs::read_to_string(entry.path()).map_err(|e| fault(&file, e))?;
        models.insert(name.to_string(), parsed(&file, &text)?);
    }
    Ok(models)
}

/// Those among the files of a mod that is in the program itself.
pub(crate) fn given(files: crate::shipped::Given) -> Result<Models, Fault> {
    let of = files.iter().filter_map(|&(path, text)| {
        let file = path.strip_prefix(MODELS)?.strip_prefix('/')?;
        Some((name_of(file)?, file, text))
    });
    of.map(|(name, file, text)| Ok((name.to_string(), parsed(file, text)?))).collect()
}

fn name_of(file: &str) -> Option<&str> {
    file.strip_suffix(".toml").filter(|name| !name.is_empty() && !name.starts_with('.'))
}

fn parsed(file: &str, text: &str) -> Result<Recipe, Fault> {
    let fault = |line: usize, what: &str| Fault::Model(format!("{MODELS}/{file}:{line}: {what}"));
    let recipe: Recipe = toml::from_str(text).map_err(|e: toml::de::Error| {
        let line = e.span().map_or(1, |s| text[..s.start.min(text.len())].matches('\n').count() + 1);
        fault(line, e.message())
    })?;
    if recipe.models.is_empty() { Err(fault(1, "it has no models")) } else { Ok(recipe) }
}
