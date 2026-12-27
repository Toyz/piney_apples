//! What the motion layer asks of the world: collision, the camera, the
//! player's frame, the animation players. The field runtime implements
//! [`World`] over its own systems (piney-world's `hit.rs`, `camera.rs`, the
//! `ccAnm`s it plays); the checks answer with scripts. Every method stands for
//! one game function and is called exactly where, and as often as, the game
//! calls it, so a world with state sees the game's sequence. Characters are
//! scene indices ([`crate::scene::Scene`]); floats are bit patterns.

use crate::geom::{F, M4, V4};

/// `ccCharHit` (0x50 bytes, main `libhit.cpp`): a character's body in the
/// collision. The motion code owns it (an enemy's at `ccEntryObj` +0x160, a
/// party member's `bodyHit` at +0x1a0) and fills `pos`, `radius` and `height`
/// before [`World::collide`]; the world keeps the list (`ccCharHitTop`/`Tail`,
/// main 0x0037890c/10) and answers `offset`. The layout is in
/// docs/engine/battle.md ("The motion layer").
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CharHit {
    /// `hitSW`: in the world's list of bodies.
    pub sw: bool,
    /// The kinds of body it is pushed out of (-1 from the constructor).
    pub mask: u32,
    /// The polygons of the ground it is pushed out of (`mask2`).
    pub mask2: u32,
    /// Its own kind (`type`: 7 the player, 2 a party member, ...).
    pub kind: u32,
    pub radius: F,
    pub height: F,
    pub pos: V4,
    /// The push out of the others and the ground, [`World::collide`]'s.
    pub offset: V4,
    /// The ground attribute of its last contact.
    pub attribute: u32,
}

impl Default for CharHit {
    /// `ccCharHit::ccCharHit` (main 0x00153220): out of the list, every
    /// mask, radius 1.
    fn default() -> Self {
        CharHit {
            sw: false,
            mask: u32::MAX,
            mask2: u32::MAX,
            kind: 0,
            radius: crate::geom::ONE,
            height: 0,
            pos: crate::geom::VF0,
            offset: [0; 4],
            attribute: 0,
        }
    }
}

/// A note an animation passed (`ccAnmNote`: +0x4 `event`, +0x8 `param`,
/// from the clip's `F_Note` records), as `ccAnm::NoteProcess` hands them
/// to the character's note function in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Note {
    /// 0x8005 a normal attack's hit, 0x8003 an enemy's skill start, 0x8002
    /// a shock wave, 1 and 2 sounds ...
    pub event: u32,
    pub param: u32,
}

/// Which of a character's animation players: `ccChar.anm` (+0xd4), or
/// the second one a middle boss's second model plays (`ccEnemy` +0x1bc).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub enum AnmSlot {
    Main,
    Second,
}

