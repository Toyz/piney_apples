//! Not the game's: the rules' `Chord` and `ButtonHeld` hooks
//! (docs/port/rules.md) and what a rule uses at them, by the bundled rule
//! Quick slots.

use piney_data::save::bag;
use piney_fieldui::MenuCtrl;
use piney_input::Buttons;
use piney_rules::hook::Row;

use super::no_cheese as nc;
use super::ride::{area, new_game_in_field, raw};
use super::*;

const SKILLS: i16 = 4;
const ITEMS: i16 = 5;
const TARGET: i16 = 65;
/// The Health Drink.
const DRINK: (i32, i32) = (10, 0);

pub(super) fn menus(s: &Session) -> &MenuCtrl {
    match &s.stage {
        Stage::Area(a) => &a.ui().ctrl,
        _ => panic!("not in The World: {}", Mode::title(s)),
    }
}

pub(super) fn area_mut(s: &mut Session) -> &mut crate::mode::area::AreaMode {
    match &mut s.stage {
        Stage::Area(a) => a,
        _ => panic!("not in The World"),
    }
}

/// The buttons down for `n` frames; the first frame's requests heard.
pub(super) fn down(s: &mut Session, pad: &mut Pad, buttons: Buttons, n: u32) {
    for _ in 0..n {
        pad.read(&raw(buttons, 128));
        s.step(pad);
        s.take_events();
    }
}

/// `press` pushed while `hold` is down, and both let go.
pub(super) fn chord(s: &mut Session, pad: &mut Pad, hold: Buttons, press: Buttons) {
    down(s, pad, hold, 3);
    down(s, pad, hold | press, 2);
    down(s, pad, Buttons::NONE, 1);
}

/// Until `done`, with nothing pressed.
pub(super) fn until(s: &mut Session, pad: &mut Pad, what: &str, done: impl Fn(&Session) -> bool) {
    for _ in 0..200 {
        if done(s) {
            return;
        }
        down(s, pad, Buttons::NONE, 1);
    }
    panic!("{what}: menu {} step {}", menus(s).menu, menus(s).proccess);
}

fn drinks(s: &Session) -> i32 {
    bag::get_item_num(&nc::world(s).state().save, 0, DRINK.0, DRINK.1)
}

pub(super) fn plays(s: &Session) -> bool {
    menus(s).menu == -1 && nc::world(s).may_open_menu()
}

/// The page `menu` opened as from PERSONAL, the cursor on its first row.
pub(super) fn open(s: &mut Session, pad: &mut Pad, menu: i16) -> Row {
    let a = area_mut(s);
    a.ui_mut().open_menu(menu);
    a.world_mut().wait_for_menu();
    until(s, pad, "no page", |s| menus(s).row().is_some());
    area_mut(s).ui_mut().ctrl.lists[menu as usize].prev = 0;
    menus(s).row().unwrap()
}

/// The page left, and PERSONAL.
fn shut(s: &mut Session, pad: &mut Pad, v: Volume) {
    for _ in 0..2 {
        down(s, pad, cancel(v), 1);
        down(s, pad, Buttons::NONE, 20);
    }
    until(s, pad, "the page stays", plays);
}

/// Kite in a field of `disc` with three drinks, the rule on, L1 and cross
/// given the drink over Items' first row.
fn slotted(disc: &str, lines: &[&str]) -> Option<(Session, Pad, Volume)> {
    let (mut s, _) = new_game_in_field(disc)?;
    let v = volume_of(&s.env.iso);
    for l in ["rule quick_slots on"].iter().chain(lines) {
        s.console(l);
    }
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    let order = area(&s).ui().texts().pers.category_order;
    let save = &mut nc::world_mut(&mut s).state_mut().save;
    for k in 0..40 {
        bag::del_item(save, 0, DRINK.0, k, 99);
    }
    bag::add_item(save, &order, 0, DRINK.0, DRINK.1, 3);
    let row = open(&mut s, &mut pad, ITEMS);
    assert!(matches!(row, Row::Item { item, usable: true } if (item.cat, item.id) == DRINK), "{disc}: {row:?}");
    chord(&mut s, &mut pad, Buttons::L1, Buttons::CROSS);
    assert_eq!((menus(&s).menu, menus(&s).proccess, drinks(&s)), (ITEMS, 1, 3), "{disc}: the page went on");
    shut(&mut s, &mut pad, v);
    Some((s, pad, v))
}

