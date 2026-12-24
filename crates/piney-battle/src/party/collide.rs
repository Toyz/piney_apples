//! `ccSpcChar::HitCheck(movePos)` (gcmn 0x0059ee20, INFJ 0x00542970): a
//! party character's move checked against the other bodies and the walls,
//! Kite's from [`super::kite`] and a member's from [`super::fellow`] (the
//! rules are in docs/engine/battle.md, "Collision").

use piney_data::volume::{Revision, Volume};

use crate::geom::{F, MINUS_ONE, ONE, V4, VF0, add, eq, le, lt, mul, neg, normalize, sub, vadd, vscale, vsub};
use crate::world::{CharHit, World};

const LAND_MASK: u32 = 0x2000_0001;
const WALL_MASK: u32 = 0x4000_0001;
/// How far from Kite a member is still checked.
pub const FAR: F = 0x45da_c000; // 7000.0
const F_8: F = 0x4100_0000;
const HALF: F = 0x3f00_0000;
/// Every kind but Kite, the members and their like (bits 0-2).
const NOT_THE_PARTY: u32 = 0xffff_fff8;

/// The part of [`World`] the check asks: the ground, the walls and the
/// list of bodies.
pub trait Bodies {
    fn land(&mut self, pos: V4, mask: u32) -> F;
    fn line(&mut self, from: V4, to: V4, mask: u32, kind: i32) -> F;
    fn collide(&mut self, who: usize, hit: &mut CharHit) -> i32;
    fn hit_char_type(&mut self) -> u32;
    fn hit_switch(&mut self, who: usize, hit: &mut CharHit, on: bool);
}

impl<W: World + ?Sized> Bodies for W {
    fn land(&mut self, pos: V4, mask: u32) -> F {
        World::land(self, pos, mask)
    }
    fn line(&mut self, from: V4, to: V4, mask: u32, kind: i32) -> F {
        World::line(self, from, to, mask, kind)
    }
    fn collide(&mut self, who: usize, hit: &mut CharHit) -> i32 {
        World::collide(self, who, hit)
    }
    fn hit_char_type(&mut self) -> u32 {
        World::hit_char_type(self)
    }
    fn hit_switch(&mut self, who: usize, hit: &mut CharHit, on: bool) {
        World::hit_switch(self, who, hit, on)
    }
}

/// Bits of the answer.
pub mod touch {
    /// A party member's body (kind 2) was touched.
    pub const MEMBER: i32 = 1;
    /// A push left next to nothing of the move.
    pub const STUCK: i32 = 2;
}

/// What `HitCheck` reads of the character.
#[derive(Clone, Copy, Debug)]
pub struct Mover {
    pub who: usize,
    pub pos: V4,
    /// `base->width` and `nowSpeed`: together the body's radius.
    pub width: F,
    pub now_speed: F,
    pub run: bool,
    /// `actNum` 14: transferred out.
    pub away: bool,
    pub dead: i16,
    /// `CheckControlMode()`: his AI drives him.
    pub manual: bool,
}

impl Mover {
    /// `HitCheck(movePos)`: `mv` pushed out of what stands in its way.
    /// Returns [`touch`]'s bits. [`Mover::stand`], then [`Mover::clear`]:
    /// a member too far from Kite only does the first.
    pub fn check<W: Bodies + ?Sized>(&self, w: &mut W, volume: Volume, hit: &mut CharHit, mv: &mut V4) -> i32 {
        self.stand(w, hit, *mv);
        self.clear(w, volume, hit, mv)
    }

    /// His body where the move ends, on the ground.
    pub fn stand<W: Bodies + ?Sized>(&self, w: &mut W, hit: &mut CharHit, mv: V4) {
        hit.pos = self.target(w, mv);
        hit.radius = add(self.width, self.now_speed);
    }

    /// The rest of the check, his body stood by [`Mover::stand`].
    ///
    /// Japan's Vol. 1 puts the body on the list or takes it off at every
    /// call, knows no manual mode, and at a wall goes up to it (half the
    /// way, or back when his body is in it) where the others stand still.
    pub fn clear<W: Bodies + ?Sized>(&self, w: &mut W, volume: Volume, hit: &mut CharHit, mv: &mut V4) -> i32 {
        let first = volume.revision() == Revision::InfJp;
        let start = hit.pos;
        if first {
            w.hit_switch(self.who, hit, !self.away && self.dead == 0);
        } else if self.away || self.dead == 4 {
            w.hit_switch(self.who, hit, false);
        }
        let mask = hit.mask;
        if self.manual && !first {
            hit.mask = NOT_THE_PARTY;
        }
        let touched = self.pushed(w, hit, *mv);
        hit.mask = mask;
        let Some((to, mut res)) = touched else {
            if self.wall(w, hit, start).is_some() {
                *mv = VF0;
            }
            return 0;
        };
        *mv = match self.wall(w, hit, to) {
            Some(d) if first => {
                let mut d = sub(d, hit.radius);
                if !le(d, 0) {
                    d = mul(d, HALF);
                }
                let mut v = vsub(to, self.pos);
                v[2] = 0;
                vscale(normalize(v), d)
            }
            Some(_) => VF0,
            None => vsub(to, self.pos),
        };
        if !first {
            let mut end = vadd(self.pos, *mv);
            end[3] = ONE;
            if self.wall(w, hit, end).is_some() {
                *mv = VF0;
            }
        }
        let least = if self.run { F_8 } else { ONE };
        if mv[..2].iter().all(|&v| lt(v, least) && !le(v, neg(least))) {
            res |= touch::STUCK;
        }
        res
    }

    /// The move out of the bodies and the ground around its end, twice
    /// (the second push halved): where it ends, and whether a member was
    /// touched. None when nothing was.
    fn pushed<W: Bodies + ?Sized>(&self, w: &mut W, hit: &mut CharHit, mv: V4) -> Option<(V4, i32)> {
        let member = |w: &mut W| if w.hit_char_type() & 2 != 0 { touch::MEMBER } else { 0 };
        if w.collide(self.who, hit) == 0 {
            return None;
        }
        let mut res = member(w);
        let mut to = self.target(w, vadd(mv, hit.offset));
        hit.pos = to;
        if w.collide(self.who, hit) != 0 {
            res |= member(w);
            let mut again = stood(w, vadd(to, hit.offset));
            again[3] = ONE;
            to = vscale(vadd(to, again), HALF);
            to[3] = ONE;
            to = stood(w, to);
        }
        Some((to, res))
    }

    /// Where the move `mv` ends, on the ground.
    fn target<W: Bodies + ?Sized>(&self, w: &mut W, mv: V4) -> V4 {
        let [x, y, z] = [0, 1, 2].map(|k| add(mv[k], self.pos[k]));
        stood(w, [x, y, z, ONE])
    }

    /// How far the wall between him and `to` is, at his body's height.
    fn wall<W: Bodies + ?Sized>(&self, w: &mut W, hit: &CharHit, to: V4) -> Option<F> {
        let raised = |mut v: V4| {
            v[2] = add(v[2], hit.height);
            v
        };
        let d = w.line(raised(self.pos), raised(to), WALL_MASK, 1);
        (!eq(d, MINUS_ONE)).then_some(d)
    }
}

/// `v` on the ground under it.
fn stood<W: Bodies + ?Sized>(w: &mut W, mut v: V4) -> V4 {
    v[2] = w.land(v, LAND_MASK);
    v
}
