//! The mods the program brings: folders of `mods/` like any, their files in the
//! program itself. A player's own mod of the same id takes the place of one, so
//! one can be copied to the mods folder and changed.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, LazyLock, OnceLock};

use crate::files::Files;
use crate::{Mod, Reading, Source, loaded};

/// A mod's files, each by its name from the mod's folder on, in order: its
/// scripts, its models, its tables and its pictures.
pub(crate) type Given = &'static [(&'static str, &'static [u8])];

macro_rules! given {
    ($id:literal: $($file:literal)*) => {
        &[$(($file, include_bytes!(concat!("../../../mods/", $id, "/", $file)))),*]
    };
}

/// What one of them says; nothing for one that is no text.
pub(crate) fn text(bytes: &'static [u8]) -> &'static str {
    std::str::from_utf8(bytes).unwrap_or_default()
}

/// Each by its id.
pub(crate) const ALL: [(&str, Given); 3] = [
    (
        "cheats",
        given!("cheats": "cheats.lua" "japanese.lua" "mod.toml" "names.lua" "pages/go.lua" "pages/here.lua"
            "pages/items.lua" "pages/party.lua" "pages/rules.lua" "pages/top.lua" "pages/who.lua" "pages/words.lua"
            "say.lua" "words.lua"),
    ),
    (
        "cutscene-models",
        given!("cutscene-models": "mod.toml" "models.lua" "models/balmung.toml" "models/blackrose.toml"
            "models/elk.toml" "models/helba.toml" "models/kite.toml" "models/mia.toml"),
    ),
    (
        "lia-fail",
        given!("lia-fail": "LICENSE-ART.txt" "city/layout.lua" "city/people.lua" "city/shops.lua" "city/town.lua" "city/words.lua"
            "letter.lua" "lia-fail.lua" "mod.toml" "models/lia-deep.glb" "models/lia-fail.toml" "models/lia-moon.glb"
            "models/lia-plaza.glb" "models/lia-ranch.glb" "models/lia-slopes.glb" "models/lia-south.glb"
            "models/lia-ways.glb" "models/lia-ways.toml" "tables/quarantine-jp/words.toml"
            "tables/quarantine/words.toml" "textures/lia-grunty.png" "textures/lia-map.png"),
    ),
];

static LOADED: OnceLock<Vec<Mod>> = OnceLock::new();

/// The program's own mods read and their rules registered, once for a run of
/// it: after [`crate::load`], whose mods come before them.
pub fn load_shipped() -> &'static [Mod] {
    LOADED.get_or_init(|| {
        let theirs: BTreeSet<_> = loaded().iter().map(|m| m.id.as_str()).collect();
        let own = ALL.into_iter().filter(|(id, _)| !theirs.contains(id));
        own.map(|(id, files)| of(id, files)).collect()
    })
}

/// Those of `files` that are pictures.
pub(crate) fn pictures(files: Given) -> Vec<(&'static str, &'static [u8])> {
    files.iter().filter(|(name, _)| crate::in_folder(name, crate::TEXTURES)).copied().collect()
}

pub(crate) fn of(id: &str, files: Given) -> Mod {
    let m = Reading::of(id.into(), Ok(Source::Given(files)), &BTreeSet::new()).loaded(&mut BTreeMap::new(), false);
    if m.fault.is_some() {
        tracing::error!("{m}");
    }
    m
}

/// The files of each whose id is not among `theirs`, for the player's mods
/// that need it.
pub(crate) fn files(theirs: &BTreeSet<&str>) -> BTreeMap<String, Arc<Files>> {
    static FILES: LazyLock<Vec<Arc<Files>>> = LazyLock::new(|| {
        let files = |(id, files): (&str, Given)| {
            let version = Source::Given(files).said().map(|said| said.version).unwrap_or_default();
            Arc::new(Files::given(files, [id.into(), version]))
        };
        ALL.into_iter().map(files).collect()
    });
    FILES.iter().filter(|f| !theirs.contains(f.id())).map(|f| (f.id().into(), f.clone())).collect()
}

/// What [`load_shipped`] found; nothing before it.
pub fn shipped() -> &'static [Mod] {
    LOADED.get().map_or(&[], Vec::as_slice)
}
