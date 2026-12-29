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
mod again;
mod air;
mod areas;
mod begun;
mod counters;
pub mod disc;
mod drawing;
mod fault;
mod files;
mod foes;
mod harm;
mod healing;
mod limits;
mod lua;
mod manifest;
mod menus;
mod models;
mod moves;
mod names;
mod orders;
mod packed;
pub mod patch;
mod placing;
mod questions;
mod ranch;
mod rhai;
mod room;
mod rules;
mod script;
mod shipped;
mod shown;
mod signs;
mod sounds;
mod switches;
mod tables;
mod town_map;
mod view;
mod walkers;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub use again::{Again, Watch, reload};
pub use begun::{Language, begin, write_names};
use disc::Disc;
pub use disc::with_versions;
pub use fault::Fault;
use files::Files;
use manifest::{Need, Version};
pub use models::{Models, OwnFile, Picture, Recipe, Shape};
pub use moves::{MoveSets, Moves, Of, OwnMoves};
use piney_rules::{Manifest, Rule};
pub use shipped::{load_shipped, shipped};
pub use switches::{switch, switched_off};
pub use tables::{Tables, use_tables};

/// What scripts are written against: the hooks' views, `this` and the
/// actions. A mod names the one it was made for (`api` in its manifest);
/// one made for a later one is refused.
pub const API: u32 = 1;

/// Where scripts' own lines go in the log (a `tracing` target): the game shows
/// them in its console, whatever their level.
pub const SAYS: &str = "piney_mods::says";

/// The file that makes a folder a mod.
pub const MANIFEST: &str = "mod.toml";

/// The folder in it for pictures in place of the game's textures.
pub const TEXTURES: &str = "textures";

/// The folder in it for recordings in place of the game's sounds.
pub const SOUNDS: &str = "sounds";

/// The folder in it for translation files, in place of the game's texts.
pub const TEXT: &str = "text";

/// The folder in it for its changes to the game's tables.
pub const TABLES: &str = "tables";

/// The folder in it for shapes the game's models are drawn as.
pub const MODELS: &str = "models";

/// The folder in it for movements in place of the game's.
pub const MOVES: &str = "moves";

/// The folder in it for its own versions of the disc's files.
pub const DISC: &str = "disc";

/// The picture of it, a PNG of at most [`ICON_SIDE`] a side and
/// [`ICON_BYTES`].
pub const ICON: &str = "icon.png";
const ICON_SIDE: u32 = 512;
const ICON_BYTES: u64 = 1 << 20;

/// A mod of the mods folder, loaded or not.
#[derive(Debug, Default)]
pub struct Mod {
    /// Its folder's name, or its packed file's without the ending: by it mods
    /// are ordered.
    pub folder: String,
    /// What other mods and its switch know it by.
    pub id: String,
    /// What its manifest says; its folder's name for one that cannot be read.
    pub name: String,
    pub version: String,
    pub author: String,
    pub about: String,
    /// Its [`ICON`], if it has one that will do.
    pub icon: Option<PathBuf>,
    /// Its rules, in its manifest's order; none unless all of it is sound.
    pub rules: Vec<&'static Manifest>,
    /// Its folder of pictures for the game's textures (docs/port/textures.md),
    /// if it has one and is sound.
    pub textures: Option<PathBuf>,
    /// The pictures of one the program brings, by their files' names in it: its
    /// scripts draw them, and they stand for none of the game's textures.
    pub pictures: Vec<(&'static str, &'static [u8])>,
    /// Its folder of recordings for the game's sounds (docs/port/sounds.md),
    /// likewise.
    pub sounds: Option<PathBuf>,
    /// Its folder of translation files for the game's texts
    /// (docs/port/text.md), likewise.
    pub text: Option<PathBuf>,
    /// Its changes to the game's tables (docs/port/tables.md), likewise.
    pub tables: Tables,
    /// The shapes it has for the game's models (docs/port/models.md),
    /// likewise.
    pub models: Models,
    /// How it has the game's bodies move (docs/port/moves.md), likewise.
    pub moves: Moves,
    /// The sets of them a rule can choose by their names.
    pub move_sets: MoveSets,
    /// Its versions of the disc's files (docs/port/files.md), likewise.
    pub disc: Disc,
    /// Switched off ([`switch`]): nothing of it is loaded, though
    /// [`load_to_show`] has its rules.
    pub off: bool,
    pub fault: Option<Fault>,
    /// What its scripts are and may read; none unless all of it is sound.
    files: Option<Arc<Files>>,
}

