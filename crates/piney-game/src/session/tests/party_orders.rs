//! Not the game's: orders to those with Kite without the CHAT menu
//! (piney-rules' `Action::OrderParty`), from the slots of Quick slots and by a
//! rule, as CHAT itself gives them.

use piney_battle::param::cond;
use piney_input::Buttons;
use piney_rules::hook::{Command, PartyOrder, Row};

use super::no_cheese as nc;
use super::party_call::mac_anu_with;
use super::quick_slots::{area_mut, chord, down, menus, open, plays, until};
use super::ride::{area, field_with_party};
use super::*;

const CHAT: i16 = 3;
const THEIR_SKILLS: i16 = 72;
const WHOM_ON: i16 = 73;
const MIA: i32 = 1;
const ELK: i32 = 10;
/// A page's place in 72's list: the recovery skills'.
const RECOVERY: i16 = 2;

/// `s` in play, the rule on.
fn ready(s: &mut Session, lines: &[&str]) -> Pad {
    for l in ["rule quick_slots on"].iter().chain(lines) {
        s.console(l);
    }
    let mut pad = Pad::default();
    until(s, &mut pad, "not in play", plays);
    pad
}

/// Out of the menus, as many as are up.
fn leave(s: &mut Session, pad: &mut Pad) {
    let v = volume_of(&s.env.iso);
    for _ in 0..5 {
        if plays(s) {
            return;
        }
        down(s, pad, cancel(v), 1);
        down(s, pad, Buttons::NONE, 20);
    }
    until(s, pad, "the menus stay", plays);
}

/// What Kite says, and what each of the two is to do and to use.
type Told = (Vec<u8>, Vec<(i16, u8)>);

/// What an order has come to; Kite's line is over with.
fn told(s: &mut Session) -> Told {
    let w = nc::world(s);
    let c = w.combat();
    let ais = [MIA, ELK].iter().filter_map(|&id| c.crew.ais.get(&c.who(id)?));
    let ais = ais.map(|a| (a.strategy, a.skill_mask)).collect();
    let chat = &mut area_mut(s).ui_mut().ctrl.chat;
    let kite = piney_world::world::CharId::Member(0).handle();
    let line = chat.slots.iter().find(|c| c.cf > 0 && c.who == kite).map(|c| c.text.clone());
    chat.close();
    (line.unwrap_or_default(), ais)
}

/// The two told to do neither, so that the next order shows.
fn forget(s: &mut Session) {
    for id in [MIA, ELK] {
        let w = nc::world_mut(s);
        if let Some(who) = w.combat().who(id) {
            w.chat_cmd(who, 15, None, 0);
        }
    }
}

/// CHAT with its cursor there, a slot filled over that row, and the order
/// given there with the game's own button. The row, and what came of it.
fn from_the_menu(s: &mut Session, pad: &mut Pad, (page, row): (i16, i16), press: Buttons) -> (Row, Told) {
    let l = &mut area_mut(s).ui_mut().ctrl.lists[CHAT as usize];
    (l.page, l.select, l.dy) = (page, row, 0);
    let on = open(s, pad, CHAT);
    chord(s, pad, Buttons::R1, press);
    assert_eq!(menus(s).menu, CHAT, "the slot's buttons are not the page's");
    down(s, pad, Buttons::NONE, 12);
    forget(s);
    down(s, pad, confirm(volume_of(&s.env.iso)), 1);
    until(s, pad, "CHAT stays", plays);
    (on, told(s))
}

