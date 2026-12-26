//! Not the game's: the rules' `FluteBlown` and `SaddleButton` hooks
//! (docs/port/rules.md) at the Grunty Flute and in the saddle, by the bundled
//! rule Later Grunties.

use piney_battle::party::ride::SAVE_GROWTH;

use piney_input::Buttons;

use super::ride::{area, blow_flute_for, dist, look, new_game_in_field, raw, ride_up, seek_look};
use super::*;

/// The kind of Grunty that comes on `disc` with two grown, kinds 1 and 2, and
/// the list's second row picked where there is one; None without the disc.
fn comes(disc: &str, lines: &[&str]) -> Option<String> {
    let (mut s, server) = new_game_in_field(disc)?;
    let Stage::Area(a) = &mut s.stage else { panic!("not in The World") };
    let pens = SAVE_GROWTH + 24 * server as usize + 0xe;
    a.world_mut().state_mut().save.set_i16(pens + 4, 1);
    for l in lines {
        s.console(l);
    }
    blow_flute_for(&mut s, &mut Pad::default(), &mut Vec::new(), 1);
    let calls = area(&s).calls().iter().map(|c| c.1.clone());
    calls.filter(|c| c.starts_with("pucciguso")).last()
}

/// The flute asks on the discs whose own calls one at random, and brings the
/// one picked; Mutation's asks as it did.
#[test]
fn the_flute_asks_on_every_disc() {
    for disc in ["infection", "infection-jp", "mutation-jp", "mutation"] {
        let Some(call) = comes(disc, &["rule later_grunties on"]) else { continue };
        assert_eq!(call, "pucciguso 2", "{disc}");
    }
}

/// A Grunty of pen `pen` ridden on `disc` with `lines` said, and Triangle
/// pushed; None without the disc.
fn triangle(disc: &str, pen: usize, lines: &[&str]) -> Option<Session> {
    let (mut s, server) = new_game_in_field(disc)?;
    let Stage::Area(a) = &mut s.stage else { panic!("not in The World") };
    let save = &mut a.world_mut().state_mut().save;
    for k in 0..3 {
        save.set_i16(SAVE_GROWTH + 24 * server as usize + 0xe + 2 * k, i16::from(k == pen));
    }
    for l in lines {
        s.console(l);
    }
    let mut pad = Pad::default();
    ride_up(&mut s, &mut pad, &mut Vec::new());
    pad.read(&raw(Buttons::TRIANGLE, 128));
    s.step(&pad);
    s.take_events();
    Some(s)
}

/// The Grunty led on until its search is over: what it says then, its
/// balloon drawn all the while it is up.
fn led(s: &mut Session) -> Option<Vec<u8>> {
    let mut pad = Pad::default();
    for _ in 0..3000 {
        pad.read(&raw(Buttons::NONE, 128));
        s.step(&pad);
        s.take_events();
        let (seeks, _, _, balloon) = seek_look(s);
        if !seeks {
            return balloon;
        }
    }
    panic!("it never got there")
}

/// Triangle in the saddle sends it to the field's dungeon on the discs that
/// never search, with a line over it: Mutation's Grunties say their own, which
/// the game never shows, the discs before it the port's.
#[test]
fn it_leads_kite_on_the_discs_before_outbreak() {
    for disc in ["infection", "infection-jp", "mutation-jp", "mutation"] {
        let Some(mut s) = triangle(disc, 1, &["rule later_grunties on"]) else { continue };
        let (seeks, lead, target, balloon) = seek_look(&s);
        assert!(seeks && lead == 40, "{disc}: {seeks} {lead}");
        let found = balloon.unwrap_or_else(|| panic!("{disc}: it says nothing"));
        let start = look(&s).ride_pos;
        let near = led(&mut s).unwrap_or_else(|| panic!("{disc}: it says nothing there"));
        assert_ne!(found, near, "{disc}");
        let at = look(&s).ride_pos;
        assert!(dist(at, target) <= 2401.0 && dist(at, start) > 100.0, "{disc}: {start:?} {at:?} {target:?}");
        if disc == "infection" {
            assert_eq!((&found[..], &near[..]), (&b"The dungeon is over there!"[..], &b"Here we are!"[..]));
        }
        // The stick is the player's again.
        let mut pad = Pad::default();
        for _ in 0..60 {
            pad.read(&raw(Buttons::NONE, 0));
            s.step(&pad);
            s.take_events();
        }
        assert!(dist(at, look(&s).ride_pos) > 300.0, "{disc}: it does not run on");
    }
}

/// Infection's others go to a food and to a magic portal, until within 1000.
#[test]
fn each_kind_goes_by_its_own_nose() {
    for pen in [0, 2] {
        let Some(mut s) = triangle("infection", pen, &["rule later_grunties on"]) else { return };
        let (seeks, _, target, balloon) = seek_look(&s);
        let found = String::from_utf8(balloon.expect("it says nothing")).unwrap();
        assert!(seeks, "pen {pen}: {found}");
        assert_eq!(led(&mut s).as_deref(), Some(&b"Here we are!"[..]), "pen {pen}");
        let at = look(&s).ride_pos;
        assert!(dist(at, target) <= 1001.0, "pen {pen}: {at:?} {target:?}");
    }
}

/// Triangle calls it off again, and does nothing with the switch off.
#[test]
fn triangle_calls_it_off() {
    let Some(mut s) = triangle("infection", 1, &["rule later_grunties on"]) else { return };
    let mut pad = Pad::default();
    for f in 0..60 {
        pad.read(&raw(if f == 50 { Buttons::TRIANGLE } else { Buttons::NONE }, 128));
        s.step(&pad);
        s.take_events();
    }
    let (seeks, lead, _, balloon) = seek_look(&s);
    assert_eq!((seeks, lead, balloon.as_deref()), (false, 0, Some(&b"All right, you lead the way."[..])));
    let s = triangle("infection", 1, &["rule later_grunties on", "rule later_grunties search off"]).unwrap();
    let (seeks, _, _, balloon) = seek_look(&s);
    assert!(!seeks && balloon.is_none());
}
