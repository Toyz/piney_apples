//! Magus (`ccBoss03`, boss03.cpp) and its twelve leaves (`ccBoss03Leaf`,
//! [`leaf`]), as Mutation's gcmn.prg has them (0x0049da20-0x004a7974; names
//! and layouts from Infection's DWARF). `ccBossEntryStart(2)` starts
//! `ccThBoss03`, which news the boss ([`new`]) and runs `MAGUS`'s steps each
//! frame; Mutation's event 115 fights it in the arena of field 3. Each leaf
//! is a `ccBoss` of its own character, lent to Magus's [`Leaves`] for the
//! body's frame; its laser's shocks are [`Laser`], its needles' pass
//! [`Needles`].
//! docs/engine/boss-magus.md.

pub mod leaf;
#[cfg(test)]
mod tests;

use crate::camera::CamId;
use crate::geom::{self, HALF_PI, NEG_HALF_PI, ONE, PI, V4, get_dirc, pi_limit, rand_f};
use piney_data::field::ee;
use piney_data::libm;
use piney_data::names;
use piney_data::tables::combat;
use piney_data::volume::Volume;

use self::leaf::Leaf;
use super::blur::Set;
use super::kyvia::fabs;
use super::systems::wave::Wave;
use super::systems::{BossSystem, Hook, Others, Systems};
use super::{
    AfterImageParams, BaseActs, Boss, BossBase, Cx, EffKind, Fade, Fx, LoopOp, Out, Output, PassMode, Patterns, VF0,
    base_exec_pattern_index, word,
};
use crate::boss::Part;
use crate::param::{SkillParam, cond};
use crate::rules::item;
use crate::rules::skill::SkillCall;

type F = u32;

/// `SelectTarget`'s radius here: 999999.
const FAR: F = 0x4974_23f0;

/// `bossFunc`'s code for Magus, its `bossTbl` row and the leaves'.
pub const CODE: i32 = 2;
pub const ROW: usize = 2;
pub const LEAF_ROW: usize = 11;
/// `slaveNum[0]`: the leaves.
pub const LEAVES: usize = 12;
/// The leaves' objects on the body (`OBJ_ex31leaf`, `OBJ_ex31leaf01`-`11`
/// of x31) and their lights (`OBJ_ex31ligh*`, paired with the leaves in
/// the search's order).
pub const LEAF_OBJS: [&str; LEAVES] = [
    "OBJ_ex31leaf",
    "OBJ_ex31leaf01",
    "OBJ_ex31leaf02",
    "OBJ_ex31leaf03",
    "OBJ_ex31leaf04",
    "OBJ_ex31leaf05",
    "OBJ_ex31leaf06",
    "OBJ_ex31leaf07",
    "OBJ_ex31leaf08",
    "OBJ_ex31leaf09",
    "OBJ_ex31leaf10",
    "OBJ_ex31leaf11",
];
pub const LIGHT_OBJS: [&str; LEAVES] = [
    names::OBJ_EX31LIGH,
    "OBJ_ex31ligh01",
    "OBJ_ex31ligh02",
    "OBJ_ex31ligh03",
    "OBJ_ex31ligh04",
    "OBJ_ex31ligh05",
    "OBJ_ex31ligh06",
    "OBJ_ex31ligh07",
    "OBJ_ex31ligh08",
    "OBJ_ex31ligh09",
    "OBJ_ex31ligh10",
    "OBJ_ex31ligh11",
];
/// The laser's clip, and its objects that are the shocks
/// (`OBJ_ex31les00`-`55`, every fifth).
const LASER_CLIP: &str = names::ANM_EX31ATC2;
pub const SHOCK_OBJS: [&str; LEAVES] = [
    "OBJ_ex31les00",
    "OBJ_ex31les05",
    "OBJ_ex31les10",
    "OBJ_ex31les15",
    "OBJ_ex31les20",
    "OBJ_ex31les25",
    "OBJ_ex31les30",
    "OBJ_ex31les35",
    "OBJ_ex31les40",
    "OBJ_ex31les45",
    "OBJ_ex31les50",
    "OBJ_ex31les55",
];
/// `bossBlur`'s colours: the constructor's and the rise's.
pub const BLUR: u32 = 0x4880_8080;
pub const BLUR_RISE: u32 = 0x6080_8080;

/// Magus's acts (`actNum`, `Think`'s switch at 0x0049fa50).
pub mod act {
    pub const NEUTRAL: i16 = 0;
    pub const DMG0: i16 = 1;
    pub const DMG1: i16 = 2;
    pub const WAVE: i16 = 4;
    pub const DRAIN_ATK: i16 = 5;
    pub const DASH: i16 = 7;
    /// Mutation's: back toward the centre after a stall (0x004a2ec0).
    pub const TO_CENTRE: i16 = 8;
    /// Mutation's: skill 250 under camera 3 (0x004a1c20).
    pub const CAST: i16 = 9;
    pub const DATA_DRAIN: i16 = 11;
    pub const EPITAPH: i16 = 12;
    pub const EPITAPH_WAVE: i16 = 13;
    pub const DIE: i16 = 14;
    pub const ESCAPE: i16 = 16;
    pub const CHASE: i16 = 18;
    pub const LEAF_DROP: i16 = 20;
    pub const WANDER: i16 = 21;
    pub const STOP: i16 = 22;
    pub const LEAF_COUNT_DOWN: i16 = 23;
    pub const LASER: i16 = 25;
    pub const LEAF_GROW: i16 = 26;
    pub const RISE: i16 = 27;
    pub const FALL: i16 = 28;
    pub const RETURN: i16 = 29;
    pub const DESTROY_LEAF: i16 = 30;
    pub const NEEDLE: i16 = 31;
}

/// A spell of three (`@1538` pattern 10's, `@2301` the sixth leaf's), a
/// word past the table's end 0.
fn pick(v: &[i32], k: usize) -> i32 {
    v.get(k).copied().unwrap_or(0)
}

/// `ccBoss03LaserShock` (0x40 bytes) as the rules keep it: the index
/// `SetupLaserShock` gave it, its fade and its count of frames its beam
/// met the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Shock {
    pub index: i32,
    pub transparency: F,
    pub draw: i32,
    pub act_count: i32,
}

/// What Magus shows that the rules do not keep, for the runtime.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Pic {
    /// A particle generator started: which, where, and who keeps it.
    Particles { which: Gen, at: Place, held: Option<Held> },
    /// What the fight does to a generator it keeps.
    Gen { held: Held, op: super::GenOp },
    /// The shocks drawn this frame (`ccBoss03LaserShock::Draw`) whose beams
    /// met the ground: where, at the transparency their `Draw` left.
    Shocks { shocks: Vec<(V4, F)> },
    /// A shock's burst where its beam met the ground: two
    /// `ccParticleExplode` and `effSmokeRock`, turned by `turn`
    /// (`ccRandF(pi)`) about z.
    ShockBurst { at: V4, turn: F },
    /// `ccEnemyEffDust(pos, 30, 4.0)`: a leaf lands.
    Dust { pos: V4 },
}

/// Magus's particle generators, by where the game makes them: a leaf's
/// marker (`ccLeafMark::InitAtOnce`, `g_leafMarkerGen` row 0, ff 0 and 1,
/// texture 102; the second ff 1 and 2 with `gSync`), the grow's charge (`Order(29)`,
/// `g_energyChargeGenerator` row 1, ff 0 and 3, distSW off), a dying
/// leaf's smoke (`DeadEffect`, `g_leafDeadGen`, ff 0, texture 108) and a
/// shock's thunder (`ccBossEffThunderCreate`, `g_thunderGenerator`, ff 0
/// and 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Gen {
    Marker(u8),
    Charge,
    LeafDead,
    Thunder,
}

/// A leaf's generators' rows, by the tables' names.
pub type GenRow = super::GenRow<piney_data::keyed::Name>;

impl Gen {
    pub fn rows(self) -> GenRow {
        let g = |table, row, ff| GenRow { tex: Some(-1), ..GenRow::new(table, row, ff, true) };
        match self {
            Gen::Marker(0) => GenRow { tex: Some(102), ..g("g_leafMarker", 0, &[0, 1]) },
            Gen::Marker(_) => GenRow { g_sync: Some(true), tex: Some(102), ..g("g_leafMarker", 0, &[1, 2]) },
            Gen::Charge => GenRow { dist_sw: false, ..g("g_energyCharge", 1, &[0, 3]) },
            Gen::LeafDead => GenRow { tex: Some(108), ..g("g_leafDead", 0, &[0]) },
            Gen::Thunder => g("g_thunder", 0, &[0, 1]),
        }
    }
}

/// Where a generator stands: its `pos`, or following a leaf's marker
/// (`ccLeafMark` +0xb0, the leaf +0x29420), by the leaf's character.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Place {
    At(V4),
    Marker(usize),
}

/// A member a leaf keeps a generator's pointer in, by its character: its
/// marker's two (+0x294a0, +0x294a4) and its charge (+0x29650).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Held {
    Marker(usize, u8),
    Charge(usize),
}

/// `ccBoss03`'s own members (+0x29350 on, Mutation's offsets: four more
/// words at +0x52720, the rest from `m_blurRad` on 16 bytes later) beside
/// its wave (`m_anmw`), leaves and laser, as its constructor starts them.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Magus {
    pub eff_dead: Option<i32>,
    /// `m_animateDead`: his going, on Japan's Vol. 2.
    pub animate_dead: Fade,
    pub animate_chase: Fade,
    pub act_cnt: i32,
    pub is_neutral_anm: i32,
    pub atk_wait: i32,
    pub prev_rise: F,
    pub laser_flash: i32,
    pub grow_interval: u32,
    pub epitaph: i32,
    /// `m_camID`: 3 while `CalcCamera` flies camera 3.
    pub cam_id: i32,
    pub prepare_explode_all: i32,
    pub dropping: i32,
    pub reserve_laser: i32,
    pub explosion: i32,
    pub dmg_count: i32,
    pub high_drive: i32,
    pub reserve_leaf_drop: i32,
    pub explode_leaf_num: i32,
    pub laser_count: i32,
    /// `m_leafGrowSE` is a voice (not -1): the grow's loop plays.
    pub grow_se: bool,
    /// +0x52720: set when Magus is held or strays in the leaf drop; the
    /// leaves' countdowns wait on it and act 8 clears it.
    pub stuck: i32,
    /// +0x52724: the frames in a row `Move` was pushed out of something.
    pub pushed: i32,
    /// +0x52728: act 9's stage effect (-1 none).
    pub stage_id: i32,
    /// +0x5272c: every leaf fell and went; `OnThinkNeutral` regrows them.
    pub regrow: i32,
    pub blur_rad: F,
    pub blur_scale: F,
    pub no_leaf: i32,
    pub cam_count: i32,
    pub prev_laser: V4,
    pub prev_dirc: V4,
    /// `actPos` (+0x1b0, a `ccBoss` member only Magus uses).
    pub act_pos: V4,
}

