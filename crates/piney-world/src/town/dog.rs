//! Dun Loireag's stray dogs: `ccSetDog` (gcmn 0x00509f30) and `ccDog`
//! (0x00509390, a `ccGimmick`), `npcTbl` rows 141-144 (Johnny, Sal, Lottel,
//! Suzie; `CDOGBOD1.CCS`). Each runs or walks its route of dummies, turns to
//! face Kite when the action button's `NorainuMenu` (44) or Talk affects it
//! (14, 15), walks on at 0, is pushed out by bodies, and raises dust
//! (`effSmoke`) running. The acts are in docs/engine/town02.md.

use std::sync::Arc;

use piney_battle::geom::{get_dirc, get_dirc_chg, set_dirc};
use piney_data::Result;
use piney_data::archive::Archive;
use piney_data::names;
use piney_data::volume::Volume;
use piney_desktop::assets::SceneFile;

use crate::chara::body::{Body, TRALL};
use crate::chara::char::{Char, w2p};
use crate::chara::npc::{self, Core, NpcRow, Stuck};
use crate::ee::{self, F, ONE, V4, from_int, get_dist3d, lt, mul};
use crate::hit::{self, WALL_MASK};
use crate::systems::npcs::NpcCtx;

/// `npcTbl`'s first dog row; the four are 141-144.
pub const ROW: usize = 141;
pub const COUNT: usize = 4;
/// The town they are in (`game.town` 1, Dun Loireag).
pub const TOWN: i32 = 1;

/// `inuAnmTbl` (gcmn 0x005ee180).
pub const ANM: [&str; 4] = [names::ANM_CDG1NUT0, names::ANM_CDG1NUT1, names::ANM_CDG1RUN0, names::ANM_CDG1WAL0];

/// `markPosTbl` (gcmn 0x005ee220): each dog's route, `markerTbl1`-`4`,
/// the town's dummies walked in turn (back to the first after the last).
pub const ROUTES: [&[&str]; COUNT] = [
    &[
        names::DMY_MARKER46,
        names::DMY_MARKER45,
        names::DMY_MARKER44,
        names::DMY_MARKER09,
        names::DMY_MARKER46,
        names::DMY_MARKER67,
        names::DMY_MARKER10,
        names::DMY_MARKER49,
        names::DMY_MARKER67,
    ],
    &[
        names::DMY_MARKER03,
        names::DMY_MARKER06,
        names::DMY_MARKER48,
        names::DMY_MARKER47,
        names::DMY_MARKER08,
        names::DMY_MARKER07,
        names::DMY_MARKER05,
        names::DMY_MARKER04,
    ],
    &[names::DMY_MARKER18, names::DMY_MARKER19, names::DMY_MARKER20],
    &[
        names::DMY_MARKER26,
        names::DMY_MARKER27,
        names::DMY_MARKER28,
        names::DMY_MARKER29,
        names::DMY_MARKER28,
        names::DMY_MARKER27,
    ],
];

/// The dogs' bodies in the character list: [`BODY_ID`] plus the dog's
/// number (the port's keys).
pub const BODY_ID: u32 = 0x200;
/// `bodyHit`: radius 65, height 120.
const RADIUS: F = 0x4282_0000;
const HEIGHT: F = 0x42f0_0000;
/// Walls only nearer Kite than 300.
const NEAR_KITE: F = 0x4396_0000;
/// At the target within 80.
const ARRIVE: F = 0x42a0_0000;
/// A walk's and a run's step.
const WALK: F = 0x3fc0_0000;
const RUN: F = 0x4140_0000;
/// The turn away from a touch.
/// The ground `move` stands the dog on.
const LAND_MASK: u32 = 0x2000_0002;

/// What a dog's frame asks of the rest of the game.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum DogEvent {
    /// `ccSeSetParamInu(param, dog)`: at `pos`, on ground `attribute`
    /// (params 0 and 1 are steps).
    Note { param: u32, pos: V4, attribute: u32 },
    /// `effSmoke(pos, v, 3.0, 10, 1, 512, 32)`: a running step's dust.
    Smoke { pos: V4, v: V4 },
}

/// One dog.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Dog {
    /// Its row, character, `ccEntryObj`, acts (+0x204 `actNum`, +0x210
    /// `actProcess`, the act's step; +0x214 `actCnt`, act 5's count) and
    /// body touch (+0x218 `bodyHitFlag`, +0x21a `bodyHitCnt`).
    pub core: Core,
    /// `inuNum` when it was made: its route.
    pub num: usize,
    /// The route's dummies (+0x228 the one walked to, +0x22c the first,
    /// +0x230 the last one reached), as indices into `route`.
    pub route: Vec<V4>,
    pub cur: usize,
    pub prev: usize,
    /// +0x1e0 the target.
    pub target: V4,
    /// +0x208 `actNumOld`, last frame's act; +0x20c `actChange`, what act
    /// 5 goes on to.
    pub act_old: i32,
    pub act_next: i32,
    /// +0x21c `posCnt` and +0x1f0 `oldPos`: the stuck check.
    pub stuck: Stuck,
    /// What this frame asked for.
    pub events: Vec<DogEvent>,
}

