//! Not the game's: the rules' `ActionButton` hook (docs/port/rules.md) in
//! the first field's fight, by the bundled rule Keep attacking.

use piney_battle::party::kite::act;
use piney_input::Buttons;

use super::*;

/// A frame of the fight.
fn step(s: &mut Session, pad: &mut Pad, raw: &Raw) {
    pad.read(raw);
    s.step(pad);
    s.take_events();
}

/// Health enough for everyone.
fn nobody_falls(s: &mut Session) {
    let Stage::Area(a) = &mut s.stage else { panic!("left the field") };
    let c = a.world_mut().combat_mut();
    for ch in &mut c.scene.chars {
        (ch.hp, ch.max_hp) = (9999, 9999);
    }
}

/// The stick towards the first goblin; None once a goblin is the target.
fn to_a_goblin(s: &Session) -> Option<Raw> {
    let Stage::Area(a) = &s.stage else { panic!("left the field") };
    let w = a.world();
    let c = w.combat();
    let foes = c.enemies();
    if w.command_target().is_some_and(|t| foes.contains(&t)) {
        return None;
    }
    let at = |i: usize| c.scene.chars[i].pos.map(f32::from_bits);
    let (k, e) = (at(c.kite.unwrap()), at(foes[0]));
    Some(stick_toward(f32::from_bits(w.camera().list.rot()[2]), (e[0] - k[0]).atan2(k[1] - e[1])))
}

/// Kite with a goblin of the first field as his target, under the console's
/// `rules`; None without the disc.
pub(super) fn at_a_goblin(rules: &[&str]) -> Option<(Session, Pad)> {
    let (mut s, mut f) = story_to_field(0)?;
    story_until(&mut s, &mut f, "menu_ban false", 60, &mut Vec::new());
    for r in rules {
        s.console(r);
    }
    let mut pad = Pad::default();
    to_the_goblins(&mut s, &mut pad);
    for _ in 0..600 {
        let Some(raw) = to_a_goblin(&s) else { break };
        step(&mut s, &mut pad, &raw);
        nobody_falls(&mut s);
    }
    assert!(to_a_goblin(&s).is_none(), "no goblin near");
    Some((s, pad))
}

fn attack(down: bool) -> Raw {
    Raw { buttons: if down { Buttons::CROSS } else { Buttons::NONE }, ..Raw::default() }
}

/// The frames, of 400, on which a blow of Kite's starts, the attack button
/// down on those `down` says.
fn blows(rules: &[&str], down: impl Fn(u32) -> bool) -> Option<Vec<u32>> {
    let (mut s, mut pad) = at_a_goblin(rules)?;
    let (mut starts, mut before) = (Vec::new(), 0);
    for n in 0..400 {
        step(&mut s, &mut pad, &attack(down(n)));
        nobody_falls(&mut s);
        let Stage::Area(a) = &s.stage else { unreachable!() };
        let c = a.world().combat();
        let now = c.scene.chars[c.kite.unwrap()].spc_char.act_num;
        if now != before && matches!(now, act::ATTACK1 | act::ATTACK2) {
            starts.push(n);
        }
        before = now;
    }
    Some(starts)
}

/// Held, the game's button is one blow; with the rule they follow each other
/// until it is let go.
#[test]
fn the_blows_go_on_while_the_button_is_held() {
    let Some(game) = blows(&[], |n| n < 200) else { return };
    assert_eq!(game.len(), 1, "{game:?}");
    let on = blows(&["rule keep_attacking on"], |n| n < 200).unwrap();
    assert!(on.len() >= 4 && on[0] == game[0] && on.iter().all(|&n| n <= 200), "{on:?}");
}

/// One press and they go on by themselves; another, and no more start.
#[test]
fn the_blows_go_on_from_one_press_to_the_next() {
    let press = ["rule keep_attacking on", "rule keep_attacking how press"];
    let Some(on) = blows(&press, |n| n == 0) else { return };
    assert!(on.len() >= 6 && on.last() > Some(&300), "{on:?}");
    let ended = blows(&press, |n| n == 0 || n == 150).unwrap();
    assert!(ended.len() >= 2 && ended.iter().all(|&n| n <= 150), "{ended:?}");
}

/// The button still held, a goblin felled is no longer the target: the next
/// one can be.
#[test]
fn a_foe_felled_is_let_go() {
    let Some((mut s, mut pad)) = at_a_goblin(&["rule keep_attacking on"]) else { return };
    step(&mut s, &mut pad, &attack(true));
    s.console("kill");
    for _ in 0..60 {
        step(&mut s, &mut pad, &attack(true));
    }
    let Stage::Area(a) = &s.stage else { panic!("left the field") };
    assert!(!a.world().combat().enemies().is_empty(), "it lies there still");
    assert_eq!(a.world().command_target(), None);
}
