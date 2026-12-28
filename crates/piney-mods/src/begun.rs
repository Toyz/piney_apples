//! A mod begun for someone who wants to make one (docs/port/mods.md, "Begun for
//! you"): a folder with a manifest and a script that does a little, and for
//! Lua the names an editor completes.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::{MANIFEST, names};

/// What a script is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Lua,
    Rhai,
}

/// Where the names are, in a mod's folder: no script of its, by the dot.
const NAMES: &str = ".names";

/// The mod `name` begun in the mods folder `dir`, in a folder that was not
/// there, which is given back.
pub fn begin(dir: &Path, name: &str, language: Language) -> io::Result<PathBuf> {
    let (word, folder) = free(dir, name);
    let (ending, script) = match language {
        Language::Lua => ("lua", include_str!("begun/script.lua")),
        Language::Rhai => ("rhai", include_str!("begun/script.rhai")),
    };
    let name = toml::Value::String(name.trim().into()).to_string();
    let manifest = include_str!("begun/mod.toml");
    let manifest = manifest.replace("{ID}", &word).replace("{ENDING}", ending).replace("{NAME}", &name);
    fs::create_dir_all(&folder)?;
    fs::write(folder.join(MANIFEST), manifest)?;
    fs::write(folder.join(format!("{word}.{ending}")), script)?;
    if language == Language::Lua {
        write_names(&folder)?;
    }
    Ok(folder)
}

/// The names of this version for the Lua language server, put into the folder
/// `of` a mod, and its settings for them unless it has some.
pub fn write_names(of: &Path) -> io::Result<()> {
    fs::create_dir_all(of.join(NAMES))?;
    fs::write(of.join(NAMES).join("piney.lua"), names::lua())?;
    let settings = of.join(".luarc.json");
    if settings.exists() { Ok(()) } else { fs::write(settings, include_str!("begun/luarc.json")) }
}

/// A word for the rule of a mod called `name`, which no other has, and a
/// folder for it in `dir` that is not there.
fn free(dir: &Path, name: &str) -> (String, PathBuf) {
    let words: Vec<String> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    let words = if words.is_empty() { vec!["my".into(), "mod".into()] } else { words };
    let numbered = (2..).map(|n| [&words[..], &[n.to_string()]].concat());
    let free = |w: &Vec<String>| !dir.join(w.join("-")).exists() && piney_rules::find(&w.join("_")).is_none();
    let first = std::iter::once(words.clone()).chain(numbered).find(free).unwrap_or(words.clone());
    (first.join("_"), dir.join(first.join("-")))
}