/// The orders to all from their slots are CHAT's own, line and all, in a field
/// on every disc.
#[test]
fn a_slot_gives_chats_orders() {
    let places = [
        ((0, 0), Command::Skills, Buttons::CROSS),
        ((0, 1), Command::FirstAid, Buttons::CIRCLE),
        ((1, 3), Command::Recover, Buttons::SQUARE),
    ];
    for v in Volume::PLAYED {
        let disc = piney_data::pack::disc_name(v).trim_end_matches(".disc");
        let Some((mut s, _)) = field_with_party(disc, &[MIA, ELK]) else { continue };
        let mut pad = ready(&mut s, &[]);
        let mut said = Vec::new();
        for (at, order, press) in places {
            let (row, by_menu) = from_the_menu(&mut s, &mut pad, at, press);
            assert_eq!(row, Row::Order(PartyOrder { to: None, order }), "{disc}");
            assert!(!by_menu.0.is_empty() && by_menu.1.len() == 2, "{disc}: {order:?} {by_menu:?}");
            forget(&mut s);
            chord(&mut s, &mut pad, Buttons::R1, press);
            until(&mut s, &mut pad, "the order stays", plays);
            assert_eq!(told(&mut s), by_menu, "{disc}: {order:?}");
            assert_eq!(menus(&s).notes.len(), 0, "{disc}");
            said.push(by_menu.0);
        }
        said.dedup();
        assert_eq!(said.len(), places.len(), "{disc}: a line of its own each");
        let tactics = nc::world(&s).state().save.u8(piney_fieldui::menus::chat::TACTICS);
        assert_eq!(tactics, 10, "{disc}: the party's strategy");
    }
}

/// In a town the orders are the town's two, and any other is refused at the
/// side; a member who is elsewhere gets none.
#[test]
fn a_town_has_its_own_orders() {
    for v in Volume::PLAYED {
        let disc = piney_data::pack::disc_name(v).trim_end_matches(".disc");
        let Some(mut s) = mac_anu_with(disc, &[MIA]) else { continue };
        let mut pad = ready(&mut s, &[]);
        for (row, order, press) in [(0, Command::FollowMe, Buttons::CROSS), (1, Command::Scatter, Buttons::CIRCLE)] {
            let (on, by_menu) = from_the_menu(&mut s, &mut pad, (0, row), press);
            assert_eq!(on, Row::Order(PartyOrder { to: None, order }), "{disc}");
            chord(&mut s, &mut pad, Buttons::R1, press);
            until(&mut s, &mut pad, "the order stays", plays);
            assert_eq!(told(&mut s).0, by_menu.0, "{disc}: {order:?}");
        }
        let slots = serde_json::json!({ "R1": [
            { "Order": { "to": null, "order": "Skills" } },
            { "Order": { "to": ELK, "order": "FollowMe" } },
            null, null,
        ] });
        nc::world_mut(&mut s).state_mut().rules.state_mut("quick_slots").set_saved(&slots);
        for (n, press) in [Buttons::TRIANGLE, Buttons::CIRCLE].into_iter().enumerate() {
            chord(&mut s, &mut pad, Buttons::R1, press);
            until(&mut s, &mut pad, "the refusal stays", plays);
            assert_eq!((told(&mut s).0, menus(&s).notes.len()), (Vec::new(), n + 1), "{disc}");
        }
        let elk = nc::world(&s).char_name(ELK);
        assert!(menus(&s).notes[1].text.starts_with(&elk), "{disc}: {:?}", menus(&s).notes[1]);
    }
}

/// The first recovery skill that goes to the party, as Mia's.
fn give_mia_a_cure(s: &mut Session) -> i16 {
    let last = piney_data::save::by_id::skill_list(MIA as usize) + 2 * (piney_fieldui::items::SKILL_SLOTS - 1);
    let n = (6..400).find(|&n| {
        nc::world_mut(s).state_mut().save.set_i16(last, n);
        let a = area(s);
        let items = &a.ui().texts().items;
        let skill = items.skill(n.into());
        skill.is_some_and(|p| p.target_type & 3 != 0 && p.cost > 0)
            && piney_fieldui::items::skill_list(items, a.world().state(), MIA as usize, RECOVERY.into())[0] == n
    });
    let w = nc::world_mut(s);
    let mia = w.combat().who(MIA).unwrap();
    let c = &mut w.combat_mut().scene.chars[mia];
    (c.sp, c.max_sp) = (99, 99);
    n.expect("no such skill")
}