/// Its line in a log: what it is and its rules, or why it is not loaded.
impl std::fmt::Display for Mod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Mod { folder, name, version, .. } = self;
        match &self.fault {
            _ if self.off => write!(f, "mod {folder} is switched off"),
            Some(fault) => write!(f, "mod {folder} is not loaded: {fault}"),
            None => {
                write!(f, "mod {folder}: {name}")?;
                if !version.is_empty() {
                    write!(f, " {version}")?;
                }
                if !self.rules.is_empty() {
                    let rules: Vec<_> = self.rules.iter().map(|r| r.id).collect();
                    write!(f, ", rules: {}", rules.join(", "))?;
                }
                if self.textures.is_some() || !self.pictures.is_empty() {
                    write!(f, ", textures")?;
                }
                if self.sounds.is_some() {
                    write!(f, ", sounds")?;
                }
                if self.text.is_some() {
                    write!(f, ", text")?;
                }
                if !self.tables.is_empty() {
                    write!(f, ", tables")?;
                }
                if !self.models.is_empty() {
                    write!(f, ", models")?;
                }
                if !self.moves.is_empty() || !self.move_sets.is_empty() {
                    write!(f, ", movements")?;
                }
                if !self.disc.is_empty() {
                    write!(f, ", files of the disc")?;
                }
                Ok(())
            }
        }
    }
}

/// The mods folder and its mods.
static LOADED: OnceLock<(PathBuf, Vec<Mod>)> = OnceLock::new();

/// The mods of `dir`, read and their rules registered, in the order of their
/// folders' names but each after those it needs (so a hook reaches them in
/// it): once for a run of the program, before anything asks which rules there
/// are.
pub fn load(dir: &Path) -> &'static [Mod] {
    loaded_once(dir, false)
}

/// As [`load`], for a program that shows the mods and plays no game: one that
/// is switched off has its rules too, their names and settings to be shown and
/// set, though they do nothing.
pub fn load_to_show(dir: &Path) -> &'static [Mod] {
    loaded_once(dir, true)
}

fn loaded_once(dir: &Path, to_show: bool) -> &'static [Mod] {
    let read = || {
        let mods = all_of(dir, to_show);
        for m in &mods {
            match m.fault {
                None => tracing::info!("{m}"),
                Some(_) => tracing::warn!("{m}"),
            }
        }
        (dir.to_path_buf(), mods)
    };
    &LOADED.get_or_init(read).1
}

/// What [`load`] found; nothing before it.
pub fn loaded() -> &'static [Mod] {
    LOADED.get().map_or(&[], |(_, mods)| mods)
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

/// The manifests of the mods of `dir`, folders and packed ones, in the order
/// to load them. A name that begins with a dot is left alone.
fn readings(dir: &Path) -> Vec<Reading> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let named = |e: std::fs::DirEntry| e.file_name().into_string().ok().filter(|n| !n.starts_with('.'));
    let names: Vec<String> = entries.filter_map(|e| named(e.ok()?)).collect();
    let folders = names.iter().filter(|n| dir.join(n).is_dir()).map(|n| (n.clone(), Ok(dir.join(n))));
    let mut all: Vec<_> = folders.chain(packed::unpacked(dir, &names)).collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    let off = switched_off(dir);
    in_order(all.into_iter().map(|(folder, at)| Reading::of(folder, at.map(Source::Folder), &off)).collect())
}

/// The mods of `dir`, each read and its rules registered.
fn all_of(dir: &Path, to_show: bool) -> Vec<Mod> {
    let readings = readings(dir);
    // One may need a mod the program brings, unless there is another by its id.
    let mut files = shipped::files(&readings.iter().map(|r| r.m.id.as_str()).collect());
    let mut mods: Vec<Mod> = Vec::new();
    let mut off = Vec::new();
    for mut r in readings {
        let twice = mods.iter().any(|m| m.id == r.m.id);
        if let Some(said) = r.said.as_mut().filter(|_| to_show && r.m.off && !twice) {
            off.push((mods.len(), std::mem::take(&mut said.rule)));
        }
        mods.push(r.loaded(&mut files, twice));
    }
    // After all that are on: an id both have is the other's.
    for (at, rules) in off {
        mods[at].rules = shown::registered(rules).unwrap_or_default();
    }
    mods
}

