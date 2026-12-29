//! Not the game's: a member of the party under the pad and Kite on his own
//! AI (plans/party-control.md), in story area 14's field with Mia and Elk.

use piney_battle::party::kite::act;
use piney_input::Buttons;

use super::revive::{area, field_with_mia_and_elk, step};
use super::shrine::{in_area_26, walk_to};
use super::*;

/// The party's slots.
const KITE: usize = 0;
const FIRST: usize = 1;
/// `charTbl`'s Goblin.
const GOBLIN: i32 = 0;

fn pos(s: &mut Session, slot: usize) -> [f32; 4] {
    let c = area(s).world().combat();
    c.scene.chars[c.party.members[slot].unwrap()].pos.map(f32::from_bits)
}

fn between(a: [f32; 4], b: [f32; 4]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// `n` frames of the stick held toward heading `h`.
fn walk(s: &mut Session, h: f32, n: u32) {
    let mut pad = Pad::default();
    for _ in 0..n {
        let cam = f32::from_bits(area(s).world().camera().list.rot()[2]);
        pad.read(&stick_toward(cam, h));
        s.step(&pad);
        s.take_events();
    }
}

/// The stick moves the member who leads, the camera and the map go with
/// her, and Kite and the other follow as members follow him. Back with
/// Kite, the stick is his.
#[test]
fn the_stick_moves_who_leads_and_kite_follows() {
    let Some(mut s) = field_with_mia_and_elk() else { return };
    assert!(area(&mut s).world_mut().set_lead(FIRST));
    let from = [KITE, FIRST].map(|k| pos(&mut s, k));
    walk(&mut s, 0.0, 200);
    let led = pos(&mut s, FIRST);
    assert!(between(from[1], led) > 1200.0, "she went {}", between(from[1], led));
    let w = area(&mut s).world();
    assert_eq!(w.player().pos().map(f32::from_bits), led);
    let view = w.camera().list.active().view.map(f32::from_bits);
    assert!(between(view, led) < 200.0, "the camera looks at {view:?}, she is at {led:?}");
    step(&mut s, 120);
    let (kite, elk) = (pos(&mut s, KITE), pos(&mut s, 2));
    assert!(between(from[0], kite) > 800.0 && between(kite, led) < 500.0, "Kite at {kite:?}, she at {led:?}");
    assert!(between(elk, led) < 500.0, "Elk at {elk:?}");

    assert!(area(&mut s).world_mut().set_lead(KITE));
    walk(&mut s, std::f32::consts::PI, 60);
    assert!(between(kite, pos(&mut s, KITE)) > 400.0);
}

/// A goblin beside them: Kite sees to it by himself while she stands.
#[test]
fn kite_fights_on_his_own() {
    let Some(mut s) = field_with_mia_and_elk() else { return };
    let w = area(&mut s).world_mut();
    assert!(w.set_lead(FIRST));
    let mut at = w.kite().pos();
    at[0] = (f32::from_bits(at[0]) + 400.0).to_bits();
    w.put_enemy(GOBLIN, at, 0).expect("the goblin");
    let (mut swung, mut she) = (0, 0);
    for _ in 0..900 {
        step(&mut s, 1);
        let c = area(&mut s).world().combat();
        let acts = [KITE, FIRST].map(|k| c.scene.chars[c.party.members[k].unwrap()].spc_char.act_num);
        swung += u32::from(matches!(acts[0], act::ATTACK1 | act::ATTACK2 | act::MAGIC..=act::ART3));
        she += u32::from(matches!(acts[1], act::ATTACK1 | act::ATTACK2 | act::MAGIC..=act::ART3));
    }
    assert!(swung > 0, "Kite never struck");
    assert_eq!(she, 0, "she fights by the pad alone");
}

/// She is walked to a goblin; near it, it is her target, and the attack
/// button is hers: her blows, not Kite's.
#[test]
fn the_attack_button_is_hers() {
    let Some(mut s) = field_with_mia_and_elk() else { return };
    let w = area(&mut s).world_mut();
    assert!(w.set_lead(FIRST));
    let mut at = w.player().pos();
    at[1] = (f32::from_bits(at[1]) - 300.0).to_bits();
    let foe = w.put_enemy(GOBLIN, at, 0).expect("the goblin");
    w.combat_mut().scene.chars[foe].hp = 9999;
    let mut pad = Pad::default();
    let (mut swung, mut aimed) = (0, 0);
    for n in 0..900 {
        let w = area(&mut s).world();
        let on = w.command_target().is_some_and(|t| w.combat().enemies().contains(&t));
        let raw = if on {
            aimed += 1;
            let buttons = if n % 2 == 0 { Buttons::CROSS } else { Buttons::NONE };
            Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, buttons, ..Raw::default() }
        } else {
            let (me, e) = (pos(&mut s, FIRST), area(&mut s).world().combat().scene.chars[foe].pos.map(f32::from_bits));
            let cam = f32::from_bits(area(&mut s).world().camera().list.rot()[2]);
            stick_toward(cam, (e[0] - me[0]).atan2(me[1] - e[1]))
        };
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
        let c = area(&mut s).world().combat();
        let mia = c.party.members[FIRST].unwrap();
        swung += u32::from(matches!(c.scene.chars[mia].spc_char.act_num, act::ATTACK1 | act::ATTACK2));
    }
    let hp = area(&mut s).world().combat().scene.chars[foe].hp;
    assert!(aimed > 0 && swung > 0 && hp < 9999, "aimed {aimed} frames, she swung {swung}, the goblin's HP {hp}");
}

