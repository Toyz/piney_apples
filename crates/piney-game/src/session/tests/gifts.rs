//! Not the game's: an item used told to the rules, and what a rule may give
//! and take (docs/port/rules.md), in story area 14's field with Mia and Elk.
//! What is in a character's record has to hold though the fight's own copy of
//! it is written over the save at each frame's end.

use std::sync::Once;

use piney_data::save::{Stat, bag, by_id, offset};
use piney_events::{Event, Item, On};
use piney_rules::hook::{Carried, HookKind, ItemUsed, Target};
use piney_rules::{Action, Cx, Hook, Manifest, Rule, State};

use super::revive::{area, field_with_mia_and_elk, step};
use super::*;

const PATRON: &str = "patron";
const MIA: i32 = 1;
const DRINK: Carried = Carried { cat: 10, id: 0, count: 1 };
const BOOK: Carried = Carried { cat: 12, id: 0, count: 2 };

/// Whoever uses a Health Drink has gifts of every sort, and is asked after.
struct Patron;

static MANIFEST: Manifest = Manifest {
    id: PATRON,
    name: "Patron",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ItemUsed],
    settings: &[],
};

impl Rule for Patron {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let Hook::ItemUsed(used) = hook else { return Vec::new() };
        let had = piney_rules::Character::of(cx.volume, cx.save, 0).map(|c| c.gold);
        state.set_saved(&(used.clone(), had));
        vec![
            Action::GiveItem { member: MIA, item: BOOK },
            Action::TakeItem { member: 0, item: Carried { count: 2, ..DRINK } },
            Action::Gold(-40),
            Action::Raise { member: 0, stat: Stat::MaxHp, by: 25 },
            Action::Raise { member: MIA, stat: Stat::PhysicalAttack, by: 7 },
            Action::GiveWord(23),
        ]
    }
}

/// A mod taken away can leave a save with items no table has (it made a list
/// longer): in the bag, worn, and in the hands of someone in the party. The
/// menus show them as nothing, and play goes on.
#[test]
fn items_no_table_has_do_no_harm() {
    const NONE: i16 = 9999;
    let Some(mut s) = field_with_mia_and_elk() else { return };
    for cat in 0..16 {
        s.console(&format!("item {cat} {NONE} 3"));
    }
    s.console("item 10 0 5");
    let save = &mut area(&mut s).world_mut().state_mut().save;
    for who in [0, MIA as usize] {
        let record = by_id::spc_param(who);
        [0xc8, 0xca, 0xcc, 0xce, 0xd0].into_iter().for_each(|at| save.set_i16(record + at, NONE));
    }
    step(&mut s, 5);
    for menu in 0..8 {
        area(&mut s).ui_mut().open_menu(menu);
        step(&mut s, 20);
        area(&mut s).ui_mut().open_menu(-1);
        step(&mut s, 5);
    }
}

#[test]
fn gifts_hold_in_the_field() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Patron).expect("the toy rule"));
    let Some(mut s) = field_with_mia_and_elk() else { return };
    s.console("rule patron on");
    s.console("item 10 0 5");
    s.console("gold 1000");
    step(&mut s, 2);
    let numbers = |s: &mut Session| {
        let save = &area(s).world().state().save;
        let gold = save.i32(by_id::spc_param(0) + offset::SPC_GOLD);
        (gold, save.stat(0, Stat::MaxHp), save.stat(MIA as usize, Stat::PhysicalAttack), save.word(23))
    };
    let held =
        |s: &mut Session, who, item: Carried| bag::get_item_num(&area(s).world().state().save, who, item.cat, item.id);
    let (gold, hp, attack, word) = numbers(&mut s);
    let (drinks, books) = (held(&mut s, 0, DRINK), held(&mut s, MIA, BOOK));
    assert!(gold >= 1000 && drinks >= 5 && !word, "{gold} {drinks} {word}");

    // Kite gives Mia a drink, by the menu's own request.
    let hub = s.listeners.listen(true);
    let w = area(&mut s).world_mut();
    let mia = w.combat().who(MIA).unwrap();
    w.use_item(mia, DRINK.cat << 16 | DRINK.id, None);
    let raised = hub.finish();
    let drink = Item { category: 10, id: 0 };
    let used = Event::UsedItem { member: 0, item: drink, on: Some(On::Member(MIA as u8)) };
    assert_eq!(raised.iter().map(|r| &r.event).collect::<Vec<_>>(), [&used]);
    s.tell_rules(&raised);
    let told = area(&mut s).world().state().rules.state(PATRON).map(State::saved::<Option<(ItemUsed, Option<i32>)>>);
    let Some(Some((used, had))) = told else { panic!("not told") };
    assert_eq!((used.member, used.item, used.on.clone(), had), (0, DRINK, Some(Target::Member(MIA)), Some(gold)));
    assert!(matches!(used.at, Some(piney_rules::hook::Place::Field { .. })), "{used:?}");

    step(&mut s, 60);
    assert_eq!(numbers(&mut s), (gold - 40, hp + 25, attack + 7, true));
    assert_eq!(held(&mut s, MIA, BOOK), books + 2);
    assert!((drinks - 3..drinks).contains(&held(&mut s, 0, DRINK)), "of {drinks}: {}", held(&mut s, 0, DRINK));
    let c = area(&mut s).world().combat();
    assert_eq!(i32::from(c.scene.chars[c.kite.unwrap()].max_hp), hp + 25, "the fight knows of it");
}
