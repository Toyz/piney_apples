//! Not the game's: a piece of armour that is seen on whoever wears it
//! (docs/port/models.md), which the game shows of none. The example
//! `mods/buckler`, played: put on from the Equipment menu, drawn beside Kite by
//! its rule or by its name, or in his place. A table is read once in a run, so
//! it is a run of its own, as in `added_rows`. `PINEY_SHOTS=DIR` keeps the
//! pictures.

use std::path::Path;

use piney_data::volume::Volume;
use piney_input::Buttons;
use piney_mods::{Models, Recipe};
use piney_render::{Cmd, Frame};

use super::added_rows::alone;
use super::figures::{apart, drawn};
use super::no_cheese as nc;
use super::own_icons::open_page;
use super::own_menus::shot;
use super::own_weapon::{EQUIPMENT, go, has, put_on};
use super::quick_slots::{down, plays, until};
use super::ride::new_game_in_field;
use super::*;
use crate::render::Kind;

const RULE: &str = "buckler";
/// Its skill, Ap Vorv, and its price: no other piece has both.
const OWN: ([i16; 3], i32) = ([182, -1, -1], 200);
/// Hand armour, its slot of the six and its page of the Equipment menu.
const HAND: i32 = 8;
const SLOT: usize = 2;
const PAGE: usize = 3;
const BLACK_ROSE: i32 = 15;

fn worn_in(s: &Session, slot: usize) -> i16 {
    piney_battle::param::SpcParam::from_save(&nc::world(s).state().save, 0).equipment[slot]
}

/// What `frame` has whoever has the body `file` wear.
fn wears(frame: &Frame, file: &str) -> Vec<String> {
    let of = |c: &Cmd| match c {
        Cmd::Model(m) if m.file == file => m.wears.as_ref().map(|w| w.to_vec()),
        _ => None,
    };
    frame.cmds.iter().find_map(of).unwrap_or_default()
}

/// How many pixels of `frame` the shapes `models` change, in each renderer,
/// with the rule or without.
fn changed(s: &mut Session, models: &Models, frame: &Frame, rule: bool, called: &str) -> [usize; 2] {
    let own = crate::figures::of(models.clone(), true, &s.env.iso, &s.env.archive, s.env.volume);
    s.console(&format!("rule {RULE} {}", if rule { "on" } else { "off" }));
    let changed = [(Kind::Classic, "classic"), (Kind::Modern, "modern")].map(|(kind, by)| {
        let mut gs = kind.headless(s.env.archive.clone()).expect("a renderer");
        let gs = gs.as_mut();
        gs.set_scale(2);
        let games = drawn(s, gs, frame, &[], &format!("armour-{called}-{by}-game"));
        gs.set_figures(own.clone());
        apart(&games, &drawn(s, gs, frame, &[], &format!("armour-{called}-{by}-own")))
    });
    s.console(&format!("rule {RULE} on"));
    changed
}

/// The mod's row on the disc `s` plays.
fn own_row(s: &Session) -> i16 {
    let list = &nc::world(s).combat().data.t.armor[SLOT];
    let ours: Vec<usize> = (0..list.len()).filter(|&n| (list[n].skill_id, list[n].price) == OWN).collect();
    let [own] = ours[..] else { panic!("its rows are {ours:?}") };
    own as i16
}

