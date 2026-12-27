//! Not the game's: the cheat mod the port brings (docs/port/cheats.md), by
//! the buttons, row by row. `PINEY_SHOTS=DIR` keeps a picture of each list.

use piney_battle::enemy::entry::Kind;
use piney_data::save::bag;
use piney_fieldui::ctrl::MENU_PERSONAL_FIELD;
use piney_input::Buttons;
use piney_rules::Character;
use piney_rules::hook::Place;

use serde_json::{Value, json};

use super::no_cheese as nc;
use super::own_menus::{push, shot, up};
use super::quick_slots::{menus, plays, until};
use super::ride::new_game_in_field;
use super::*;

/// The cursor put on the row of this value, and OK: the texts are the disc's
/// language's.
fn pick(s: &mut Session, pad: &mut Pad, value: &Value) {
    let (menu, on) = menus(s).own_up().expect("no list of the mod's");
    let to = menu.rows.iter().position(|r| r.value.get::<Value>() == *value);
    let to = to.unwrap_or_else(|| panic!("no {value} in {:?}", menu.rows));
    let (b, n) = if to < on { (Buttons::UP, on - to) } else { (Buttons::DOWN, to - on) };
    for _ in 0..n {
        push(s, pad, b);
    }
    push(s, pad, confirm(volume_of(&s.env.iso)));
}

/// The list `name` is up, all its rows there.
fn list(s: &mut Session, pad: &mut Pad, name: &str) {
    until(s, pad, name, |s| menus(s).menu_status == 2 && menus(s).own_up().is_some_and(|(m, _)| m.name == name));
}

/// What stands at the right of the row of this value.
fn right(s: &Session, value: &Value) -> String {
    let (menu, _) = menus(s).own_up().unwrap();
    let row = menu.rows.iter().find(|r| r.value.get::<Value>() == *value);
    row.unwrap_or_else(|| panic!("no {value}")).right.clone()
}

/// PERSONAL, and the mod's row in it, the last; from the second time on the
/// cursor is where it was.
fn cheats(s: &mut Session, pad: &mut Pad, first: bool) {
    until(s, pad, "not in play", plays);
    push(s, pad, Buttons::TRIANGLE);
    until(s, pad, "no PERSONAL", |s| up(s, MENU_PERSONAL_FIELD));
    if first {
        push(s, pad, Buttons::UP);
    }
    push(s, pad, confirm(volume_of(&s.env.iso)));
    list(s, pad, "top");
}

fn frames(s: &mut Session, n: u32) {
    for _ in 0..n {
        s.step(&Pad::default());
        s.take_events();
    }
}

fn kite(s: &Session) -> Character {
    Character::of(volume_of(&s.env.iso), &nc::world(s).state().save, 0).unwrap()
}

