//! Not the game's: a weapon of a mod's own, whole. The example
//! `mods/wooden-swords`, played: its row and its skill (docs/port/tables.md),
//! and its look, which nothing else has (docs/port/models.md). A table is read
//! once in a run, so it is a run of its own, as in `added_rows`.
//! `PINEY_SHOTS=DIR` keeps the pictures.

use std::path::Path;

use piney_data::save::bag;
use piney_data::volume::Volume;
use piney_fieldui::items::skill_list;
use piney_fieldui::menus::equip::EquipRaw;
use piney_input::Buttons;
use piney_mods::Models;
use piney_render::{Cmd, Frame};
use piney_world::area::kind;
use piney_world::chara::body::weapon_of;

use super::added_rows::alone;
use super::figures::{apart, drawn};
use super::no_cheese as nc;
use super::own_icons::open_page;
use super::own_menus::shot;
use super::quick_slots::{down, plays, until};
use super::ride::new_game_in_field;
use super::town06::arrive;
use super::*;
use crate::render::Kind;

const RULE: &str = "wooden_swords";
/// Its skills: Splinter Waltz, the mod's, and Repth.
const SPLINTER: i16 = 304;
const REPTH: i16 = 150;
/// Pages of the menu.
const STATUS: i16 = 8;
pub(super) const EQUIPMENT: i16 = 63;

fn save_of(s: &mut Session) -> &mut SaveData {
    &mut nc::world_mut(s).state_mut().save
}

/// How many of row `row` of the kind `cat` Kite carries.
pub(super) fn has(s: &Session, cat: i32, row: i16) -> i32 {
    bag::get_item_num(&nc::world(s).state().save, 0, cat, row.into())
}

/// Row `row` of the kind `cat` on Kite, as the Equipment menu puts it there.
pub(super) fn put_on(s: &mut Session, cat: i32, row: i16) {
    let raw = EquipRaw::of(nc::world(s).volume(), &nc::world(s).combat().data.t);
    let w = nc::world_mut(s);
    piney_fieldui::newgame::change_equipment(&mut w.state_mut().save, &raw, 0, cat, row.into());
    w.change_equip(0, cat);
}

/// Off to the town `n` by the console, until he is there.
pub(super) fn go(s: &mut Session, pad: &mut Pad, n: i32) {
    s.console(&format!("town {n}"));
    arrive(s, pad, (kind::TOWN, n, n));
}

/// What a mod may call each twin blade `frame` draws, beside its file.
fn blades(frame: &Frame) -> Vec<Option<&str>> {
    let models = frame.cmds.iter().filter_map(|c| if let Cmd::Model(m) = c { Some(m) } else { None });
    models.filter(|m| m.file.starts_with("cwdh")).map(|m| m.item.as_deref()).collect()
}

/// How many pixels of `frame` the mod's `models` change, in each renderer, as
/// `lines` have its rule.
fn changed(s: &mut Session, models: &Models, frame: &Frame, lines: &[&str], called: &str) -> [usize; 2] {
    let own = crate::figures::of(models.clone(), true, &s.env.iso, &s.env.archive, s.env.volume);
    let changed = [(Kind::Classic, "classic"), (Kind::Modern, "modern")].map(|(kind, by)| {
        let mut gs = kind.headless(s.env.archive.clone()).expect("a renderer");
        let gs = gs.as_mut();
        gs.set_scale(2);
        for l in ["every_pair off"].iter().chain(lines) {
            s.console(&format!("rule {RULE} {l}"));
        }
        let games = drawn(s, gs, frame, &[], &format!("swords-{called}-{by}-game"));
        gs.set_figures(own.clone());
        apart(&games, &drawn(s, gs, frame, &[], &format!("swords-{called}-{by}-own")))
    });
    s.console(&format!("rule {RULE} on"));
    changed
}