/// The position of dummy `name` in `file`.
fn dummy(file: &SceneFile, name: &str) -> Option<V4> {
    let d = file.ccs.find_object(name).and_then(|o| file.scene.dummies.get(&o))?;
    Some([d.pos.x.to_bits(), d.pos.y.to_bits(), d.pos.z.to_bits(), ONE])
}

impl Dog {
    /// `ccEntryCtrl::entryObject` and `ccDog::ccDog` for dog `num` (row
    /// 141 + `num`) with `body`, on its route through `town_file`'s
    /// dummies; its body onto the character list of `hits`.
    pub fn new(
        row: &NpcRow,
        body: piney_data::keyed::Shared<Body>,
        num: usize,
        town_file: &SceneFile,
        hits: &mut hit::Hits,
    ) -> Option<Dog> {
        let route: Vec<V4> = ROUTES.get(num)?.iter().map(|n| dummy(town_file, n).unwrap_or(ee::VF0)).collect();
        let pos = *route.first()?;
        let target = *route.get(1)?;
        let dirc = [0, 0, get_dirc(pos, target), ONE];
        let mut ch = Char::new(body, ANM[0], pos, dirc, row.height, row.width)?;
        ch.hit = hit::Body {
            pos,
            radius: RADIUS,
            height: HEIGHT,
            mask2: WALL_MASK,
            kind: npc::body_kind(hits.volume),
            id: BODY_ID + num as u32,
            ..hit::Body::default()
        };
        hits.hit_enable(&mut ch.hit);
        let mut core = Core::new(row.clone(), ch);
        core.entry.obj_flag = true;
        core.acts.num = 3;
        Some(Dog {
            core,
            num,
            route,
            cur: 1,
            prev: 0,
            target,
            act_old: 3,
            act_next: -1,
            stuck: Stuck { cnt: 0, old: pos },
            events: Vec::new(),
        })
    }

    fn set_anm(&mut self, k: usize) {
        self.core.ch.set_anim(ANM[k]);
    }

    /// `ccDog::main` (0x00509680) after `routine`.
    pub fn main(&mut self, ctx: &mut NpcCtx) {
        self.core.ch.pos_p = w2p(self.core.ch.pos, ctx.player);
        let face = |d: &mut Dog| {
            let mut z = d.core.ch.dirc[2];
            z = set_dirc(z, d.core.entry.pl_dirc, 64);
            d.core.ch.dirc[2] = z;
        };
        match self.core.acts.num {
            3 | 4 => {
                if self.core.acts.process == 0 {
                    self.set_anm(if self.core.acts.num == 3 { 2 } else { 3 });
                    self.core.acts.process += 1;
                }
                self.walk(ctx);
            }
            1 | 2 => {
                if self.core.acts.process == 0 {
                    self.set_anm(if self.core.acts.num == 1 { 1 } else { 0 });
                    self.core.acts.process += 1;
                }
                face(self);
            }
            5 => match self.core.acts.process {
                0 => {
                    self.set_anm(1);
                    self.core.acts.process += 1;
                    self.core.acts.cnt = 0;
                }
                1 => {
                    if self.core.acts.cnt >= 101 {
                        self.core.acts.process = 2;
                    }
                    self.core.acts.cnt += 1;
                }
                2 if matches!(self.act_next, 3 | 4) => {
                    self.core.acts.num = self.act_next;
                    self.core.acts.process = 0;
                }
                _ => {}
            },
            _ => {}
        }
        self.core.ch.hit.mask2 = if lt(self.core.entry.pl_dist, NEAR_KITE) { WALL_MASK } else { 1 };
        self.core.touch.collide(&mut self.core.ch, ctx.hits, true);
        // _AnimateForward, SetMatrix_PosRotZYX, NoteProcess (inuCheckNote).
        let (_, notes) = self.core.ch.play.forward_notes(&self.core.ch.body.file);
        for (event, param) in notes {
            if !matches!(event, 1 | 2) {
                continue;
            }
            if param != 0 {
                self.events.push(DogEvent::Note {
                    param,
                    pos: self.core.ch.pos,
                    attribute: self.core.ch.hit_attribute,
                });
            }
            if param == 1 {
                self.effect(ctx.rand);
            }
        }
        // ccChar::Draw.
        self.core.ch.fade(ctx.cams, ctx.player);
        self.act_old = self.core.acts.num;
    }

