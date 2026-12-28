//! Not the game's: how much of an item anyone can carry as a rule has it
//! (docs/port/carrying.md), at a shop and at a trade, by the buttons, and as
//! the party's kit is bought back. The game's other pages are in
//! `piney-fieldui`'s tests. `PINEY_SHOTS=DIR` keeps a picture of the refusals.

use std::sync::Once;

use piney_data::save::bag;
use piney_fieldui::menus::shop::{BUY, GOLD};
use piney_fieldui::menus::trade::TRADE;
use piney_input::Buttons;
use piney_rules::carry::{Goods, Limit};
use piney_rules::hook::HookKind;
use piney_rules::{Action, Cx, Hook, Kind, Manifest, Rule, Setting, State, Value};
use piney_world::area::Restock;

use super::no_cheese as nc;
use super::own_counters::{CLERK, DOLL, GIVES, RESURRECT, clerk, dismiss, has, offered, page};
use super::own_menus::{push, shot};
use super::quick_slots::{down, menus, plays, until};
use super::ride::new_game_in_field;
use super::*;

/// Nobody has more than three dolls, more Resurrects than the setting says, or
/// more than two of an item to be drunk.
struct Porter;

static MANIFEST: Manifest = Manifest {
    id: "bag_porter",
    name: "Porter",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::SettingsChanged],
    settings: &[Setting {
        name: "resurrects",
        label: "Resurrects",
        help: "",
        kind: Kind::Number { default: 2, from: 0, to: 99, step: 1 },
    }],
};

impl Rule for Porter {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _: &mut State) -> Vec<Action> {
        let (Hook::SettingsChanged(_), Some(Value::Int(resurrects))) = (hook, cx.setting("resurrects")) else {
            return Vec::new();
        };
        let limit = |member, of, most| Action::CarryLimit(Limit { member, of, most: Some(most) });
        vec![
            limit(None, Goods::Each(vec![DOLL.0]), 3),
            limit(Some(0), Goods::Item { cat: RESURRECT.0, id: RESURRECT.1 }, resurrects as i32),
            limit(Some(MIA), Goods::Each(vec![10]), 2),
        ]
    }
}

fn porter() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Porter).expect("the toy rule"));
}

const MIA: i32 = 1;

/// Whether a window says this number in the game's own refusal.
fn says(s: &Session, n: i32) -> bool {
    let wide: String = n.to_string().chars().map(|c| char::from_u32(c as u32 - 0x30 + 0xff10).unwrap()).collect();
    let v = volume_of(&s.env.iso);
    let number = piney_data::tables::sjis::encode(&v.region().pick(n.to_string(), wide));
    (0..4).any(|k| menus(s).msg.line(k).is_some_and(|l| l.windows(number.len()).any(|w| w == number)))
}

