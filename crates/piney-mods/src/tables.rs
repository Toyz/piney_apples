//! A mod's changes to the game's tables: TOML files in its `tables` folder,
//! whose tables and keys are the places of [`piney_data::edits`]. A file in a
//! folder with a disc's name in it (`tables/infection`) is for that disc alone.

use std::path::Path;

use piney_data::edits::{self, Edit, Said};
use piney_data::tables::NAMES;
use piney_data::volume::Volume;
use toml::{Table, Value};

use crate::{Fault, TABLES};

/// The largest one file may be: the export's own, of a whole group, fit.
const LARGEST: u64 = 16 << 20;

/// What one file changes.
#[derive(Debug)]
struct File {
    /// Its one disc; None for all.
    volume: Option<Volume>,
    name: String,
    said: Table,
}

/// What a mod changes, a disc's own files last, so they go before the others.
#[derive(Debug, Default)]
pub struct Tables(Vec<File>);

impl Tables {
    /// The files of the folder `dir`; none if it is not there.
    pub fn read(dir: &Path) -> Result<Tables, Fault> {
        let mut all = Tables::default();
        if dir.is_dir() {
            all.folder(dir, TABLES, None)?;
            for v in Volume::PLAYED {
                let own = dir.join(v.dir());
                if own.is_dir() {
                    all.folder(&own, &format!("{TABLES}/{}", v.dir()), Some(v))?;
                }
            }
        }
        Ok(all)
    }

    fn folder(&mut self, dir: &Path, name: &str, volume: Option<Volume>) -> Result<(), Fault> {
        let fault = |file: &str, why| Fault::File { file: file.into(), why };
        let mut files = Vec::new();
        for entry in std::fs::read_dir(dir).map_err(|e| fault(name, e))? {
            let path = entry.map_err(|e| fault(name, e))?.path();
            let Some(own) = path.file_name().and_then(|n| n.to_str()).filter(|n| !n.starts_with('.')) else { continue };
            let file = format!("{name}/{own}");
            if path.is_dir() {
                if volume.is_some() || !Volume::PLAYED.iter().any(|v| v.dir() == own) {
                    let all: Vec<&str> = Volume::PLAYED.iter().map(|v| v.dir()).collect();
                    return Err(Fault::Table(format!("{file}: a folder in {TABLES} is a disc's: {}", all.join(", "))));
                }
            } else if own.ends_with(".toml") {
                files.push((file, path));
            }
        }
        files.sort();
        for (name, path) in files {
            if path.metadata().map_err(|e| fault(&name, e))?.len() > LARGEST {
                return Err(Fault::Large { file: name });
            }
            let text = std::fs::read_to_string(&path).map_err(|e| fault(&name, e))?;
            let said = toml::from_str(&text).map_err(|e| {
                let line = e.span().map_or(1, |s| text[..s.start.min(text.len())].matches('\n').count() + 1);
                Fault::Table(format!("{name}:{line}: {}", e.message()))
            })?;
            sound(&said).map_err(|why| Fault::Table(format!("{name}: {why}")))?;
            self.0.push(File { volume, name, said });
        }
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Its changes for `v` put into `edit`, over those there. `whose` is told
    /// with what does not fit.
    pub fn put(&self, v: Volume, whose: &str, edit: &mut Edit) {
        for f in self.0.iter().filter(|f| f.volume.is_none_or(|own| own == v)) {
            let from = format!("mod {whose}, {}", f.name);
            f.said.iter().for_each(|(k, value)| say(edit.at(k), k.clone(), value, &from));
        }
    }
}

/// The first of a file's faults that can be known without a disc.
fn sound(said: &Table) -> Result<(), String> {
    if let Some(name) = said.keys().find(|k| !NAMES.contains(&k.as_str())) {
        let mut all = NAMES.to_vec();
        all.sort_unstable();
        return Err(format!("there is no table {name}; there are {}", all.join(", ")));
    }
    fn dates(value: &Value, place: &str) -> Result<(), String> {
        match value {
            Value::Datetime(_) => Err(format!("{place} is a date, and no table has one")),
            Value::Table(t) => t.iter().try_for_each(|(k, v)| dates(v, &format!("{place}.{k}"))),
            Value::Array(a) => a.iter().enumerate().try_for_each(|(i, v)| dates(v, &format!("{place}.{i}"))),
            _ => Ok(()),
        }
    }
    said.iter().try_for_each(|(k, v)| dates(v, k))
}

fn say(edit: &mut Edit, place: String, value: &Value, from: &str) {
    let said = match value {
        Value::Table(t) => {
            t.iter().for_each(|(k, v)| say(edit.at(k), format!("{place}.{k}"), v, from));
            return;
        }
        Value::Array(rows) => {
            edit.whole(rows.len());
            for (i, v) in rows.iter().enumerate() {
                say(edit.at(&i.to_string()), format!("{place}.{i}"), v, from);
            }
            return;
        }
        Value::Integer(n) => Said::Whole(*n),
        Value::Float(n) => Said::Fraction(*n),
        Value::Boolean(on) => Said::Switch(*on),
        Value::String(s) => Said::Text(s.clone()),
        Value::Datetime(_) => return,
    };
    edit.set(said, place, from.into());
}

/// What the mods loaded change in the game's tables, in use for whatever is
/// read of them from here on.
pub fn use_tables() {
    for v in Volume::PLAYED {
        let mut edit = Edit::default();
        crate::loaded().iter().for_each(|m| m.tables.put(v, &m.folder, &mut edit));
        edits::use_edits(v, edit);
    }
}
