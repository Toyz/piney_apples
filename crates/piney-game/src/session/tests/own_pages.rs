//! Not the game's: the pages behind its counters where a mod opens them
//! (docs/port/counters.md#the-games-own-counters), by the buttons.
//! `PINEY_SHOTS=DIR` keeps a picture of each.

use std::sync::Once;

use piney_data::save::{bag, offset};
use piney_fieldui::ctrl::MENU_PERSONAL_FIELD;
use piney_fieldui::menus::record::SAVE;
use piney_fieldui::menus::shop::{DEPOSIT, GOLD, SELL, WITHDRAW};
use piney_input::Buttons;
use piney_rules::hook::{HookKind, MenuAnswered};
use piney_rules::menu::{Counter, List, Menu, Page, Speech};
use piney_rules::{Action, Cx, Hook, Manifest, Rule, State};
use serde_json::{Value, json};

use super::no_cheese as nc;
use super::own_counters::{dismiss, has, page};
use super::own_menus::{push, shot, up};
use super::quick_slots::{area_mut, down, menus, plays, until};
use super::ride::new_game_in_field;
use super::*;

const DRINK: (i32, i32) = (10, 0);

/// Kite in a field with five drinks, and what of the game's storage is his.
fn with_drinks(disc: &str) -> Option<(Session, Pad)> {
    let (mut s, _) = new_game_in_field(disc)?;
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    let order = bag::category_order(volume_of(&s.env.iso));
    let save = &mut nc::world_mut(&mut s).state_mut().save;
    (0..40).for_each(|id| bag::del_item(save, 0, DRINK.0, id, 99));
    bag::add_item(save, &order, 0, DRINK.0, DRINK.1, 5);
    save.set_i32(GOLD, 700);
    Some((s, pad))
}

/// What is first in Elf's Haven, and how many.
fn kept(s: &Session) -> ((i32, i32), u8) {
    let (save, at) = (&nc::world(s).state().save, offset::PL_ITEM_LIST);
    ((save.u8(at + 2).into(), save.i16(at).into()), save.u8(at + 3))
}

/// OK on the first of the page that is up, the number it asks for one up from
/// what it says, and yes to the question.
fn some(s: &mut Session, pad: &mut Pad, more: bool) {
    let v = volume_of(&s.env.iso);
    push(s, pad, confirm(v));
    down(s, pad, Buttons::NONE, 30);
    if more {
        push(s, pad, Buttons::UP);
    }
    for _ in 0..2 {
        push(s, pad, confirm(v));
        down(s, pad, Buttons::NONE, 30);
    }
}

/// The example mod `mods/pocket-haven`: things kept, taken out and a game
/// saved in the middle of a field.
#[test]
fn a_mod_opens_the_games_counters() {
    crate::test_mods::load();
    for disc in ["infection", "infection-jp", "quarantine"] {
        let Some((mut s, mut pad)) = with_drinks(disc) else { continue };
        let v = volume_of(&s.env.iso);
        let (iso, dir) = (s.env.iso.clone(), nc::card_dir(&format!("counters-{disc}")));
        nc::saved(&iso, &dir, nc::world(&s).state());
        area_mut(&mut s).set_card(Some(&dir), (0, 3));
        s.console("rule pocket_haven on");
        let names = v
            .region()
            .pick(["Store Items", "Withdraw Items", "Save"], ["アイテムあずける", "アイテムひきだす", "記録する"]);
        down(&mut s, &mut pad, Buttons::NONE, 1);
        let at = nc::world(&s).rules_place();
        let state = nc::world_mut(&mut s).state_mut();
        let rows = state.rules.rows(v, List::Personal, at, &mut state.save);
        assert_eq!(rows.iter().map(|r| r.row.text.as_str()).collect::<Vec<_>>(), names, "{disc}");
        push(&mut s, &mut pad, Buttons::TRIANGLE);
        until(&mut s, &mut pad, "no PERSONAL", |s| up(s, MENU_PERSONAL_FIELD));
        // The mod's are the last three.
        (0..3).for_each(|_| push(&mut s, &mut pad, Buttons::UP));
        shot(&mut s, &format!("{disc}-personal-haven"));
        let back = |s: &mut Session, pad: &mut Pad| {
            push(s, pad, cancel(v));
            until(s, pad, "the page stays", |s| up(s, MENU_PERSONAL_FIELD));
            down(s, pad, Buttons::NONE, 12);
        };

        push(&mut s, &mut pad, confirm(v));
        page(&mut s, &mut pad, disc, DEPOSIT, 1);
        shot(&mut s, &format!("{disc}-deposit"));
        some(&mut s, &mut pad, true);
        assert_eq!((has(&s, DRINK), kept(&s)), (3, (DRINK, 2)), "{disc}");
        page(&mut s, &mut pad, disc, DEPOSIT, 1);
        back(&mut s, &mut pad);

        push(&mut s, &mut pad, Buttons::DOWN);
        push(&mut s, &mut pad, confirm(v));
        page(&mut s, &mut pad, disc, WITHDRAW, 1);
        some(&mut s, &mut pad, false);
        assert_eq!((has(&s, DRINK), kept(&s)), (4, (DRINK, 1)), "{disc}");
        page(&mut s, &mut pad, disc, WITHDRAW, 1);
        back(&mut s, &mut pad);

        push(&mut s, &mut pad, Buttons::DOWN);
        push(&mut s, &mut pad, confirm(v));
        page(&mut s, &mut pad, disc, SAVE, 2);
        push(&mut s, &mut pad, confirm(v));
        page(&mut s, &mut pad, disc, SAVE, 5);
        shot(&mut s, &format!("{disc}-save"));
        push(&mut s, &mut pad, confirm(v));
        saves(&mut s, &mut pad, v);
        let got = nc::loaded(&iso, &dir).save;
        assert_eq!((got.i32(GOLD), bag::get_item_num(&got, 0, DRINK.0, DRINK.1)), (700, 4), "{disc}");
        push(&mut s, &mut pad, confirm(v));
        page(&mut s, &mut pad, disc, SAVE, 5);
        push(&mut s, &mut pad, cancel(v));
        page(&mut s, &mut pad, disc, SAVE, 2);
        back(&mut s, &mut pad);
        push(&mut s, &mut pad, cancel(v));
        until(&mut s, &mut pad, "PERSONAL stays", plays);
        assert_eq!(menus(&s).still, 0, "{disc}: the world stands");
    }
}