/// Where a mod's files are: in its folder, or in the program itself.
enum Source {
    Folder(PathBuf),
    Given(shipped::Given),
}

impl Source {
    fn said(&self) -> Result<manifest::Said, Fault> {
        match self {
            Source::Folder(dir) => manifest::read(dir),
            Source::Given(files) => {
                let text = files.iter().find(|f| f.0 == MANIFEST).map_or("", |f| shipped::text(f.1));
                manifest::parsed(text)
            }
        }
    }

    /// The mod's picture; one that is too large, or none at all, is as
    /// though it had none.
    fn icon(&self) -> Option<PathBuf> {
        let Source::Folder(dir) = self else { return None };
        let path = dir.join(ICON);
        let file = std::fs::File::open(&path).ok()?;
        let fits = file.metadata().is_ok_and(|m| m.len() <= ICON_BYTES)
            && png_size(file).is_some_and(|size| size.iter().all(|side| (1..=ICON_SIDE).contains(side)));
        if !fits {
            tracing::warn!("{}: no PNG of at most {ICON_SIDE} x {ICON_SIDE} and 1 MB", path.display());
        }
        fits.then_some(path)
    }

    /// The files the scripts of the mod `m` have, and those of the mods it
    /// `needs`, which `of` finds by their ids.
    fn files(&self, m: &Mod, needs: &[Need], of: impl Fn(&str) -> Option<Arc<Files>>) -> Result<Arc<Files>, Fault> {
        let of = |Need { id, least }: &Need| {
            let files = of(id).ok_or_else(|| Fault::Needs(id.clone()))?;
            let has = files.version();
            match least {
                Some(least) if Version::of(has) < Version::of(least) => {
                    Err(Fault::Older { id: id.clone(), least: least.clone(), has: has.into() })
                }
                _ => Ok(files),
            }
        };
        let needs = needs.iter().map(of).collect::<Result<_, _>>()?;
        let about = [&m.id, &m.version].map(String::clone);
        Ok(Arc::new(match self {
            Source::Folder(dir) => Files::read(dir, about, needs)?,
            Source::Given(files) => Files::given(files, about),
        }))
    }
}

/// The width and the height a PNG begins with; None for another file.
fn png_size(mut file: impl Read) -> Option<[u32; 2]> {
    let mut head = [0; 24];
    file.read_exact(&mut head).ok()?;
    let side = |at: usize| u32::from_be_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
    head.starts_with(b"\x89PNG\r\n\x1a\n").then(|| [side(16), side(20)])
}

/// A mod whose manifest is read and no more.
struct Reading {
    m: Mod,
    at: Option<Source>,
    said: Option<manifest::Said>,
}

impl Reading {
    fn of(folder: String, at: Result<Source, Fault>, off: &BTreeSet<String>) -> Reading {
        let mut m = Mod { id: folder.clone(), name: folder.clone(), folder, ..Mod::default() };
        let read = at.and_then(|at| Ok((at.said()?, at)));
        let (said, at) = match read {
            Ok((mut said, at)) => {
                let take = std::mem::take::<String>;
                (m.name, m.version) = (take(&mut said.name), take(&mut said.version));
                (m.author, m.about) = (take(&mut said.author), take(&mut said.about));
                m.id = said.id.take().unwrap_or(m.id);
                m.icon = at.icon();
                (Some(said), Some(at))
            }
            Err(fault) => {
                m.fault = Some(fault);
                (None, None)
            }
        };
        m.off = off.contains(&m.id);
        Reading { m, at, said }
    }

    /// The mods it is to come after, by their ids.
    fn waits_for(&self) -> impl Iterator<Item = &String> {
        self.said.iter().flat_map(|s| s.needs.iter().map(|n| &n.id).chain(&s.after))
    }

