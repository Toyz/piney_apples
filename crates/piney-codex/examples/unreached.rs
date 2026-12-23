//! What the discs' tables hold and no volume gives or places
//! (docs/content/unused.md): the items without a source in any of the four,
//! and each volume's enemies seen nowhere, as `Codex` counts both. Reads the
//! discs under `work/`.

use std::collections::{BTreeMap, HashSet};

use piney_codex::Codex;
use piney_codex::items::{Category, ItemId};
use piney_data::volume::Volume;

/// The key items that name the desktop's pictures, tunes and films.
const DESKTOP: [&str; 3] = ["Image ", "BGM ", "Movie "];

fn main() {
    let volumes = Volume::PLAYED.map(|v| (v, Codex::of(v)));
    let mut left: BTreeMap<ItemId, String> = BTreeMap::new();
    for (k, (volume, codex)) in volumes.iter().enumerate() {
        let unseen: Vec<String> = codex
            .enemies
            .iter()
            .filter(|e| !e.boss && codex.seen(e.index).is_empty())
            .map(|e| format!("{} {}", e.row, e.name))
            .collect();
        println!("{volume:?}: {} enemies nothing places: {}", unseen.len(), unseen.join(", "));
        let given = given(codex);
        let here = codex.items.iter().filter(|i| !given.contains(&i.id));
        let here: BTreeMap<ItemId, String> = here.map(|i| (i.id, i.name.to_string())).collect();
        println!("{volume:?}: {} of {} items nothing gives", here.len(), codex.items.len());
        match k {
            0 => left = here,
            // A row only the later volumes have counts too; the last name stays.
            _ => {
                let new = codex.items.iter().filter(|i| volumes[0].1.item(i.id).is_none() && !given.contains(&i.id));
                let new: Vec<ItemId> = new.map(|i| i.id).collect();
                left.retain(|id, _| here.contains_key(id));
                let known: Vec<ItemId> = left.keys().copied().chain(new).collect();
                left.extend(here.into_iter().filter(|(id, _)| known.contains(id)));
            }
        }
    }
    let mut by: BTreeMap<Category, Vec<String>> = BTreeMap::new();
    for (id, name) in left.iter().filter(|(_, name)| !DESKTOP.iter().any(|d| name.starts_with(d))) {
        by.entry(id.category).or_default().push(format!("{} {name}", id.id));
    }
    for (category, names) in &by {
        println!("in no volume, {category} ({}): {}", names.len(), names.join(", "));
    }
}

/// Every item something in the volume gives.
fn given(codex: &Codex) -> HashSet<ItemId> {
    let mut all: HashSet<ItemId> = codex.items.iter().map(|i| i.id).filter(|&i| !codex.sources(i).is_empty()).collect();
    // A town's pick of equipment for a walking PC reads the ladders.
    for l in &codex.ladders {
        let last = l.last.iter().max().map_or(0, |n| n + 1);
        all.extend(l.items.iter().take(last));
    }
    // The members' own first weapons are most of the unique ones.
    all.extend(codex.members.iter().flat_map(|m| m.equipment.iter().copied()));
    all
}