    /// `ccDog::move` (0x00509a80).
    fn walk(&mut self, ctx: &mut NpcCtx) {
        let pos = self.core.ch.pos;
        let dist = get_dist3d(ctx.hits.volume, pos, self.target);
        let mut dir = get_dirc(pos, self.target);
        let s2 = ee::rad2deg(dir);
        let s1 = ee::rad2deg(self.core.ch.dirc[2]);
        let s1 = (i32::from(s1) + get_dirc_chg(s1, s2, 256)) as i16;
        self.core.ch.dirc[2] = ee::deg2rad(s1);
        if ((i32::from(s2 as u16) - i32::from(s1 as u16) + 4096) & 0xffff) < 8192 {
            if !ee::le(dist, ARRIVE) && self.stuck.going() {
                dir = self.core.touch.avoid(dir);
                let v = if self.core.acts.num == 4 { WALK } else { RUN };
                self.core.ch.pos = ee::ahead(self.core.ch.pos, v, dir);
            } else {
                if lt(dist, ARRIVE) {
                    let next = if ctx.rand.rand() & 1 != 0 { 4 } else { 3 };
                    if self.core.acts.num != next {
                        self.core.acts.num = 5;
                        self.act_next = next;
                        self.core.acts.process = 0;
                    }
                    self.prev = self.cur;
                    self.cur += 1;
                    if self.cur >= self.route.len() {
                        self.cur = 0;
                    }
                } else {
                    std::mem::swap(&mut self.cur, &mut self.prev);
                }
                self.target = self.route[self.cur];
                self.stuck.cnt = 0;
            }
        }
        // ccTransPosW2M (no wrap in a town) and the ground.
        let mut p = self.core.ch.pos;
        p[3] = ONE;
        self.core.ch.pos[2] = ctx.hits.land(p, LAND_MASK);
        self.core.ch.hit_attribute = ctx.hits.attribute();
        self.stuck.check(self.core.ch.pos);
    }

    /// `ccDog::effect` (0x0050a2e0): a running step's dust.
    fn effect(&mut self, rand: &mut crate::Rand) {
        if ee::le(self.core.ch.transparency, 0x3d4c_cccd) || self.core.acts.num != 3 {
            return;
        }
        let m = piney_data::vu0::rot_matrix_z(&piney_data::vu0::UNIT, self.core.ch.dirc[2]);
        let p = [self.core.ch.pos[0], self.core.ch.pos[1], self.core.ch.pos[2], ONE];
        let r = rand.rand() % 5;
        let s = mul(0xbf80_0000, 0x4120_0000);
        let y = mul(0x3dcc_cccd, mul(mul(0x3d99_999a, s), from_int(10 - r)));
        let v = ee::apply(&m, [0, y, 0, ONE]);
        self.events.push(DogEvent::Smoke { pos: p, v });
    }

    /// `dogAction` (0x0050a1f0), the dog's `affectFunc`.
    pub fn action(&mut self, cmd: i16) {
        self.core.affect_type = cmd;
        let act = match cmd {
            0 => 4,
            14 => 1,
            15 => 2,
            _ => return,
        };
        self.core.acts.num = act;
        self.core.acts.process = 0;
    }
}

impl Dog {
    /// `ccEntryObj::routine`, then `ccDog::main`.
    pub fn step(&mut self, ctx: &mut NpcCtx) {
        self.events.clear();
        let reach = ctx.cams.reach();
        self.core.entry.routine(ctx.hits.volume, &mut self.core.ch, ctx.player, reach);
        self.main(ctx);
    }
}

/// `ccSetDog` (gcmn 0x00509f30) in town `town` (area 0): the four dogs,
/// in Dun Loireag only; their file `CDOGBOD1.CCS`.
pub fn set_dogs(
    archive: &Arc<Archive>,
    volume: Volume,
    town_file: &SceneFile,
    hits: &mut hit::Hits,
    town: i32,
) -> Result<Vec<Dog>> {
    if town != TOWN {
        return Ok(Vec::new());
    }
    let mut body: Option<piney_data::keyed::Shared<Body>> = None;
    let mut out = Vec::new();
    for num in 0..COUNT {
        let row = NpcRow::of(volume, ROW + num)?;
        let b = match &body {
            Some(b) => b.clone(),
            None => {
                let b = piney_data::keyed::Shared::new(Body::read(archive, &row.stem(), TRALL)?);
                body = Some(b.clone());
                b
            }
        };
        if let Some(d) = Dog::new(&row, b, num, town_file, hits) {
            out.push(d);
        }
    }
    Ok(out)
}
