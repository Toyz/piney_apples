//! A mod's changes to the game's tables: TOML files in its `tables` folder,
//! whose tables and keys are the places of [`piney_data::edits`]. A file in a
//! folder with a disc's name in it (`tables/infection`) is for that disc alone,
//! one in a region's (`tables/japan`) for the discs of that region.

use std::path::Path;

use piney_data::edits::{self, Edit, Said};
use piney_data::tables::NAMES;
use piney_data::volume::{Region, Volume};
use toml::{Table, Value};

use crate::shipped::{Given, text};
use crate::{Fault, TABLES};

/// The largest one file may be: the export's own, of a whole group, fit.
const LARGEST: u64 = 16 << 20;

/// The discs a file is for.
#[derive(Clone, Copy, Debug)]
enum Discs {
    All,
    Of(Region),
    One(Volume),
}

impl Discs {
    /// Those with a folder of their own and its name, the wider first.
    fn own() -> impl Iterator<Item = (Discs, &'static str)> {
        let regions = Region::ALL.map(|r| (Discs::Of(r), r.pick("america", "japan")));
        regions.into_iter().chain(Volume::PLAYED.map(|v| (Discs::One(v), v.dir())))
    }

    fn has(self, v: Volume) -> bool {
        match self {
            Discs::All => true,
            Discs::Of(region) => region == v.region(),
            Discs::One(own) => own == v,
        }
    }
}

/// What one file changes.
#[derive(Debug)]
struct File {
    discs: Discs,
    name: String,
    said: Table,
}

/// What a mod changes, a disc's own files last and a region's next to them, so
/// they go before the others.
#[derive(Debug, Default)]
pub struct Tables(Vec<File>);

impl Tables {
    /// The files of the folder `dir`; none if it is not there.
    pub fn read(dir: &Path) -> Result<Tables, Fault> {
        let mut all = Tables::default();
        if dir.is_dir() {
            all.folder(dir, TABLES, Discs::All)?;
            for (discs, name) in Discs::own() {
                let own = dir.join(name);
                if own.is_dir() {
                    all.folder(&own, &format!("{TABLES}/{name}"), discs)?;
                }
            }
        }
        Ok(all)
    }

    /// Those among the files of a mod that is in the program itself.
    pub(crate) fn given(files: Given) -> Result<Tables, Fault> {
        let mut all = Tables::default();
        let own = Discs::own().map(|(discs, name)| (discs, format!("{TABLES}/{name}")));
        for (discs, folder) in std::iter::once((Discs::All, TABLES.to_string())).chain(own) {
            for (name, bytes) in files {
                if name.rsplit_once('/').is_some_and(|(dir, file)| dir == folder && file.ends_with(".toml")) {
                    all.file(discs, name.to_string(), text(bytes))?;
                }
            }
        }
        Ok(all)
    }

    fn folder(&mut self, dir: &Path, name: &str, discs: Discs) -> Result<(), Fault> {
        let fault = |file: &str, why| Fault::File { file: file.into(), why };
        let mut files = Vec::new();
        for entry in std::fs::read_dir(dir).map_err(|e| fault(name, e))? {
            let path = entry.map_err(|e| fault(name, e))?.path();
            let Some(own) = path.file_name().and_then(|n| n.to_str()).filter(|n| !n.starts_with('.')) else { continue };
            let file = format!("{name}/{own}");
            if path.is_dir() {
                if !matches!(discs, Discs::All) || !Discs::own().any(|(_, name)| name == own) {
                    let all: Vec<&str> = Discs::own().map(|(_, name)| name).collect();
                    return Err(Fault::Table(format!(
                        "{file}: a folder in {TABLES} is a region's or a disc's: {}",
                        all.join(", ")
                    )));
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
            self.file(discs, name, &text)?;
        }
        Ok(())
    }

    /// One more file, which says `text`.
    fn file(&mut self, discs: Discs, name: String, text: &str) -> Result<(), Fault> {
        let said = toml::from_str(text).map_err(|e| {
            let line = e.span().map_or(1, |s| text[..s.start.min(text.len())].matches('\n').count() + 1);
            Fault::Table(format!("{name}:{line}: {}", e.message()))
        })?;
        sound(&said).map_err(|why| Fault::Table(format!("{name}: {why}")))?;
        self.0.push(File { discs, name, said });
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Its changes for `v` put into `edit`, over those there. `whose` is told
    /// with what does not fit.
    pub fn put(&self, v: Volume, whose: &str, edit: &mut Edit) {
        for f in self.0.iter().filter(|f| f.discs.has(v)) {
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

/// What the mods change in the game's tables, in use for whatever is read of
/// them from here on: the program's own first, so that a player's hold.
pub fn use_tables() {
    for v in Volume::PLAYED {
        let mut edit = Edit::default();
        crate::shipped().iter().chain(crate::loaded()).for_each(|m| m.tables.put(v, &m.folder, &mut edit));
        edits::use_edits(v, edit);
    }
}
