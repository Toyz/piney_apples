//! A mod's own files that its scripts may use: other scripts, and data in
//! TOML, JSON or plain text. All are read once, as the mod is loaded, so a
//! script never touches the disk and finds the same ones as long as the
//! program runs. A file is named from the mod's folder on, with `/` between
//! folders (`lib/words.lua`), one of a mod it needs with that mod's id before
//! it (`@library/words.lua`).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use serde_json::Value;

use crate::manifest::LARGEST;
use crate::{DISC, Fault, MODELS, SOUNDS, TABLES, TEXT, TEXTURES};

/// The endings of the files a script may use.
const ENDINGS: [&str; 6] = ["lua", "luau", "rhai", "toml", "json", "txt"];

/// The folders at the top that hold something else.
const OTHERS: [&str; 6] = [TEXTURES, SOUNDS, TEXT, TABLES, MODELS, DISC];

/// How many files a mod may have for its scripts, and how large all are.
const MANY: usize = 1000;
const ALL: u64 = 16 << 20;

/// How many folders down one may be: an end to a link that leads round.
const DEEP: usize = 8;

/// The files of one mod.
#[derive(Debug, Default)]
pub(crate) struct Files {
    id: String,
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
    pub fn read(dir: &Path, id: String, needs: Vec<Arc<Files>>) -> Result<Files, Fault> {
        let mut files = Files { id, own: BTreeMap::new(), needs };
        let mut room = ALL;
        files.folder(dir, "", 0, &mut room)?;
        Ok(files)
    }

    /// Those of the mod `id` that are in the program: `given`, by their names.
    pub fn given(given: crate::shipped::Given, id: String) -> Files {
        let file = |&(name, text): &(&str, &str)| (name.into(), File { text: text.into(), data: OnceLock::new() });
        Files { id, own: given.iter().map(file).collect(), needs: Vec::new() }
    }

    /// Its own files' names, in order.
    #[cfg(test)]
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.own.keys().map(String::as_str)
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

    fn folder(&mut self, dir: &Path, under: &str, deep: usize, room: &mut u64) -> Result<(), Fault> {
        let fault = |file: &str, why| Fault::File { file: file.into(), why };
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
                    self.folder(&path, &format!("{full}/"), deep + 1, room)?;
                }
                continue;
            }
            if !ENDINGS.contains(&ending(&name)) {
                continue;
            }
            let size = path.metadata().map_err(|e| fault(&full, e))?.len();
            *room = room.checked_sub(size).filter(|_| size <= LARGEST).ok_or(Fault::Large { file: full.clone() })?;
            if self.own.len() == MANY {
                return Err(Fault::Many(MANY));
            }
            let text = std::fs::read_to_string(&path).map_err(|e| fault(&full, e))?;
            self.own.insert(full, File { text, data: OnceLock::new() });
        }
        Ok(())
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