impl Default for Magus {
    fn default() -> Magus {
        Magus {
            eff_dead: None,
            animate_dead: Fade { transparency: ONE, ..Fade::default() },
            animate_chase: Fade { transparency: ONE, ..Fade::default() },
            act_cnt: 0,
            is_neutral_anm: 0,
            atk_wait: 0,
            prev_rise: 0,
            laser_flash: -1,
            grow_interval: 0,
            epitaph: 0,
            cam_id: 1,
            prepare_explode_all: 0,
            dropping: 0,
            reserve_laser: 0,
            explosion: 0,
            dmg_count: 100,
            high_drive: 0,
            reserve_leaf_drop: 1,
            explode_leaf_num: 0,
            laser_count: 0,
            grow_se: false,
            stuck: 0,
            pushed: 0,
            stage_id: -1,
            regrow: 0,
            blur_rad: 0,
            blur_scale: 0x3f80_a3d7,
            no_leaf: 0,
            cam_count: 0,
            prev_laser: [0; 4],
            prev_dirc: [0; 4],
            act_pos: [0; 4],
        }
    }
}

/// The twelve leaves (`slaveCtrl[0]`, their characters by slave), each a
/// boss of its own lent out of its character for the body's frame
/// ([`Hook::Lend`] to [`Hook::Return`]; one missing is skipped), and where
/// each hangs on the body (`OBJ_ex31leafNN`'s world place as last posed,
/// which a leaf's `Init` reads; one the model lacks kept).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Leaves {
    pub me: Vec<usize>,
    pub pos: [V4; LEAVES],
    parts: Vec<Part<Leaf>>,
}

impl Leaves {
    /// How many leaves have fallen (`m_bDrop`).
    fn dropped(&self) -> usize {
        self.parts.iter().filter(|p| p.x.drop != 0).count()
    }
}

/// The laser's twelve shocks (`ccBoss03LaserShock`, `m_shockIdx`) and what
/// the frame reads of them off the body as last drawn: their objects'
/// places (`OBJ_ex31les00`-`55`, where the thunder starts) and where each
/// beam meets the ground (`ccHitCheckLM`'s contact, None for -1; until
/// the laser reads them, each under its place).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Laser {
    pub shocks: [Shock; LEAVES],
    pub shock_idx: i32,
    pub shock_pos: [V4; LEAVES],
    pub shock_at: [Option<V4>; LEAVES],
}

impl Default for Laser {
    fn default() -> Laser {
        Laser {
            shocks: [Shock { transparency: ONE, ..Shock::default() }; LEAVES],
            shock_idx: 0,
            shock_pos: [[0; 4]; LEAVES],
            shock_at: [Some(VF0); LEAVES],
        }
    }
}

/// The effect manager's pass over Magus's effects, whose only lives of
/// their own are its needles' ([`Needle`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Needles;

impl BossSystem for Magus {
    fn step(&mut self, hook: Hook, b: &mut BossBase, o: &mut Others, cx: &mut Cx) {
        match hook {
            // The attack's wait counted down where it waits.
            Hook::Early => {
                if matches!(b.act_num, act::RETURN | act::WANDER | act::STOP | act::EPITAPH | act::NEUTRAL) {
                    self.atk_wait = (self.atk_wait - 1).max(0);
                }
            }
            Hook::Think => {
                let ls = o.take::<Leaves>().expect("Magus's def has its leaves");
                let l = o.take::<Laser>().expect("Magus's def has its laser");
                let w = o.take::<Wave>().expect("Magus's def has its wave");
                think(b, self, ls, l, w, cx);
            }
            Hook::Move => mov(b, self, cx),
            Hook::PreDraw => {
                if b.draw_sw != 0 && (b.act_num != act::LASER || b.act_proccess != 1) {
                    b.anm_status = i8::from(b.anm.forward());
                }
            }
            Hook::Late => {
                calc_camera(b, self, cx);
                if b.lock_player != 0 {
                    cx.pp_count_tick();
                }
            }
            Hook::Affect => affect(b, self, cx),
            _ => {}
        }
    }

    /// Its images hidden while it goes to the centre.
    fn draw(&self, b: &BossBase, _all: &Systems, _cx: &mut Cx, out: &mut Output) {
        out.hidden_in_images = b.act_num == act::TO_CENTRE;
    }
}

impl BossSystem for Leaves {
    fn step(&mut self, hook: Hook, b: &mut BossBase, o: &mut Others, cx: &mut Cx) {
        match hook {
            // Where each leaf hangs on the body as last drawn.
            Hook::Early => {
                for (k, name) in LEAF_OBJS.iter().enumerate() {
                    if let Some(p) = cx.field.node(cx.me, name) {
                        self.pos[k] = p;
                    }
                }
            }
            Hook::Lend => self.parts = self.me.iter().filter_map(|&me| Part::take(cx, me)).collect(),
            Hook::Return => {
                for p in std::mem::take(&mut self.parts) {
                    p.put(cx);
                }
            }
            // `Slave()`: each leaf not exited drawn and run.
            Hook::Action => {
                let x = o.take::<Magus>().expect("Magus's def has its own");
                for k in 0..self.parts.len() {
                    if self.parts[k].b.base.exit == 0 {
                        self.parts[k].b.base.draw_sw = 1;
                        leaf::main(self, k, b, x, cx);
                    }
                }
            }
            Hook::Late => {
                for p in &self.parts {
                    cx.scene.chars[p.me].cond[cond::HOLD] = 0;
                }
            }
            _ => {}
        }
    }

    /// The leaves as parts; the dropped leaves' objects and lights
    /// (`m_bDrop`) hidden, unless in the Epitaph (`ccBoss03::PreDrawAnm`
    /// 0x004a0a90 and 0x0049e7f0) or the grow (act 26); act 8's
    /// after-image callback (0x0049e7c0) hides them likewise.
    fn draw(&self, b: &BossBase, all: &Systems, cx: &mut Cx, out: &mut Output) {
        out.parts.extend_from_slice(&self.me);
        let dropped = |c: usize| {
            let leaf = cx.scene.chars[c].foe_state().and_then(|f| f.boss.as_deref());
            leaf.and_then(|l| l.systems.get::<Leaf>()).is_some_and(|l| l.drop != 0)
        };
        let epitaph = all.get::<Magus>().is_some_and(epitaph);
        if !epitaph && b.act_num != act::LEAF_GROW {
            for (k, _) in self.me.iter().enumerate().filter(|&(_, &c)| dropped(c)) {
                out.hidden.extend([LEAF_OBJS[k], LIGHT_OBJS[k]]);
            }
        }
    }
}

impl BossSystem for Laser {
    fn step(&mut self, hook: Hook, b: &mut BossBase, _o: &mut Others, cx: &mut Cx) {
        match hook {
            Hook::Early => read_shocks(b, self, cx),
            // `ccBoss03::PreDrawAnm`'s third step of the laser: the
            // shocks' beams by the clip's frame.
            Hook::PreDraw
                if b.draw_sw != 0 && b.act_num == act::LASER && b.act_proccess == 2 && b.anm.frame() >= 100 =>
            {
                shocks_draw(b, self, cx);
            }
            _ => {}
        }
    }
}

impl BossSystem for Needles {
    fn step(&mut self, hook: Hook, b: &mut BossBase, _o: &mut Others, cx: &mut Cx) {
        if hook == Hook::Pass {
            manager_pass(b, cx);
        }
    }
}

// --- small rules ------------------------------------------------------------------------

/// `ccRandF()` (main 0x001ef330): `ccRand()` over 2^32.
fn rand_unit(cx: &mut Cx) -> F {
    ee::div(ee::from_int(cx.cc.rand()), 0x4f80_0000)
}

/// `CheckEpitaph()` (Mutation's 0x0049e9c0): `m_bEpitaph`.
fn epitaph(x: &Magus) -> bool {
    x.epitaph != 0
}

fn pp_of(cx: &Cx) -> i16 {
    cx.scene.param(cx.me).map_or(0, |p| p.pp)
}

/// `GetMaxPP()` (0x00475540): `bossTbl[base->id].maxPP`.
fn max_pp_of(cx: &Cx) -> i16 {
    let id = usize::try_from(cx.scene.chars[cx.me].id()).unwrap_or(0);
    cx.boss_max_pp(id)
}

fn held(b: &BossBase, cx: &Cx) -> bool {
    b.stop != 0 || cx.scene.chars[cx.me].cond[cond::HOLD] != 0
}

// --- the constructor ------------------------------------------------------------------------