/// What the motion layer asks of the world.
pub trait World {
    /// `ccTransPosW2P(out, pos)` (gcmn 0x0059b940, `ccPlayer::W2PPos`
    /// 0x0059b5a0): a world position in the player's frame (a field's map
    /// wraps around the player; in a town and a dungeon it is a copy).
    fn w2p(&mut self, pos: V4) -> V4;
    /// `ccTransPosP2W(out, pos)` (gcmn 0x0059b980, `ccPlayer::P2WPos`
    /// 0x0059b710): back from the player's frame.
    fn p2w(&mut self, pos: V4) -> V4;
    /// `ccLandHitCheck(pos, mask)` (gcmn 0x00571e00): the height of the
    /// ground under `pos` among the polygons `mask` names (a segment from
    /// 105 above to 1000 below).
    fn land(&mut self, pos: V4, mask: u32) -> F;
    /// `checkHitResultAttlibute()` (main 0x00153e80): the attribute of the
    /// nearest polygon the last query hit.
    fn hit_attribute(&mut self) -> u32;
    /// `_ccHitCheckLM(from, to, mask, kind)` (main 0x00153930): the segment
    /// against the polygons `mask` names; -1.0 ([`crate::geom::MINUS_ONE`])
    /// when nothing is in the way. `kind` 0 is `ccHitCheckLM` (main
    /// 0x001538d0), 1 `ccHitCheckLM2` (0x00153900).
    fn line(&mut self, from: V4, to: V4, mask: u32, kind: i32) -> F;
    /// `ccCharHit::CollisionDetection()` (main 0x00153470) on `who`'s
    /// body: `hit.offset` set to the push out of every other body in the
    /// list whose kind `hit.mask` names (while `hit.sw`), then out of the
    /// ground polygons `hit.mask2` names around `pos + height`, and
    /// `hit.attribute`. Returns 1 when a body was touched, plus 2 when the
    /// ground was. The world refreshes its list's copy of the body first.
    fn collide(&mut self, who: usize, hit: &mut CharHit) -> i32;
    /// `hitResultCharType` (main 0x0037892c): the kinds of the bodies the
    /// last [`World::collide`] touched.
    fn hit_char_type(&mut self) -> u32;
    /// `ccCharHit::HitEnable()` (main 0x00153310, `on`) and `HitDisable()`
    /// (0x00153360): `who`'s body into the list at its tail, or out of it
    /// (`hit.sw` follows).
    fn hit_switch(&mut self, who: usize, hit: &mut CharHit, on: bool);
    /// The list's copy of `who`'s body made current. The game's list links
    /// the `ccCharHit` itself, so a body its owner moves (a box's
    /// `bodyHit.pos = pos`) is where the others meet it. Nothing for a
    /// world that keeps no copies.
    fn hit_sync(&mut self, who: usize, hit: &CharHit) {
        let _ = (who, hit);
    }
    /// `ccCheckCameraDeg(pos, deg)` (main 0x001da710): whether `pos` lies
    /// within `deg` (16-bit units) either side of the active camera's line
    /// of sight, on the ground.
    fn camera_deg(&mut self, pos: V4, deg: i16) -> bool;
    /// `ccGetCameraTransparency(pos, width, height, far, len)` (main
    /// 0x001da880): 1.0 in the open, toward 0 as the camera closes in on
    /// the character and beyond `far` over `len`.
    fn camera_transparency(&mut self, pos: V4, width: F, height: F, far: F, len: F) -> F;
    /// Not the game's: whether what stands `dist` from the player, where
    /// `dispSW` has it off, is still drawn at the port's draw distance. For
    /// the drawing alone: what the switch runs (a breath, a fire, a clip)
    /// draws from `ccRand`, so it keeps to the switch.
    fn drawn_afar(&mut self, _dist: F) -> bool {
        false
    }
    /// `ccEnemy::initEnemyCCS(entry)` (gcmn 0x00432fc0)'s clumps for enemy
    /// `who` of `enemyTbl` row `row`: `CMP_trall` of the entry's file with
    /// its CLUT (`ccEntryChangeCLUT`), and a middle boss's second clump from
    /// its 'X' file (`ccEnemy` +0x1b4), before [`World::anim_set`] plays
    /// clips on them. Nothing where no model is drawn.
    fn enemy_ccs(&mut self, _who: usize, _row: i32) {}
    /// `ccStream::GetChunkAdrsF(name, 0)` then `ccAnm::SetAnm(chunk, 0)`
    /// (main 0x00150f50) on `who`'s player `slot`: play the clip `name`
    /// (an `ANM_` object of the character's scene file) from frame 0.
    fn anim_set(&mut self, who: usize, slot: AnmSlot, name: &str);
    /// `ccAnm.frameNow` (+0x98): the frame the player is at.
    fn anim_frame(&mut self, who: usize, slot: AnmSlot) -> u16;
    /// `ccAnm::_AnimateForward(step)` (main 0x00152270), `step` in 1/256
    /// frames (`ccAnm.frameSpd`, +0x9c): 1 when a play-once clip reached
    /// its end, else 0; 0 without a clip (the callers test `ccAnm` +0xac
    /// first).
    fn anim_forward(&mut self, who: usize, slot: AnmSlot, step: u16) -> i16;
    /// `ccAnm::NoteProcess()` (main 0x00152210): the notes the last
    /// [`World::anim_forward`] passed, in order, for the character's note
    /// function to act on.
    fn anim_notes(&mut self, who: usize, slot: AnmSlot) -> Vec<Note>;
    /// `patNum` (`ccEff` +0x30) of the Eff chunk `name` in character
    /// `who`'s own file (a symbol's fires); None when unknown.
    fn eff_pat_num(&mut self, _who: usize, _name: &str) -> Option<u16> {
        None
    }
    /// The `lwMatrix` of party character `who`'s right hand
    /// (`ccSpcChar::objHandR`, +0x130) as its last draw left it; None
    /// without one.
    fn hand_r(&mut self, _who: usize) -> Option<M4> {
        None
    }
    /// `ccSpcChar::CheckControlMode()` (gcmn 0x0059f550) of `who`: its AI
    /// (+0x128) in manual mode, the events' control.
    fn control_mode(&mut self, _who: usize) -> bool {
        false
    }
}