/// A skill of one member's: the slot is filled over their own page, asks whom
/// it is for or goes to the first there is, and says at the side why not.
#[test]
fn a_members_skill_has_a_slot() {
    for disc in ["infection", "infection-jp", "mutation-jp", "quarantine"] {
        let Some((mut s, _)) = field_with_party(disc, &[MIA, ELK]) else { continue };
        let v = volume_of(&s.env.iso);
        let mut pad = ready(&mut s, &[]);
        let skill = give_mia_a_cure(&mut s);
        let lists = &mut area_mut(&mut s).ui_mut().ctrl.lists;
        (lists[CHAT as usize].page, lists[CHAT as usize].select) = (2, 0);
        lists[THEIR_SKILLS as usize].page = RECOVERY;
        area_mut(&mut s).ui_mut().open_menu(CHAT);
        nc::world_mut(&mut s).wait_for_menu();
        // The members, and then the skills: on Infection's Japanese disc and
        // in a field that is the first row on every other.
        for menu in [71, THEIR_SKILLS] {
            down(&mut s, &mut pad, Buttons::NONE, 30);
            assert_eq!(menus(&s).row(), None, "{disc}: {menu} is ahead");
            down(&mut s, &mut pad, confirm(v), 1);
            until(&mut s, &mut pad, "no such page", |s| menus(s).menu == menu && menus(s).proccess == 1);
        }
        until(&mut s, &mut pad, "no skill", |s| menus(s).row().is_some());
        let order = PartyOrder { to: Some(MIA), order: Command::Skill(skill.into()) };
        assert_eq!(menus(&s).row(), Some(Row::Order(order)), "{disc}");
        chord(&mut s, &mut pad, Buttons::L2, Buttons::CROSS);
        leave(&mut s, &mut pad);

        let (mia, name) = {
            let a = area(&s);
            (a.world().char_name(MIA), a.ui().texts().items.skill(skill.into()).unwrap().name.clone())
        };
        let has = |line: &[u8], part: &[u8]| line.windows(part.len()).any(|w| w == part);
        for ask in [true, false] {
            s.console(if ask { "rule quick_slots ask on" } else { "rule quick_slots ask off" });
            told(&mut s);
            chord(&mut s, &mut pad, Buttons::L2, Buttons::CROSS);
            if ask {
                until(&mut s, &mut pad, "no question", |s| menus(s).menu == WHOM_ON && menus(s).proccess == 1);
                down(&mut s, &mut pad, Buttons::NONE, 12);
                down(&mut s, &mut pad, confirm(v), 1);
            }
            until(&mut s, &mut pad, "the menu stays", plays);
            let line = told(&mut s).0;
            assert!(line.starts_with(&mia) && has(&line, &name), "{disc}: {line:?}");
        }
        s.console("rule quick_slots ask on");
        chord(&mut s, &mut pad, Buttons::L2, Buttons::CROSS);
        until(&mut s, &mut pad, "no question", |s| menus(s).menu == WHOM_ON && menus(s).proccess == 1);
        down(&mut s, &mut pad, Buttons::NONE, 12);
        down(&mut s, &mut pad, cancel(v), 1);
        until(&mut s, &mut pad, "the question stays", plays);
        assert_eq!((told(&mut s).0, menus(&s).notes.len()), (Vec::new(), 0), "{disc}");

        // Not enough SP, and then down.
        let who = nc::world(&s).combat().who(MIA).unwrap();
        for (n, down_too) in [false, true].into_iter().enumerate() {
            let c = &mut nc::world_mut(&mut s).combat_mut().scene.chars[who];
            c.sp = 0;
            if down_too {
                c.cond[cond::DEAD] = 2;
            }
            chord(&mut s, &mut pad, Buttons::L2, Buttons::CROSS);
            until(&mut s, &mut pad, "the refusal stays", plays);
            let texts = area(&s).ui().texts();
            let why = if down_too { texts.dead_info.clone() } else { texts.skill_help[1][0].clone() };
            assert_eq!(menus(&s).notes.get(n).map(|l| l.text.clone()), Some(why), "{disc}");
        }
    }
}

/// Kite asleep can use nothing, and still tell the others what to do, as the
/// game has it with CHAT.
#[test]
fn kite_asleep_gives_orders() {
    let Some((mut s, _)) = field_with_party("infection", &[MIA, ELK]) else { return };
    let mut pad = ready(&mut s, &[]);
    let (_, by_menu) = from_the_menu(&mut s, &mut pad, (0, 1), Buttons::CROSS);
    forget(&mut s);
    let w = nc::world_mut(&mut s);
    let kite = w.combat().kite.unwrap();
    w.combat_mut().scene.chars[kite].cond[cond::SLEEP] = 600;
    down(&mut s, &mut pad, Buttons::NONE, 3);
    assert!(!nc::world(&s).may_open_menu() && nc::world(&s).may_open_chat());
    chord(&mut s, &mut pad, Buttons::R1, Buttons::CROSS);
    until(&mut s, &mut pad, "the order stays", |s| menus(s).menu == -1 && nc::world(s).may_open_chat());
    assert_eq!(told(&mut s), by_menu);
}