/// `ccBoss03::ccBoss03` (0x0049db40) with its twelve leaves
/// (`ccBoss03Leaf::ccBoss03Leaf`, `SetMaster(this, k)`), whose characters
/// it adds to the scene. The boss is `scene.chars[cx.me]` (`bossTbl` row
/// 2); it stands 500 behind Kite. `center` is the arena's `DMY_center01`.
pub fn new(cx: &mut Cx, kite_pos: V4, kite_dirc: V4, center: V4) -> Boss {
    let me = cx.me;
    let mut b = super::kyvia::plain_boss();
    b.anm_tbl = combat::of(cx.volume()).magus_anims;
    // OffExit, OnDraw, OnBodyHit, OnCheatHP.
    b.exit = 0;
    b.draw_sw = 1;
    b.body_hit_sw = 1;
    b.cheat_hp = 1;
    let mut pos = kite_pos;
    pos[1] = ee::sub(pos[1], 0x43fa_0000);
    cx.scene.chars[me].pos = pos;
    b.dirc = kite_dirc;
    let mut x = Magus { atk_wait: (cx.cc.rand() & 31).abs(), ..Magus::default() };
    let leaves: Vec<usize> = (0..LEAVES).map(|k| leaf::new(cx, k as i32)).collect();
    crate::party::fellow::entry_cmnd(cx.scene, me);
    change_action(&mut b, &mut x, cx, act::NEUTRAL, 3, true);
    // InitCenterPos; InitStageEffect (the stage fader).
    b.center_pos = [center[0], center[1], center[2], ONE];
    b.center_pos_p = super::w2p(cx, b.center_pos);
    b.use_stage_eff = true;
    // The blur (the manager's +4): on, its colour, scale 1.01 (MUT gcmn
    // 0x0049e614).
    for s in [Set::Enable, Set::Abgr(BLUR), Set::Scale(0x3f81_47ae)] {
        cx.out(Out::Blur(s));
    }
    // SetPatternTbl(boss03EpitaphActTbl): its index 0.
    b.pat_index = 0;
    let mut boss = Boss::build(&crate::boss::defs::MAGUS, b);
    let (own, mut o) = boss.systems.split::<Magus>().expect("Magus's def has its own");
    *own = x;
    o.take::<Leaves>().expect("Magus's def has its leaves").me = leaves;
    boss
}

// --- the frame --------------------------------------------------------------------------------

/// Magus's `Move` (Mutation's, 0x0049f400): `ccBoss::Move`, counting the
/// frames in a row the body was pushed out of something.
fn mov(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    let me = cx.me;
    let mut pp = super::w2p(cx, cx.scene.chars[me].pos);
    let spd = b.move_spd;
    if !geom::eq(0, spd) {
        pp[0] = ee::add(pp[0], ee::mul(spd, libm::sinf(b.move_dirc)));
        pp[1] = ee::sub(pp[1], ee::mul(spd, libm::cosf(b.move_dirc)));
    }
    pp = geom::vadd(pp, b.move_vector);
    let mut pos = super::p2w(cx, pp);
    if b.body_hit_sw == 0 {
        x.pushed = 0;
    } else if let Some(mut off) = cx.field.push(cx.me, pos) {
        off[2] = 0;
        pos = geom::vadd(pos, off);
        pp = geom::vadd(pp, off);
        x.pushed += 1;
    } else {
        x.pushed = 0;
    }
    let ch = &mut cx.scene.chars[me];
    ch.pos_p = pp;
    ch.pos = pos;
}

/// What the laser reads of the body as last drawn: the clip one step on
/// from the body's anm (from frame 0 under another clip, as
/// `SetupLaserShock` follows `SetAnm` and a step), each shock's place and
/// where its beam, turned by its leaf of the other parity, meets the land.
fn read_shocks(b: &BossBase, l: &mut Laser, cx: &mut Cx) {
    if b.act_num != act::LASER {
        return;
    }
    let me = cx.me;
    let mut anm = b.anm.clone();
    if anm.clip.as_deref() != Some(LASER_CLIP) {
        anm.set(LASER_CLIP, cx.clips);
    }
    anm.forward();
    let names: [&str; 2 * LEAVES] =
        std::array::from_fn(|k| if k < LEAVES { SHOCK_OBJS[k] } else { LEAF_OBJS[k - LEAVES] });
    let mut found = [None; 2 * LEAVES];
    if !cx.field.clip_entries(me, LASER_CLIP, [anm.time, anm.posed], &names, &mut found) {
        return;
    }
    for k in 0..LEAVES {
        let (Some((a, _)), Some((_, leaf))) = (found[k], found[LEAVES + (k ^ 1)]) else {
            (l.shock_pos[k], l.shock_at[k]) = (VF0, None);
            continue;
        };
        let end = shock_beam(a, &leaf, b.dirc);
        (l.shock_pos[k], l.shock_at[k]) = (a, cx.field.line(a, end, 0x2000_0000));
    }
}

/// The shocks' beams in the laser's third step (`ccBoss03::PreDrawAnm`
/// 0x004a08c0), by the clip's frame: asked before their bursts, with
/// what their draws leave.
fn shocks_draw(b: &BossBase, l: &mut Laser, cx: &mut Cx) {
    let n = (((b.anm.frame() - 100) as u32 / 15) * 2).min(11) as usize;
    let at = cx.out.len();
    cx.out(Pic::Shocks { shocks: Vec::new() });
    for k in 0..=n {
        shock_draw(l, k, cx);
    }
    let shocks = (0..=n).filter_map(|k| Some((l.shock_at[k]?, l.shocks[k].transparency))).collect();
    cx.out[at] = Pic::Shocks { shocks }.into();
}

/// `ccBoss03LaserShock::Draw` (0x004a7630) as far as the rules go
/// ([`Shock::draw`]), its burst shown.
fn shock_draw(l: &mut Laser, k: usize, cx: &mut Cx) {
    if let Some(turn) = l.shocks[k].draw(l.shock_at[k].is_some(), cx.cc)
        && let Some(at) = l.shock_at[k]
    {
        cx.out(Pic::ShockBurst { at, turn });
    }
}

impl Shock {
    /// One `Draw` (0x004a7630) whose beam met the ground (`hit`) or not:
    /// met, its fade 0.01, and every sixth for shocks 0, 3, 6, 9 a burst
    /// turned by a `ccRandF(pi)`, returned. `draw` is 1 once faded out.
    pub fn draw(&mut self, hit: bool, cc: &mut dyn crate::rand::Rng) -> Option<F> {
        let mut done = 0;
        let mut burst = None;
        if hit {
            self.transparency = ee::sub(self.transparency, 0x3c23_d70a);
            if ee::lt(self.transparency, 0) {
                done = 1;
                self.transparency = 0;
            }
            let c = self.act_count;
            self.act_count = c + 1;
            if c == 5 && self.index % 3 == 0 {
                burst = Some(rand_f(cc, PI));
                self.act_count = 0;
            }
        }
        self.draw = done;
        burst
    }
}

/// `ccBossEffManager::Draw`'s pass over Magus's effects: a needle steps
/// its own life ([`Needle`]), the others theirs.
fn manager_pass(b: &mut BossBase, cx: &mut Cx) {
    b.effect_pass(PassMode::ClearOnly, |_, _, _, fx| {
        let Fx::Needle(n) = fx else { return true };
        if let Some(se) = n.draw() {
            cx.out(Out::Se3d { se, pos: n.pos });
        }
        !n.done
    });
}

/// `ccBoss03LaserShock::Draw`'s beam (0x004a7630): from the shock's
/// object at `a`, 2000 down turned by its leaf's local matrix `leaf`
/// (`sceVu0RotMatrix` by Magus's turn `dirc`); the end the line test
/// (`ccHitCheckLM(a, end, 0x20000000)`) runs to.
pub fn shock_beam(a: V4, leaf: &geom::M4, dirc: V4) -> V4 {
    let mut down = a;
    down[2] = ee::sub(down[2], 0x44fa_0000);
    let d = geom::vsub(down, a);
    let m = geom::rot_matrix(leaf, dirc);
    geom::vadd(geom::apply(&m, d), a)
}

/// `ccBossEffNeedle` (MUT gcmn 0x00481180, `Draw` 0x004814d0): its
/// needles grow in, hold, and fade; three `ccRandF(pi)` a needle when made.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Needle {
    pub pos: V4,
    /// Each needle's turn (x, y, z; `ccRandF(pi)` each).
    pub rots: Vec<V4>,
    /// The transparency and scale the last `Draw` drew them at (before
    /// its step), and the `Draw`s so far.
    pub shown: (F, F),
    pub draws: u32,
    pub scale: F,
    pub scale_spd: F,
    pub alpha: F,
    pub alpha_spd: F,
    pub hold: F,
    pub fade_spd: F,
    pub state: i32,
    pub done: bool,
}

impl Needle {
    /// `ccBossEffNeedleCreate(pos, scale, speed, alpha, n, t0, t1, t2)`:
    /// `n` needles turned at random.
    pub fn new(
        cc: &mut dyn crate::rand::Rng,
        pos: V4,
        [scale, speed, alpha]: [F; 3],
        n: i32,
        [t0, t1]: [i32; 2],
    ) -> Needle {
        let rots = (0..n).map(|_| [rand_f(cc, PI), rand_f(cc, PI), rand_f(cc, PI), ONE]).collect();
        Needle {
            pos,
            rots,
            shown: (alpha, scale),
            draws: 0,
            scale,
            scale_spd: speed,
            alpha,
            alpha_spd: ee::div(ee::sub(ONE, alpha), ee::from_int(t0)),
            hold: ee::from_int(t1),
            fade_spd: ee::div(0xbf80_0000, ee::from_int(t1)),
            state: 0,
            done: false,
        }
    }

    /// One `Draw`: the sound it plays, if any.
    pub fn draw(&mut self) -> Option<i32> {
        self.shown = (self.alpha, self.scale);
        self.draws += 1;
        let mut se = None;
        let mut hold = ee::to_int(self.hold) as i16;
        let mut a = self.alpha;
        match self.state {
            0 => {
                self.scale = ee::add(self.scale, self.scale_spd);
                a = ee::add(a, self.alpha_spd);
                if !ee::lt(a, ONE) {
                    se = Some(231);
                    a = ONE;
                    self.state += 1;
                }
            }
            1 => {
                // `hold-- > 0` holds on: the old value compared.
                let old = hold;
                hold -= 1;
                if old <= 0 {
                    self.state += 1;
                }
            }
            2 => {
                self.scale = ee::sub(self.scale, self.scale_spd);
                a = ee::add(a, self.fade_spd);
                if ee::le(a, 0) {
                    self.done = true;
                }
            }
            _ => {}
        }
        self.alpha = a;
        self.hold = ee::from_int(i32::from(hold));
        se
    }
}