    /// The mod with all of its rules registered, or none and why. `files` has
    /// those of the mods before it, and is given its own.
    fn loaded(self, files: &mut BTreeMap<String, Arc<Files>>, twice: bool) -> Mod {
        let Reading { mut m, at, said } = self;
        let Some((said, at)) = said.zip(at).filter(|_| !m.off && m.fault.is_none()) else { return m };
        let made = || -> Result<_, Fault> {
            if twice {
                return Err(Fault::Twice(m.id.clone()));
            }
            let own = at.files(&m, &said.needs, |id| files.get(id).cloned())?;
            let made = Made::of(said, &at, own)?;
            piney_rules::register_all(&made.rules)?;
            Ok(made)
        };
        match made() {
            Ok(made) => {
                let Made { files: own, rules, brings: [textures, sounds, text], pictures, .. } = made;
                files.insert(m.id.clone(), own.clone());
                m.files = Some(own);
                m.rules = rules.iter().map(|r| r.manifest()).collect();
                (m.textures, m.pictures, m.sounds, m.text) = (textures, pictures, sounds, text);
                (m.tables, m.models, m.disc) = (made.tables, made.models, made.disc);
                (m.moves, m.move_sets) = made.moves;
            }
            Err(fault) => m.fault = Some(fault),
        }
        m
    }
}

/// Whether the file `name` of a mod is one of its `folder`'s.
fn in_folder(name: &str, folder: &str) -> bool {
    name.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'))
}

/// All a mod brings, read and found sound; nothing of it is in use yet.
struct Made {
    files: Arc<Files>,
    rules: Vec<&'static dyn Rule>,
    /// Its folders of [`TEXTURES`], [`SOUNDS`] and [`TEXT`].
    brings: [Option<PathBuf>; 3],
    pictures: Vec<(&'static str, &'static [u8])>,
    tables: Tables,
    models: Models,
    moves: (Moves, MoveSets),
    disc: Disc,
}

impl Made {
    /// Of the mod `at`, whose manifest is `said` and whose scripts have `files`.
    fn of(said: manifest::Said, at: &Source, files: Arc<Files>) -> Result<Made, Fault> {
        let folder = |name: &str| match at {
            Source::Folder(dir) => Some(dir.join(name)).filter(|d| d.is_dir()),
            Source::Given(_) => None,
        };
        let brings = [TEXTURES, SOUNDS, TEXT].map(folder);
        let pictures = match at {
            Source::Folder(_) => Vec::new(),
            Source::Given(files) => shipped::pictures(files),
        };
        let (tables, models) = match at {
            Source::Folder(dir) => (Tables::read(&dir.join(TABLES))?, models::read(&dir.join(MODELS))?),
            Source::Given(files) => (Tables::given(files)?, models::given(files)?),
        };
        let disc = folder(DISC).map(|dir| Disc::read(&dir)).transpose()?.unwrap_or_default();
        let moves = folder(MOVES).map(|dir| moves::read(&dir)).transpose()?.unwrap_or_default();
        let none = [tables.is_empty(), models.is_empty(), moves.0.is_empty(), moves.1.is_empty(), disc.is_empty()];
        let nothing = brings.iter().all(Option::is_none) && none == [true; 5];
        if said.rule.is_empty() && nothing && !files.has_scripts() {
            return Err(Fault::Empty);
        }
        let rules = said.rule.into_iter().map(|r| script::Script::of(at, &files, r));
        // A rule is for as long as the program runs, as the bundled ones are.
        let rules = rules.map(|r| Ok(&*Box::leak(Box::new(r?)) as _)).collect::<Result<_, Fault>>()?;
        Ok(Made { files, rules, brings, pictures, tables, models, moves, disc })
    }
}

/// `all`, in the order given but each after those it waits for. Those that
/// wait for each other come last, and are told so.
fn in_order(mut all: Vec<Reading>) -> Vec<Reading> {
    let mut out: Vec<Reading> = Vec::new();
    while !all.is_empty() {
        let still = |id: &String, but: usize| all.iter().enumerate().any(|(i, r)| i != but && r.m.id == *id);
        let next = (0..all.len()).find(|&i| !all[i].waits_for().any(|id| still(id, i)));
        let Some(next) = next else {
            all.iter_mut().filter(|r| !r.m.off).for_each(|r| r.m.fault = Some(Fault::Round));
            out.append(&mut all);
            break;
        };
        out.push(all.remove(next));
    }
    out
}