/// The mod Standing orders: the party is told as a fight begins, and to heal
/// once when Kite is badly hurt.
#[test]
fn a_mod_orders_the_party() {
    const GOBLIN: i32 = 0;
    crate::test_mods::load();
    let Some(mut s) = super::revive::field_with_mia_and_elk() else { return };
    s.console("rule standing_orders on");
    s.console("rule standing_orders begin magic");
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    forget(&mut s);
    told(&mut s);
    let w = nc::world_mut(&mut s);
    let mut at = w.kite().pos();
    at[0] = (f32::from_bits(at[0]) + 400.0).to_bits();
    let foe = w.put_enemy(GOBLIN, at, 0).expect("the goblin");
    // Mia has no spell for either, and says so.
    let elks = |s: &Session| {
        let c = nc::world(s).combat();
        c.crew.ais[&c.who(ELK).unwrap()].skill_mask
    };
    until(&mut s, &mut pad, "nothing said at its beginning", |s| elks(s) == 2);
    let magic = told(&mut s).0;
    let kite = nc::world(&s).combat().kite.unwrap();
    let c = &mut nc::world_mut(&mut s).combat_mut().scene.chars[kite];
    c.hp = c.max_hp / 4 + 5;
    nc::world_mut(&mut s).entry_affect(kite, Some(foe), 1, [5, 1, 0]);
    until(&mut s, &mut pad, "no first aid", |s| elks(s) == 4);
    let aid = told(&mut s).0;
    assert!(!magic.is_empty() && !aid.is_empty() && magic != aid);
}

/// Pictures for the eye: the slots over CHAT and in play, and the question.
/// `$PINEY_SHOTS/orders-DISC-WHAT.png`.
#[test]
#[ignore]
fn the_orders_shots() {
    let dir = std::env::var("PINEY_SHOTS").expect("PINEY_SHOTS");
    for disc in ["infection", "infection-jp"] {
        let Some((mut s, _)) = field_with_party(disc, &[MIA, ELK]) else { continue };
        let mut pad = ready(&mut s, &[]);
        let skill = give_mia_a_cure(&mut s);
        let slots = serde_json::json!({ "R1": [
            { "Order": { "to": null, "order": "Skills" } },
            { "Order": { "to": null, "order": "UnionBattle" } },
            { "Order": { "to": MIA, "order": { "Skill": skill } } },
            { "Order": { "to": ELK, "order": "Target" } },
        ] });
        nc::world_mut(&mut s).state_mut().rules.state_mut("quick_slots").set_saved(&slots);
        let mut gs = crate::render::headless(s.env.archive.clone()).unwrap();
        for what in ["play", "chat", "whom", "said"] {
            let held = match what {
                "play" => Buttons::R1,
                "chat" => {
                    open(&mut s, &mut pad, CHAT);
                    Buttons::R1
                }
                "whom" => {
                    leave(&mut s, &mut pad);
                    chord(&mut s, &mut pad, Buttons::R1, Buttons::CROSS);
                    until(&mut s, &mut pad, "no question", |s| menus(s).menu == WHOM_ON && menus(s).proccess == 1);
                    Buttons::NONE
                }
                _ => {
                    let v = volume_of(&s.env.iso);
                    down(&mut s, &mut pad, confirm(v), 1);
                    until(&mut s, &mut pad, "the question stays", plays);
                    Buttons::NONE
                }
            };
            for f in 0..24 {
                pad.read(&super::ride::raw(held, 128));
                let frame = s.step(&pad);
                s.take_events();
                gs.set_overlay(Mode::archive(&s));
                if f > 20 {
                    gs.render(&frame);
                }
            }
            let (w, h) = gs.target_size();
            let png = piney_data::png::encode(w, h, &gs.read_back());
            std::fs::write(format!("{dir}/orders-{disc}-{what}.png"), png).unwrap();
            down(&mut s, &mut pad, Buttons::NONE, 5);
        }
    }
}