// --- ChangeAction and the patterns ----------------------------------------------------------------

/// `ccBoss03::ChangeAction(n, forbid, af)` (0x004a0110): the clip set
/// unless the laser's (it sets its own), and the neutral clip noted.
fn change_action(b: &mut BossBase, x: &mut Magus, cx: &mut Cx, n: i16, forbid: i16, af: bool) {
    let ok = match forbid {
        0 => b.act_forbid == 0,
        1 => {
            b.act_forbid = 0;
            true
        }
        2 | 3 => {
            b.act_forbid = forbid as i8;
            true
        }
        _ => false,
    };
    if !ok {
        return;
    }
    b.act_num = n;
    b.act_proccess = 0;
    b.act_count = 0;
    if !af || n == act::LASER {
        return;
    }
    let Some(Some(clip)) = usize::try_from(n).ok().and_then(|k| b.anm_tbl.get(k)).cloned() else { return };
    b.anm.set(clip, cx.clips);
    // SetupLeafObjPtr unless drained: the body's leaves found anew (every
    // clip of Magus's has them).
    if n == act::NEUTRAL {
        x.is_neutral_anm = 1;
    } else if n != act::EPITAPH {
        x.is_neutral_anm = 0;
    }
}

impl Patterns for Magus {
    const ACTS: BaseActs = BaseActs { dash_w: 0, still_w: 0x3f80_0000 };

    fn words(&self, _b: &BossBase, v: Volume) -> &'static [i32] {
        combat::of(v).magus_epitaph
    }

    fn epitaph(&self, _b: &BossBase) -> bool {
        epitaph(self)
    }

    fn change_action(&mut self, b: &mut BossBase, cx: &mut Cx, n: i16, forbid: i16, af: bool) {
        change_action(b, self, cx, n, forbid, af);
    }

    /// `ccBoss03::ExecPatternIndex(tbl, i)` (0x0049fd30), falling back on
    /// `ccBoss::ExecPatternIndex` (0x00472470): the next index. Its words 9
    /// and 10 read their target type from `patTbl`, not `tbl`.
    fn exec_pattern_index(&mut self, b: &mut BossBase, cx: &mut Cx, tbl: &[i32], i: i32) -> i32 {
        let x = self;
        let mut orig = i;
        let mut s0 = i;
        let mut pat = word(tbl, i);
        s0 += 1;
        if pat == -1 {
            s0 = 1;
            orig = 1;
            pat = word(tbl, 0);
        }
        b.pat_num = pat;
        let me = cx.me;
        match pat {
            14 => change_action(b, x, cx, act::CAST, 3, true),
            2 => {
                b.stop_time = word(tbl, s0);
                s0 += 1;
                b.stop_counter = 0;
                change_action(b, x, cx, act::EPITAPH, 3, true);
            }
            1 => {
                let n = if epitaph(x) { act::EPITAPH_WAVE } else { act::WAVE };
                change_action(b, x, cx, n, 3, true);
            }
            9..=11 => {
                let pat_tbl = combat::of(cx.volume()).magus_epitaph;
                if pat != 11 {
                    let ty = word(pat_tbl, s0);
                    s0 += 1;
                    let t = b.select_target(cx, ty, FAR);
                    cx.scene.chars[me].target_char = t;
                }
                if !cx.target_ok(cx.scene.chars[me].target_char) {
                    let t = b.select_target(cx, 3, FAR);
                    cx.scene.chars[me].target_char = t;
                    if !cx.target_ok(t) {
                        x.exec_pattern(b, cx, 2, 30);
                        return orig;
                    }
                }
                b.calc_target_info(cx);
                let sid = if pat == 10 {
                    let k = (cx.cc.rand() % 3).unsigned_abs() as usize;
                    pick(combat::of(cx.volume()).magus_skills, k)
                } else {
                    let s = word(pat_tbl, s0);
                    s0 += 1;
                    s
                };
                if let Some(tp) = cx.scene.chars[me].target_char
                    && let Some(s) =
                        item::item_skill_compel(cx.t, cx.scene, SkillCall::item(me, tp, sid, 1), false, cx.rand)
                {
                    cx.out(Out::Skill(tp, s));
                }
                x.exec_pattern(b, cx, 2, -2);
            }
            _ => return base_exec_pattern_index(x, b, cx, tbl, orig),
        }
        s0
    }
}

// --- Think ----------------------------------------------------------------------------------

/// `ccBoss03::Think` (0x0049fa50).
fn think(b: &mut BossBase, x: &mut Magus, ls: &mut Leaves, l: &mut Laser, w: &mut Wave, cx: &mut Cx) {
    match b.act_num {
        act::NEUTRAL => on_neutral(b, x, ls, cx),
        act::WAVE => on_wave(b, x, w, cx),
        act::DRAIN_ATK => on_drain_atk(b, x, cx),
        act::DASH => on_dash(b, x, cx),
        act::TO_CENTRE => on_to_centre(b, x, cx),
        act::CAST => on_cast(b, x, cx),
        act::DATA_DRAIN => on_data_drain(b, x, ls, cx),
        act::EPITAPH => on_epitaph(b, x, cx),
        act::EPITAPH_WAVE => on_epitaph_wave(b, x, w, cx),
        act::DIE => on_die(b, x, cx),
        act::ESCAPE => on_escape(b, x, cx),
        act::CHASE => on_chase(b, x, cx),
        act::LEAF_DROP => on_leaf_drop(b, x, ls, cx),
        act::WANDER => on_wander(b, x, cx),
        act::STOP => on_stop(b, x, cx),
        act::LEAF_COUNT_DOWN => on_leaf_count_down(b, x, ls, cx),
        act::LASER => on_laser(b, x, l, cx),
        act::LEAF_GROW => on_leaf_grow(b, x, ls, cx),
        act::RISE => on_rise(b, x, ls, cx),
        act::FALL => on_fall(b, x, ls, cx),
        act::RETURN => on_return(b, x, cx),
        act::DESTROY_LEAF => on_destroy_leaf(b, x, ls, cx),
        act::NEEDLE => on_needle(b, x, cx),
        _ => {}
    }
}

/// `OnThinkNeutral` (0x004a0d50): the next attack by the reserves' flags.
fn on_neutral(b: &mut BossBase, x: &mut Magus, ls: &mut Leaves, cx: &mut Cx) {
    let me = cx.me;
    b.move_spd = 0;
    b.move_vector = VF0;
    b.dirc[2] = geom::set_dirc(b.dirc[2], b.target_dirc, 256);
    let c = b.act_count;
    b.act_count += 1;
    if c == 0 {
        x.atk_wait = (cx.cc.rand() & 61).abs();
    }
    b.move_spd = 0;
    let t = b.select_target(cx, 0, FAR);
    cx.scene.chars[me].target_char = t;
    if t.is_none() {
        if x.prepare_explode_all != 0 {
            for k in 0..ls.parts.len() {
                leaf::order(ls, k, 27, b, x, cx);
            }
        }
        return;
    }
    b.calc_target_info(cx);
    if x.dmg_count == 0 {
        change_action(b, x, cx, act::NEEDLE, 3, true);
        x.dmg_count = (cx.cc.rand() & 31) + 50;
        return;
    }
    if x.regrow != 0 {
        x.regrow = 0;
        change_action(b, x, cx, act::LEAF_GROW, 3, true);
        return;
    }
    if x.prepare_explode_all != 0 {
        change_action(b, x, cx, act::RISE, 3, true);
        x.prepare_explode_all = 0;
        return;
    }
    if x.dropping != 0 {
        change_action(b, x, cx, act::LEAF_DROP, 3, true);
        return;
    }
    if x.reserve_laser != 0 {
        if ls.dropped() != 0 {
            change_action(b, x, cx, act::DESTROY_LEAF, 3, true);
            return;
        }
        if x.high_drive != 0 && x.laser_count > 0 {
            change_action(b, x, cx, act::DRAIN_ATK, 3, true);
            x.laser_count = 0;
        } else {
            change_action(b, x, cx, act::LASER, 3, true);
            x.laser_count += 1;
        }
        x.reserve_laser = 0;
        x.reserve_leaf_drop = 1;
        return;
    }
    if x.reserve_leaf_drop != 0 {
        if ls.dropped() == LEAVES {
            if max_pp_of(cx) >> 2 < pp_of(cx) {
                x.reserve_laser = 1;
            } else {
                x.reserve_leaf_drop = 1;
            }
            change_action(b, x, cx, act::LEAF_GROW, 3, true);
            return;
        }
        x.reserve_leaf_drop = 0;
        change_action(b, x, cx, act::LEAF_DROP, 3, true);
        return;
    }
    x.reserve_leaf_drop = 1;
    change_action(b, x, cx, act::LEAF_DROP, 3, true);
}

/// `OnThinkEpitaph` (0x004a1310): the drained neutral, its wait and the
/// next pattern.
fn on_epitaph(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    let me = cx.me;
    b.act_count += 1;
    b.move_spd = 0;
    b.move_vector = VF0;
    b.dirc[2] = geom::set_dirc(b.dirc[2], b.target_dirc, 256);
    if !b.wait_over(cx) {
        return;
    }
    let t = b.select_target(cx, 0, FAR);
    cx.scene.chars[me].target_char = t;
    if !cx.valid(t) {
        return;
    }
    b.calc_target_info(cx);
    x.change_next_pattern(b, cx);
}

/// `OnThinkDataDrain` (0x004a1470): drained; the leaves go.
fn on_data_drain(b: &mut BossBase, x: &mut Magus, ls: &mut Leaves, cx: &mut Cx) {
    b.cheat_hp = 0;
    x.epitaph = 1;
    change_action(b, x, cx, act::EPITAPH, 3, true);
    b.move_spd = 0;
    for k in 0..ls.parts.len() {
        leaf::order(ls, k, 27, b, x, cx);
    }
}

