//! Not the game's: a rule's goods on the game's Buy and Trade pages
//! (docs/port/counters.md), by the buttons, and people with the looks of the
//! party's (docs/port/people.md). `PINEY_SHOTS=DIR` keeps a picture of each.

use std::sync::Once;

use piney_data::save::bag;
use piney_fieldui::menus::own::MENUS;
use piney_fieldui::menus::shop::{BUY, GOLD};
use piney_fieldui::menus::trade::TRADE;
use piney_input::Buttons;
use piney_rules::hook::{Carried, HookKind, MenuAnswered, Ware};
use piney_rules::menu::{Menu, Page, Speech, Swap};
use piney_rules::put::{Likeness, Person, Put, Spot, What};
use piney_rules::{Action, Cx, Hook, Json, Manifest, Rule, State};
use serde_json::{Value, json};

use super::no_cheese as nc;
use super::own_menus::{push, shot, up};
use super::quick_slots::{down, menus, plays, until};
use super::ride::new_game_in_field;
use super::*;

pub(super) const CLERK: &str = "clerk";
/// `TradeSubMenu`: what Kite gives.
pub(super) const GIVES: i16 = 49;

pub(super) const RESURRECT: (i32, i32) = (10, 5);
const DRINK: (i32, i32) = (10, 0);
pub(super) const DOLL: (i32, i32) = (14, 0);
/// Of no disc.
const NOTHING: (i32, i32) = (10, 900);

/// Opens a shop once play begins, and its trades when that is left and each
/// time one is made; writes down each answer.
struct Clerk;

static MANIFEST: Manifest = Manifest {
    id: CLERK,
    name: "Clerk",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn, HookKind::MenuAnswered],
    settings: &[],
};

fn some((cat, id): (i32, i32), count: i32) -> Carried {
    Carried { cat, id, count }
}

fn shop() -> Menu {
    let ware = |(cat, id), price| Ware { cat, id, price };
    let speech = Speech { speaker: "Rena".into(), says: vec!["Have a look, #0.".into()] };
    let page = Page::Shop(vec![ware(NOTHING, 5), ware(RESURRECT, -1), ware(DOLL, 40)]);
    Menu { name: "till".into(), speech, page, ..Menu::default() }
}

fn trades() -> Menu {
    let swap = |gives, wants: &[Carried], value| Swap { gives, wants: wants.to_vec(), value: Json::from(&value) };
    let page = Page::Trade(vec![
        swap(some(NOTHING, 1), &[], json!("no")),
        swap(some(RESURRECT, 3), &[some(DOLL, 2)], json!("doll")),
        swap(some(DRINK, 5), &[], json!("gift")),
    ]);
    Menu { name: "swap".into(), speech: Speech { speaker: "Rena".into(), says: Vec::new() }, page, ..Menu::default() }
}

type Said = Vec<(String, Value)>;

impl Rule for Clerk {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        match hook {
            Hook::ScreenDrawn(s) if state.saved::<Said>().is_empty() && !s.menu && !s.event => {
                state.set_saved(&vec![("asked", ())]);
                vec![Action::Menu(shop())]
            }
            Hook::MenuAnswered(MenuAnswered { menu, value, .. }) => {
                let mut said: Said = state.saved();
                said.push((menu.clone(), value.clone()));
                state.set_saved(&said);
                let again = if menu == "till" { value.is_null() } else { !value.is_null() };
                if again { vec![Action::Menu(trades())] } else { Vec::new() }
            }
            _ => Vec::new(),
        }
    }
}

/// The answers so far.
fn said(s: &Session) -> Said {
    nc::world(s).state().rules.state(CLERK).map(State::saved::<Said>).unwrap_or_default().split_off(1)
}

pub(super) fn has(s: &Session, (cat, id): (i32, i32)) -> i32 {
    bag::get_item_num(&nc::world(s).state().save, 0, cat, id)
}

/// The game's page `menu`, ready for the buttons.
pub(super) fn page(s: &mut Session, pad: &mut Pad, disc: &str, menu: i16, step: i16) {
    until(s, pad, disc, |s| up(s, menu) && menus(s).proccess == step);
    down(s, pad, Buttons::NONE, 12);
}