/// Yes to what the Recorder asks, until it says that the game is saved.
fn saves(s: &mut Session, pad: &mut Pad, v: Volume) {
    const QUESTION: u32 = 0x8000;
    for _ in 0..600 {
        let result = menus(s).talk.record.save_sys.result;
        if result & 0xfff == 28 {
            return down(s, pad, Buttons::NONE, 60);
        }
        let asks = result & QUESTION != 0 && up(s, SAVE);
        match menus(s).lists[SAVE as usize].select {
            1 if asks => push(s, pad, Buttons::UP),
            0 if asks => push(s, pad, confirm(v)),
            _ => down(s, pad, Buttons::NONE, 1),
        }
    }
    panic!("not saved: {:#x}", menus(s).talk.record.save_sys.result);
}

/// Buys what Kite has as soon as play begins, and writes down each answer.
struct Collector;

static COLLECTOR: Manifest = Manifest {
    id: "collector",
    name: "Collector",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn, HookKind::MenuAnswered],
    settings: &[],
};

type Said = Vec<Value>;

impl Rule for Collector {
    fn manifest(&self) -> &'static Manifest {
        &COLLECTOR
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let mut said: Said = state.saved();
        match hook {
            Hook::ScreenDrawn(d) if said.is_empty() && !d.menu && !d.event => {
                said.push(json!("asked"));
                state.set_saved(&said);
                let speech = Speech { speaker: "Marl".into(), says: vec!["Anything to sell?".into()] };
                let page = Page::Counter(Counter::Sell);
                vec![Action::Menu(Menu { name: "buys".into(), speech, page, ..Menu::default() })]
            }
            Hook::MenuAnswered(MenuAnswered { value, .. }) => {
                said.push(value.clone());
                state.set_saved(&said);
                Vec::new()
            }
            _ => Vec::new(),
        }
    }
}

#[test]
fn a_rule_is_told_what_is_sold_to_it() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Collector).expect("the toy rule"));
    for disc in ["infection", "outbreak-jp"] {
        let Some((mut s, mut pad)) = with_drinks(disc) else { continue };
        let v = volume_of(&s.env.iso);
        s.console("rule collector on");
        until(&mut s, &mut pad, disc, |s| menus(s).msg.window_status != 0);
        dismiss(&mut s, &mut pad, disc, SELL);
        page(&mut s, &mut pad, disc, SELL, 1);
        some(&mut s, &mut pad, true);
        let gold = nc::world(&s).state().save.i32(GOLD);
        page(&mut s, &mut pad, disc, SELL, 1);
        push(&mut s, &mut pad, cancel(v));
        until(&mut s, &mut pad, "it stays", plays);
        let said: Said = nc::world(&s).state().rules.state("collector").map(State::saved).unwrap_or_default();
        let sold = json!({ "cat": DRINK.0, "id": DRINK.1, "count": 2, "price": gold - 700 });
        assert_eq!(said, [json!("asked"), sold, json!(null)], "{disc}");
        assert!(gold > 700 && has(&s, DRINK) == 3 && menus(&s).still == 0, "{disc}: {gold}");
    }
}