/// Where the member who leads falls, Kite is under the pad again; and no
/// one leads who is down, or from an empty slot.
#[test]
fn kite_takes_over_where_she_falls() {
    let Some(mut s) = field_with_mia_and_elk() else { return };
    assert!(area(&mut s).world_mut().set_lead(FIRST));
    step(&mut s, 10);
    let c = area(&mut s).world_mut().combat_mut();
    assert_eq!(c.party.lead, FIRST);
    let mia = c.party.members[FIRST].unwrap();
    c.scene.chars[mia].cond.v[piney_battle::param::cond::DEAD] = 3;
    step(&mut s, 2);
    let w = area(&mut s).world_mut();
    assert_eq!(w.combat().party.lead, KITE);
    assert!(!w.set_lead(FIRST) && !w.set_lead(3));
}

fn lead(s: &mut Session) -> usize {
    area(s).world().combat().party.lead
}

/// The bundled rule Take the lead: its two buttons go round the party, the
/// one it would go to told while the first is held, the one who leads
/// yellow on the panels; turned off, it gives Kite back.
#[test]
fn two_buttons_go_round_the_party() {
    let Some(mut s) = field_with_mia_and_elk() else { return };
    let mut pad = Pad::default();
    let mut down = |s: &mut Session, buttons: Buttons, n: u32| {
        for _ in 0..n {
            pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, buttons, ..Raw::default() });
            s.step(&pad);
            s.take_events();
        }
    };
    let both = Buttons::L2 | Buttons::TRIANGLE;
    down(&mut s, Buttons::L2, 3);
    down(&mut s, both, 2);
    assert_eq!(lead(&mut s), KITE, "with the rule off");
    down(&mut s, Buttons::NONE, 40);
    s.console("rule take_the_lead on");
    while area(&mut s).ui().menu_type() != -1 {
        down(&mut s, Buttons::CIRCLE, 1);
        down(&mut s, Buttons::NONE, 20);
    }
    for (now, then) in [("Mia", 1), ("Elk", 2), ("Kite", KITE), ("Mia", 1)] {
        down(&mut s, Buttons::L2, 14);
        let told = area(&mut s).ui().ctrl.offers.clone();
        assert!(matches!(&told[..], [(_, piney_rules::Note::Text(t))] if then == KITE || t == now), "{told:?}");
        down(&mut s, both, 2);
        down(&mut s, Buttons::NONE, 4);
        assert_eq!((lead(&mut s), area(&mut s).ui().menu_type()), (then, -1));
        let w = area(&mut s).menu_world();
        let yellow: Vec<usize> =
            (0..3).filter(|&k| w.party[k].as_ref().is_some_and(|c| w.name_colour(c.id) == 6)).collect();
        assert_eq!(yellow, if then == KITE { vec![] } else { vec![then] });
    }
    // A save state brings her back.
    let state = s.view().owned();
    down(&mut s, Buttons::L2, 3);
    down(&mut s, both, 2);
    assert_eq!(lead(&mut s), 2);
    s.restore(state).unwrap();
    down(&mut s, Buttons::NONE, 2);
    assert_eq!(lead(&mut s), FIRST);
    s.console("rule take_the_lead off");
    down(&mut s, Buttons::NONE, 2);
    assert_eq!(lead(&mut s), KITE);
}