/// The window that is up read and shut, until the game's page `menu` is there.
pub(super) fn dismiss(s: &mut Session, pad: &mut Pad, disc: &str, menu: i16) {
    let v = volume_of(&s.env.iso);
    for _ in 0..6 {
        down(s, pad, Buttons::NONE, 30);
        if menus(s).menu == menu {
            return;
        }
        push(s, pad, confirm(v));
    }
    panic!("{disc}: menu {} instead of {menu}", menus(s).menu);
}

/// On the Trade page of `offers` offers, the one at `row` taken for `count` of
/// `item`, up to the window that says so.
fn swapped(s: &mut Session, pad: &mut Pad, disc: &str, of: [i16; 2], given: ((i32, i32), usize)) {
    offered(s, pad, disc, of, given);
    until(s, pad, disc, |s| (menus(s).menu, menus(s).proccess) == (GIVES, 7));
}

/// The same up to the yes to it.
pub(super) fn offered(
    s: &mut Session,
    pad: &mut Pad,
    disc: &str,
    [offers, row]: [i16; 2],
    (item, count): ((i32, i32), usize),
) {
    let v = volume_of(&s.env.iso);
    page(s, pad, disc, TRADE, 3);
    assert_eq!(menus(s).lists[TRADE as usize].my, offers, "{disc}");
    for _ in 0..row {
        push(s, pad, Buttons::DOWN);
    }
    shot(s, &format!("{disc}-trade-{offers}"));
    push(s, pad, confirm(v));
    page(s, pad, disc, GIVES, 1);
    push(s, pad, confirm(v));
    page(s, pad, disc, GIVES, 3);
    let held = (0..40).map(|k| piney_fieldui::items::save_item(nc::world(s).state(), 0, k));
    let mut listed = held.filter(|i| i.cat >= 0 && i.cat != 15);
    let at = listed.position(|i| (i32::from(i.cat), i32::from(i.id)) == item).expect("what is asked for");
    for _ in 0..at {
        push(s, pad, Buttons::DOWN);
    }
    for _ in 0..count {
        push(s, pad, confirm(v));
    }
    shot(s, &format!("{disc}-gives-{offers}"));
    push(s, pad, confirm(v));
    page(s, pad, disc, GIVES, 5);
    push(s, pad, confirm(v));
}

pub(super) fn clerk() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Clerk).expect("the toy rule"));
}

#[test]
fn a_rules_goods_are_on_the_games_pages() {
    clerk();
    for disc in ["infection", "infection-jp", "quarantine", "outbreak-jp"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        let v = volume_of(&s.env.iso);
        let mut pad = Pad::default();
        until(&mut s, &mut pad, "not in play", plays);
        let order = bag::category_order(v);
        let save = &mut nc::world_mut(&mut s).state_mut().save;
        save.set_i32(GOLD, 1000);
        for (cat, id) in [RESURRECT, DRINK, DOLL] {
            bag::del_item(save, 0, cat, id, 99);
        }
        // Something of a merchant's, to be left alone by the trades.
        bag::add_item(save, &order, 0, DOLL.0, DOLL.1, 1);
        s.console("rule clerk on");

        // She speaks, then Buy: two of three, since the disc has not got one.
        until(&mut s, &mut pad, disc, |s| menus(s).msg.window_status != 0);
        dismiss(&mut s, &mut pad, disc, BUY);
        page(&mut s, &mut pad, disc, BUY, 1);
        assert_eq!((menus(&s).lists[BUY as usize].my, menus(&s).still), (2, 1), "{disc}");
        push(&mut s, &mut pad, Buttons::DOWN);
        shot(&mut s, &format!("{disc}-buy"));
        for _ in 0..3 {
            push(&mut s, &mut pad, confirm(v));
            down(&mut s, &mut pad, Buttons::NONE, 30);
        }
        let gold = |s: &Session| nc::world(s).state().save.i32(GOLD);
        let sold = json!({ "cat": DOLL.0, "id": DOLL.1, "count": 1, "price": 40 });
        assert_eq!((has(&s, DOLL), gold(&s), said(&s)), (2, 960, vec![("till".into(), sold)]), "{disc}");
        page(&mut s, &mut pad, disc, BUY, 1);
        push(&mut s, &mut pad, cancel(v));

        // Trade: what an offer asks for is said under it.
        page(&mut s, &mut pad, disc, TRADE, 1);
        assert_eq!(said(&s)[1], ("till".into(), json!(null)), "{disc}: left");
        push(&mut s, &mut pad, confirm(v));
        swapped(&mut s, &mut pad, disc, [2, 0], (DOLL, 2));
        assert_eq!([has(&s, DOLL), has(&s, RESURRECT)], [0, 3], "{disc}");
        assert_eq!(said(&s)[2], ("swap".into(), json!("doll")), "{disc}");
        dismiss(&mut s, &mut pad, disc, TRADE);

        // The rule's next, asked for at the answer; left without a trade.
        page(&mut s, &mut pad, disc, TRADE, 1);
        push(&mut s, &mut pad, confirm(v));
        page(&mut s, &mut pad, disc, TRADE, 3);
        push(&mut s, &mut pad, cancel(v));
        until(&mut s, &mut pad, "it stays", plays);
        assert_eq!(said(&s)[3..], [("swap".into(), json!(null))], "{disc}");
        assert_eq!(menus(&s).still, 0, "{disc}: the world stands");
        assert!(MENUS.iter().all(|&m| !up(&s, m)));
    }
}

