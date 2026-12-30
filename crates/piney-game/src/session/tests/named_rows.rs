//! Not the game's: rows a mod adds by a name (docs/port/tables.md) and a save
//! that has them, with other mods in use than as it was written. A table is read
//! once in a run, so each step is a run of this program of its own, and the card
//! stays between them.

use std::path::{Path, PathBuf};

use piney_data::area::{AreaTables, sim_generate_code};
use piney_data::edits;
use piney_data::save::{SaveData, bag, by_id};
use piney_data::volume::Volume;
use piney_input::Buttons;
use piney_world::area::kind;

use super::added_rows::alone;
use super::no_cheese::{self as nc, loaded, saved};
use super::own_areas::asked;
use super::ride::{field_words, new_game_in_field};
use super::town06::{area_mut, arrive, down, menus};
use super::*;

const DISCS: [&str; 3] = ["infection", "infection-jp", "quarantine"];
/// Dun Loireag, and its server.
const TOWN: i32 = 1;
const LANTERN: &str = "area.words.lantern";
/// The weapon in Kite's hand, in his record.
const WEAPON: usize = 0xd0;

pub(super) const OWN: &str = r#"
[battle.item_r.cold-drink]
like = 0
name = "Cold Drink"
skill_id = "battle.skills.long-sip"

[battle.item_e.lantern]
like = 0
name = "Lantern"

[battle.weapon1.ember]
like = 0
name = "Ember Blades"

[battle.skills.long-sip]
like = 150
name = "Long Sip"
"#;

/// Each before the other's in its list.
const ANOTHERS: &str = r#"
[area.words.a-first]
text = "Another's"
slot = 1
group = 1
[battle.item_r.a-first]
name = "Another"
[battle.item_e.a-first]
name = "Another"
[battle.weapon1.a-first]
name = "Another"
[battle.skills.a-first]
name = "Another"
"#;

/// The mods with these tables in use for every disc, and the example's word.
pub(super) fn with(own: &[&str], word: bool) {
    let dir = std::env::temp_dir().join(format!("piney-named-{}", std::process::id()));
    for (n, tables) in own.iter().enumerate() {
        let to = dir.join(format!("mod-{n}"));
        std::fs::create_dir_all(to.join("tables")).unwrap();
        std::fs::write(to.join("mod.toml"), "api = 1\nname = \"Rows\"\n").unwrap();
        std::fs::write(to.join("tables/rows.toml"), tables).unwrap();
    }
    if word {
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods/lantern-word");
        crate::test_mods::copy(&from, &dir.join("lantern-word")).unwrap();
    }
    let mods = piney_mods::load(&dir);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(mods.len(), own.len() + usize::from(word));
    assert!(mods.iter().all(|m| m.fault.is_none()), "{:?}", mods.iter().map(|m| &m.fault).collect::<Vec<_>>());
    piney_mods::use_tables();
}

/// The folder of this test's cards, the same in every step's run.
fn cards() -> PathBuf {
    std::env::current_exe().unwrap().parent().unwrap().join("piney-named-rows")
}

fn card(disc: &str) -> PathBuf {
    cards().join(disc)
}

/// The numbers of the word, the drink, the key item, the blades and the skill.
fn numbers(v: Volume) -> [i32; 5] {
    [LANTERN, "battle.item_r.cold-drink", "battle.item_e.lantern", "battle.weapon1.ember", "battle.skills.long-sip"]
        .map(|place| edits::names(v)[place] as i32)
}

/// What the word makes with the two a new game has: the field, its dungeons
/// and what is in them.
fn made(disc: &str, word: i32) -> String {
    let [a, _, c] = field_words(disc, TOWN).unwrap();
    let t = AreaTables::of(Volume::PLAYED.into_iter().find(|v| v.dir() == disc).unwrap());
    let made = sim_generate_code(t, a, word, c, TOWN, false).expect("an area");
    format!("{} {:?} {:?}", made.field_seed, made.dungeon_seed, made.attrs)
}

/// How many Kite has of the drink and the key item, whether he has the word,
/// what is in his hand and the first skill that is learned.
fn told(save: &SaveData, [word, drink, key, blade, skill]: [i32; 5]) -> [bool; 5] {
    [
        save.word(word as usize),
        bag::get_item_num(save, 0, 10, drink) == 3,
        save.key_item(key as usize) == 2,
        i32::from(save.i16(by_id::spc_param(0) + WEAPON)) == blade,
        i32::from(save.i16(by_id::skill_list(0))) == skill,
    ]
}

