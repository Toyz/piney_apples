//! Not the game's: what the maps leave out, as the rules' `MapDrawn` hook
//! has it (docs/port/rules.md), and the bundled rule Portals shown on it:
//! in an ordinary field the map an orb would make, and in a dungeon the
//! game's own until its option is on.

use piney_world::map::Mark;
use piney_world::map::dungeon::MAP1;
use piney_world::map::sprite::Out;

use super::no_cheese as nc;
use super::ride::{area, in_field};
use super::*;

fn rule(s: &mut Session, lines: &[&str]) {
    for l in lines {
        s.console(&format!("rule portals_shown {l}"));
    }
}

/// What the map of the area Kite is in leaves out.
fn hidden(s: &Session) -> Vec<Mark> {
    let a = area(s);
    let w = a.world();
    w.area().map_hidden(&a.map_state().modes, &w.map_entries(), w.kite().pos()).expect("a map")
}

/// The map a while into an ordinary field, with the rule's `lines` given and
/// an orb's `ShowMap` run or not, and what it leaves out then.
fn in_a_field(lines: &[&str], orb: bool) -> Option<(Vec<Out>, Vec<Mark>)> {
    let (mut s, _) = in_field()?;
    rule(&mut s, lines);
    let mut pad = Pad::default();
    for _ in 0..3000 {
        pad.read(&super::ride::raw(piney_input::Buttons::NONE, 128));
        s.step(&pad);
        s.take_events();
        let Stage::Area(a) = &mut s.stage else { continue };
        match a.world().phase() {
            piney_world::Phase::Play(90) if orb => assert!(a.world_mut().show_map()),
            piney_world::Phase::Play(120..) => return Some((a.map_state().last.clone(), hidden(&s))),
            _ => {}
        }
    }
    panic!("the field never played")
}

/// `game.field` is 0 in every area made of keywords, where orbs are spent.
#[test]
fn an_ordinary_field_s_portals_show_as_an_orb_shows_them() {
    let Some((game, left_out)) = in_a_field(&[], false) else { return };
    assert!(!left_out.is_empty() && left_out.iter().all(|m| matches!(m, Mark::Portal(_))), "{left_out:?}");
    let (orb, after) = in_a_field(&[], true).unwrap();
    assert_eq!(after, [], "nothing is left out once the orb is spent");
    assert!(orb != game, "the orb's portals");
    assert!(in_a_field(&["on"], false).unwrap().0 == orb, "the rule's map is not the orb's");
    assert!(in_a_field(&["on"], true).unwrap().0 == orb, "the portals drawn twice");
}

/// How many marks the dungeon's map drew: `minimap1`'s packets.
fn marks(s: &Session) -> usize {
    let sent = area(s).map_state().last.iter();
    sent.map(|o| {
        if let Out::Send(send) = o
            && send.spr == MAP1
        {
            send.packets.len()
        } else {
            0
        }
    })
    .sum()
}

#[test]
fn a_dungeon_s_unseen_portals_show_by_the_rule_s_option() {
    let iso = crate::check_image("infection");
    if !iso.exists() || !piney_data::store::has_tables(piney_data::volume::Volume::Inf) {
        eprintln!("infection.iso or its tables not present; skipped");
        return;
    }
    let entered = |words, lines: &[&str]| {
        let mut s = nc::in_dungeon(&iso, words);
        rule(&mut s, lines);
        let mut drive = nc::Drive::new(&s);
        assert!(drive.until(&mut s, 900, |s| nc::dungeon_at(s, 30).is_some()), "{words:?}: the dungeon");
        s
    };
    let portals = |s: &Session| hidden(s).iter().filter(|m| matches!(m, Mark::Portal(_))).count();
    let (words, mut game) = (nc::candidates(&iso, 12).into_iter())
        .map(|w| (w, entered(w, &[])))
        .find(|(_, s)| portals(s) > 0)
        .expect("a dungeon with a portal past its first room");
    assert_eq!(marks(&entered(words, &["on"])), marks(&game), "the option is off");
    let shown = entered(words, &["on", "dungeons on"]);
    assert_eq!(marks(&shown), marks(&game) + portals(&game), "{words:?}");

    // An orb: the floor's rooms put on the map one after another.
    let done = (0..16).any(|_| nc::world_mut(&mut game).show_map());
    assert!(done && hidden(&game).is_empty(), "left out after the orb: {:?}", hidden(&game));
}