/// The example mod `mods/peddler`, played: bought from, and traded with once
/// for each of the two trades there are.
#[test]
fn the_peddler_sells_and_trades() {
    use super::area15::{hold, start};
    const CARD: (i32, i32) = (14, 1);
    const ORB: (i32, i32) = (13, 2);
    const BLOOD: (i32, i32) = (10, 6);
    const BOOK: (i32, i32) = (12, 0);
    crate::test_mods::load();
    let marl = |s: &Session| nc::world(s).state().rules.people.iter().find(|p| p.who == "peddler").map(|p| p.at);
    for v in [Volume::Inf, Volume::MutJp] {
        let Some(iso) = crate::testing::check_disc(v) else { continue };
        let mut d = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(d.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let mut s = start(&iso, &archive, None);
        let mut pad = Pad::default();
        let disc = &format!("{}-peddler", v.dir());
        s.console("rule peddler on");
        hold(&mut s, 128, 128, 900, super::ryu_book_covers::in_town);
        until(&mut s, &mut pad, "no peddler", |s| marl(s).is_some());
        let order = bag::category_order(v);
        let save = &mut nc::world_mut(&mut s).state_mut().save;
        save.set_i32(GOLD, 2000);
        for (item, count) in [(ORB, 0), (CARD, 1), (DOLL, 2), (BLOOD, 1), (BOOK, 0)] {
            bag::del_item(save, 0, item.0, item.1, 99);
            bag::add_item(save, &order, 0, item.0, item.1, count);
        }
        let at = marl(&s).unwrap();
        people::step_up(&mut s, &mut pad, at);
        shot(&mut s, disc);
        // Asked with row `n` of the list.
        let ask = |s: &mut Session, pad: &mut Pad, n: usize| {
            people::meet(s, pad, disc);
            people::read(s, pad, disc);
            until(s, pad, "no list", |s| MENUS.iter().any(|&m| up(s, m)));
            (0..n).for_each(|_| push(s, pad, Buttons::DOWN));
            push(s, pad, confirm(v));
        };

        ask(&mut s, &mut pad, 0);
        page(&mut s, &mut pad, disc, BUY, 1);
        assert_eq!((menus(&s).lists[BUY as usize].my, menus(&s).still), (3, 1), "{disc}");
        for _ in 0..3 {
            push(&mut s, &mut pad, confirm(v));
            down(&mut s, &mut pad, Buttons::NONE, 30);
        }
        assert_eq!((has(&s, (10, 2)), nc::world(&s).state().save.i32(GOLD)), (1, 800), "{disc}");
        page(&mut s, &mut pad, disc, BUY, 1);
        push(&mut s, &mut pad, cancel(v));
        until(&mut s, &mut pad, "the shop stays", |s| plays(s) && menus(s).still == 0);

        ask(&mut s, &mut pad, 1);
        page(&mut s, &mut pad, disc, TRADE, 1);
        push(&mut s, &mut pad, confirm(v));
        swapped(&mut s, &mut pad, disc, [2, 1], (CARD, 1));
        let bag = |s: &Session| [CARD, ORB, DOLL, BLOOD, BOOK].map(|item| has(s, item));
        assert_eq!(bag(&s), [0, 5, 2, 1, 0], "{disc}");
        dismiss(&mut s, &mut pad, disc, MENUS[0]);
        people::read(&mut s, &mut pad, disc);
        until(&mut s, &mut pad, "the talk goes on", |s| plays(s) && menus(s).still == 0);

        // One left, and it can be left alone.
        ask(&mut s, &mut pad, 1);
        page(&mut s, &mut pad, disc, TRADE, 1);
        push(&mut s, &mut pad, confirm(v));
        page(&mut s, &mut pad, disc, TRADE, 3);
        assert_eq!(menus(&s).lists[TRADE as usize].my, 1, "{disc}");
        push(&mut s, &mut pad, cancel(v));
        until(&mut s, &mut pad, "the trades stay", |s| plays(s) && menus(s).still == 0);
        assert_eq!((bag(&s), marl(&s)), ([0, 5, 2, 1, 0], Some(at)), "{disc}");
    }
}

/// Puts one with the looks of each of the party's before Kite, and on the next
/// frame one of each row of the story's.
struct Crowd;

/// The story's characters among the people of the towns: Aura and those of the
/// party's an event may need, and .hack//SIGN's.
fn story(v: Volume) -> Vec<i32> {
    let rows = piney_data::tables::battle::of(v).npcs.len() as i32;
    (128..=137).chain(159..=174).filter(|&row| row < rows).collect()
}

static CROWD: Manifest = Manifest {
    id: "crowd",
    name: "Crowd",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn],
    settings: &[],
};