/// `OnThinkChase` (0x004a1530).
fn on_chase(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    let me = cx.me;
    let c = b.act_count;
    b.act_count += 1;
    match b.act_proccess {
        0 => {
            b.spd_up(0x4316_0000, 0x4316_0000);
            b.erase_cmnd_target(cx);
            cx.cursor(true);
            x.animate_chase.set(b.transparency, 0x3f00_0000, 0x4170_0000);
            cx.se3d(229);
            b.act_proccess += 1;
            return;
        }
        1 => {
            if c & 3 == 3 {
                cx.after_image(AfterImageParams::PLAIN);
                if c == 6 {
                    cx.se3d(57);
                }
            }
            let t = cx.scene.chars[me].target_char;
            let mut end = false;
            if cx.valid(t) {
                b.move_dirc = b.target_dirc;
                if ee::lt(b.target_dist, 0x4316_0000) {
                    x.change_next_pattern(b, cx);
                    end = true;
                }
            } else {
                let t = b.select_target(cx, 0, FAR);
                cx.scene.chars[me].target_char = t;
                if !cx.valid(t) {
                    x.exec_pattern(b, cx, 2, -1);
                    end = true;
                } else {
                    b.calc_target_info(cx);
                }
            }
            if !end {
                if c >= 120 {
                    b.act_proccess += 1;
                }
                b.dirc[2] = b.move_dirc;
                x.animate_chase.animate();
                b.set_transparency = x.animate_chase.transparency;
                return;
            }
        }
        2 => {}
        _ => return,
    }
    b.set_transparency = ONE;
    b.entry_cmnd_target(cx);
    cx.cursor(false);
}

/// `OnThinkEpitaphWave` (0x004a17d0): the drained wave, row 12 at 60.
fn on_epitaph_wave(b: &mut BossBase, x: &mut Magus, w: &mut Wave, cx: &mut Cx) {
    match b.act_proccess {
        0 => {
            w.anm.set(super::ANM_WAVE, cx.clips);
            b.act_proccess += 1;
            cx.se3d(223);
        }
        1 => {
            let c = b.act_count;
            b.act_count += 1;
            if c == 60 {
                let pos = cx.pos();
                b.skill_damage(cx, None, Some(pos), 12);
            }
            if b.anm.frame() == 30 {
                cx.se3d(224);
            }
            if b.act_count >= 35 {
                if b.act_count == 36 {
                    b.effect(cx, EffKind::WaveShock);
                    cx.out(Out::Flash { t: 15, colour: 0x80e0_ffff });
                }
                let pos = cx.pos();
                cx.camera_shake(pos, [2, 2, 3, 2]);
                let done = w.anm.forward();
                w.anm.speed = 512;
                cx.out(Out::DrawWave);
                if done && b.anm_status != 0 {
                    change_action(b, x, cx, act::EPITAPH, 3, true);
                }
            }
        }
        _ => {}
    }
    b.spd_down(0, 0x40a0_0000);
}

/// `OnThinkDataDrainAtk` (0x004a1a50): a member drained through menu 74
/// (stream 46).
fn on_drain_atk(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    let me = cx.me;
    match b.act_proccess {
        0 => {
            let t = b.select_target(cx, 0, FAR);
            cx.scene.chars[me].target_char = t;
            if !cx.target_ok(t) {
                change_action(b, x, cx, act::NEUTRAL, 3, true);
                return;
            }
            b.calc_target_info(cx);
            b.lock_player(cx, false);
            let id = t.map_or(-1, |t| i32::from(cx.scene.chars[t].id()));
            let slot = cx.party.slot_of(id);
            cx.out(Out::StreamMenu { stream: 46, mask: 1 << slot });
            b.act_proccess += 1;
        }
        1 if cx.env.menu_type == -1 => {
            let t = cx.scene.chars[me].target_char;
            if let Some(tp) = t
                && cx.valid(t)
            {
                cx.affect(tp, 13, 0);
            }
            b.unlock_player(cx);
            change_action(b, x, cx, act::NEUTRAL, 3, true);
        }
        _ => {}
    }
}

/// Mutation's act 9 (0x004a1c20): the stage darkened, camera 3 on the
/// target, skill 250 at frame 15, the stage back at 90, camera 1 at 15.
fn on_cast(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    let me = cx.me;
    let c = b.act_count;
    b.act_count += 1;
    match b.act_proccess {
        0 => {
            let t = b.select_target(cx, 0, FAR);
            cx.scene.chars[me].target_char = t;
            if !cx.target_ok(t) {
                x.exec_pattern(b, cx, 2, -1);
                return;
            }
            b.calc_target_info(cx);
            x.stage_id = b.begin_stage_effect(cx, 0x6400_0000, [15, 15, 3000]);
            b.lock_player(cx, true);
            b.erase_cmnd_target(cx);
            cx.cursor(true);
            let view = [b.target_pos[0], b.target_pos[1], 0x4348_0000, b.target_pos[3]];
            let m = geom::rot_matrix_z(&geom::UNIT, NEG_HALF_PI);
            let m = geom::rot_matrix_x(&m, 0);
            let m = geom::rot_matrix_y(&m, 0);
            let m = geom::rot_matrix_z(&m, b.target_dirc);
            let v = geom::apply(&m, [0x447a_0000, 0, 0, ONE]);
            let p = geom::vadd(v, super::w2p(cx, view));
            let eye = super::p2w(cx, p);
            cx.cams().change(CamId::Event);
            cx.cams().cam_mut(CamId::Event).pos = eye;
            cx.cams().cam_mut(CamId::Event).view = view;
            b.act_proccess += 1;
        }
        1 if c == 15 => {
            // The flag is a3 as the frame left it (not set here): 1, cast
            // through Magus (the harness measures it).
            if let Some(tp) = cx.scene.chars[me].target_char
                && let Some(s) =
                    item::item_skill_request(cx.t, cx.scene, SkillCall::item(me, tp, 250, 1), false, cx.rand)
            {
                cx.out(Out::Skill(tp, s));
            }
            b.act_count = 0;
            b.act_proccess += 1;
        }
        2 if c == 90 => {
            let id = std::mem::replace(&mut x.stage_id, -1);
            b.end_stage_effect(cx, id, 0x6400_0000, 15);
            b.act_count = 0;
            b.act_proccess += 1;
        }
        3 if c == 15 => {
            b.entry_cmnd_target(cx);
            cx.cursor(false);
            b.unlock_player(cx);
            cx.cams().change(CamId::Field);
            x.change_next_pattern(b, cx);
        }
        _ => {}
    }
}

/// `OnThinkNeedle` (0x004a1f80): needles out of the ground 465 ahead,
/// boss skill 11 there two frames on.
fn on_needle(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    let me = cx.me;
    let m = geom::trans_matrix(&geom::UNIT, [0, 0xc3e8_8000, 0x4348_0000, ONE]);
    let m = geom::rot_matrix_z(&m, b.dirc[2]);
    let m = geom::trans_matrix(&m, cx.scene.chars[me].pos_p);
    let p = geom::apply(&m, [0, 0, 0, ONE]);
    let at = super::p2w(cx, p);
    match b.act_proccess {
        0 => {
            if !cx.valid(cx.scene.chars[me].target_char) {
                let t = b.select_target(cx, 0, FAR);
                cx.scene.chars[me].target_char = t;
                if t.is_none() {
                    change_action(b, x, cx, act::NEUTRAL, 3, false);
                    return;
                }
            }
            b.act_proccess += 1;
        }
        1 => {
            let c = b.act_count;
            b.act_count += 1;
            if c >= 21 {
                let n = Needle::new(cx.cc, at, [0, 0x4248_0000, 0x3e99_999a], 128, [3, 15]);
                let dirc = b.dirc;
                b.make_fx(cx, EffKind::Needle { n: 128 }, n, at, dirc);
                b.act_proccess += 1;
                b.act_count = 0;
            }
        }
        2 => {
            let c = b.act_count;
            b.act_count += 1;
            if c == 2 {
                b.skill_damage(cx, None, Some(at), 11);
            }
            if b.act_count >= 35 {
                change_action(b, x, cx, act::NEUTRAL, 3, true);
            }
        }
        _ => {}
    }
}

/// `OnThinkDie` (0x004a2200): the dead effect, then exit once it ends. On
/// Japan's Vol. 2 he fades out over 30 frames before he goes.
fn on_die(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    match b.act_proccess {
        0 => {
            crate::party::fellow::delete_cmnd(cx.scene, cx.me);
            cx.out(Out::DeleteCmnd);
            b.move_spd = 0;
            b.move_vector = VF0;
            x.eff_dead = Some(b.begin_dead_effect(cx, 0x451c_4000, 0x451c_4000));
            if cx.early() {
                x.animate_dead.set(ONE, 0, 0x41f0_0000);
            }
            b.act_proccess += 1;
        }
        1 if x.eff_dead.is_some() && !b.effects.enabled(x.eff_dead) => {
            x.eff_dead = None;
            b.act_proccess += 1;
            if !cx.early() {
                b.exit = 1;
            }
        }
        2 if cx.early() => {
            b.transparency = x.animate_dead.transparency;
            b.set_transparency = x.animate_dead.transparency;
            if x.animate_dead.animate() {
                b.exit = 1;
            }
        }
        _ => {}
    }
}

/// `ccBoss::IsValidArea(p)` (0x00473800): the world place's x and y each
/// under the centre's plus 2500 (a sign lost to `fabs`).
fn valid_area(b: &BossBase, cx: &Cx, p: V4) -> bool {
    let w = super::p2w(cx, p);
    let lx = ee::sub(ee::add(0x453b_8000, b.center_pos[0]), 0x43fa_0000);
    let ly = ee::sub(ee::add(0x453b_8000, b.center_pos[1]), 0x43fa_0000);
    ee::lt(fabs(w[0]), lx) && ee::lt(fabs(w[1]), ly)
}