/// The slot filled over Items asks for the target in play, and a drink goes
/// to whom is chosen; with a cancel none does.
#[test]
fn a_slot_asks_for_its_target() {
    for disc in ["infection", "infection-jp", "quarantine-jp"] {
        let Some((mut s, mut pad, v)) = slotted(disc, &[]) else { continue };
        // The player's own cursor there stays where they left it.
        let cursor = |s: &Session| {
            let l = &menus(s).lists[ITEMS as usize];
            (l.page, l.select, l.dy)
        };
        area_mut(&mut s).ui_mut().ctrl.lists[ITEMS as usize].page = 3;
        for (button, left) in [(cancel(v), 3), (confirm(v), 2)] {
            chord(&mut s, &mut pad, Buttons::L1, Buttons::CROSS);
            until(&mut s, &mut pad, "no question", |s| menus(s).menu == TARGET && menus(s).proccess == 1);
            down(&mut s, &mut pad, Buttons::NONE, 12);
            down(&mut s, &mut pad, button, 1);
            until(&mut s, &mut pad, "the menu stays", plays);
            assert_eq!(drinks(&s), left, "{disc}");
            assert_eq!(cursor(&s), (3, 0, 0), "{disc}: Items as it was");
        }
    }
}

/// Unasked it goes to Kite, who is alone, and when the last is gone a line
/// at the side says so.
#[test]
fn a_slot_unasked_goes_at_once() {
    for disc in ["infection", "outbreak"] {
        let Some((mut s, mut pad, _)) = slotted(disc, &["rule quick_slots ask off"]) else { continue };
        for left in [2, 1, 0] {
            chord(&mut s, &mut pad, Buttons::L1, Buttons::CROSS);
            assert_ne!(menus(&s).menu, TARGET, "{disc}");
            until(&mut s, &mut pad, "the menu stays", plays);
            assert_eq!((drinks(&s), menus(&s).notes.len()), (left, 0), "{disc}");
        }
        chord(&mut s, &mut pad, Buttons::L1, Buttons::CROSS);
        until(&mut s, &mut pad, "the menu stays", plays);
        assert_eq!((drinks(&s), menus(&s).notes.len()), (0, 1), "{disc}");
    }
}

/// The first skill of the Recovery page's, learned by Kite, and Skills left
/// open on that page.
fn at_a_cure(s: &mut Session, pad: &mut Pad) -> i32 {
    const RECOVERY: i16 = 2;
    let last = piney_data::save::by_id::skill_list(0) + 2 * (piney_fieldui::items::SKILL_SLOTS - 1);
    let n = (6..400).find(|&n| {
        nc::world_mut(s).state_mut().save.set_i16(last, n);
        let a = area(s);
        piney_fieldui::items::skill_list(&a.ui().texts().items, a.world().state(), 0, RECOVERY.into())[0] == n
    });
    area_mut(s).ui_mut().ctrl.lists[SKILLS as usize].page = RECOVERY;
    let n = n.expect("no such skill");
    assert_eq!(open(s, pad, SKILLS), Row::Skill(n.into()));
    n.into()
}

/// A skill's slot refuses as Skills does, at the side, with no SP. With them
/// it asks for a target and is cast.
#[test]
fn a_skill_is_cast_or_refused_at_the_side() {
    for disc in ["infection", "mutation-jp"] {
        let Some((mut s, mut pad, v)) = slotted(disc, &[]) else { continue };
        let cost = {
            let n = at_a_cure(&mut s, &mut pad);
            area(&s).ui().texts().items.skill(n).unwrap().cost
        };
        chord(&mut s, &mut pad, Buttons::R1, Buttons::SQUARE);
        shut(&mut s, &mut pad, v);
        nc::world_mut(&mut s).set_player_sp(0);
        chord(&mut s, &mut pad, Buttons::R1, Buttons::SQUARE);
        until(&mut s, &mut pad, "the menu stays", plays);
        let help = area(&s).ui().texts().skill_help[1][0].clone();
        assert_eq!(menus(&s).notes.iter().map(|l| l.text.clone()).collect::<Vec<_>>(), [help], "{disc}");
        let sp = |s: &Session| {
            let c = nc::world(s).combat();
            let kite = &c.scene.chars[c.kite.unwrap()];
            (i32::from(kite.sp), i32::from(kite.max_sp))
        };
        let full = sp(&s).1;
        nc::world_mut(&mut s).set_player_sp(full as i16);
        chord(&mut s, &mut pad, Buttons::R1, Buttons::SQUARE);
        until(&mut s, &mut pad, "no question", |s| menus(s).menu == TARGET && menus(s).proccess == 1);
        down(&mut s, &mut pad, Buttons::NONE, 12);
        down(&mut s, &mut pad, confirm(v), 1);
        until(&mut s, &mut pad, "the menu stays", plays);
        let left = sp(&s).0;
        assert!((full - cost..full - cost + 3).contains(&left), "{disc}: {left} SP left of {full}, {cost} spent");
    }
}