/// The word comes by its mail and leads somewhere by the gate, where it is
/// night; and the save is written with it and the rest.
#[test]
#[ignore = "a run of its own: a_save_keeps_the_rows_of_mods"]
fn as_it_is_written() {
    with(&[OWN], true);
    for disc in DISCS {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        let v = volume_of(&s.env.iso);
        let mut pad = Pad::default();
        let all @ [word, drink, key, blade, skill] = numbers(v);
        let t = &nc::world(&s).combat().data.t;
        assert_eq!(t.items[0][drink as usize].skill_id, skill, "{disc}: the drink's skill, by its place");
        let newest = AreaTables::of(v).words.iter().max_by_key(|w| w.id).map(|w| (w.id, w.text));
        assert_eq!(newest, Some((word, v.region().pick("Lantern-Lit", "灯火の"))), "{disc}");
        s.console("god");
        s.console("rule lantern_word on");
        let [a, _, c] = field_words(disc, TOWN).unwrap();
        let state = area_mut(&mut s).world_mut().state_mut();
        state.operate = 0;
        let newest = piney_fieldui::menus::gate::GATE_RECORD + 80 * TOWN as usize;
        state.save.set_i32(newest, a * 1_000_000 + word * 1000 + c);
        down(&mut s, &mut pad, Buttons::NONE, 60);
        assert!(!nc::world(&s).state().save.word(word as usize));
        area_mut(&mut s).world_mut().change_area(kind::TOWN, TOWN);
        arrive(&mut s, &mut pad, (kind::TOWN, TOWN, TOWN));
        assert!(nc::world(&s).state().save.word(word as usize), "{disc}: the word");
        asked(&mut s, &mut pad, disc);
        let there = menus(&s).generated.clone();
        assert_eq!((there.ids, there.attrs.item_ofs, there.attrs.circle_ofs), ([a, word, c], 6, 2), "{disc}");
        super::own_menus::shot(&mut s, &format!("{disc}-lantern-gate"));
        down(&mut s, &mut pad, confirm(v), 1);
        arrive(&mut s, &mut pad, (kind::FIELD, TOWN, TOWN));
        super::own_menus::shot(&mut s, &format!("{disc}-lantern-field"));

        let save = &mut area_mut(&mut s).world_mut().state_mut().save;
        bag::add_item(save, &bag::category_order(v), 0, 10, drink, 3);
        save.set_key_item(key as usize, 2);
        save.set_i16(by_id::spc_param(0) + WEAPON, blade as i16);
        save.set_i16(by_id::skill_list(0), skill as i16);
        assert_eq!(told(save, all), [true; 5], "{disc}");
        let dir = card(disc);
        std::fs::create_dir_all(&dir).unwrap();
        saved(&s.env.iso, &dir, nc::world(&s).state());
        std::fs::write(dir.join("made.txt"), made(disc, word)).unwrap();
    }
}

/// Every number is another, the save has them, and the same words lead to the
/// same place.
#[test]
#[ignore = "a run of its own: a_save_keeps_the_rows_of_mods"]
fn with_anothers_mod() {
    with(&[OWN, ANOTHERS], true);
    for disc in DISCS.into_iter().filter(|d| card(d).is_dir()) {
        let (iso, dir) = (crate::check_image(disc), card(disc));
        let state = loaded(&iso, &dir);
        let v = volume_of(&iso);
        let all = numbers(v);
        assert_eq!(told(&state.save, all), [true; 5], "{disc}");
        assert_eq!(told(&state.save, all.map(|n| n - 1)), [false; 5], "{disc}: another's are not his");
        assert_eq!(made(disc, all[0]), std::fs::read_to_string(dir.join("made.txt")).unwrap(), "{disc}");
        saved(&iso, &dir, &state);
    }
}

/// With the mod gone what he has is nobody's and every menu opens on it.
#[test]
#[ignore = "a run of its own: a_save_keeps_the_rows_of_mods"]
fn without_the_mod() {
    with(&[ANOTHERS], false);
    for disc in DISCS.into_iter().filter(|d| card(d).is_dir()) {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        let (iso, dir) = (s.env.iso.clone(), card(disc));
        let state = loaded(&iso, &dir);
        let another = edits::names(volume_of(&iso));
        assert!(!state.save.word(another["area.words.a-first"]), "{disc}");
        assert_eq!(bag::get_item_num(&state.save, 0, 10, another["battle.item_r.a-first"] as i32), 0, "{disc}");
        let hand = state.save.i16(by_id::spc_param(0) + WEAPON);
        assert!(hand >= 0x7000, "{disc}: {hand:#x}");
        *area_mut(&mut s).world_mut().state_mut() = state;
        let mut pad = Pad::default();
        down(&mut s, &mut pad, Buttons::NONE, 5);
        for menu in 0..8 {
            area_mut(&mut s).ui_mut().open_menu(menu);
            down(&mut s, &mut pad, Buttons::NONE, 20);
            area_mut(&mut s).ui_mut().open_menu(-1);
            down(&mut s, &mut pad, Buttons::NONE, 5);
        }
        saved(&iso, &dir, nc::world(&s).state());
    }
}

/// And with it back he has them all.
#[test]
#[ignore = "a run of its own: a_save_keeps_the_rows_of_mods"]
fn with_it_back() {
    with(&[OWN], true);
    for disc in DISCS.into_iter().filter(|d| card(d).is_dir()) {
        let iso = crate::check_image(disc);
        let state = loaded(&iso, &card(disc));
        assert_eq!(told(&state.save, numbers(volume_of(&iso))), [true; 5], "{disc}");
        eprintln!("added: {disc}: all five are back");
    }
}

#[test]
fn a_save_keeps_the_rows_of_mods() {
    let _ = std::fs::remove_dir_all(cards());
    for step in ["as_it_is_written", "with_anothers_mod", "without_the_mod", "with_it_back"] {
        alone(&format!("{}::{step}", module_path!()));
    }
    let _ = std::fs::remove_dir_all(cards());
}