/// `OnThinkReturn` (0x004a2300): back to within 100 of the centre, then
/// stop.
fn on_return(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    b.spd_up(0x4120_0000, 0x4120_0000);
    if held(b, cx) {
        b.move_spd = 0;
        return;
    }
    let pp = cx.scene.chars[cx.me].pos_p;
    if !valid_area(b, cx, pp) {
        b.move_dirc = b.center_dirc;
    } else if ee::le(b.center_dist, 0x42c8_0000) {
        b.stop_time = 0;
        b.stop_counter = 0;
        change_action(b, x, cx, act::STOP, 3, true);
    }
    b.dirc[2] = geom::set_dirc(b.dirc[2], b.move_dirc, 256);
}

/// `OnThinkStop` (0x004a2420): the stop time down, then back to neutral at
/// the clip's start.
fn on_stop(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    b.move_spd = 0;
    b.move_vector = VF0;
    if b.stop_time != 0 {
        b.stop_time -= 1;
    }
    if b.stop_time != 0 || b.anm.frame() != 0 {
        return;
    }
    if epitaph(x) {
        change_action(b, x, cx, act::EPITAPH, 3, true);
    } else {
        change_action(b, x, cx, act::NEUTRAL, 3, true);
    }
    b.stop_time = 0;
    b.stop_counter = 0;
}

/// `OnThinkWander` (0x004a2540).
fn on_wander(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    b.spd_up(0x4120_0000, 0x4120_0000);
    if held(b, cx) {
        b.move_spd = 0;
        return;
    }
    let pp = cx.scene.chars[cx.me].pos_p;
    if !valid_area(b, cx, pp) {
        if epitaph(x) {
            x.change_next_pattern(b, cx);
        } else {
            change_action(b, x, cx, act::RETURN, 3, true);
        }
        return;
    }
    let c = b.act_count;
    b.act_count += 1;
    if c == 0 {
        let r = rand_unit(cx);
        b.move_dirc = pi_limit(ee::add(b.center_dirc, r));
        b.act_proccess = ((cx.cc.rand() & 31) + 90) as i16;
    }
    if b.act_count < b.act_proccess {
        b.dirc[2] = geom::set_dirc(b.dirc[2], b.move_dirc, 256);
        return;
    }
    b.move_spd = 0;
    if epitaph(x) {
        x.change_next_pattern(b, cx);
        return;
    }
    b.stop_time = 0;
    b.stop_counter = 0;
    change_action(b, x, cx, act::STOP, 3, true);
}

/// `OnThinkDash` (0x004a27a0): to `dashPos` at 50, off the targets.
fn on_dash(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    let me = cx.me;
    b.spd_up(0x4248_0000, 0x4248_0000);
    match b.act_proccess {
        0 | 1 => {
            if b.act_proccess == 0 {
                b.erase_cmnd_target(cx);
                cx.cursor(true);
                b.act_proccess += 1;
                cx.se3d(229);
            }
            if b.act_count & 3 == 3 {
                cx.after_image(AfterImageParams::PLAIN);
                if b.act_count == 6 {
                    cx.se3d(57);
                }
            }
            if b.act_count >= 121 {
                b.act_proccess += 1;
                return;
            }
            let p = super::w2p(cx, b.dash_pos);
            let pp = cx.scene.chars[me].pos_p;
            b.move_dirc = get_dirc(pp, p);
            if ee::lt(super::dist(cx, pp, p), 0x42c8_0000) {
                b.act_proccess += 1;
            }
            b.dirc[2] = b.move_dirc;
            b.act_count += 1;
        }
        2 => {
            b.entry_cmnd_target(cx);
            cx.cursor(false);
            x.change_next_pattern(b, cx);
            b.set_transparency = ONE;
        }
        _ => {}
    }
}

/// `OnThinkEscape` (0x004a2990): 120 frames off at 30, its heading
/// swinging every 32; it turns `moveDirc` toward `dirc.x` (0) each frame.
fn on_escape(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    let c = b.act_count;
    b.act_count += 1;
    if c >= 121 {
        b.entry_cmnd_target(cx);
        cx.cursor(false);
        x.change_next_pattern(b, cx);
        return;
    }
    b.move_spd = 0x41f0_0000;
    if held(b, cx) {
        b.move_spd = 0;
        return;
    }
    if c == 0 {
        let r = rand_f(cx.cc, PI);
        let d = ee::add(b.center_dirc, r);
        b.move_dirc = d;
        b.act_dirc[0] = d;
        b.act_dirc[2] = d;
        b.move_dirc = geom::pi_limit(d);
        x.act_pos = cx.pos();
    }
    if c & 31 == 31 {
        b.act_proccess ^= 1;
        let f =
            if b.act_proccess != 0 { ee::add(0x3f06_0a92, b.act_dirc[2]) } else { ee::sub(b.act_dirc[2], 0x3f06_0a92) };
        b.act_dirc[0] = geom::pi_limit(f);
    }
    b.move_dirc = geom::set_dirc(b.move_dirc, b.dirc[0], 512);
    let pp = cx.scene.chars[cx.me].pos_p;
    if !valid_area(b, cx, pp) {
        x.change_next_pattern(b, cx);
        return;
    }
    b.dirc[2] = b.move_dirc;
}

/// `OnThinkWave` (0x004a2c40): SEs at 0 and 30, the wave at 35, boss
/// skill 12 25 frames on.
fn on_wave(b: &mut BossBase, x: &mut Magus, w: &mut Wave, cx: &mut Cx) {
    match b.act_proccess {
        0 => {
            let c = b.act_count;
            b.act_count += 1;
            if c == 0 {
                cx.se3d(223);
            } else if b.act_count == 30 {
                cx.se3d(224);
            }
            if b.act_count == 35 {
                w.anm.set(super::ANM_WAVE, cx.clips);
                b.act_count = 0;
                b.act_proccess += 1;
                cx.out(Out::Flash { t: 15, colour: 0x80e0_ffff });
                b.effect(cx, EffKind::WaveShock);
            }
        }
        1 => {
            let c = b.act_count;
            b.act_count += 1;
            if c == 25 {
                let pos = cx.pos();
                b.skill_damage(cx, None, Some(pos), 12);
            }
            let pos = cx.pos();
            cx.camera_shake(pos, [2, 2, 3, 2]);
            w.anm.speed = 512;
            let done = w.anm.forward();
            cx.out(Out::DrawWave);
            if b.anm_status != 0 && done {
                change_action(b, x, cx, act::NEUTRAL, 3, true);
            }
        }
        _ => {}
    }
    b.spd_down(0, 0x40a0_0000);
}

/// Mutation's act 8 (0x004a2ec0): off the targets and body hit, 100 a
/// frame toward the centre until 1500 from where it began.
fn on_to_centre(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    let me = cx.me;
    b.dirc[2] = b.move_dirc;
    match b.act_proccess {
        0 => {
            b.erase_cmnd_target(cx);
            cx.cursor(true);
            b.body_hit_sw = 0;
            b.move_dirc = b.center_dirc;
            b.move_spd = 0x42c8_0000;
            x.act_pos = cx.pos();
            b.act_proccess += 1;
        }
        1 => {
            let c = b.act_count;
            b.act_count += 1;
            if c & 3 == 0 {
                cx.after_image(AfterImageParams::ENTRY);
            }
            let from = super::w2p(cx, x.act_pos);
            if !ee::le(super::dist(cx, from, cx.scene.chars[me].pos_p), 0x44bb_8000) {
                b.act_proccess += 1;
            }
        }
        2 => {
            b.entry_cmnd_target(cx);
            cx.cursor(false);
            b.body_hit_sw = 1;
            x.stuck = 0;
            if epitaph(x) {
                change_action(b, x, cx, act::EPITAPH, 3, true);
            } else {
                change_action(b, x, cx, act::NEUTRAL, 3, true);
            }
        }
        _ => {}
    }
}

/// `OnThinkLeafDrop` (0x004a3100): Magus circles the centre, a leaf off
/// every 60 frames; the first and seventh bring the wave, the sixth a
/// skill; held too long or astray, act 8.
fn on_leaf_drop(b: &mut BossBase, x: &mut Magus, ls: &mut Leaves, cx: &mut Cx) {
    let me = cx.me;
    b.spd_up(0x4120_0000, 0x4120_0000);
    x.dropping = 1;
    b.dirc[2] = geom::set_dirc(b.dirc[2], b.move_dirc, 256);
    if x.pushed >= 90 {
        to_centre(b, x, cx);
        return;
    }
    if held(b, cx) {
        b.move_spd = 0;
        b.move_vector = VF0;
        let c = b.act_proccess;
        b.act_proccess += 1;
        if c >= 61 {
            change_action(b, x, cx, act::WAVE, 3, true);
            return;
        }
    }
    let d = b.center_dist;
    if !ee::le(d, 0x44bb_8000) {
        b.move_dirc = ee::sub(ee::add(HALF_PI, b.center_dirc), 0x3e32_b8c3);
        b.dirc[2] = geom::set_dirc(b.dirc[2], b.move_dirc, 256);
        let pp = cx.scene.chars[me].pos_p;
        if !valid_area(b, cx, pp) {
            to_centre(b, x, cx);
        }
        return;
    }
    if ee::lt(d, 0x447a_0000) {
        let f = ee::sub(ONE, ee::div(d, 0x44bb_8000));
        b.move_dirc = ee::add(ee::add(HALF_PI, b.center_dirc), ee::mul(HALF_PI, f));
    } else {
        b.move_dirc = ee::add(HALF_PI, b.center_dirc);
    }
    let c = x.act_cnt;
    x.act_cnt += 1;
    if c < 60 {
        return;
    }
    x.act_cnt = 0;
    let mut id = -1;
    for k in 0..ls.parts.len() {
        if ls.parts[k].x.drop == 0 {
            ls.parts[k].x.act_cnt = 0;
            ls.parts[k].b.base.exit = 0;
            leaf::order(ls, k, 24, b, x, cx);
            id = ls.parts[k].x.slave_id;
            break;
        }
    }
    if id == -1 {
        x.act_cnt = 0;
        x.no_leaf = 1;
        if max_pp_of(cx) >> 2 < pp_of(cx) {
            x.reserve_laser = 1;
        } else {
            x.reserve_leaf_drop = 1;
        }
        change_action(b, x, cx, act::NEUTRAL, 3, true);
        return;
    }
    if (id % 6).abs() == 0 {
        change_action(b, x, cx, act::WAVE, 3, true);
        return;
    }
    if id != 5 {
        return;
    }
    let t = b.select_target(cx, 3, FAR);
    cx.scene.chars[me].target_char = t;
    if cx.target_ok(t) {
        let k = (cx.cc.rand() % 3).unsigned_abs() as usize;
        let sid = pick(combat::of(cx.volume()).magus_drop_skills, k);
        if let Some(tp) = t
            && let Some(s) = item::item_skill_compel(cx.t, cx.scene, SkillCall::item(me, tp, sid, 0), false, cx.rand)
        {
            cx.out(Out::Skill(tp, s));
        }
    }
    change_action(b, x, cx, act::STOP, 3, true);
}

