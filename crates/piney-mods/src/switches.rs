//! Which mods are switched off: a file in the mods folder, a mod's id to a
//! line. It is not among the settings, as those are read once it is known
//! which rules there are.

use std::collections::BTreeSet;
use std::path::Path;

const FILE: &str = ".off";

/// The ids of the mods in the mods folder `dir` that are switched off, there
/// or not.
pub fn switched_off(dir: &Path) -> BTreeSet<String> {
    let text = std::fs::read_to_string(dir.join(FILE)).unwrap_or_default();
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

/// The mod `id` of the mods folder `dir` switched on or off, from the next
/// start of the program on.
pub fn switch(dir: &Path, id: &str, on: bool) -> std::io::Result<()> {
    let mut all = switched_off(dir);
    if on {
        all.remove(id)
    } else {
        all.insert(id.into())
    };
    let lines: String = all.iter().map(|id| format!("{id}\n")).collect();
    std::fs::write(dir.join(FILE), lines)
}
