//! Mods: rules of a player's own (docs/port/mods.md). A mod is a folder in
//! the mods folder with a `mod.toml` that says what it is and the scripts of
//! its rules, in Lua or Rhai by the file's ending. A script's rule is a rule
//! like any other ([`piney_rules::Rule`]): the hooks it has a function for
//! reach it with their view, what it answers are the same actions, its state
//! is the port's to keep. It has nothing else in reach: no file, no clock,
//! no chance, and a bound on its work and its memory.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

mod actions;
mod fault;
mod lua;
mod manifest;
mod questions;
mod rhai;
mod room;
mod script;
mod view;

#[cfg(test)]
mod tests;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub use fault::Fault;
use piney_rules::{Manifest, Rule};

/// What scripts are written against: the hooks' views, `this` and the
/// actions. A mod names the one it was made for (`api` in its manifest);
/// one made for a later one is refused.
pub const API: u32 = 1;

/// The file that makes a folder a mod.
pub const MANIFEST: &str = "mod.toml";

/// The folder in it for pictures in place of the game's textures.
pub const TEXTURES: &str = "textures";

/// The folder in it for recordings in place of the game's sounds.
pub const SOUNDS: &str = "sounds";

/// The folder in it for translation files, in place of the game's texts.
pub const TEXT: &str = "text";

/// A mod of the mods folder, loaded or not.
#[derive(Debug)]
pub struct Mod {
    /// Its folder's name, by which mods are ordered.
    pub folder: String,
    /// What its manifest says; its folder's name for one that cannot be read.
    pub name: String,
    pub version: String,
    pub author: String,
    pub about: String,
    /// Its rules, in its manifest's order; none unless all of it is sound.
    pub rules: Vec<&'static Manifest>,
    /// Its folder of pictures for the game's textures (docs/port/textures.md),
    /// if it has one and is sound.
    pub textures: Option<PathBuf>,
    /// Its folder of recordings for the game's sounds (docs/port/sounds.md),
    /// likewise.
    pub sounds: Option<PathBuf>,
    /// Its folder of translation files for the game's texts
    /// (docs/port/text.md), likewise.
    pub text: Option<PathBuf>,
    pub fault: Option<Fault>,
}

/// Its line in a log: what it is and its rules, or why it is not loaded.
impl std::fmt::Display for Mod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Mod { folder, name, version, .. } = self;
        match &self.fault {
            Some(fault) => write!(f, "mod {folder} is not loaded: {fault}"),
            None => {
                write!(f, "mod {folder}: {name} {version}")?;
                if !self.rules.is_empty() {
                    let rules: Vec<_> = self.rules.iter().map(|r| r.id).collect();
                    write!(f, ", rules: {}", rules.join(", "))?;
                }
                if self.textures.is_some() {
                    write!(f, ", textures")?;
                }
                if self.sounds.is_some() {
                    write!(f, ", sounds")?;
                }
                if self.text.is_some() {
                    write!(f, ", text")?;
                }
                Ok(())
            }
        }
    }
}

static LOADED: OnceLock<Vec<Mod>> = OnceLock::new();

/// The mods of `dir`, read and their rules registered, in their folders'
/// order (so a hook reaches them in it): once for a run of the program,
/// before anything asks which rules there are.
pub fn load(dir: &Path) -> &'static [Mod] {
    LOADED.get_or_init(|| {
        let mods = all_of(dir);
        for m in &mods {
            match m.fault {
                None => tracing::info!("{m}"),
                Some(_) => tracing::warn!("{m}"),
            }
        }
        mods
    })
}

/// What [`load`] found; nothing before it.
pub fn loaded() -> &'static [Mod] {
    LOADED.get().map_or(&[], Vec::as_slice)
}

/// The folder of the mod `name` in the mods folder `dir`, for pictures alone:
/// made with its manifest and its textures folder, or left as it is.
pub fn for_textures(dir: &Path, name: &str, about: &str) -> std::io::Result<PathBuf> {
    // A name with a dot first would be passed over.
    let folder = dir.join(name.trim_start_matches('.'));
    std::fs::create_dir_all(folder.join(TEXTURES))?;
    let said = |s: &str| toml::Value::String(s.into());
    let manifest = format!("api = {API}\nname = {}\nabout = {}\n", said(name), said(about));
    match std::fs::File::create_new(folder.join(MANIFEST)) {
        Ok(mut f) => f.write_all(manifest.as_bytes())?,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    Ok(folder)
}

/// The folders of `dir`, each read and registered. A folder whose name
/// begins with a dot is left alone.
fn all_of(dir: &Path) -> Vec<Mod> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut folders: Vec<String> = entries
        .filter_map(|e| e.ok().filter(|e| e.path().is_dir())?.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.'))
        .collect();
    folders.sort();
    folders.into_iter().map(|name| one(&dir.join(&name), name)).collect()
}

/// The mod in `dir`: all of its rules registered, or none and why.
fn one(dir: &Path, folder: String) -> Mod {
    let mut m = Mod {
        name: folder.clone(),
        folder,
        version: String::new(),
        author: String::new(),
        about: String::new(),
        rules: Vec::new(),
        textures: None,
        sounds: None,
        text: None,
        fault: None,
    };
    let read = manifest::read(dir).and_then(|said| {
        (m.name, m.version, m.author, m.about) = (said.name, said.version, said.author, said.about);
        let rules = said.rule.into_iter().map(|r| script::Script::of(dir, r)).collect::<Result<Vec<_>, _>>()?;
        // A rule is for as long as the program runs, as the bundled ones are.
        let rules: Vec<&'static dyn Rule> = rules.into_iter().map(|r| &*Box::leak(Box::new(r)) as _).collect();
        piney_rules::register_all(&rules)?;
        Ok(rules.iter().map(|r| r.manifest()).collect())
    });
    match read {
        Ok(rules) => {
            let own = |folder| Some(dir.join(folder)).filter(|d| d.is_dir());
            (m.rules, m.textures, m.sounds, m.text) = (rules, own(TEXTURES), own(SOUNDS), own(TEXT));
        }
        Err(fault) => m.fault = Some(fault),
    }
    m
}
