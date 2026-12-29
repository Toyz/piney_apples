use std::path::Path;

use piney_data::save::{Class, InitText, SaveData, bag, by_id, offset};
use piney_rules::hook::{MenuAnswered, SettingsChanged};
use piney_rules::menu::List;
use piney_rules::{Book, Hook, Kind, Volume};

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

/// Its other rule: from the row in PERSONAL he is made one of a class and
/// moves as one, with what he had in his hands as one before, if he has it
/// still; with no room in the bag he is left alone. As a game is loaded he
/// moves as what he is.
#[test]
fn a_row_in_personal_makes_him_one_of_another_class() {
    examples();
    const ID: &str = "change_of_class";
    let v = Volume::Inf;
    if !piney_data::store::has_tables(v) {
        return;
    }
    let (mut b, mut save) = (book(ID, &[]), SaveData::boot(&InitText::default()));
    let order = bag::category_order(v);
    let answer = |b: &mut Book, save: &mut SaveData, menu: &str, value| {
        b.answer(v, ID, MenuAnswered { menu: menu.into(), value, at: None }, save);
        b.take_menu().map(|a| a.menu)
    };
    let row = b.rows(v, List::Personal, None, &mut save).remove(0).row;
    let list = answer(&mut b, &mut save, "Personal", row.value.get()).unwrap();
    let grey: Vec<_> = list.rows.iter().map(|r| r.grey).collect();
    assert_eq!(grey, [true, false, false, false, false, false], "a Twin Blade already");

    let class_at = by_id::spc_param(0) + offset::SPC_JOB;
    let pick = |b: &mut Book, save: &mut SaveData, n: usize| {
        assert!(answer(b, save, "class", list.rows[n].value.get()).is_none());
        let (class, weapon) = b.take_classes().remove(&0)?;
        save.set_i16(class_at, class.job());
        Some((class, weapon))
    };
    assert_eq!(pick(&mut b, &mut save, 2), Some((Class::HeavyBlade, None)));
    assert_eq!(b.moves_as(0), Some("heavy_blade"));
    let blades = 7;
    b.state_mut(ID).set_saved(&serde_json::json!({ "twin_blade": blades }));
    assert_eq!(pick(&mut b, &mut save, 0), Some((Class::TwinBlade, None)), "he has them no more");
    assert_eq!(b.moves_as(0), None);
    pick(&mut b, &mut save, 5).unwrap();
    assert_eq!(b.moves_as(0), None, "a Wavemaster");
    b.state_mut(ID).set_saved(&serde_json::json!({ "twin_blade": blades }));
    bag::add_item(&mut save, &order, 0, 0, blades, 1);
    assert_eq!(pick(&mut b, &mut save, 0), Some((Class::TwinBlade, Some(blades))));

    save.set_i16(class_at, Class::LongArm.job());
    b.hook(v, &Hook::SettingsChanged(SettingsChanged { first: true }), &mut save);
    assert_eq!(b.moves_as(0), Some("long_arm"));
    (0..40).for_each(|row| bag::add_item(&mut save, &order, 0, 11, row, 1));
    assert_eq!(pick(&mut b, &mut save, 0), None);
    assert_eq!(b.moves_as(0), Some("long_arm"));
    assert_eq!(b.take_notes().len(), 1, "no room");
}
