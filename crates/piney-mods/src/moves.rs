//! A mod's `moves` folder: how the game's bodies move, otherwise
//! (docs/port/moves.md). Each file is called as the game's file with the body
//! in it: in a `.glb` are movements made in another program, called as the
//! game's are; a `.toml` says which of the game's own go in the place of which.

use std::collections::BTreeMap;
use std::path::Path;

use crate::manifest::LARGEST;
use crate::{Fault, MOVES, OwnFile};

const MADE: &str = ".glb";
const SAID: &str = ".toml";
/// The largest file of movements there may be.
const LARGEST_MADE: u64 = 64 << 20;

/// A mod's movements by the files they are for, in small letters.
pub type Moves = BTreeMap<String, OwnMoves>;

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

/// The movements in the folder `dir`; none if it is not there.
pub(crate) fn read(dir: &Path) -> Result<Moves, Fault> {
    let mut all = Moves::new();
    if !dir.is_dir() {
        return Ok(all);
    }
    let fault = |file: &str, why| Fault::File { file: format!("{MOVES}/{file}"), why };
    for entry in std::fs::read_dir(dir).map_err(|e| fault("", e))? {
        let entry = entry.map_err(|e| fault("", e))?;
        let Ok(file) = entry.file_name().into_string() else { continue };
        let small = file.to_ascii_lowercase();
        let of = |ending: &str| small.strip_suffix(ending).filter(|name| !name.is_empty() && !name.starts_with('.'));
        let long = entry.metadata().map_err(|e| fault(&file, e))?.len();
        let large = |most: u64| (long <= most).then_some(()).ok_or(Fault::Large { file: format!("{MOVES}/{file}") });
        if let Some(name) = of(MADE) {
            large(LARGEST_MADE)?;
            all.entry(name.to_string()).or_default().made = Some(OwnFile::At(entry.path()));
        } else if let Some(name) = of(SAID) {
            large(LARGEST)?;
            let text = std::fs::read_to_string(entry.path()).map_err(|e| fault(&file, e))?;
            all.entry(name.to_string()).or_default().of = said(&file, &text)?;
        }
    }
    Ok(all)
}

/// What the file `file` says: a line for each movement.
fn said(file: &str, text: &str) -> Result<BTreeMap<String, Of>, Fault> {
    let all: BTreeMap<String, String> = toml::from_str(text).map_err(|e: toml::de::Error| {
        let line = e.span().map_or(1, |s| text[..s.start.min(text.len())].matches('\n').count() + 1);
        Fault::Moves(format!("{MOVES}/{file}:{line}: {}", e.message()))
    })?;
    let of = |said: String| match said.split_once('+') {
        Some((file, name)) => Of { file: Some(file.to_ascii_lowercase()), name: name.into() },
        None => Of { file: None, name: said },
    };
    Ok(all.into_iter().map(|(name, said)| (name, of(said))).collect())
}