#[test]
fn a_shop_and_a_trade_stop_at_the_limit() {
    clerk();
    porter();
    for disc in ["infection", "infection-jp", "quarantine", "outbreak-jp"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        let v = volume_of(&s.env.iso);
        let mut pad = Pad::default();
        until(&mut s, &mut pad, "not in play", plays);
        let order = bag::category_order(v);
        let save = &mut nc::world_mut(&mut s).state_mut().save;
        save.set_i32(GOLD, 1000);
        for (cat, id) in [RESURRECT, DOLL] {
            bag::del_item(save, 0, cat, id, 99);
        }
        bag::add_item(save, &order, 0, DOLL.0, DOLL.1, 1);
        s.console("rule bag_porter on");
        s.console(&format!("rule {CLERK} on"));

        // Ten more asked for: two go in, and then none.
        until(&mut s, &mut pad, disc, |s| menus(s).msg.window_status != 0);
        dismiss(&mut s, &mut pad, disc, BUY);
        page(&mut s, &mut pad, disc, BUY, 1);
        push(&mut s, &mut pad, Buttons::DOWN);
        push(&mut s, &mut pad, confirm(v));
        down(&mut s, &mut pad, Buttons::NONE, 30);
        push(&mut s, &mut pad, Buttons::LEFT);
        for _ in 0..2 {
            push(&mut s, &mut pad, confirm(v));
            down(&mut s, &mut pad, Buttons::NONE, 30);
        }
        assert_eq!((has(&s, DOLL), nc::world(&s).state().save.i32(GOLD)), (3, 920), "{disc}");
        page(&mut s, &mut pad, disc, BUY, 1);
        for _ in 0..2 {
            push(&mut s, &mut pad, confirm(v));
            down(&mut s, &mut pad, Buttons::NONE, 30);
        }
        assert!(says(&s, 3), "{disc}: no word of the limit");
        shot(&mut s, &format!("{disc}-enough"));
        push(&mut s, &mut pad, confirm(v));
        page(&mut s, &mut pad, disc, BUY, 1);
        push(&mut s, &mut pad, cancel(v));

        // Three for two dolls: as many as are allowed since a moment ago.
        s.console("rule bag_porter resurrects 3");
        page(&mut s, &mut pad, disc, TRADE, 1);
        push(&mut s, &mut pad, confirm(v));
        offered(&mut s, &mut pad, disc, [2, 0], (DOLL, 2));
        until(&mut s, &mut pad, disc, |s| (menus(s).menu, menus(s).proccess) == (GIVES, 7));
        assert_eq!([has(&s, DOLL), has(&s, RESURRECT)], [1, 3], "{disc}");
        dismiss(&mut s, &mut pad, disc, TRADE);

        // Three more are not, and that is the end of it, as of any trade that
        // is refused.
        bag::add_item(&mut nc::world_mut(&mut s).state_mut().save, &order, 0, DOLL.0, DOLL.1, 2);
        page(&mut s, &mut pad, disc, TRADE, 1);
        push(&mut s, &mut pad, confirm(v));
        offered(&mut s, &mut pad, disc, [2, 0], (DOLL, 2));
        until(&mut s, &mut pad, disc, |s| menus(s).menu == GIVES && says(s, 3));
        down(&mut s, &mut pad, Buttons::NONE, 30);
        shot(&mut s, &format!("{disc}-no-trade"));
        push(&mut s, &mut pad, confirm(v));
        until(&mut s, &mut pad, "it stays", plays);
        assert_eq!([has(&s, DOLL), has(&s, RESURRECT)], [3, 3], "{disc}");
    }
}

/// Mia buys her kit back in a town: every item of it, and of each to be drunk
/// no more than she may carry.
#[test]
fn a_kit_is_bought_as_far_as_the_limit() {
    porter();
    let Some((mut s, server)) = new_game_in_field("infection") else { return };
    let v = volume_of(&s.env.iso);
    let kit = piney_data::tables::battle::of(v).spc_default_items[MIA as usize];
    let mut bought = |line: &str| {
        s.console(line);
        down(&mut s, &mut Pad::default(), Buttons::NONE, 2);
        let mut state = nc::world(&s).state().clone();
        let known = 1 << MIA;
        state.save.set_i32(piney_data::save::offset::PARTY_MEMBER_FLAG, known);
        state.save.set_i32(piney_data::save::offset::PARTY_MEMBER_CALL, known);
        for d in kit.iter().filter(|d| d.category >= 0) {
            bag::del_item(&mut state.save, MIA, d.category.into(), d.id.into(), 99);
        }
        Restock::KitAndTrades.apply(&mut state, v, server);
        let of = |(cat, id): (i32, i32)| bag::get_item_num(&state.save, MIA, cat, id);
        kit.iter()
            .filter(|d| d.category >= 0)
            .map(|d| (d.num.into(), d.category, of((d.category.into(), d.id.into()))))
            .collect::<Vec<(i32, i8, i32)>>()
    };
    let all = bought("rule bag_porter off");
    assert!(all.iter().all(|&(kit, _, had)| had == kit) && all.iter().any(|&(kit, cat, _)| cat == 10 && kit > 2));
    for (kit, cat, had) in bought("rule bag_porter on") {
        assert_eq!(had, if cat == 10 { kit.min(2) } else { kit }, "category {cat}");
    }
}