/// The leaf drop's way out when stuck or astray: `stuck`, still, act 8.
fn to_centre(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    x.stuck = 1;
    b.move_spd = 0;
    b.move_vector = VF0;
    change_action(b, x, cx, act::TO_CENTRE, 3, true);
}

/// `OnThinkLeafCountDown` (0x004a36b0): each fallen leaf's countdown
/// started again (order 25).
fn on_leaf_count_down(b: &mut BossBase, x: &mut Magus, ls: &mut Leaves, cx: &mut Cx) {
    let c = x.act_cnt;
    x.act_cnt += 1;
    if c < 0 {
        return;
    }
    for k in 0..ls.parts.len() {
        if ls.parts[k].x.drop != 0 && ls.parts[k].b.base.exit == 0 {
            leaf::order(ls, k, 25, b, x, cx);
        }
    }
    change_action(b, x, cx, act::NEUTRAL, 3, true);
    x.act_cnt = 0;
}

/// `OnThinkLeafGrow` (0x004a37c0): the grow clip at a fifth of its speed,
/// the leaves' charges on at frame 1, and all back on the body at its end.
fn on_leaf_grow(b: &mut BossBase, x: &mut Magus, ls: &mut Leaves, cx: &mut Cx) {
    b.move_spd = 0;
    b.move_vector = VF0;
    if b.act_count == 1 {
        for k in 0..ls.parts.len() {
            leaf::order(ls, k, 29, b, x, cx);
        }
        x.grow_se = true;
        let pos = cx.pos();
        cx.se_loop(230, LoopOp::On(pos));
    }
    let c = b.act_count;
    b.act_count += 1;
    if c == 0 {
        b.anm.speed = 51;
        x.grow_interval = 0;
    }
    if b.anm_status == 0 {
        return;
    }
    for k in 0..ls.parts.len() {
        leaf::order(ls, k, 30, b, x, cx);
        ls.parts[k].x.drop = 0;
    }
    x.dropping = 0;
    if x.grow_se {
        cx.se_loop(230, LoopOp::Off { forget: true });
    }
    x.grow_se = false;
    b.anm.speed = 256;
    change_action(b, x, cx, act::NEUTRAL, 3, true);
}

/// `OnThinkDestroyLeaf` (0x004a39a0): at the clip's first frame, each
/// leaf still on the body sent off to fade (order 28), one a pass.
fn on_destroy_leaf(b: &mut BossBase, _x: &mut Magus, ls: &mut Leaves, cx: &mut Cx) {
    b.move_spd = 0;
    b.move_vector = VF0;
    if b.anm.frame() != 0 {
        return;
    }
    let c = b.act_count;
    b.act_count += 1;
    if c != 0 {
        return;
    }
    for _ in 0..LEAVES {
        for k in 0..ls.parts.len() {
            if ls.parts[k].x.drop == 0 {
                ls.parts[k].x.act_cnt = 0;
                ls.parts[k].b.base.exit = 0;
                leaf::order(ls, k, 28, b, _x, cx);
                break;
            }
        }
    }
}

/// `OnThinkLaser` (0x004a3ae0): locked, cinema 9, camera 3; up to 1500,
/// the laser clip and its shocks, down with boss skill 9 at the target.
fn on_laser(b: &mut BossBase, x: &mut Magus, l: &mut Laser, cx: &mut Cx) {
    let me = cx.me;
    match b.act_proccess {
        0 => {
            let c = b.act_count;
            b.act_count += 1;
            if c == 0 {
                // LockPlayer's argument is left in a1 by `Think`: its jump
                // table's address, so the chat stays open.
                b.lock_player(cx, true);
                b.erase_cmnd_target(cx);
                cx.cursor(true);
                cx.cinema(9);
                cx.cams().change(CamId::Event);
                x.cam_id = 3;
                b.move_vector = VF0;
                b.move_spd = 0;
                x.prev_laser = cx.pos();
                x.prev_dirc = b.dirc;
            }
            if b.act_count == 5 {
                cx.out(Out::Se { se: 223 });
            }
            if ee::lt(cx.scene.chars[me].pos[2], 0x44bb_8000) {
                b.move_vector[2] = 0x4248_0000;
            } else {
                if b.anm.frame() == 0 {
                    b.act_proccess += 1;
                    b.act_count = 0;
                }
                b.move_vector[2] = 0;
            }
        }
        1 => {
            let c = b.act_count;
            b.act_count += 1;
            if c == 0 {
                if let Some(Some(clip)) = b.anm_tbl.get(act::LASER as usize).cloned() {
                    b.anm.set(clip, cx.clips);
                }
                if b.anm.clip.is_some() {
                    b.anm.forward();
                }
                setup_laser_shock(l);
                for &pos in &l.shock_pos {
                    let at = Place::At(pos);
                    cx.out(Pic::Particles { which: Gen::Thunder, at, held: None });
                }
                cx.out(Out::Se { se: 68 });
            } else if b.act_count == 40 {
                b.act_proccess += 1;
                b.act_count = 0;
            }
        }
        2 => {
            if b.anm_status != 0 {
                cx.scene.chars[me].pos[2] = 0;
                b.act_proccess += 1;
                b.act_count = 0;
                cx.scene.chars[me].pos = x.prev_laser;
                b.dirc = x.prev_dirc;
                cx.scene.chars[me].pos[2] = 0;
                b.move_vector[2] = 0;
            }
        }
        3 if ee::le(cx.scene.chars[me].pos[2], 0) => {
            let tp = b.target_pos;
            b.skill_damage(cx, None, Some(tp), 9);
            b.move_vector[2] = 0;
            cx.scene.chars[me].pos[2] = 0;
            x.cam_id = 1;
            cx.cams().change(CamId::Field);
            b.unlock_player(cx);
            b.entry_cmnd_target(cx);
            cx.cursor(false);
            change_action(b, x, cx, act::NEUTRAL, 3, true);
            cx.cinema_off();
            b.act_proccess += 1;
        }
        _ => {}
    }
    if b.act_proccess == 0 {
        return;
    }
    match b.anm.frame() {
        222 => cx.out(Out::Se { se: 40 }),
        202 | 187 | 172 | 157 | 142 | 127 => cx.out(Out::SeNote { se: 56, note: 70 }),
        190 | 175 | 165 | 150 | 135 | 120 => cx.out(Out::SeNote { se: 61, note: 72 }),
        _ => {}
    }
}

/// `SetupLaserShock` (0x0049f080): each of the twelve shocks (the body's
/// `OBJ_ex31les00`-`55`) set on its leaf; `m_shockIdx` 0.
fn setup_laser_shock(l: &mut Laser) {
    for (k, s) in l.shocks.iter_mut().enumerate() {
        *s = Shock { index: k as i32, transparency: ONE, draw: 0, act_count: 0 };
    }
    l.shock_idx = 0;
}

/// `OnThinkRise` (0x004a3fd0): the leaves about to burst lift Magus to
/// 5000; the flash, boss skill 10 at 300/7 a leaf, one leaf burst every 5
/// frames. On Japan's Vol. 2 the skill waits for the last burst
/// ([`end_fire`]) and counts each leaf as it goes.
fn on_rise(b: &mut BossBase, x: &mut Magus, ls: &mut Leaves, cx: &mut Cx) {
    let me = cx.me;
    match b.act_proccess {
        0 => {
            let c = b.act_count;
            b.act_count += 1;
            if c == 0 {
                x.explode_leaf_num = 0;
                cx.out(Out::Blur(Set::Abgr(BLUR_RISE)));
                cx.cams().change(CamId::Event);
                x.cam_id = 3;
                b.move_vector = VF0;
                b.move_spd = 0;
                b.lock_player(cx, true);
                b.erase_cmnd_target(cx);
                cx.cursor(true);
                cx.cinema(10);
                cx.out(Out::SeNote { se: 61, note: 36 });
            }
            b.move_vector[2] = 0x437a_0000;
            let z = cx.scene.chars[me].pos[2];
            if !ee::lt(z, 0x459c_4000) {
                b.move_vector[2] = 0;
                b.act_proccess += 1;
                b.act_count = 0;
            } else if !ee::lt(z, 0x44fa_0000) {
                b.move_vector[2] = ee::add(0x4120_0000, ee::div(ee::sub(0x459c_4000, z), 0x40c0_0000));
            }
        }
        1 => {
            b.move_vector[2] = 0;
            let c = b.act_count;
            b.act_count += 1;
            if c >= 15 {
                b.act_count = 0;
                b.act_proccess += 1;
            }
        }
        _ => {
            b.act_count += 1;
            if b.act_proccess == 2 && b.act_count >= 5 {
                cx.out(Out::FlashFade { t_in: 60, t_out: 60, hold: None, colour: 0x80e0_ffff });
                // The count's loop never steps its leaf: leaf 0, twelve
                // times over.
                if !cx.early() {
                    if let Some(p) = ls.parts.first()
                        && p.b.base.exit == 0
                        && p.x.drop != 0
                        && p.x.explode == 0
                    {
                        x.explode_leaf_num += LEAVES as i32;
                    }
                    burst_damage(b, x, cx);
                }
                b.act_proccess += 1;
            }
            if b.act_count == 5 {
                b.act_count = 0;
                for k in 0..ls.parts.len() {
                    let p = &ls.parts[k];
                    if p.b.base.exit == 0 && p.x.drop != 0 && p.x.explode == 0 {
                        leaf::order(ls, k, 26, b, x, cx);
                        if cx.early() {
                            x.explode_leaf_num += 1;
                        }
                        break;
                    }
                }
            }
        }
    }
}