impl Rule for Crowd {
    fn manifest(&self) -> &'static Manifest {
        &CROWD
    }

    fn hook(&self, cx: &Cx<'_>, _: &Hook, state: &mut State) -> Vec<Action> {
        let looks: Vec<Likeness> = match state.saved::<i32>() {
            0 => (0..cx.volume.characters() as i32).map(Likeness::Member).collect(),
            1 => story(cx.volume).into_iter().map(Likeness::Row).collect(),
            _ => return Vec::new(),
        };
        let wave = state.saved::<i32>();
        state.set_saved(&(wave + 1));
        let one = |(n, look): (usize, Likeness)| {
            let (row, k) = (n as i32 / 7, n as i32 % 7);
            let at = Spot::Ahead { by: 350 + 220 * row, aside: 1400 * wave + 150 * (k - 3) };
            let who = Person { who: format!("{look:?}"), look, ..Person::default() };
            Action::Put(Put { what: What::Person(who), at })
        };
        looks.into_iter().enumerate().map(one).collect()
    }
}

#[test]
fn a_person_may_look_like_any_of_the_party() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Crowd).expect("the toy rule"));
    for v in Volume::PLAYED {
        let disc = v.dir();
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        let mut pad = Pad::default();
        until(&mut s, &mut pad, "not in play", plays);
        s.console("rule crowd on");
        down(&mut s, &mut pad, Buttons::NONE, 40);
        shot(&mut s, &format!("{disc}-crowd"));
        let people: Vec<_> = (0x4000..).map_while(|id| nc::world(&s).person(id)).collect();
        assert_eq!(people.len(), v.characters() + story(v).len(), "{disc}");
        for p in people {
            // Aura alone has no steps.
            let steps = !p.pc.core.row.stem().starts_with("aur");
            let clips = &p.pc.anm_tbl;
            assert!(clips[0].contains("nut") && clips[1].ends_with("wal0") == steps, "{disc} {}: {clips:?}", p.who);
            assert!(clips.iter().all(|c| p.pc.core.ch.body.anim(c).is_some()), "{disc} {}: {clips:?}", p.who);
        }
    }
}
