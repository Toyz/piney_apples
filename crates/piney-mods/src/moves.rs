//! A mod's `moves` folder: how the game's bodies move, otherwise
//! (docs/port/moves.md). Each file is called as the game's file with the body
//! in it: in a `.glb` are movements made in another program, called as the
//! game's are; a `.toml` says which of the game's own go in the place of which.
//! A folder in it is a set of the same, for a rule to choose by its name.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use piney_rules::Action;
use serde::de::Error as _;
use serde_json::{Error, Value};

use crate::manifest::LARGEST;
use crate::{Fault, MOVES, OwnFile};

const MADE: &str = ".glb";
const SAID: &str = ".toml";
/// The largest file of movements there may be.
const LARGEST_MADE: u64 = 64 << 20;

/// A mod's movements by the files they are for, in small letters.
pub type Moves = BTreeMap<String, OwnMoves>;

/// A mod's sets of movements by their names, in small letters.
pub type MoveSets = BTreeMap<String, Moves>;

/// Those for one file of the game's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnMoves {
    /// The file they are made in.
    pub made: Option<OwnFile>,
    /// By the name of the movement, which of the game's it is to be.
    pub of: BTreeMap<String, Of>,
}

/// A movement of the game's: `cha1body+cha1run0`, or one of the same file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Of {
    pub file: Option<String>,
    pub name: String,
}

/// The movements in the folder `dir`, and the sets in the folders there.
pub(crate) fn read(dir: &Path) -> Result<(Moves, MoveSets), Fault> {
    let (all, folders) = folder(dir, MOVES)?;
    let set = |name: String| {
        let (moves, _) = folder(&dir.join(&name), &format!("{MOVES}/{name}"))?;
        Ok((name.to_ascii_lowercase(), moves))
    };
    let sets = folders.into_iter().map(set).collect::<Result<MoveSets, Fault>>()?;
    Ok((all, sets.into_iter().filter(|(_, moves)| !moves.is_empty()).collect()))
}

/// The movements in the folder `dir`, told of as `called`, and the names of
/// the folders in it.
fn folder(dir: &Path, called: &str) -> Result<(Moves, Vec<String>), Fault> {
    let (mut all, mut folders) = (Moves::new(), Vec::new());
    let fault = |file: &str, why| Fault::File { file: format!("{called}/{file}"), why };
    for entry in std::fs::read_dir(dir).map_err(|e| fault("", e))? {
        let entry = entry.map_err(|e| fault("", e))?;
        let Ok(file) = entry.file_name().into_string() else { continue };
        if entry.path().is_dir() {
            if !file.starts_with('.') {
                folders.push(file);
            }
            continue;
        }
        let small = file.to_ascii_lowercase();
        let of = |ending: &str| small.strip_suffix(ending).filter(|name| !name.is_empty() && !name.starts_with('.'));
        let long = entry.metadata().map_err(|e| fault(&file, e))?.len();
        let large = |most: u64| (long <= most).then_some(()).ok_or(Fault::Large { file: format!("{called}/{file}") });
        if let Some(name) = of(MADE) {
            large(LARGEST_MADE)?;
            all.entry(name.to_string()).or_default().made = Some(OwnFile::At(entry.path()));
        } else if let Some(name) = of(SAID) {
            large(LARGEST)?;
            let text = std::fs::read_to_string(entry.path()).map_err(|e| fault(&file, e))?;
            all.entry(name.to_string()).or_default().of = said(&format!("{called}/{file}"), &text)?;
        }
    }
    folders.sort();
    Ok((all, folders))
}

/// `move_as(member, set)`: a set of any mod's, which has to be there.
pub(crate) fn move_as(given: Value) -> Result<Action, Error> {
    let (member, set): (i32, Option<String>) = serde_json::from_value(given)?;
    let set = set.map(|set| set.to_ascii_lowercase());
    let mods = crate::loaded();
    let there: BTreeSet<&str> = mods.iter().flat_map(|m| m.move_sets.keys()).map(String::as_str).collect();
    match &set {
        Some(set) if !mods.is_empty() && !there.contains(set.as_str()) => {
            let there = if there.is_empty() { "none".into() } else { Vec::from_iter(there).join(", ") };
            Err(Error::custom(format!("no set of movements {set}; there are: {there}")))
        }
        _ => Ok(Action::MoveAs { member, set }),
    }
}

/// What the file `file` says: a line for each movement.
fn said(file: &str, text: &str) -> Result<BTreeMap<String, Of>, Fault> {
    let all: BTreeMap<String, String> = toml::from_str(text).map_err(|e: toml::de::Error| {
        let line = e.span().map_or(1, |s| text[..s.start.min(text.len())].matches('\n').count() + 1);
        Fault::Moves(format!("{file}:{line}: {}", e.message()))
    })?;
    let of = |said: String| match said.split_once('+') {
        Some((file, name)) => Of { file: Some(file.to_ascii_lowercase()), name: name.into() },
        None => Of { file: None, name: said },
    };
    Ok(all.into_iter().map(|(name, said)| (name, of(said))).collect())
}