/// Boss skill 10 at 300/7 a burst leaf, on the target.
fn burst_damage(b: &mut BossBase, x: &Magus, cx: &mut Cx) {
    let mut sk: SkillParam = BossBase::skill(cx, 10);
    sk.atk = (300 * x.explode_leaf_num / 7) as i16;
    let tp = b.target_pos;
    b.skill_damage_with(cx, tp, &sk);
}

/// The last burst leaf gone: Magus comes down (act 28) and his blur back;
/// on Japan's Vol. 2 the bursts' damage lands now (`OnFireEnd`, MUTJ gcmn
/// 0x00479620).
pub(crate) fn end_fire(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    x.explosion = 0;
    change_action(b, x, cx, act::FALL, 3, true);
    if cx.early() {
        burst_damage(b, x, cx);
    }
    cx.out(Out::Blur(Set::Abgr(BLUR)));
}

/// `OnThinkFall` (0x004a4460): down at 50 to the height it rose from, 30
/// frames, then camera 1 and the leaves back if all fell.
fn on_fall(b: &mut BossBase, x: &mut Magus, ls: &mut Leaves, cx: &mut Cx) {
    let me = cx.me;
    match b.act_proccess {
        0 => {
            b.move_vector[2] = 0xc248_0000;
            if ee::le(cx.scene.chars[me].pos[2], 0) {
                b.move_vector[2] = 0;
                b.act_proccess += 1;
                cx.scene.chars[me].pos[2] = x.prev_rise;
            }
        }
        1 => {
            b.move_vector[2] = 0;
            let c = b.act_count;
            b.act_count += 1;
            if c >= 30 {
                b.act_proccess += 1;
                b.act_count = 0;
            }
        }
        2 => {
            cx.cams().change(CamId::Field);
            x.cam_id = 1;
            b.unlock_player(cx);
            b.entry_cmnd_target(cx);
            cx.cursor(false);
            cx.scene.chars[me].pos[2] = 0;
            cx.cinema_off();
            if ls.dropped() == LEAVES {
                for p in &mut ls.parts {
                    p.x.drop = 0;
                }
                x.regrow = 1;
            }
            change_action(b, x, cx, act::NEUTRAL, 3, true);
        }
        _ => {}
    }
}

/// `ccBoss03::OnExitLeaf` (0x004a0c20): once every leaf fell and went
/// (not while rising or falling), the regrow asked and the destroy ended.
pub(crate) fn on_exit_leaf(b: &mut BossBase, x: &mut Magus, ls: &Leaves, cx: &mut Cx) {
    if b.act_num == act::RISE || b.act_num == act::FALL {
        return;
    }
    if ls.parts.iter().any(|p| p.x.drop == 0 || p.b.base.exit == 0) {
        return;
    }
    x.regrow = 1;
    if b.act_num == act::DESTROY_LEAF {
        change_action(b, x, cx, act::NEUTRAL, 3, true);
    }
    x.no_leaf = 0;
}

/// The rise's leaves' `ChangeAction(27, 3, 4)` on the body from a leaf's
/// countdown.
pub(crate) fn begin_rise(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    change_action(b, x, cx, act::RISE, 3, true);
}

// --- CalcCamera -------------------------------------------------------------------------------

/// `ccBoss03::CalcCamera` (0x0049e9e0): camera 3 while `m_camID` is 3 -
/// round the rise, behind the fall, and in the laser over Kite, where
/// Magus stands above him from the clip's frame 135.
fn calc_camera(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    if x.cam_id != 3 {
        return;
    }
    let me = cx.me;
    let pos = cx.scene.chars[me].pos;
    match b.act_num {
        act::RISE => {
            let f = geom::pi_limit(ee::add(0x40b8_4e89, b.dirc[2]));
            let neg = [pos[0] ^ 0x8000_0000, pos[1] ^ 0x8000_0000, pos[2] ^ 0x8000_0000, ONE];
            let m = geom::trans_matrix(&geom::UNIT, neg);
            let m = geom::rot_matrix_y(&m, 0x3e86_0a92);
            let m = geom::rot_matrix_z(&m, f);
            let m = geom::trans_matrix(&m, pos);
            let e = [ee::add(pos[0], ONE), ee::add(pos[1], ONE), ee::add(pos[2], 0x44bb_8000), pos[3]];
            let eye = geom::apply(&m, e);
            cx.cams().cam_mut(CamId::Event).pos = eye;
            cx.cams().cam_mut(CamId::Event).view = pos;
        }
        act::FALL => {
            let m = geom::rot_matrix_z(&geom::UNIT, NEG_HALF_PI);
            let m = geom::rot_matrix_z(&m, b.target_dirc);
            let v = geom::apply(&m, [0x44fa_0000, 0, 0, ONE]);
            let mut eye = geom::vadd(pos, v);
            eye[2] = 0x42c8_0000;
            cx.cams().cam_mut(CamId::Event).pos = eye;
            cx.cams().cam_mut(CamId::Event).view = pos;
        }
        act::LASER if b.act_proccess == 0 => {
            b.dirc[2] = b.center_dirc;
            laser_eye(b, cx, pos);
            cx.cams().cam_mut(CamId::Event).view = pos;
        }
        act::LASER if b.act_proccess == 2 => {
            let frame = b.anm.frame() as u32;
            let mut at_135 = frame == 135;
            if frame < 135 {
                let c = b.act_count;
                b.act_count += 1;
                if c == 15 {
                    b.act_count = 0;
                    at_135 = false;
                }
            }
            if at_135 {
                x.prev_laser = pos;
                let kite = cx.scene.pc_list.first().copied();
                if let Some(k) = kite {
                    let kp = cx.scene.chars[k].pos;
                    cx.scene.chars[me].pos[0] = kp[0];
                    cx.scene.chars[me].pos[1] = kp[1];
                }
                b.dirc[2] = geom::set_dirc(b.dirc[2], b.center_dirc, 256);
                x.cam_id = 3;
                let pos = cx.scene.chars[me].pos;
                laser_eye(b, cx, pos);
                let view = [pos[0], pos[1], 0x4120_0000, pos[3]];
                cx.cams().cam_mut(CamId::Event).view = view;
                x.cam_count = 0;
                cx.out(Out::FlashFade { t_in: 80, t_out: 80, hold: Some(20), colour: 0x80e0_ffff });
                x.laser_flash = 0;
            }
            let _ = cx.cc.rand();
            if frame >= 150 {
                x.cam_count += 1;
                let f = pi_limit(rand_unit(cx));
                let pos = cx.scene.chars[me].pos;
                let z = ee::add(0x4120_0000, ee::mul(0x42c8_0000, libm::sinf(f)));
                cx.cams().cam_mut(CamId::Event).view = [pos[0], pos[1], z, pos[3]];
            }
        }
        _ => {}
    }
}

/// The laser's eye: 1000 behind Magus's heading, a tenth aside, 50 up.
fn laser_eye(b: &BossBase, cx: &mut Cx, pos: V4) {
    let m = geom::rot_matrix_z(&geom::UNIT, b.dirc[2]);
    let e = [ee::add(pos[0], 0x3dcc_cccd), ee::sub(pos[1], 0x447a_0000), 0x4248_0000, pos[3]];
    let v = geom::apply(&m, geom::vsub(e, pos));
    let eye = geom::vadd(v, pos);
    cx.cams().cam_mut(CamId::Event).pos = eye;
}

// --- Affect -----------------------------------------------------------------------------------

/// `ccBoss03::Affect` (0x0049f6a0): the drain (13) to act 11 and the grow's
/// sound off; 21's 4500 HP; a hit as the base's, then the laser reserved
/// once its protect gauge is past half; the rest the base's.
fn affect(b: &mut BossBase, x: &mut Magus, cx: &mut Cx) {
    let me = cx.me;
    let (t, p0, person) = {
        let a = &cx.scene.chars[me].affect;
        (a.ty, a.param[0], a.person)
    };
    if t != 21 && (b.lock_player != 0 || b.act_forbid == 2) {
        return;
    }
    let hp = cx.scene.chars[me].hp;
    let mhp = cx.scene.chars[me].max_hp;
    match t {
        13 => {
            change_action(b, x, cx, act::DATA_DRAIN, 2, true);
            cx.scene.chars[me].affect.ty = 0;
            // The id is kept: a later grow's end ends it again.
            if x.grow_se {
                cx.se_loop(230, LoopOp::Off { forget: false });
            }
        }
        21 => {
            let hp = cx.boss_hp(4500);
            let ch = &mut cx.scene.chars[me];
            (ch.hp, ch.max_hp) = (hp, hp);
            if let Some(p) = cx.scene.param_mut(me) {
                p.pp = -1;
                p.pp_count = 0;
            }
            b.anm.speed = 256;
        }
        1 | 3 => {
            if cx.annihilated() || cx.game_over {
                return;
            }
            cx.out(Out::FlyFont { kind: 2, n: i32::from(p0) });
            if p0 >= 0 {
                cx.out(Out::HitMark { by: person });
                let mut h = super::hit_hp(hp, p0, (b.cheat_hp != 0).then_some(10), mhp);
                if h <= 0 {
                    h = 0;
                    cx.out(Out::ClearSpcCondition);
                    crate::rules::affect::clear_conditions(&mut cx.scene.chars[me]);
                    change_action(b, x, cx, act::DIE, 2, true);
                } else if t == 1 {
                    let n = if cx.env.count & 1 != 0 { act::DMG0 } else { act::DMG1 };
                    change_action(b, x, cx, n, 0, true);
                }
                cx.scene.chars[me].hp = h;
            }
            if epitaph(x) || x.high_drive != 0 {
                return;
            }
            if pp_of(cx) >= max_pp_of(cx) >> 1 {
                x.reserve_laser = 1;
                x.high_drive = 1;
            }
        }
        _ => b.base_affect(cx),
    }
}