#[test]
fn the_cheat_mod_does_what_it_says() {
    piney_mods::load_shipped();
    for disc in ["infection", "infection-jp", "quarantine", "outbreak-jp"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        let v = volume_of(&s.env.iso);
        let mut pad = Pad::default();
        s.console("rule cheats on");
        let [is_on, is_off, is_here] = v.region().pick(["On", "Off", "In the party"], ["オン", "オフ", "参加中"]);
        cheats(&mut s, &mut pad, true);
        shot(&mut s, &format!("{disc}-top"));

        // God mode, seen to once there is a foe below.
        assert_eq!(right(&s, &json!({ "god": true })), is_off, "{disc}");
        pick(&mut s, &mut pad, &json!({ "god": true }));
        list(&mut s, &mut pad, "top");
        assert_eq!(right(&s, &json!({ "god": true })), is_on, "{disc}");

        // An item, ten at a time, the list saying how many there are.
        pick(&mut s, &mut pad, &json!("top/items"));
        list(&mut s, &mut pad, "top/items");
        shot(&mut s, &format!("{disc}-items"));
        pick(&mut s, &mut pad, &json!({ "many": true }));
        list(&mut s, &mut pad, "top/items");
        assert_eq!(right(&s, &json!({ "many": true })), "10", "{disc}");
        pick(&mut s, &mut pad, &json!("top/items/11"));
        list(&mut s, &mut pad, "top/items/11");
        let had: i32 = bag::get_item_num(&nc::world(&s).state().save, 0, 11, 0);
        push(&mut s, &mut pad, confirm(v));
        list(&mut s, &mut pad, "top/items/11");
        assert_eq!(bag::get_item_num(&nc::world(&s).state().save, 0, 11, 0), had + 10, "{disc}");
        let (menu, on) = menus(&s).own_up().unwrap();
        assert_eq!((menu.rows[0].right.clone(), on), ((had + 10).to_string(), 0), "{disc}");
        shot(&mut s, &format!("{disc}-scrolls"));

        // Back goes up a list, onto the row it was opened from.
        push(&mut s, &mut pad, cancel(v));
        list(&mut s, &mut pad, "top/items");
        push(&mut s, &mut pad, cancel(v));
        list(&mut s, &mut pad, "top");
        assert_eq!(menus(&s).own_up().map(|(m, on)| m.rows[on].value.get::<Value>()).unwrap(), "top/items", "{disc}");

        // Someone new in the party, for the next place, and out again.
        pick(&mut s, &mut pad, &json!("top/party"));
        list(&mut s, &mut pad, "top/party");
        shot(&mut s, &format!("{disc}-party"));
        let party = |s: &Session| nc::world(s).party();
        let (before, rows) = (party(&s), &menus(&s).own_up().unwrap().0.rows);
        let someone = rows.iter().find(|r| r.right.starts_with("Lv")).unwrap().value.get::<Value>();
        pick(&mut s, &mut pad, &someone);
        list(&mut s, &mut pad, "top/party");
        assert_eq!(right(&s, &someone), is_here, "{disc}");
        assert_eq!(party(&s).iter().filter(|p| !before.contains(p)).count(), 1, "{disc}: {someone}");
        pick(&mut s, &mut pad, &someone);
        list(&mut s, &mut pad, "top/party");
        assert_eq!(party(&s), before, "{disc}: {someone} is still there");
        push(&mut s, &mut pad, cancel(v));
        list(&mut s, &mut pad, "top");

        // Gold and a level, both seen to in play.
        let had = kite(&s).gold;
        pick(&mut s, &mut pad, &json!({ "gold": 1000 }));
        list(&mut s, &mut pad, "top");
        assert_eq!(kite(&s).gold, had + 1000, "{disc}");
        let level = kite(&s).level;
        pick(&mut s, &mut pad, &json!("top/who"));
        list(&mut s, &mut pad, "top/who");
        push(&mut s, &mut pad, confirm(v));
        list(&mut s, &mut pad, "top/who/0");
        shot(&mut s, &format!("{disc}-kite"));
        push(&mut s, &mut pad, confirm(v));
        list(&mut s, &mut pad, "top/who/0");
        push(&mut s, &mut pad, cancel(v));
        list(&mut s, &mut pad, "top/who");
        push(&mut s, &mut pad, cancel(v));
        list(&mut s, &mut pad, "top");

        // A keyword Kite has not.
        pick(&mut s, &mut pad, &json!("top/words"));
        list(&mut s, &mut pad, "top/words");
        pick(&mut s, &mut pad, &json!({ "all": true }));
        list(&mut s, &mut pad, "top/words");
        pick(&mut s, &mut pad, &json!("top/words/0"));
        list(&mut s, &mut pad, "top/words/0");
        assert!(menus(&s).own_up().unwrap().0.rows.iter().all(|r| r.grey), "{disc}: a word is wanting");
        push(&mut s, &mut pad, cancel(v));
        list(&mut s, &mut pad, "top/words");
        push(&mut s, &mut pad, cancel(v));
        list(&mut s, &mut pad, "top");

        // Another cheat switched on, for good.
        pick(&mut s, &mut pad, &json!("top/rules"));
        list(&mut s, &mut pad, "top/rules");
        s.take_rule_lines();
        push(&mut s, &mut pad, confirm(v));
        until(&mut s, &mut pad, "no list of the cheat's", |s| {
            menus(s).menu_status == 2 && menus(s).own_up().is_some_and(|(m, _)| m.title == "CHEAT")
        });
        assert_eq!(right(&s, &json!({ "switch": true })), is_off, "{disc}");
        push(&mut s, &mut pad, confirm(v));
        until(&mut s, &mut pad, "not switched", |s| {
            menus(s).menu_status == 2 && menus(s).own_up().is_some_and(|(m, _)| m.rows[0].right == is_on)
        });
        assert_eq!(s.take_rule_lines().len(), 1, "{disc}");
        shot(&mut s, &format!("{disc}-cheat"));
        push(&mut s, &mut pad, cancel(v));
        list(&mut s, &mut pad, "top/rules");
        push(&mut s, &mut pad, cancel(v));
        list(&mut s, &mut pad, "top");

        // A foe before Kite: the menus leave, and it is there.
        let foes = |s: &Session| nc::world(s).combat().ctrl.list(Kind::Enemy).len();
        let had = foes(&s);
        pick(&mut s, &mut pad, &json!("top/here"));
        list(&mut s, &mut pad, "top/here");
        shot(&mut s, &format!("{disc}-here"));
        pick(&mut s, &mut pad, &json!("top/here/0"));
        list(&mut s, &mut pad, "top/here/0");
        shot(&mut s, &format!("{disc}-foes"));
        push(&mut s, &mut pad, confirm(v));
        until(&mut s, &mut pad, "the menus stay", plays);
        frames(&mut s, 30);
        assert_eq!(foes(&s), had + 1, "{disc}");
        assert_eq!(kite(&s).level, level + 1, "{disc}");

        // God mode is on still: a blow of any size leaves Kite well. It is seen
        // to as the frame of the blow ends, before the game asks who is down.
        let who = nc::world(&s).combat().kite.unwrap();
        nc::world_mut(&mut s).entry_affect(who, None, 1, [9999, 0, 0]);
        assert_eq!(nc::world(&s).combat().scene.chars[who].hp, 0, "{disc}");
        nc::world_mut(&mut s).keep_well(false);
        frames(&mut s, 100);
        let ch = &nc::world(&s).combat().scene.chars[who];
        assert_eq!((ch.hp, nc::world(&s).combat().dead(who)), (ch.max_hp, false), "{disc}");

        // Away, to a town.
        cheats(&mut s, &mut pad, false);
        pick(&mut s, &mut pad, &json!("top/go"));
        list(&mut s, &mut pad, "top/go");
        shot(&mut s, &format!("{disc}-go"));
        pick(&mut s, &mut pad, &json!({ "town": 0 }));
        let town = |s: &Session| matches!(&s.stage, Stage::Area(a) if matches!(a.world().rules_place(), Some(Place::Town { town: 0, .. })));
        until(&mut s, &mut pad, "no way to Mac Anu", town);
    }
}