/// She opens a box as Kite does, with a swing of her own, and he keeps
/// out of it.
#[test]
fn she_breaks_what_she_opens() {
    let Some(mut s) = field_with_mia_and_elk() else { return };
    /// A breakable, a row of `gimmickTbl`.
    const JAR: i32 = 7;
    let w = area(&mut s).world_mut();
    assert!(w.set_lead(FIRST));
    let mut at = w.player().pos();
    at[1] = (f32::from_bits(at[1]) - 300.0).to_bits();
    let jar = w.entry_gimmick(JAR, at, [0; 4]).expect("the jar");
    let count = |s: &mut Session| area(s).world().state().save.i16(piney_fieldui::menus::objects::BREAK_COUNT);
    let before = count(&mut s);
    let mut pad = Pad::default();
    let (mut swung, mut kites) = (false, false);
    for n in 0..600 {
        let menu = area(&mut s).ui().menu_type();
        let on = area(&mut s).world().command_target() == Some(jar);
        let raw = if menu != -1 || on {
            let buttons = if n % 8 == 0 { Buttons::CROSS } else { Buttons::NONE };
            Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, buttons, ..Raw::default() }
        } else {
            let (me, e) = (pos(&mut s, FIRST), area(&mut s).world().combat().scene.chars[jar].pos.map(f32::from_bits));
            let cam = f32::from_bits(area(&mut s).world().camera().list.rot()[2]);
            stick_toward(cam, (e[0] - me[0]).atan2(me[1] - e[1]))
        };
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
        let c = area(&mut s).world().combat();
        let acts = [KITE, FIRST].map(|k| c.scene.chars[c.party.members[k].unwrap()].spc_char.act_num);
        kites |= acts[0] == act::BREAK;
        swung |= acts[1] == act::ATTACK1;
        if count(&mut s) > before && area(&mut s).ui().menu_type() == -1 {
            assert!(swung && !kites, "she swung: {swung}, Kite: {kites}");
            step(&mut s, 30);
            let c = area(&mut s).world().combat();
            let she = &c.scene.chars[c.party.members[FIRST].unwrap()].spc_char;
            assert!(!matches!(she.act_num, act::ATTACK1 | act::ATTACK2), "she stands again");
            return;
        }
    }
    panic!("the jar was never broken: she swung {swung}");
}

/// Through a dungeon's door she leads on, and Kite comes after.
#[test]
fn she_leads_through_a_door() {
    let Some(mut s) = in_area_26((0, 0)) else { return };
    let mut pad = Pad::default();
    for f in 0..400 {
        pad.read(&story_player(&s, f));
        s.step(&pad);
        s.take_events();
    }
    let w = area(&mut s).world_mut();
    let up = |c: &mut piney_battle::Char| {
        c.hp = c.max_hp.max(1);
        c.cond.v[piney_battle::param::cond::DEAD] = 0;
        c.spc_char.flags &= !piney_battle::chara::spc_flag::GHOST;
    };
    let c = w.combat_mut();
    for k in c.party.members.into_iter().flatten() {
        up(&mut c.scene.chars[k]);
    }
    assert!(w.set_lead(FIRST), "{:?}", w.combat().party);
    let who = w.combat().party.ids[FIRST];
    let from = (w.scene().floor, w.scene().block);
    assert_eq!(from, (0, 0));
    walk_to(&mut s, (0, 1), 4000, |_, _, _| {});
    step(&mut s, 60);
    let w = area(&mut s).world();
    let party = &w.combat().party;
    assert_eq!((w.scene().floor, w.scene().block), (0, 1));
    assert_eq!(party.ids[party.lead], who, "{party:?}");
    let apart = between(pos(&mut s, KITE), pos(&mut s, FIRST));
    assert!(apart < 1000.0, "{apart} apart");
}