/// Every [`World`] method answered by the world a field holds as `&mut`:
/// `impl World for Handle<'_, W> { world_via!(world); }` for a handle that
/// moves through a world it borrows (the party's movement, Kite's host).
#[macro_export]
macro_rules! world_via {
    ($($f:ident).+) => {
        fn w2p(&mut self, pos: $crate::geom::V4) -> $crate::geom::V4 {
            $crate::world::World::w2p(&mut *self.$($f).+, pos)
        }
        fn p2w(&mut self, pos: $crate::geom::V4) -> $crate::geom::V4 {
            $crate::world::World::p2w(&mut *self.$($f).+, pos)
        }
        fn land(&mut self, pos: $crate::geom::V4, mask: u32) -> $crate::geom::F {
            $crate::world::World::land(&mut *self.$($f).+, pos, mask)
        }
        fn hit_attribute(&mut self) -> u32 {
            $crate::world::World::hit_attribute(&mut *self.$($f).+)
        }
        fn line(&mut self, from: $crate::geom::V4, to: $crate::geom::V4, mask: u32, kind: i32) -> $crate::geom::F {
            $crate::world::World::line(&mut *self.$($f).+, from, to, mask, kind)
        }
        fn collide(&mut self, who: usize, hit: &mut $crate::world::CharHit) -> i32 {
            $crate::world::World::collide(&mut *self.$($f).+, who, hit)
        }
        fn hit_char_type(&mut self) -> u32 {
            $crate::world::World::hit_char_type(&mut *self.$($f).+)
        }
        fn hit_switch(&mut self, who: usize, hit: &mut $crate::world::CharHit, on: bool) {
            $crate::world::World::hit_switch(&mut *self.$($f).+, who, hit, on)
        }
        fn hit_sync(&mut self, who: usize, hit: &$crate::world::CharHit) {
            $crate::world::World::hit_sync(&mut *self.$($f).+, who, hit)
        }
        fn camera_deg(&mut self, pos: $crate::geom::V4, deg: i16) -> bool {
            $crate::world::World::camera_deg(&mut *self.$($f).+, pos, deg)
        }
        fn camera_transparency(
            &mut self,
            pos: $crate::geom::V4,
            width: $crate::geom::F,
            height: $crate::geom::F,
            far: $crate::geom::F,
            len: $crate::geom::F,
        ) -> $crate::geom::F {
            $crate::world::World::camera_transparency(&mut *self.$($f).+, pos, width, height, far, len)
        }
        fn drawn_afar(&mut self, dist: $crate::geom::F) -> bool {
            $crate::world::World::drawn_afar(&mut *self.$($f).+, dist)
        }
        fn enemy_ccs(&mut self, who: usize, row: i32) {
            $crate::world::World::enemy_ccs(&mut *self.$($f).+, who, row)
        }
        fn anim_set(&mut self, who: usize, slot: $crate::world::AnmSlot, name: &str) {
            $crate::world::World::anim_set(&mut *self.$($f).+, who, slot, name)
        }
        fn anim_frame(&mut self, who: usize, slot: $crate::world::AnmSlot) -> u16 {
            $crate::world::World::anim_frame(&mut *self.$($f).+, who, slot)
        }
        fn anim_forward(&mut self, who: usize, slot: $crate::world::AnmSlot, step: u16) -> i16 {
            $crate::world::World::anim_forward(&mut *self.$($f).+, who, slot, step)
        }
        fn anim_notes(&mut self, who: usize, slot: $crate::world::AnmSlot) -> Vec<$crate::world::Note> {
            $crate::world::World::anim_notes(&mut *self.$($f).+, who, slot)
        }
        fn eff_pat_num(&mut self, who: usize, name: &str) -> Option<u16> {
            $crate::world::World::eff_pat_num(&mut *self.$($f).+, who, name)
        }
        fn hand_r(&mut self, who: usize) -> Option<$crate::geom::M4> {
            $crate::world::World::hand_r(&mut *self.$($f).+, who)
        }
        fn control_mode(&mut self, who: usize) -> bool {
            $crate::world::World::control_mode(&mut *self.$($f).+, who)
        }
    };
}

/// The bodies' half of `ccCharHit::CollisionDetection` (main 0x00153470):
/// the push out of each of `others` (their place, radius and kind, in the
/// list's order, the body itself left out) whose kind `mask` names, `r1 +
/// r2 - d` along the line between the centres (w 0), summed in order; and
/// the kinds touched (`hitResultCharType`). None when none was touched.
pub fn char_push(
    volume: piney_data::volume::Volume,
    pos: V4,
    radius: F,
    mask: u32,
    others: impl IntoIterator<Item = (V4, F, u32)>,
) -> Option<(V4, u32)> {
    use crate::geom::{add, dot, lt, normalize, sqrt_on, sub, vadd, vscale, vsub};
    let mut hit = None;
    for (at, r, kind) in others {
        if mask & kind == 0 {
            continue;
        }
        let d = vsub(at, pos);
        let over = sub(add(r, radius), sqrt_on(volume, dot(d, d)));
        if lt(over, 0) {
            continue;
        }
        let mut v = vscale(normalize(vsub(pos, at)), over);
        v[3] = 0;
        let (off, kinds) = hit.unwrap_or(([0; 4], 0));
        hit = Some((vadd(off, v), kinds | kind));
    }
    hit
}