/// In a fight an unasked spell is cast at the foe the action button is on.
#[test]
fn an_unasked_spell_goes_to_the_foe_aimed_at() {
    const MAGIC: i32 = 1;
    let lines = ["rule quick_slots on", "rule quick_slots ask off"];
    let Some((mut s, mut pad)) = super::keep_attacking::at_a_goblin(&lines) else { return };
    let last = piney_data::save::by_id::skill_list(0) + 2 * (piney_fieldui::items::SKILL_SLOTS - 1);
    let spell = (6..400).find(|&n| {
        nc::world_mut(&mut s).state_mut().save.set_i16(last, n);
        let a = area(&s);
        let list = piney_fieldui::items::skill_list(&a.ui().texts().items, a.world().state(), 0, MAGIC);
        list.contains(&n)
    });
    let spell = spell.expect("no spell");
    let w = nc::world_mut(&mut s);
    let slots = serde_json::json!({ "L1": [null, null, { "Skill": spell }, null] });
    w.state_mut().rules.state_mut("quick_slots").set_saved(&slots);
    w.combat_mut().scene.chars.iter_mut().for_each(|c| c.max_sp = 99);
    w.set_player_sp(99);
    let aimed = nc::world(&s).command_target().unwrap();
    chord(&mut s, &mut pad, Buttons::L1, Buttons::CROSS);
    let hp = |s: &Session| nc::world(s).combat().scene.chars[aimed].hp;
    let before = hp(&s);
    for _ in 0..300 {
        assert_ne!(menus(&s).menu, TARGET);
        down(&mut s, &mut pad, Buttons::NONE, 1);
        if hp(&s) < before {
            return;
        }
    }
    panic!("the foe is not hurt, notes {:?}", menus(&s).notes);
}

/// A free slot's buttons are the game's: triangle opens PERSONAL with L1
/// down. L2 changes the camera's type as it is let go, and not for a chord.
#[test]
fn the_games_buttons_go_on() {
    let Some((mut s, mut pad, v)) = slotted("infection", &[]) else { return };
    let kind = |s: &Session| nc::world(s).camera().list.active().kind;
    let was = kind(&s);
    down(&mut s, &mut pad, Buttons::L2, 3);
    assert_eq!(kind(&s), was);
    down(&mut s, &mut pad, Buttons::NONE, 40);
    assert_ne!(kind(&s), was, "a tap is the game's");
    for _ in 0..4 {
        if kind(&s) == was {
            break;
        }
        down(&mut s, &mut pad, Buttons::L2, 3);
        down(&mut s, &mut pad, Buttons::NONE, 40);
    }
    assert_eq!(kind(&s), was);
    down(&mut s, &mut pad, Buttons::L2, 30);
    down(&mut s, &mut pad, Buttons::NONE, 40);
    assert_eq!(kind(&s), was, "held for long it is none");
    down(&mut s, &mut pad, Buttons::L1, 3);
    down(&mut s, &mut pad, Buttons::L1 | Buttons::TRIANGLE, 2);
    until(&mut s, &mut pad, "no PERSONAL", |s| menus(s).menu >= 0);
    down(&mut s, &mut pad, Buttons::NONE, 20);
    down(&mut s, &mut pad, cancel(v), 1);
    until(&mut s, &mut pad, "PERSONAL stays", plays);
}

/// Pictures of the slots over Items and in play, for the eye:
/// `$PINEY_SHOTS/slots-DISC-page.png` and `-play.png`.
#[test]
#[ignore]
fn the_slots_shown_shots() {
    let dir = std::env::var("PINEY_SHOTS").expect("PINEY_SHOTS");
    for disc in ["infection", "infection-jp"] {
        let Some((mut s, mut pad, v)) = slotted(disc, &[]) else { continue };
        at_a_cure(&mut s, &mut pad);
        chord(&mut s, &mut pad, Buttons::L1, Buttons::SQUARE);
        shut(&mut s, &mut pad, v);
        let mut gs = crate::render::headless(s.env.archive.clone()).unwrap();
        for at in ["play", "page"] {
            if at == "page" {
                open(&mut s, &mut pad, ITEMS);
            }
            for f in 0..24 {
                pad.read(&raw(Buttons::L1, 128));
                let frame = s.step(&pad);
                s.take_events();
                gs.set_overlay(Mode::archive(&s));
                if f > 20 {
                    gs.render(&frame);
                }
            }
            let (w, h) = gs.target_size();
            let png = piney_data::png::encode(w, h, &gs.read_back());
            std::fs::write(format!("{dir}/slots-{disc}-{at}.png"), png).unwrap();
            down(&mut s, &mut pad, Buttons::NONE, 5);
        }
    }
}
