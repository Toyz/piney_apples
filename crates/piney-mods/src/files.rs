//! A mod's own files that its scripts may use: other scripts, and data in
//! TOML, JSON or plain text. All are read once, as the mod is loaded, so a
//! script never touches the disk and finds the same ones until the player has
//! the mods read again. A file is named from the mod's folder on, with `/` between
//! folders (`lib/words.lua`), one of a mod it needs with that mod's id before
//! it (`@library/words.lua`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::SystemTime;

use serde_json::Value;

use crate::manifest::LARGEST;
use crate::{DISC, Fault, MODELS, MOVES, SOUNDS, TABLES, TEXT, TEXTURES};

/// The endings of the files a script may use.
const ENDINGS: [&str; 6] = ["lua", "luau", "rhai", "toml", "json", "txt"];

/// The folders at the top that hold something else.
const OTHERS: [&str; 7] = [TEXTURES, SOUNDS, TEXT, TABLES, MODELS, MOVES, DISC];

/// How many files a mod may have for its scripts, and how large all are.
const MANY: usize = 1000;
const ALL: u64 = 16 << 20;

/// How many folders down one may be: an end to a link that leads round.
const DEEP: usize = 8;

/// The files of one mod.
#[derive(Debug, Default)]
pub(crate) struct Files {
    id: String,
    version: String,
    own: BTreeMap<String, File>,
    /// Those of the mods it needs.
    needs: Vec<Arc<Files>>,
}

#[derive(Debug)]
struct File {
    text: String,
    /// What it says, for a file of data, once a script has asked.
    data: OnceLock<Result<Value, String>>,
}

/// A file found by a script.
pub(crate) struct Found<'a> {
    /// Its name from the script's own mod: with the id of another before it.
    pub name: String,
    /// Whose it is.
    pub of: &'a Arc<Files>,
    file: &'a File,
}

impl<'a> Found<'a> {
    pub fn text(&self) -> &'a str {
        &self.file.text
    }
}

impl Files {
    /// The files in `dir`, the folder of the mod `id`, which needs `needs`.
    pub fn read(dir: &Path, [id, version]: [String; 2], needs: Vec<Arc<Files>>) -> Result<Files, Fault> {
        let mut own = BTreeMap::new();
        let mut room = ALL;
        walk(dir, "", 0, &mut |full, path| {
            let size = path.metadata().map_err(|e| fault(&full, e))?.len();
            room = room.checked_sub(size).filter(|_| size <= LARGEST).ok_or(Fault::Large { file: full.clone() })?;
            if own.len() == MANY {
                return Err(Fault::Many(MANY));
            }
            let text = std::fs::read_to_string(path).map_err(|e| fault(&full, e))?;
            own.insert(full, File { text, data: OnceLock::new() });
            Ok(())
        })?;
        Ok(Files { id, version, own, needs })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// The mod's version, as it says it.
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Whether a script would find the same in `other`: the same files, and the
    /// very ones of the mods needed.
    pub fn same(&self, other: &Files) -> bool {
        let one = |((a, x), (b, y)): ((&String, &File), (&String, &File))| a == b && x.text == y.text;
        self.id == other.id
            && self.needs.len() == other.needs.len()
            && self.needs.iter().zip(&other.needs).all(|(a, b)| Arc::ptr_eq(a, b))
            && self.own.len() == other.own.len()
            && self.own.iter().zip(&other.own).all(one)
    }

    /// Those of the mod `id` that are in the program: `given`, by their names.
    pub fn given(given: crate::shipped::Given, [id, version]: [String; 2]) -> Files {
        let own = given.iter().filter(|(name, _)| {
            ENDINGS.contains(&ending(name)) && !name.split_once('/').is_some_and(|(top, _)| OTHERS.contains(&top))
        });
        let own = own.map(|&(name, bytes)| {
            let text = crate::shipped::text(bytes).into();
            (name.into(), File { text, data: OnceLock::new() })
        });
        Files { id, version, own: own.collect(), needs: Vec::new() }
    }

    /// The text of its own file `name`, if it has it by that very name.
    pub fn own(&self, name: &str) -> Option<&str> {
        self.own.get(name).map(|f| f.text.as_str())
    }

    /// Whether there is a script among them, for its own rules or another
    /// mod's.
    pub fn has_scripts(&self) -> bool {
        self.own.keys().any(|name| ["lua", "luau", "rhai"].contains(&ending(name)))
    }

    /// The mod whose file `name` is, as [`Found::name`] has it: this one's or
    /// one of those it needs, or that they need.
    pub fn whose(self: &Arc<Self>, name: &str) -> &Arc<Files> {
        let Some((id, _)) = name.strip_prefix('@').and_then(|n| n.split_once('/')) else { return self };
        self.by_id(id).unwrap_or(self)
    }

    fn by_id(self: &Arc<Self>, id: &str) -> Option<&Arc<Files>> {
        if self.id == id { Some(self) } else { self.needs.iter().find_map(|n| n.by_id(id)) }
    }

    /// The file a script of this mod calls `name`, whose ending may be left
    /// out where it is one of `endings`. `root` is the mod the rule is of.
    pub fn find<'a>(self: &'a Arc<Self>, root: &Files, name: &str, endings: &[&str]) -> Result<Found<'a>, String> {
        let (of, path) = match name.strip_prefix('@') {
            Some(other) => {
                let (id, path) = other.split_once('/').ok_or_else(|| format!("{name}: a file of that mod's?"))?;
                let of = self.needs.iter().find(|n| n.id == id);
                (of.ok_or_else(|| format!("{name}: {id} is not among what this mod needs"))?, path)
            }
            None => (self, name),
        };
        let with = endings.iter().map(|e| format!("{path}.{e}"));
        let found = std::iter::once(path.to_string()).chain(with).find_map(|p| Some((of.own.get(&p)?, p)));
        let (file, path) = found.ok_or_else(|| format!("the mod has no {name}"))?;
        let name = if of.id == root.id { path } else { format!("@{}/{path}", of.id) };
        Ok(Found { name, of, file })
    }

    /// What the data file `name` says: a table or a list of TOML's or
    /// JSON's, or the text of any other.
    pub fn data<'a>(self: &'a Arc<Self>, root: &Files, name: &str) -> Result<(String, &'a Value), String> {
        let found = self.find(root, name, &[])?;
        let data = found.file.data.get_or_init(|| parsed(&found.name, &found.file.text));
        data.as_ref().map(|v| (found.name, v)).map_err(String::clone)
    }
}

