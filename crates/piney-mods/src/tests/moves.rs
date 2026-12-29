use std::path::Path;

use piney_data::save::SaveData;
use piney_rules::hook::SettingsChanged;
use piney_rules::{Hook, Kind, Volume};

use super::{Folder, book, examples};
use crate::{Of, all_of, moves};

const MANIFEST: &str = "api = 1\nname = \"m\"\nabout = \"a test's\"\n";

/// What lies in `moves` itself goes always, and a folder in it is a set by its
/// name; one with no movements in it is none.
#[test]
fn a_folder_of_movements_is_a_set() {
    let folder = Folder::new();
    folder.put("m/mod.toml", MANIFEST);
    folder.put("m/moves/ctu1body.toml", "ctu1wal0 = \"cbu4body+cbu4wal0\"");
    folder.put("m/moves/Sword/CTU1body.toml", "ctu1run0 = \"chb1body+chb1run0\"");
    folder.put("m/moves/Sword/ctu1body.glb", "glTF");
    folder.put("m/moves/notes/read me.txt", "of no use here");
    folder.put("m/moves/.old/ctu1body.toml", "ctu1run0 = \"ctu1wal0\"");
    let [m] = <[_; 1]>::try_from(folder.sound()).unwrap();
    assert!(m.moves.keys().eq(["ctu1body"]) && m.moves["ctu1body"].of.contains_key("ctu1wal0"));
    assert!(m.move_sets.keys().eq(["sword"]), "{:?}", m.move_sets);
    let kite = &m.move_sets["sword"]["ctu1body"];
    assert_eq!(kite.of["ctu1run0"], Of { file: Some("chb1body".into()), name: "chb1run0".into() });
    assert!(kite.made.is_some() && kite.of.len() == 1);
}

/// A set alone is enough for a mod, and what is wrong in one is told by its
/// place.
#[test]
fn a_fault_in_a_set_is_told_by_its_place() {
    let folder = Folder::new();
    folder.put("m/mod.toml", MANIFEST).put("m/moves/sword/cbu4body.toml", "cbu4run0 = \"cbu4wal0\"");
    assert!(folder.sound()[0].moves.is_empty());
    folder.put("m/moves/sword/cbu4body.toml", "\ncbu4run0 = 3");
    let why = all_of(&folder.0, false)[0].fault.as_ref().unwrap().to_string();
    assert!(why.contains("moves/sword/cbu4body.toml:2"), "{why}");
}

/// The example: each choice of its setting is a set of its own, of all that
/// someone of the party has, and choosing it asks for that one.
#[test]
fn each_of_the_other_schools_is_a_set() {
    examples();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods/other-schools/moves");
    let (always, sets) = moves::read(&dir).unwrap();
    assert!(always.is_empty());
    let rule = piney_rules::find("other_schools").unwrap().manifest();
    let Kind::Choice(choices) = rule.settings[0].kind else { panic!("{:?}", rule.settings[0]) };
    let mut names: Vec<_> = choices.iter().map(|c| c.name).collect();
    for school in &names {
        let mut b = book("other_schools", &[format!("school {school}")]);
        let asked = b.hook(Volume::Inf, &Hook::SettingsChanged(SettingsChanged { first: true }), &mut SaveData::new());
        assert!(asked.is_empty() && b.moves_as(0) == Some(school), "{school}: {asked:?}");
        let kite = &sets[*school]["ctu1body"].of;
        let own = |(his, of): (&String, &Of)| of.file.is_some() && his[4..] == of.name[4..];
        assert!(kite.len() == 17 && kite.iter().all(own), "{school}");
    }
    names.sort_unstable();
    assert!(sets.keys().eq(&names), "{:?}", sets.keys());
    // Told no more, he is himself again.
    let mut b = book("other_schools", &[]);
    b.hook(Volume::Inf, &Hook::SettingsChanged(SettingsChanged { first: true }), &mut SaveData::new());
    b.configure(&piney_rules::Config::none_on());
    assert_eq!(b.moves_as(0), None);
}