fn played(s: &mut Session, models: &Models, disc: &str) {
    let mut pad = Pad::default();
    until(s, &mut pad, "not in play", plays);
    let own = own_row(s);
    let name = format!("arm.{own}");
    until(s, &mut pad, "no buckler", |s| has(s, HAND, own) == 1);

    // With what he has begun in, nothing is seen of it.
    let bracer = worn_in(s, SLOT);
    let frame = area15::hold_frame(s, 128, 128, 150);
    let begun = wears(&frame, "ctu1body");
    assert!(begun.contains(&format!("arm.{bracer}")) && !begun.contains(&name), "{disc}: {begun:?}");
    assert_eq!(changed(s, models, &frame, true, &format!("{disc}-other")), [0; 2], "{disc}: on another piece");

    // The Equipment menu puts it on.
    open_page(s, &mut pad, EQUIPMENT);
    for _ in 0..PAGE {
        down(s, &mut pad, Buttons::R1, 1);
        down(s, &mut pad, Buttons::NONE, 8);
    }
    down(s, &mut pad, Buttons::DOWN, 1);
    down(s, &mut pad, Buttons::NONE, 20);
    shot(s, &format!("armour-{disc}-equipment"));
    let ok = confirm(s.env.volume);
    down(s, &mut pad, ok, 1);
    down(s, &mut pad, Buttons::NONE, 20);
    assert_eq!((worn_in(s, SLOT), has(s, HAND, own), has(s, HAND, bracer)), (own, 0, 1), "{disc}: not put on");
    town06::area_mut(s).ui_mut().open_menu(-1);
    down(s, &mut pad, Buttons::NONE, 60);
    let frame = area15::hold_frame(s, 128, 128, 3);
    assert!(wears(&frame, "ctu1body").contains(&name), "{disc}: {:?}", wears(&frame, "ctu1body"));

    // It is on his arm, and he as he was. A model called as the piece needs no
    // rule, and one for him with it on stands in his place.
    let on_arm = 150..12_000;
    let by_rule = changed(s, models, &frame, true, &format!("{disc}-worn"));
    let alone = |name: &str| -> Models { [(name.to_string(), models[RULE].clone())].into() };
    let by_name = changed(s, &alone(&name), &frame, false, &format!("{disc}-named"));
    let on_him = Recipe { on: vec![format!("{name}+ctu1body")], ..models[RULE].clone() };
    assert!(by_rule.iter().all(|n| on_arm.contains(n)), "{disc}: {by_rule:?}");
    // What is for him goes before what is for everybody, here another Kite.
    let finer = piney_mods::load_shipped().iter().find_map(|m| m.models.get("kite")).expect("the finer Kite").clone();
    let both = [(name.clone(), finer), ("his".to_string(), on_him.clone())].into();
    let both = changed(s, &both, &frame, false, &format!("{disc}-both"));
    let on_him = changed(s, &[("his".to_string(), on_him)].into(), &frame, false, &format!("{disc}-his"));
    assert_eq!((by_name, on_him, both), (by_rule, by_rule, by_rule), "{disc}");
    let instead = changed(s, &alone(&format!("{name}+ctu1body")), &frame, false, &format!("{disc}-instead"));
    assert!((0..2).all(|k| instead[k] > 2 * by_rule[k]), "{disc}: {instead:?} in his place, {by_rule:?} beside");
    eprintln!("added: {disc}: row {own}; {by_rule:?} pixels of a buckler, {instead:?} without him");

    // It goes with him, and off again.
    go(s, &mut pad, 1);
    let frame = area15::hold_frame(s, 128, 255, 60);
    assert!(changed(s, models, &frame, true, &format!("{disc}-town")).iter().all(|n| on_arm.contains(n)), "{disc}");
    put_on(s, HAND, bracer);
    let frame = area15::hold_frame(s, 128, 128, 3);
    assert_eq!(wears(&frame, "ctu1body"), begun, "{disc}");
    assert_eq!(has(s, HAND, own), 0, "{disc}: given again");
}

/// One of the party has it on, and she alone.
fn on_another(models: &Models) {
    let Some(mut s) = party_call::mac_anu_with("infection", &[BLACK_ROSE]) else { return };
    let own = own_row(&s);
    let at = piney_data::save::by_id::spc_param(BLACK_ROSE as usize) + 0xc8 + 2 * SLOT;
    nc::world_mut(&mut s).state_mut().save.set_i16(at, own);
    nc::world_mut(&mut s).change_equip(BLACK_ROSE, HAND);
    let frame = area15::hold_frame(&mut s, 128, 255, 60);
    let name = format!("arm.{own}");
    assert!(wears(&frame, "chb1body").contains(&name) && !wears(&frame, "ctu1body").contains(&name));
    let hers = changed(&mut s, models, &frame, true, "infection-hers");
    assert!(hers.iter().all(|n| (150..12_000).contains(n)), "{hers:?}");
}

#[test]
#[ignore = "a run of its own: armour_of_a_mods_is_seen"]
fn the_buckler() {
    let dir = std::env::temp_dir().join(format!("piney-buckler-{}", std::process::id()));
    let from = Path::new(crate::test_mods::EXAMPLES).join(RULE);
    crate::test_mods::copy(&from, &dir.join(RULE)).unwrap();
    let mods = piney_mods::load(&dir);
    assert!(mods.len() == 1 && mods[0].fault.is_none(), "{:?}", mods[0].fault);
    piney_mods::use_tables();
    for volume in Volume::PLAYED {
        let Some((mut s, _)) = new_game_in_field(volume.dir()) else { continue };
        played(&mut s, &mods[0].models, volume.dir());
    }
    on_another(&mods[0].models);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn armour_of_a_mods_is_seen() {
    alone(concat!(module_path!(), "::the_buckler"));
}