/// Over the field's seams, where the map comes round, she walks on and the
/// two others stay with her.
#[test]
fn the_field_comes_round_under_her() {
    let Some(mut s) = field_with_mia_and_elk() else { return };
    s.console("god");
    assert!(area(&mut s).world_mut().set_lead(FIRST));
    let (mut seams, mut far, mut at) = (0, 0, pos(&mut s, FIRST));
    for n in 0..500 {
        // Past what stands in her way, a little to the side.
        walk(&mut s, if n % 5 == 4 { 1.0 } else { 0.0 }, 10);
        assert_eq!(lead(&mut s), FIRST);
        let now = pos(&mut s, FIRST);
        seams += u32::from(between(at, now) > 1000.0);
        at = now;
        let w = area(&mut s).world();
        let c = w.combat();
        let apart = [KITE, 2].map(|k| {
            let p = c.scene.chars[c.party.members[k].unwrap()].pos_p.map(f32::from_bits);
            p[0].hypot(p[1])
        });
        far += u32::from(apart.iter().any(|&d| d > 2500.0));
    }
    assert!(seams > 0 && far < 25, "{seams} seams, {far} of 500 apart");
}

/// Pictures of it, for the eye: the button held, she leading at a walk, her
/// skills, a fight. `PINEY_SHOTS` says where.
#[test]
#[ignore]
fn the_lead_in_pictures() {
    let dir = std::env::var("PINEY_SHOTS").expect("PINEY_SHOTS");
    let Some(mut s) = field_with_mia_and_elk() else { return };
    s.console("rule take_the_lead on");
    let mut gs = crate::render::headless(s.env.archive.clone()).unwrap();
    let mut pad = Pad::default();
    let mut shot = |s: &mut Session, name: &str, buttons: Buttons, up: bool, n: u32| {
        for f in 0..n {
            let ly = if up { 0 } else { 128 };
            pad.read(&Raw { analog: true, lx: 128, ly, rx: 128, ry: 128, buttons, ..Raw::default() });
            let frame = s.step(&pad);
            s.take_events();
            gs.set_overlay(Mode::archive(s));
            if f + 3 > n {
                gs.render(&frame);
            }
        }
        if !name.is_empty() {
            let (w, h) = gs.target_size();
            std::fs::write(format!("{dir}/{name}.png"), piney_data::png::encode(w, h, &gs.read_back())).unwrap();
        }
    };
    shot(&mut s, "", Buttons::NONE, false, 5);
    shot(&mut s, "held", Buttons::L2, false, 20);
    shot(&mut s, "", Buttons::L2 | Buttons::TRIANGLE, false, 2);
    shot(&mut s, "leads", Buttons::NONE, false, 30);
    shot(&mut s, "walks", Buttons::NONE, true, 90);
    let w = area(&mut s).world_mut();
    let mut at = w.player().pos();
    at[0] = (f32::from_bits(at[0]) + 250.0).to_bits();
    w.put_enemy(GOBLIN, at, 0).expect("the goblin");
    shot(&mut s, "fight", Buttons::NONE, false, 100);
    // Her eyes, not the inside of her head.
    shot(&mut s, "", Buttons::L2, false, 2);
    shot(&mut s, "eyes", Buttons::NONE, false, 30);
    area(&mut s).ui_mut().open_menu(4);
    area(&mut s).world_mut().wait_for_menu();
    shot(&mut s, "skills", Buttons::NONE, false, 30);
}