fn played(s: &mut Session, models: &Models, disc: &str) {
    let mut pad = Pad::default();
    until(s, &mut pad, "not in play", plays);
    let t = &nc::world(s).combat().data.t;
    let ours: Vec<i16> =
        (0..200).filter(|&n| t.job_weapon(0, n.into()).is_some_and(|w| w.skill_id[0] == SPLINTER)).collect();
    let [own] = ours[..] else { panic!("{disc}: its rows are {ours:?}") };
    until(s, &mut pad, "no swords", |s| has(s, 0, own) == 1);

    // What he has begun with is drawn as it was, and as wood if every pair is.
    let w = nc::world(s);
    let begun = weapon_of(&w.combat().data.t, &w.state().save, 0).expect("Kite's blades").row;
    let frame = area15::hold_frame(s, 128, 128, 150);
    let name = |row: i16| format!("weapon1.{row}");
    assert_eq!(blades(&frame), [Some(&*name(begun)); 2], "{disc}");
    let one = changed(s, models, &frame, &["on"], &format!("{disc}-others"));
    let every = changed(s, models, &frame, &["every_pair on", "on"], &format!("{disc}-every"));
    assert_eq!(one, [0; 2], "{disc}: another pair is of wood");

    // The new pair is wood, and brings its skills.
    put_on(s, 0, own);
    let frame = area15::hold_frame(s, 128, 128, 3);
    assert_eq!(blades(&frame), [Some(&*name(own)); 2], "{disc}");
    let wood = changed(s, models, &frame, &["on"], &format!("{disc}-own"));
    eprintln!("added: {disc}: row {own}; {every:?} pixels of every pair, {wood:?} of its own");
    assert!([every, wood].concat().iter().all(|n| (300..20_000).contains(n)), "{disc}: {every:?} {wood:?}");
    // A model called as it is needs no rule.
    let called: Models = [(name(own), models["left"].clone())].into();
    let by_name = changed(s, &called, &frame, &["off"], &format!("{disc}-named"));
    assert!(by_name.iter().all(|n| (300..20_000).contains(n)), "{disc}: {by_name:?}");
    let Stage::Area(a) = &s.stage else { panic!("{disc}: left the field") };
    let listed =
        |sid: i16| (0..6).any(|page| skill_list(&a.ui().texts().items, a.world().state(), 0, page).contains(&sid));
    assert!(listed(SPLINTER) && listed(REPTH), "{disc}: his skills");
    for (page, called) in [(STATUS, "status"), (EQUIPMENT, "equipment")] {
        open_page(s, &mut pad, page);
        down(s, &mut pad, Buttons::NONE, 40);
        shot(s, &format!("swords-{disc}-{called}"));
        town06::area_mut(s).ui_mut().open_menu(-1);
        down(s, &mut pad, Buttons::NONE, 60);
    }

    // Once for each save; and with no room in the bag, another time.
    go(s, &mut pad, 1);
    assert_eq!(has(s, 0, own), 1, "{disc}: given again");
    let order = bag::category_order(s.env.volume);
    nc::world_mut(s).state_mut().rules.state_mut(RULE).set_saved(&());
    bag::del_item(save_of(s), 0, 0, own.into(), 99);
    let kinds = (0..=9).flat_map(|cat| (0..60).map(move |id| (cat, id))).filter(|&k| k != (0, own.into()));
    for (cat, id) in kinds {
        if bag::get_item_slot(save_of(s), 0) >= 0 {
            bag::add_item(save_of(s), &order, 0, cat, id, 1);
        }
    }
    assert_eq!(bag::get_item_slot(save_of(s), 0), -1, "{disc}: room in the bag");
    go(s, &mut pad, 0);
    assert_eq!(has(s, 0, own), 0, "{disc}");
    (10..=60).for_each(|id| bag::del_item(save_of(s), 0, 0, id, 1));
    go(s, &mut pad, 1);
    assert_eq!(has(s, 0, own), 1, "{disc}: not given another time");
}

#[test]
#[ignore = "a run of its own: a_weapon_of_a_mods_has_its_own_look"]
fn the_wooden_swords() {
    let dir = std::env::temp_dir().join(format!("piney-swords-{}", std::process::id()));
    let from = Path::new(crate::test_mods::EXAMPLES).join("wooden-swords");
    crate::test_mods::copy(&from, &dir.join("wooden-swords")).unwrap();
    let mods = piney_mods::load(&dir);
    assert!(mods.len() == 1 && mods[0].fault.is_none(), "{:?}", mods[0].fault);
    piney_mods::use_tables();
    for volume in Volume::PLAYED {
        let Some((mut s, _)) = new_game_in_field(volume.dir()) else { continue };
        played(&mut s, &mods[0].models, volume.dir());
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_weapon_of_a_mods_has_its_own_look() {
    alone(concat!(module_path!(), "::the_wooden_swords"));
}
