//! The mods' scripts read again while the game runs (docs/port/mods.md,
//! "Trying one out"), for one who is making a mod. Only the rules change, and
//! only those of a mod whose files have: its pictures, sounds, texts, tables,
//! models and files of the disc are in use already and wait for the next start.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::files::{Files, stamps};
use crate::{Fault, LOADED, Made, Mod, Reading, SAYS, readings, script};

/// What of each mod the rules in use were made of, by its folder's name.
#[derive(Default)]
pub(crate) struct InUse(BTreeMap<String, Used>);

#[derive(Default)]
struct Used {
    /// None for a mod that had a fault.
    files: Option<Arc<Files>>,
    rules: Vec<&'static str>,
}

/// What [`reload`] did: how many mods it read, and how many it found a fault
/// in, whose rules are as they were.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Again {
    pub read: usize,
    pub faults: usize,
}

impl fmt::Display for Again {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mods = |n| if n == 1 { "mod" } else { "mods" };
        match *self {
            Again { read: 0, faults: 0 } => write!(f, "no mod's scripts have changed"),
            Again { read, faults: 0 } => write!(f, "{read} {} read again", mods(read)),
            Again { read: 0, faults } => write!(f, "{faults} {} with a fault", mods(faults)),
            Again { read, faults } => write!(f, "{read} {} read again, {faults} with a fault", mods(read)),
        }
    }
}

/// The scripts of the mods folder read again, and the rules of each mod that
/// has changed put in the place of its old ones, which stay where there is a
/// fault. What was read and every fault is said in the log ([`SAYS`]). A mod
/// switched off or taken away since the start is left as it is.
pub fn reload() -> Again {
    static IN_USE: Mutex<Option<InUse>> = Mutex::new(None);
    let Some((dir, mods)) = LOADED.get() else { return Again::default() };
    let mut in_use = IN_USE.lock().unwrap_or_else(PoisonError::into_inner);
    script::print_afresh();
    in_use.get_or_insert_with(|| InUse::of(mods)).read(dir)
}

impl InUse {
    pub fn of(mods: &[Mod]) -> InUse {
        let used = |m: &Mod| Used { files: m.files.clone(), rules: m.rules.iter().map(|r| r.id).collect() };
        InUse(mods.iter().map(|m| (m.folder.clone(), used(m))).collect())
    }

    pub fn read(&mut self, dir: &Path) -> Again {
        let mut again = Again::default();
        let mut ids = BTreeSet::new();
        for r in readings(dir) {
            let twice = !ids.insert(r.m.id.clone());
            if r.m.off {
                continue;
            }
            let folder = r.m.folder.clone();
            match self.one(r, twice) {
                Ok(false) => {}
                Ok(true) => {
                    again.read += 1;
                    tracing::info!(target: SAYS, "mod {folder} is read again");
                }
                Err(fault) => {
                    again.faults += 1;
                    let had = self.0.get(&folder).is_some_and(|u| u.files.is_some());
                    let so = if had { "is as it was" } else { "is not loaded" };
                    tracing::warn!(target: SAYS, "mod {folder} {so}: {fault}");
                }
            }
        }
        again
    }

    /// The mod `r`'s rules put in the place of its old ones, if it has changed.
    fn one(&mut self, r: Reading, twice: bool) -> Result<bool, Fault> {
        let Reading { m, at, said } = r;
        if let Some(fault) = m.fault {
            return Err(fault);
        }
        let Some((said, at)) = said.zip(at) else { return Ok(false) };
        if twice {
            return Err(Fault::Twice(m.id));
        }
        // Those before it are the new ones by now, or the old if they stay.
        let of = |id: &String| self.0.values().find_map(|u| u.files.as_ref().filter(|f| f.id() == id)).cloned();
        let files = at.files(&m.id, &said.needs, of)?;
        // A script may be where `Files` does not look, and is not compared.
        let whole = said.rule.iter().all(|r| files.own(&r.script).is_some());
        let had = self.0.entry(m.folder).or_default();
        if whole && had.files.as_ref().is_some_and(|f| f.same(&files)) {
            return Ok(false);
        }
        let made = Made::of(said, &at, files)?;
        piney_rules::replace(&had.rules, &made.rules)?;
        *had = Used { files: Some(made.files), rules: made.rules.iter().map(|r| r.manifest().id).collect() };
        Ok(true)
    }
}

/// How often a [`Watch`] looks.
const LOOK: Duration = Duration::from_millis(500);

/// Looks at the files of the mods folder for as long as it is held, beside the
/// game, and tells of a change once they have been left alone for a look: an
/// editor may write one in two goes.
pub struct Watch(Arc<AtomicBool>);

impl Watch {
    /// None when no mods folder has been read.
    pub fn begin() -> std::io::Result<Option<Watch>> {
        LOADED.get().map(|(dir, _)| Watch::of(dir, LOOK)).transpose()
    }

    pub(crate) fn of(dir: &Path, look: Duration) -> std::io::Result<Watch> {
        let changed = Arc::new(AtomicBool::new(false));
        let held = Arc::downgrade(&changed);
        let dir = dir.to_path_buf();
        let mut told = stamps(&dir);
        let looks = move || {
            let mut before = told.clone();
            loop {
                std::thread::sleep(look);
                let Some(changed) = held.upgrade() else { return };
                let now = stamps(&dir);
                if now == before && now != told {
                    told.clone_from(&now);
                    changed.store(true, Ordering::Relaxed);
                }
                before = now;
            }
        };
        std::thread::Builder::new().name("the mods' files".into()).spawn(looks)?;
        Ok(Watch(changed))
    }

    /// Whether a file has changed since the last call.
    pub fn changed(&self) -> bool {
        self.0.swap(false, Ordering::Relaxed)
    }
}