fn fault(file: &str, why: std::io::Error) -> Fault {
    Fault::File { file: file.into(), why }
}

/// `each` given every file in the mod's folder `dir` that a script may use, by
/// its name and its path. `under` and `deep` say where in the folder it is.
fn walk(
    dir: &Path,
    under: &str,
    deep: usize,
    each: &mut dyn FnMut(String, &Path) -> Result<(), Fault>,
) -> Result<(), Fault> {
    for entry in std::fs::read_dir(dir).map_err(|e| fault(under, e))? {
        let entry = entry.map_err(|e| fault(under, e))?;
        // A name that is no text has no script that could write it.
        let Ok(name) = entry.file_name().into_string() else { continue };
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let full = format!("{under}{name}");
        if path.is_dir() {
            if deep < DEEP && !(deep == 0 && OTHERS.contains(&name.as_str())) {
                walk(&path, &format!("{full}/"), deep + 1, each)?;
            }
        } else if ENDINGS.contains(&ending(&name)) {
            each(full, &path)?;
        }
    }
    Ok(())
}

/// How large each file is and when it was last written, of the mods folder
/// `dir`: the packed mods, and what the scripts of the others may use.
pub(crate) fn stamps(dir: &Path) -> BTreeMap<PathBuf, (u64, Option<SystemTime>)> {
    let mut all = BTreeMap::new();
    let mut stamp = |path: &Path| {
        if let Ok(about) = path.metadata() {
            all.insert(path.to_path_buf(), (about.len(), about.modified().ok()));
        }
    };
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    for path in entries.filter(|e| !e.file_name().as_encoded_bytes().starts_with(b".")).map(|e| e.path()) {
        if path.is_dir() {
            // A folder that cannot be read whole counts for what was read.
            let _ = walk(&path, "", 0, &mut |_, file| {
                stamp(file);
                Ok(())
            });
        } else {
            stamp(&path);
        }
    }
    all
}

fn ending(name: &str) -> &str {
    name.rsplit_once('.').map_or("", |(_, e)| e)
}

fn parsed(name: &str, text: &str) -> Result<Value, String> {
    match ending(name) {
        "toml" => toml::from_str(text).map_err(|e: toml::de::Error| {
            let line = e.span().map_or(1, |s| text[..s.start.min(text.len())].matches('\n').count() + 1);
            format!("{name}:{line}: {}", e.message())
        }),
        "json" => serde_json::from_str(text).map_err(|e| format!("{name}:{}: {e}", e.line())),
        _ => Ok(text.into()),
    }
}
