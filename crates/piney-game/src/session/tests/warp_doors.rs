//! The doors of story areas 52 and 88 that lead elsewhere (ROOMDATA's side
//! flags, `WORLD_MAN.warpPoint`, `DUNGEON::GotoNextRoom` 0x005cbda4): the
//! party comes out at the warp point by the transfer (act 13), where an
//! ordinary door has it standing.

use std::collections::BTreeSet;

use piney_battle::party::{fellow, kite};

use super::boxes::in_story_dungeon;
use super::ocarina::{dungeon_at, go_through, wait};
use super::*;

/// The acts Kite and the members play from here until the scene has run
/// `frames` frames.
fn acts(s: &mut Session, frames: u32) -> (BTreeSet<i16>, BTreeSet<i16>) {
    let seen = std::cell::RefCell::new((BTreeSet::new(), BTreeSet::new()));
    // Past the scene left behind, whose own count is on.
    assert!(wait(s, 60, |s| dungeon_at(s, 0).is_none()), "the scene changes");
    let done = wait(s, 900, |s| {
        if let Stage::Area(a) = &s.stage
            && !a.in_town()
        {
            let c = a.world().combat();
            for &(id, who) in &c.members {
                let (kite, members) = &mut *seen.borrow_mut();
                let acts = if id == 0 { kite } else { members };
                acts.insert(c.scene.chars[who].spc_char.act_num);
            }
        }
        dungeon_at(s, frames).is_some()
    });
    assert!(done, "the next room plays");
    seen.into_inner()
}

/// Area 52's room 1: from the entrance by an ordinary door, then through
/// its door to room 3, which comes out in room 4 (point 0, kind 7).
#[test]
fn a_door_of_area_52_warps_the_party() {
    let Some(mut s) = in_story_dungeon(25, 52) else { return };
    assert!(wait(&mut s, 900, |s| dungeon_at(s, 5).is_some()), "in area 52's dungeon");
    let world = |s: &Session| {
        let Stage::Area(a) = &s.stage else { panic!("not in an area") };
        let k = a.world().kite().pos().map(f32::from_bits);
        (a.world().scene().block, a.world().world_man().warp_flag, [k[0], k[1]])
    };

    go_through(&mut s, 0, 1);
    let (kite, members) = acts(&mut s, 10);
    assert_eq!((world(&s).0, world(&s).1), (1, false), "an ordinary door");
    assert!(!kite.contains(&kite::act::ARRIVE), "Kite stands: {kite:?}");
    assert!(!members.contains(&fellow::act::TRANSFER_IN), "the members stand: {members:?}");

    go_through(&mut s, 1, 3);
    let (kite, members) = acts(&mut s, 10);
    assert_eq!(world(&s), (4, true, [14250.0, 18703.0]), "room 4, at its warp point");
    assert!(kite.contains(&kite::act::ARRIVE), "Kite comes in by the transfer: {kite:?}");
    assert!(members.is_empty() || members.contains(&fellow::act::TRANSFER_IN), "and the members: {members:?}");
}
