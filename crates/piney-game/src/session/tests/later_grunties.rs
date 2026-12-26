//! Not the game's: the rules' `FluteBlown` hook (docs/port/rules.md) at the
//! Grunty Flute, by the bundled rule Later Grunties.

use piney_battle::party::ride::SAVE_GROWTH;

use super::ride::{area, blow_flute_for, new_game_in_field};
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
