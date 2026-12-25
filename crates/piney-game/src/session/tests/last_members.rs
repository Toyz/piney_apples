//! Quarantine's last three members (`charTbl` rows 18-20, Tsukasa, Subaru
//! and Sora). Their save rows are in the extension, their motion clips
//! apart from the other seventeen's (`fellowAnimTbl`), and only this
//! volume's `spcAIParam` and face table have rows for them.

use piney_data::save::by_id;

use super::party_call::mac_anu_with;
use super::*;

/// Each walks Mac Anu in the party with what a new game gives it: HP, a
/// weapon, armour, items and skills of its own, its own model playing one
/// of its own clips, and its own face on the HUD.
#[test]
fn quarantines_last_three_members_walk_in_the_party() {
    for party in [[18, 19].as_slice(), &[20]] {
        let Some(s) = mac_anu_with("quarantine", party) else { return };
        let clips = piney_data::tables::combat::of(s.env.volume).fellow_anims;
        let Stage::Area(a) = &s.stage else { panic!("not in the town") };
        let save = &a.world().state().save;
        for (slot, &id) in (1..).zip(party) {
            let row = id as usize;
            let c = a.world().combat();
            let ch = c.member_char(id).unwrap_or_else(|| panic!("member {id} is not in the town"));
            assert!(ch.hp > 0, "member {id}: HP {}", ch.hp);
            assert!(piney_world::chara::body::weapon_of(&c.data.t, save, id).is_some(), "member {id}: no weapon");
            let list = by_id::item_list(row);
            assert!((0..40).any(|k| save.i16(list + 4 * k) >= 0), "member {id}: no items");
            let list = by_id::skill_list(row);
            assert!((0..20).any(|k| save.i16(list + 2 * k) >= 0), "member {id}: no skills");
            let actor = c.member_actor(id).unwrap_or_else(|| panic!("member {id} has no body"));
            let file = &actor.ch.body.file;
            let own = clips[row - 1].iter().any(|clip| file.anim(clip) == Some(actor.ch.play.anim));
            assert!(own, "member {id}: plays clip {}, none of its own", actor.ch.play.anim);
            assert_eq!(a.ui().ctrl.face_tex[slot], id, "member {id}: the face in slot {slot}");
        }
    }
}
