//! Not the game's: the rules' `StorageListed` hook (docs/port/rules.md) on
//! Elf's Haven's pages, by the bundled rule More room at Elf's Haven.

use piney_data::save::{STORAGE_SLOTS, Stock, bag};
use piney_fieldui::MenuCtrl;
use piney_input::Buttons;

use super::no_cheese as nc;
use super::ride::{area, new_game_in_field, raw};
use super::*;

const STORE: i16 = 54;
const WITHDRAW: i16 = 55;
/// The pages' Weapons and armor.
const EQUIPMENT: i16 = 4;
/// The kind that finds the save's places taken: hand equipment, listed last.
const LAST: (i32, i32) = (9, 50);

fn menus(s: &Session) -> &MenuCtrl {
    &area(s).ui().ctrl
}

fn down(s: &mut Session, pad: &mut Pad, buttons: Buttons, n: u32) {
    for _ in 0..n {
        pad.read(&raw(buttons, 128));
        s.step(pad);
        s.take_events();
    }
}

fn until(s: &mut Session, pad: &mut Pad, what: &str, done: impl Fn(&Session) -> bool) {
    for _ in 0..200 {
        if done(s) {
            return;
        }
        down(s, pad, Buttons::NONE, 1);
    }
    panic!("{what}: menu {} step {}", menus(s).menu, menus(s).proccess);
}

/// Elf's Haven's page `menu` open at its equipment, the cursor on the row
/// `select`.
fn open(s: &mut Session, pad: &mut Pad, menu: i16, select: i16) {
    let Stage::Area(a) = &mut s.stage else { panic!("not in The World") };
    let l = &mut a.ui_mut().ctrl.lists[menu as usize];
    (l.prev, l.page, l.select, l.dy) = (0, EQUIPMENT, select, 0);
    a.ui_mut().open_menu(menu);
    a.world_mut().wait_for_menu();
    until(s, pad, "no page", |s| menus(s).menu == menu && menus(s).proccess == 1);
    down(s, pad, Buttons::NONE, 12);
}

fn shut(s: &mut Session, pad: &mut Pad, v: Volume) {
    for _ in 0..3 {
        down(s, pad, cancel(v), 1);
        down(s, pad, Buttons::NONE, 20);
    }
    until(s, pad, "the page stays", |s| menus(s).menu == -1);
}

/// OK on the row, on the count and on the question.
fn agree(s: &mut Session, pad: &mut Pad, v: Volume) {
    for _ in 0..3 {
        down(s, pad, confirm(v), 1);
        down(s, pad, Buttons::NONE, 30);
    }
}

/// Of [`LAST`]: in the bag, at Elf's Haven, and of that in the save's places.
fn last(s: &Session) -> [i32; 3] {
    let state = nc::world(s).state();
    [
        bag::get_item_num(&state.save, 0, LAST.0, LAST.1),
        state.rules.beside.count(&state.save, LAST.0, LAST.1),
        bag::get_pl_item_num(&state.save, LAST.0, LAST.1),
    ]
}

/// Kite in a field of `disc`, the save's 99 places taken, two of [`LAST`] his
/// only equipment.
fn full(disc: &str) -> Option<(Session, Pad, Volume)> {
    let (mut s, _) = new_game_in_field(disc)?;
    let v = volume_of(&s.env.iso);
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", |s| menus(s).menu == -1 && nc::world(s).may_open_menu());
    let order = area(&s).ui().texts().pers.category_order;
    let save = &mut nc::world_mut(&mut s).state_mut().save;
    for (cat, id) in (0..10).flat_map(|c| (0..128).map(move |i| (c, i))) {
        bag::del_item(save, 0, cat, id, 99);
        bag::del_pl_item(save, cat, id, 99);
    }
    let kinds = (0..10).flat_map(|c| (0..45).map(move |i| (c, i)));
    for (cat, id) in kinds {
        if bag::get_pl_item_slot(save) >= 0 {
            bag::add_pl_item(save, &order, cat, id, 1);
        }
    }
    bag::add_item(save, &order, 0, LAST.0, LAST.1, 2);
    assert_eq!(last(&s), [2, 0, 0]);
    Some((s, pad, v))
}

/// With the 99 places taken Store refuses, as in the game; with the rule on
/// the item goes in and comes out again, and it does so with the rule off
/// once more.
#[test]
fn past_the_saves_places() {
    for disc in ["infection", "infection-jp", "quarantine", "outbreak-jp"] {
        let Some((mut s, mut pad, v)) = full(disc) else { continue };
        open(&mut s, &mut pad, STORE, 0);
        down(&mut s, &mut pad, confirm(v), 1);
        assert_eq!((menus(&s).proccess, last(&s)), (10, [2, 0, 0]), "{disc}: no room for it");
        down(&mut s, &mut pad, Buttons::NONE, 30);
        down(&mut s, &mut pad, confirm(v), 1);
        until(&mut s, &mut pad, "the window stays", |s| menus(s).proccess == 1);
        shut(&mut s, &mut pad, v);

        s.console("rule more_room on");
        open(&mut s, &mut pad, STORE, 0);
        agree(&mut s, &mut pad, v);
        assert_eq!(last(&s), [1, 1, 0], "{disc}: one in, not into the save");
        agree(&mut s, &mut pad, v);
        assert_eq!(last(&s), [0, 2, 0], "{disc}: and the other");
        shut(&mut s, &mut pad, v);

        s.console("rule more_room off");
        open(&mut s, &mut pad, WITHDRAW, 99);
        assert_eq!(menus(&s).lists[WITHDRAW as usize].my, 100, "{disc}: the page has them all");
        agree(&mut s, &mut pad, v);
        assert_eq!(last(&s), [1, 1, 0], "{disc}: out again with the rule off");
        shut(&mut s, &mut pad, v);

        // One of the save's own out: the last takes its place.
        open(&mut s, &mut pad, WITHDRAW, 0);
        agree(&mut s, &mut pad, v);
        assert_eq!(last(&s), [1, 1, 1], "{disc}");
        let state = nc::world(&s).state();
        let held = (0..STORAGE_SLOTS).filter(|&k| state.save.held(Stock::Storage, k).is_some()).count();
        assert!(held == 99 && state.rules.beside.is_empty(), "{disc}: {held}");
    }
}

/// The pages with 100 kinds in and room for 300, to `$PINEY_SHOTS`.
#[test]
#[ignore]
fn more_room_shots() {
    let Ok(dir) = std::env::var("PINEY_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    for disc in ["infection", "outbreak-jp"] {
        let Some((mut s, mut pad, v)) = full(disc) else { continue };
        s.console("rule more_room on");
        open(&mut s, &mut pad, STORE, 0);
        agree(&mut s, &mut pad, v);
        let mut g = crate::render::headless(s.env.archive.clone()).unwrap();
        g.set_overlay(Mode::archive(&s));
        let mut shot = |s: &mut Session, pad: &mut Pad, name: &str| {
            pad.read(&raw(Buttons::NONE, 128));
            let frame = s.step(pad);
            g.render(&frame);
            let (w, h) = g.target_size();
            std::fs::write(format!("{dir}/{disc}-{name}.png"), piney_data::png::encode(w, h, &g.read_back())).unwrap();
        };
        shot(&mut s, &mut pad, "store");
        shut(&mut s, &mut pad, v);
        open(&mut s, &mut pad, WITHDRAW, 99);
        shot(&mut s, &mut pad, "withdraw");
        down(&mut s, &mut pad, confirm(v), 1);
        down(&mut s, &mut pad, Buttons::NONE, 10);
        shot(&mut s, &mut pad, "count");
    }
}
