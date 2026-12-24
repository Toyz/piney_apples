//! Gorre (`ccBoss05`, boss05.cpp) and its two `ccBoss05Brother`s, Outbreak's
//! second phase boss: `bossTbl` row 4, `bossFunc` code 4, fought in event
//! 218 in field 5. Outbreak's gcmn.prg 0x004a9130-0x004b0b50 (names and
//! layouts from Infection's DWARF). Gorre is never listed nor struck; it
//! orders its brothers (each a [`Boss`] on its own character, lent to
//! Gorre's [`Brothers`] for its frame), which report back ([`message`])
//! and share its one HP; its Kerse shows it ([`Kerse`]).
//! docs/engine/boss-gorre.md.

pub mod brother;
mod message;
#[cfg(test)]
mod tests;

use crate::camera::CamId;
use piney_data::field::ee;
use piney_data::tables::combat;
use piney_data::volume::Volume;

use self::brother::Brother;
use super::systems::{BossSystem, Hook, Others, Systems};
use super::{
    BaseActs, BodyDraw, Boss, BossBase, Cx, EffKind, Out, Output, PI, Patterns, Tbl, VF0, base_exec_pattern_index, word,
};
use crate::boss::{Part, Parts};
use crate::event::{Event, Who};
use crate::geom::{self, HALF_PI, NEG_HALF_PI, ONE, V4, get_dirc};
use crate::rules::item;
use crate::rules::skill::SkillCall;

type F = u32;

/// `bossFunc`'s code for Gorre, its `bossTbl` row and its file.
pub const CODE: i32 = 4;
pub const ROW: usize = 4;
pub const FILE: &str = "x51";
/// The brothers' own `bossTbl` rows (`ccBoss05Brother::Init`,
/// `ccGetBossParam(id ? 41 : 40)`): distinct from Gorre's own row 4.
pub const BROTHER_ROW: [usize; 2] = [40, 41];
/// The brothers' formation offset off Gorre on x, one each side
/// (`ccBoss05::ccBoss05`, OUT gcmn ctor): 300.
pub const BROTHER_OFFSET: F = 0x4396_0000;
/// `InitBossCamera(200, 1500)`: the camera's height and distance; 1500 is
/// also the reach of several of Gorre's camera shots.
pub const CAM_Z: F = 0x4348_0000;
pub const CAM_Y: F = 0x44bb_8000;

/// Gorre's acts (`actNum`, `Think`'s switch, OUT gcmn 0x004aa760, table
/// `@1462`); 9, 10, 17 and 19 are the table's own trap, never reached.
pub mod act {
    pub const NEUTRAL: i16 = 0;
    pub const DMG0: i16 = 1;
    pub const DMG1: i16 = 2;
    pub const KERSE: i16 = 3;
    pub const WAVE: i16 = 4;
    pub const TALK: i16 = 5;
    pub const DATA_DRAIN_ATK: i16 = 6;
    pub const DASH_CENTER: i16 = 7;
    pub const WANDER: i16 = 8;
    pub const DRAIN: i16 = 11;
    pub const EPITAPH: i16 = 12;
    pub const EPITAPH_WAVE: i16 = 13;
    pub const DEAD: i16 = 14;
    pub const NEUTRAL_AGAIN: i16 = 15;
    pub const ESCAPE: i16 = 16;
    pub const CHASE: i16 = 18;
    pub const SKILL: i16 = 20;
    pub const TORNADE: i16 = 21;
    pub const MAGIC: i16 = 22;
}

/// `EntryAfterImage(&params)` on the brother `who` as it stands.
fn brother_image(b: &BossBase, who: usize, params: super::AfterImageParams, cx: &mut Cx) {
    let clip = b.anm.clip.clone().unwrap_or_default();
    let pos = cx.scene.chars[who].pos;
    cx.out(Out::AfterImageAnm { who, clip, frame: b.anm.frame(), pos, dirc: b.dirc, params });
}

/// Gorre's tables, the volume's (`tables::combat`): `boss05NormalActTbl`,
/// `boss05SuperActTbl`, `boss05EpitaphActTbl`, each through its closing
/// -1, as `patTbl` points at them.
fn words(v: Volume, t: Tbl) -> &'static [i32] {
    let c = combat::of(v);
    match t {
        Tbl::None => &[],
        Tbl::Normal => c.gorre_normal,
        Tbl::Super => c.gorre_super,
        Tbl::Epitaph => c.gorre_epitaph,
    }
}

/// A spell of four (`@1777` the Skill's, `@1672` the Magic's, `@2074` the
/// Tornade's), a word past the table's end 0.
fn pick(v: &[i32], k: usize) -> i32 {
    v.get(k).copied().unwrap_or(0)
}

/// `ccBoss05`'s own members, as its constructor starts them (the boss
/// camera on).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Gorre {
    /// `m_patMode` (+0x29408): 0 the Normal table, 1 the Super, 2 the
    /// Epitaph's.
    pub pat_mode: i32,
    /// `stageEffId`: the stage effect a spell holds.
    pub stage_eff_id: i32,
    /// `useBossCam` (+0x150): the boss camera on (`InitBossCamera`), until
    /// `OffBossCamera` as the three fall.
    pub cam_sw: bool,
    /// `m_skillID`: `OnThinkSkill`'s or `OnThinkMagic`'s spell.
    pub skill_id: i32,
    /// `m_effStart`: `effSkillStart`'s frames before its `endFlag`.
    pub skill_start: Option<i32>,
}

impl Default for Gorre {
    fn default() -> Gorre {
        Gorre { pat_mode: 0, stage_eff_id: 0, cam_sw: true, skill_id: 0, skill_start: None }
    }
}

/// The two brothers (+0x29350, +0x29354): each its own [`Boss`] on its
/// own scene character (`me`), lent out of it for Gorre's frame
/// ([`Hook::Lend`] to [`Hook::Return`]) and for a brother's own `Affect`.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Brothers {
    pub me: [usize; 2],
    parts: Parts<Brother>,
}

/// The Kerse's members: `m_transparency` (the fade, the brothers' then
/// Gorre's), `m_talkPos` and `m_talkDirc[2]` (where it shows Gorre, 500
/// off the target, facing the camera), `m_effAdrs` (its FinalPhotonFlash).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Kerse {
    pub fade: F,
    pub talk_pos: V4,
    pub talk_dirc: F,
    pub flash: Option<i32>,
}

/// What Gorre's code holds of its systems for a step: its own members,
/// its brothers as lent and its Kerse.
pub(super) struct G<'a> {
    pub own: &'a mut Gorre,
    pub brothers: &'a mut [Part<Brother>],
    pub kerse: &'a mut Kerse,
}

impl BossSystem for Gorre {
    /// `ccBoss05::Main` up to `Slave` ([`frame`]).
    fn step(&mut self, hook: Hook, b: &mut BossBase, o: &mut Others, cx: &mut Cx) {
        if hook == Hook::Think {
            let br = o.take::<Brothers>().expect("Gorre's def has its brothers");
            let kerse = o.take::<Kerse>().expect("Gorre's def has its Kerse");
            frame(b, &mut G { own: self, brothers: &mut br.parts, kerse }, cx);
        }
    }

    /// Its body at its place, undrawn: only the Kerse shows it.
    fn draw(&self, b: &BossBase, _all: &Systems, cx: &mut Cx, out: &mut Output) {
        out.body = BodyDraw { pos: cx.scene.chars[cx.me].pos, dirc: b.dirc, ..BodyDraw::default() };
    }
}

impl BossSystem for Brothers {
    fn step(&mut self, hook: Hook, b: &mut BossBase, o: &mut Others, cx: &mut Cx) {
        match hook {
            Hook::Lend => self.parts = Parts::take(cx, &self.me),
            Hook::Return => self.parts.put(cx),
            Hook::Tick => {
                for p in self.parts.iter_mut() {
                    p.b.base.effects.tick();
                }
            }
            // `Slave` (OUT gcmn 0x004ad980): each brother's own `Main`.
            Hook::Action => {
                let own = o.take::<Gorre>().expect("Gorre's def has its own");
                let kerse = o.take::<Kerse>().expect("Gorre's def has its Kerse");
                let mut x = G { own, brothers: &mut self.parts, kerse };
                for k in 0..2 {
                    brother::frame(b, &mut x, k, cx);
                }
            }
            _ => {}
        }
    }

    /// The brothers, drawn as parts.
    fn draw(&self, _b: &BossBase, _all: &Systems, _cx: &mut Cx, out: &mut Output) {
        out.parts.extend(self.me);
    }
}

impl BossSystem for Kerse {
    /// Its step 2 shows Gorre at `m_talkPos` (`SetMatrix_PosRotZYX`,
    /// `ccBoss::Draw`).
    fn draw(&self, b: &BossBase, _all: &Systems, _cx: &mut Cx, out: &mut Output) {
        if b.act_num == act::KERSE && b.act_proccess == 2 {
            out.body =
                BodyDraw { pos: self.talk_pos, dirc: [0, 0, self.talk_dirc, ONE], shown: true, ..BodyDraw::default() };
        }
    }
}

// --- small rules ------------------------------------------------------------------------

/// `this->br0->Order(on)` / `br1->Order(on)`.
fn order_brother(x: &mut G<'_>, k: usize, cx: &mut Cx, on: i16) {
    brother::order(&mut x.brothers[k], cx, on);
}

/// Both brothers' `Order(on)`.
fn order_both(x: &mut G<'_>, cx: &mut Cx, on: i16) {
    for k in 0..2 {
        order_brother(x, k, cx, on);
    }
}

/// A brother's own call (`EraseCmndTarget`, `EntryCmndTarget`): `cx.me`
/// its character for the span of `f`.
fn on_brother(x: &mut G<'_>, k: usize, cx: &mut Cx, f: impl FnOnce(&mut Boss, &mut Cx)) {
    let old = std::mem::replace(&mut cx.me, x.brothers[k].me);
    f(&mut x.brothers[k].b, cx);
    cx.me = old;
}

/// Both brothers untargetable (`EraseCmndTarget`), the cursor off.
fn erase_brothers(x: &mut G<'_>, cx: &mut Cx) {
    for k in 0..2 {
        on_brother(x, k, cx, |bb, cx| bb.base.erase_cmnd_target(cx));
    }
    cx.cursor(true);
}

/// Both brothers targetable again (`EntryCmndTarget`), the cursor back.
fn entry_brothers(x: &mut G<'_>, cx: &mut Cx) {
    for k in 0..2 {
        on_brother(x, k, cx, |bb, cx| bb.base.entry_cmnd_target(cx));
    }
    cx.cursor(false);
}

/// `ccBoss05::IsValidArea(posP)` (OUT gcmn 0x004aa100): the world place
/// inside 2500 plus the centre's own x (y) of 0 either way.
fn valid_area(b: &BossBase, cx: &Cx, pp: V4) -> bool {
    let w = super::p2w(cx, pp);
    let lim = |c: F| ee::sub(ee::add(0x453b_8000, c), 0x43fa_0000);
    ee::lt(w[0] & 0x7fff_ffff, lim(b.center_pos[0])) && ee::lt(w[1] & 0x7fff_ffff, lim(b.center_pos[1]))
}

fn stopped_or_held(b: &BossBase, cx: &Cx) -> bool {
    b.stop != 0 || cx.scene.chars[cx.me].cond[crate::param::cond::HOLD] != 0
}

/// `ccBoss05::ChangeAction` (OUT gcmn 0x004aa6b0): the base's own, then
/// both brothers `Order`'d into the same act, taken or not (not from
/// [`new`]: its first `ChangeAction` comes before the brothers).
fn change_action(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx, act: i16, forbid: i16, af: bool) {
    b.change_action(cx, act, forbid, af);
    order_both(x, cx, act);
}

/// The camera shot several acts share (the Tornade, the Skill, the Magic,
/// the Dead): `off` turned by `d` (Rz(-pi/2), Rx, Ry, Rz) from `vp`, and
/// camera 3 there looking at `vp`.
fn focus_camera(cx: &mut Cx, vp: V4, d: V4, off: V4) {
    let m = geom::rot_matrix_z(&geom::UNIT, NEG_HALF_PI);
    let m = geom::rot_matrix_x(&m, d[0]);
    let m = geom::rot_matrix_y(&m, d[1]);
    let m = geom::rot_matrix_z(&m, d[2]);
    let v = geom::apply(&m, off);
    let eye = super::p2w(cx, geom::vadd(super::w2p(cx, vp), v));
    cx.cams().change(CamId::Event);
    cx.cams().cam_mut(CamId::Event).pos = eye;
    cx.cams().cam_mut(CamId::Event).view = vp;
}

// --- the constructor ------------------------------------------------------------------------

/// `ccBoss05::ccBoss05` (OUT gcmn 0x004a9130): the boss is
/// `scene.chars[cx.me]` (`bossTbl` row 4), 500 behind Kite; two
/// `ccBoss05Brother`s made (rows 40 and 41, `BROTHER_OFFSET` either side,
/// Gorre's heading) and entered (`EntrySlave`); the Normal table's first
/// pattern.
pub fn new(cx: &mut Cx, kite_pos: V4, kite_dirc: V4, center: V4) -> Boss {
    let me = cx.me;
    let mut b = super::kyvia::plain_boss();
    b.anm_tbl = combat::of(cx.volume()).gorre_anims;
    b.exit = 0;
    b.draw_sw = 1;
    // `OffBodyHit()` (vtable +0x60), not On: Gorre itself takes no direct
    // hit (`Affect` is empty; the brothers carry the body hit).
    b.body_hit_sw = 0;
    b.cheat_hp = 1;
    let mut pos = kite_pos;
    pos[1] = ee::sub(pos[1], 0x43fa_0000);
    cx.scene.chars[me].pos = pos;
    b.dirc = kite_dirc;
    // No `ccEntryCmnd`: Gorre is never on the command lists (only its
    // brothers are), so nothing targets or affects it.
    b.change_action(cx, act::NEUTRAL, 0, true);
    b.center_pos = [center[0], center[1], center[2], ONE];
    b.center_pos_p = super::w2p(cx, b.center_pos);
    b.use_stage_eff = true;
    // `InitBossCamera(200, 1500)`; `MaxRenge` left at the camera's own
    // 1000 (Fidchell's constructor alone sets its 600 after).
    b.init_boss_camera(cx, 0x4348_0000, 0x44bb_8000);
    let mut brother_me = [0usize; 2];
    for (k, slot) in brother_me.iter_mut().enumerate() {
        let row = BROTHER_ROW[k];
        let bm = super::kyvia::new_char(cx, row);
        super::kyvia::set_base_param(cx, bm, row);
        crate::party::fellow::entry_cmnd(cx.scene, bm);
        let sign = if k == 0 { BROTHER_OFFSET } else { BROTHER_OFFSET ^ 0x8000_0000 };
        let part = brother::new(cx, bm, me, [sign, 0, 0, ONE], kite_dirc, k as i32);
        part.put(cx);
        *slot = bm;
    }

    b.pat_tbl = Tbl::Normal;
    b.pat_index = 0;
    let mut boss = Boss::build(&crate::boss::defs::GORRE, b);
    let Boss { base: b, systems, .. } = &mut boss;
    let (own, mut o) = systems.split::<Gorre>().expect("Gorre's def has it");
    let br = o.take::<Brothers>().expect("Gorre's def has its brothers");
    let kerse = o.take::<Kerse>().expect("Gorre's def has its Kerse");
    own.pat_mode = 0;
    br.me = brother_me;
    br.parts = Parts::take(cx, &brother_me);
    let tbl = words(cx.volume(), Tbl::Normal);
    b.pat_index = G { own, brothers: &mut br.parts, kerse }.exec_pattern_index(b, cx, tbl, 0);
    br.parts.put(cx);
    boss
}

// --- the frame --------------------------------------------------------------------------------

/// `ccBoss05::Main` (OUT gcmn 0x004aa210) up to `Slave`: `CalcRealEx(0)`,
/// the centre's distance and heading, the stop's count, `hold` while a
/// brother's is set, `Think`, the party held while `lockPlayer` (a broken
/// protect's count on), `Move` and the boss camera's `CamMain` (OUT
/// 0x004aa514), the count handed to both brothers.
fn frame(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    let me = cx.me;
    calc_real_ex(b, x, cx);
    b.calc_target_info(cx);
    b.centre(cx);
    b.tick_stop();
    // Held while either brother is.
    let held = x.brothers.iter().any(|p| cx.scene.chars[p.me].cond[crate::param::cond::HOLD] != 0);
    cx.scene.chars[me].cond[crate::param::cond::HOLD] = i16::from(held);
    think(b, x, cx);
    b.lock_party(cx);
    if b.lock_player != 0 {
        cx.pp_count_tick();
    }
    b.move_(cx);
    b.cam_main(cx);
    // No `PreDrawAnm`: Gorre's own clip stands still but in the Kerse.
    // The broken protect's count handed to both brothers' `param`s (after
    // the drain's 21 the one block, written onto itself).
    let count = cx.scene.param(me).map_or(0, |p| p.pp_count);
    for b in x.brothers.iter() {
        if let Some(p) = cx.scene.param_mut(b.me) {
            p.pp_count = count;
        }
    }
}

/// `ccBoss05::CalcRealEx(0)` (OUT gcmn 0x004a9650): `CalcReal`'s, but
/// the protect's return is shown on both brothers, each with its
/// `SetProtect` (`effProtect(brother, 1, kind)`, 0x004a980c, 0x004a9844),
/// not on Gorre, whose body is not drawn.
fn calc_real_ex(b: &mut BossBase, x: &G<'_>, cx: &mut Cx) {
    let me = cx.me;
    let from = cx.ev.len();
    b.calc_real(cx);
    let raised: Vec<Event> = cx.ev.drain(from..).collect();
    for e in raised {
        match e {
            Event::Protect { on: Who::Char(c), broken, kind } if c == me => {
                for p in x.brothers.iter() {
                    cx.ev.push(Event::Protect { on: Who::Char(p.me), broken, kind });
                    cx.ev.push(Event::SetProtect { state: 1, on: Who::Char(p.me) });
                }
            }
            Event::SetProtect { on: Who::Char(c), .. } if c == me => {}
            e => cx.ev.push(e),
        }
    }
}

// --- the patterns --------------------------------------------------------------------------------

/// Gorre's patterns: OUT's `ccBoss::ExecPatternIndex` (0x0046dd20): an
/// unknown word's neutral forbid 1 (0x0046e384), the dash's vector and the
/// still vector `vf0`, w 1 (0x0046df4c, 0x0046dd68).
impl Patterns for G<'_> {
    const ACTS: BaseActs = BaseActs { dash_w: 0x3f80_0000, still_w: 0x3f80_0000 };

    fn words(&self, b: &BossBase, v: Volume) -> &'static [i32] {
        words(v, b.pat_tbl)
    }

    fn change_action(&mut self, b: &mut BossBase, cx: &mut Cx, n: i16, forbid: i16, af: bool) {
        change_action(b, self, cx, n, forbid, af);
    }

    /// `ccBoss05::ExecPatternIndex` (OUT gcmn 0x004a99a0), falling back on
    /// `ccBoss::ExecPatternIndex` (0x0046dd20). Pattern 10 skips its word
    /// (the spell is `OnThinkSkill`'s own).
    fn exec_pattern_index(&mut self, b: &mut BossBase, cx: &mut Cx, tbl: &[i32], i: i32) -> i32 {
        let x = self;
        let orig = i;
        let mut s = i;
        let mut pat = word(tbl, s);
        s += 1;
        b.move_spd = 0;
        b.move_vector = VF0;
        if pat == -1 {
            pat = word(tbl, 0);
            s = 1;
        }
        b.pat_num = pat;
        let me = cx.me;
        match pat {
            19 => change_action(b, x, cx, act::MAGIC, 3, true),
            18 => change_action(b, x, cx, act::DATA_DRAIN_ATK, 3, true),
            17 => change_action(b, x, cx, act::TORNADE, 3, true),
            16 => change_action(b, x, cx, act::TALK, 3, true),
            15 => change_action(b, x, cx, act::KERSE, 3, true),
            10 => {
                s += 1;
                change_action(b, x, cx, act::SKILL, 3, true);
            }
            1 => {
                let n = if b.epitaph != 0 { act::EPITAPH_WAVE } else { act::WAVE };
                change_action(b, x, cx, n, 3, true);
            }
            9 | 11 => {
                if pat == 9 {
                    let ty = word(tbl, s);
                    s += 1;
                    if ty < 0 {
                        // A member standing, by `abs(ccRand()) % n` (a first
                        // draw dropped).
                        let _ = cx.cc.rand();
                        let up: Vec<usize> = cx
                            .party
                            .members
                            .into_iter()
                            .flatten()
                            .filter(|&m| cx.valid(Some(m)) && !cx.dead(m))
                            .collect();
                        if up.is_empty() {
                            x.exec_pattern(b, cx, 2, -1);
                            return s;
                        }
                        let r = cx.cc.rand().unsigned_abs() as usize;
                        cx.scene.chars[me].target_char = Some(up[r % up.len()]);
                    } else {
                        b.select(cx, ty);
                    }
                }
                if !cx.target_ok(cx.scene.chars[me].target_char) {
                    let t = b.select(cx, 3);
                    if !cx.target_ok(t) {
                        x.exec_pattern(b, cx, 2, 30);
                        return orig;
                    }
                }
                b.calc_target_info(cx);
                let sid = word(tbl, s);
                s += 1;
                // The second brother casts: on the target (9), or on the first
                // and on itself (11).
                let (br0, br1) = (x.brothers[0].me, x.brothers[1].me);
                let on = if pat == 11 { vec![br0, br1] } else { cx.scene.chars[me].target_char.into_iter().collect() };
                for t in on {
                    if let Some(k) =
                        item::item_skill_request(cx.t, cx.scene, SkillCall::item(br1, t, sid, 0), false, cx.rand)
                    {
                        cx.out(Out::SkillFrom { user: br1, target: t, skill: k });
                    }
                }
                x.exec_pattern(b, cx, 2, 60);
            }
            // The base's, through Gorre's own vtable: its `ChangeAction`
            // orders both brothers, its `ExecPatternIndex` runs `ExecPattern`.
            _ => return base_exec_pattern_index(x, b, cx, tbl, orig),
        }
        s
    }
}

// --- Think ----------------------------------------------------------------------------------

/// `ccBoss05::Think` (OUT gcmn 0x00498670).
fn think(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    match b.act_num {
        act::NEUTRAL => on_neutral(b, x, cx),
        act::DMG0 | act::DMG1 => on_dmg(b, x, cx),
        act::KERSE => on_kerse(b, x, cx),
        act::WAVE => on_wave(b, x, cx),
        act::TALK => on_talk(b, x, cx),
        act::DATA_DRAIN_ATK => on_data_drain_atk(b, x, cx),
        act::DASH_CENTER => on_dash_center(b, x, cx),
        act::WANDER => on_wander(b, x, cx),
        act::DRAIN => on_drain(b, x, cx),
        act::EPITAPH => on_epitaph(b, x, cx),
        act::EPITAPH_WAVE => on_wave(b, x, cx),
        act::DEAD => on_dead(b, x, cx),
        act::NEUTRAL_AGAIN => on_neutral(b, x, cx),
        act::ESCAPE => on_escape(b, x, cx),
        act::CHASE => on_chase(b, x, cx),
        act::SKILL => on_skill(b, x, cx),
        act::TORNADE => on_tornade(b, x, cx),
        act::MAGIC => on_magic(b, x, cx),
        // The table's own trap (acts 9, 10, 17, 19): unreached from the
        // boss's own tables.
        _ => {}
    }
}

/// `OnThinkNeutral` (0x004987f0) and its `act` 15 twin, and `OnThinkEpitaph`
/// (0x0049b0d0, which also counts): the wait (`Boss::wait_over`), then the
/// next pattern at the nearest.
fn on_neutral(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    b.move_spd = 0;
    b.move_vector = VF0;
    b.set_dirc(b.target_dirc);
    if !b.wait_over(cx) {
        return;
    }
    let t = b.select(cx, 0);
    if !cx.valid(t) {
        return;
    }
    b.calc_target_info(cx);
    x.change_next_pattern(b, cx);
}

fn on_epitaph(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    b.act_count += 1;
    on_neutral(b, x, cx);
}

/// `OnThinkDmg` (0x004990e0): back to the neutral at once.
fn on_dmg(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    let n = if b.epitaph != 0 { act::EPITAPH } else { act::NEUTRAL };
    change_action(b, x, cx, n, 1, true);
    b.spd_down(0, 0x40a0_0000);
}

/// `OnThinkDrain` (OUT gcmn 0x004aaa40): drained, the Epitaph (act 12,
/// which marks `epitaph`) and its table, `m_patMode` 2.
fn on_drain(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    change_action(b, x, cx, act::EPITAPH, 3, true);
    b.set_pattern_tbl(Tbl::Epitaph);
    x.own.pat_mode = 2;
    let tbl = words(cx.volume(), Tbl::Epitaph);
    b.pat_index = x.exec_pattern_index(b, cx, tbl, 0);
}

/// `OnThinkWave` (OUT gcmn 0x004ad0c0) and `OnThinkEpitaphWave`
/// (0x004ad740): both brothers untargetable and without a body, then from
/// frame 115 the camera's quake and at 115 the flash and a wave shock at
/// each brother; the brothers' own [`Msg::WaveDone`] ends it. The plain
/// Wave runs a broken protect's count on.
fn on_wave(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    let c = b.act_count;
    b.act_count += 1;
    if b.act_num == act::WAVE
        && let Some(p) = cx.scene.param_mut(cx.me)
        && p.pp_count > 0
    {
        p.pp_count += 1;
    }
    match b.act_proccess {
        0 => {
            for k in 0..2 {
                on_brother(x, k, cx, |bb, cx| bb.base.erase_cmnd_target(cx));
            }
            cx.cursor(true);
            for p in x.brothers.iter_mut() {
                p.b.base.body_hit_sw = 0;
            }
            b.act_proccess += 1;
        }
        1 if c >= 115 => {
            if cx.in_shake_range(cx.pos()) {
                b.quake_cam(cx, 0x4170_0000);
            }
            if c == 115 {
                cx.out(Out::Flash { t: 15, colour: 0x80e0_ffff });
                let d = b.dirc;
                for k in 0..2 {
                    let bp = cx.scene.chars[x.brothers[k].me].pos;
                    b.effect_at(cx, EffKind::WaveShock, bp, d);
                }
            }
        }
        _ => {}
    }
}
/// `OnThinkTalk` (OUT gcmn 0x004acdf0): a member (type 2) held under the
/// cinema; at 45 its stream (71); once the menu is shut the second
/// brother's skill 20 on it and a flash.
fn on_talk(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    stream_attack(b, x, cx, 2, 71);
}

/// `OnThinkDataDrainAtk` (OUT gcmn 0x004ac060): as [`on_talk`] with a
/// target of type 0 and stream 72, then the drain (`EntryAffect` 13).
fn on_data_drain_atk(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    stream_attack(b, x, cx, 0, 72);
}

/// The Talk and the Data Drain: their shared steps, by their target type
/// and stream.
fn stream_attack(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx, ty: i32, stream: i32) {
    let me = cx.me;
    let c = b.act_count;
    b.act_count += 1;
    match b.act_proccess {
        0 => {
            let t = b.select(cx, ty);
            if !cx.target_ok(t) {
                return x.exec_pattern(b, cx, 2, -1);
            }
            b.calc_target_info(cx);
            b.lock_player(cx, false);
            erase_brothers(x, cx);
            cx.out(Out::Cinema(Some(-1)));
            b.act_count = 0;
            b.act_proccess += 1;
        }
        1 if c == 45 => {
            let id = cx.scene.chars[me].target_char.map_or(-1, |t| i32::from(cx.scene.chars[t].id()));
            let slot = cx.party.slot_of(id);
            cx.out(Out::StreamMenu { stream, mask: 1 << slot });
            b.act_proccess += 1;
            if stream == 71 {
                b.act_count = 0;
            }
        }
        2 if cx.env.menu_type == -1 => {
            let t = cx.scene.chars[me].target_char;
            if stream == 71 {
                on_brother(x, 1, cx, |bb, cx| {
                    bb.base.skill_damage(cx, t, None, 20);
                });
                cx.cinema_off();
                cx.out(Out::Flash { t: 15, colour: 0x80e0_ffff });
            } else if let Some(t) = t.filter(|&t| cx.valid(Some(t))) {
                cx.affect(t, 13, 0);
            }
            b.unlock_player(cx);
            entry_brothers(x, cx);
            if stream == 72 {
                cx.cinema_off();
            }
            x.change_next_pattern(b, cx);
        }
        _ => {}
    }
}

/// `OnThinkDashCenter` (OUT gcmn 0x004ac320): the base's dash at 50, the
/// brothers untargetable and held, a trail of both; at the dash's place
/// (or 121 frames) the next pattern.
fn on_dash_center(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    let me = cx.me;
    b.spd_up(0x4248_0000, 0x4248_0000);
    match b.act_proccess {
        0 => {
            erase_brothers(x, cx);
            b.act_proccess += 1;
            cx.se3d(229);
        }
        1 => {
            // `m_brotherM`'s, then `m_brotherP`'s (0x004ac414, 0x004ac42c).
            if b.act_count & 3 == 3 {
                for p in x.brothers.iter().rev() {
                    brother_image(&p.b.base, p.me, super::AfterImageParams::ENTRY, cx);
                }
                if b.act_count == 3 {
                    cx.se3d(57);
                }
            }
            if b.act_count >= 121 {
                b.act_proccess += 1;
                return;
            }
            for br in x.brothers.iter().take(2) {
                cx.affect(br.me, 5, 0);
            }
            let p = super::w2p(cx, b.dash_pos);
            let pp = cx.scene.chars[me].pos_p;
            b.move_dirc = get_dirc(pp, p);
            if ee::lt(super::dist(cx, pp, p), 0x4348_0000) {
                b.act_proccess += 1;
            }
            b.dirc[2] = b.move_dirc;
            b.act_count += 1;
        }
        2 => {
            entry_brothers(x, cx);
            x.change_next_pattern(b, cx);
        }
        _ => {}
    }
}

/// `OnThinkChase` (OUT gcmn 0x004ad320): at a target (type 7) at 100, the
/// brothers turned with Gorre, untargetable; close (300) or 60 frames on,
/// the next pattern; out of the arena, a dash of 500 back.
fn on_chase(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    let me = cx.me;
    match b.act_proccess {
        0 => {
            let t = b.select(cx, 7);
            if !cx.target_ok(t) {
                return x.exec_pattern(b, cx, 2, -1);
            }
            b.calc_target_info(cx);
            b.move_spd = 0x42c8_0000;
            erase_brothers(x, cx);
            b.act_proccess += 1;
        }
        1 => {
            b.move_dirc = b.target_dirc;
            b.dirc[2] = b.target_dirc;
            for p in x.brothers.iter_mut() {
                p.b.base.dirc = b.dirc;
            }
            let c = b.act_count;
            b.act_count += 1;
            if c == 60 || ee::lt(b.target_dist, 0x4396_0000) {
                entry_brothers(x, cx);
                x.change_next_pattern(b, cx);
            } else if !valid_area(b, cx, cx.scene.chars[me].pos_p) {
                entry_brothers(x, cx);
                x.exec_pattern(b, cx, 6, 500);
            }
        }
        _ => {}
    }
}

/// `OnThinkEscape` (OUT gcmn 0x004aaf40): every 32 frames a way a quarter
/// turn off the target's, across the centre's (the centre's own out of the
/// arena); at 100 on a target, 30 after 60 frames, the next pattern at 300.
fn on_escape(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    let me = cx.me;
    let c = b.act_count;
    b.act_count += 1;
    if c & 31 == 0 {
        let off = ee::sub(b.target_dirc, b.center_dirc) & 0x7fff_ffff;
        let r = if ee::lt(off, HALF_PI) { ee::sub(b.target_dirc, HALF_PI) } else { ee::add(HALF_PI, b.target_dirc) };
        b.act_dirc[2] = geom::wrap_lo(r);
    }
    if !valid_area(b, cx, cx.scene.chars[me].pos_p) {
        b.act_dirc[2] = b.center_dirc;
    }
    b.move_dirc = geom::set_dirc(b.move_dirc, b.act_dirc[2], 256);
    match b.act_proccess {
        0 => {
            let t = b.select(cx, 0);
            if !cx.target_ok(t) {
                return x.exec_pattern(b, cx, 2, -1);
            }
            b.calc_target_info(cx);
            if !valid_area(b, cx, cx.scene.chars[me].pos_p) {
                b.move_dirc = b.center_dirc;
            }
            b.move_spd = 0x42c8_0000;
            b.act_proccess += 1;
        }
        1 => {
            if c >= 60 {
                b.move_spd = 0x41f0_0000;
            }
            if c == 300 {
                x.change_next_pattern(b, cx);
            } else if stopped_or_held(b, cx) {
                b.move_spd = 0;
            }
        }
        _ => {}
    }
}

/// `OnThinkWander` (OUT gcmn 0x004aba30): a way drawn (`ccRandF(pi)`),
/// then 120 frames at 30 turning to it (still while stopped or held); out
/// of the arena, a dash of 500 back.
fn on_wander(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    let me = cx.me;
    match b.act_proccess {
        0 => {
            b.act_dirc[2] = geom::rand_f(cx.cc, PI);
            b.act_proccess += 1;
        }
        1 => {
            b.move_spd = 0x41f0_0000;
            if !valid_area(b, cx, cx.scene.chars[me].pos_p) {
                return x.exec_pattern(b, cx, 6, 500);
            }
            if stopped_or_held(b, cx) {
                b.move_spd = 0;
            } else {
                b.move_dirc = geom::set_dirc(b.move_dirc, b.act_dirc[2], 256);
                b.dirc[2] = b.move_dirc;
            }
            let c = b.act_count;
            b.act_count += 1;
            if c == 120 {
                x.change_next_pattern(b, cx);
            }
        }
        _ => {}
    }
}

/// The Kerse's fade a frame: a fifteenth (the brothers), a thirtieth
/// (Gorre).
const FADE_FAST: F = 0x3d88_8889;
const FADE_SLOW: F = 0x3d08_8889;

/// `OnThinkKerse` (OUT gcmn 0x004ab2e0), seven steps (`@1644`): a target
/// (type 11) under the cinema (19) and camera 3; the brothers fade out;
/// Gorre's own clip (the only time it runs) until it fades at frame 80 into
/// the FinalPhotonFlash; the second brother's skill 19 at the target; once
/// the flash is gone the brothers back, fading in; the stage fader out;
/// Gorre undrawn and neutral (forbid 3).
fn on_kerse(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    let c = b.act_count;
    match b.act_proccess {
        0 => {
            let t = b.select(cx, 11);
            if !cx.target_ok(t) {
                return x.exec_pattern(b, cx, 2, -1);
            }
            b.calc_target_info(cx);
            b.lock_player(cx, true);
            cx.out(Out::SwitchLayer);
            x.own.stage_eff_id = b.begin_stage_effect(cx, 0x6400_0000, [15, 15, 30000]);
            x.kerse.fade = ONE;
            b.transparency = ONE;
            b.set_transparency = ONE;
            erase_brothers(x, cx);
            cx.out(Out::Cinema(Some(19)));
            let mut eye = b.calc_effect_camera_pos(cx, b.target_pos, CAM_Y);
            eye[2] = 0x4248_0000;
            let mut vp = b.target_pos;
            vp[2] = 0x4348_0000;
            cx.cams().change(CamId::Event);
            cx.cams().cam_mut(CamId::Event).pos = eye;
            cx.cams().cam_mut(CamId::Event).view = vp;
            x.kerse.talk_pos = b.calc_effect_camera_pos(cx, b.target_pos, 0xc3fa_0000);
            x.kerse.talk_dirc = get_dirc(super::w2p(cx, x.kerse.talk_pos), super::w2p(cx, eye));
            b.act_proccess += 1;
        }
        1 => {
            let t = x.kerse.fade;
            for p in x.brothers.iter_mut() {
                p.b.base.transparency = t;
                p.b.base.set_transparency = t;
            }
            let t = ee::sub(t, FADE_FAST);
            if ee::lt(t, 0) {
                for p in x.brothers.iter_mut() {
                    p.b.base.draw_sw = 0;
                }
                x.kerse.fade = ONE;
                b.act_proccess += 1;
            } else {
                x.kerse.fade = t;
            }
        }
        2 => {
            match b.anm.frame() {
                75 => cx.out(Out::Se { se: 234 }),
                0 => {
                    cx.out(Out::SeNote { se: 191, note: 50 });
                    cx.out(Out::Se { se: 191 });
                }
                f if (f as u32) >= 80 => {
                    let mut t = ee::sub(x.kerse.fade, FADE_SLOW);
                    if ee::lt(t, 0) {
                        t = 0;
                        let tp = b.target_pos;
                        x.kerse.flash = Some(b.effect_at(cx, EffKind::FinalPhotonFlash, tp, VF0));
                        b.act_count = 0;
                        b.act_proccess += 1;
                    }
                    b.transparency = t;
                    b.set_transparency = t;
                    x.kerse.fade = t;
                }
                _ => {}
            }
            // Gorre's own clip runs and draws here only (`PreDrawAnm` is
            // never called on Outbreak's Gorre), posed at `m_talkPos`.
            b.anm_status = i8::from(b.anm.forward());
            b.draw(cx);
        }
        3 => {
            b.act_count += 1;
            if c == 15 {
                let tp = b.target_pos;
                on_brother(x, 1, cx, |bb, cx| {
                    bb.base.skill_damage(cx, None, Some(tp), 19);
                });
            }
            if !b.effects.enabled(x.kerse.flash) {
                for p in x.brothers.iter_mut() {
                    p.b.base.draw_sw = 1;
                }
                b.act_count = 0;
                b.act_proccess += 1;
            }
        }
        4 => {
            let mut t = ee::add(x.kerse.fade, FADE_FAST);
            if !ee::le(t, ONE) {
                t = ONE;
                b.act_proccess += 1;
            }
            x.kerse.fade = t;
            for p in x.brothers.iter_mut() {
                p.b.base.transparency = t;
                p.b.base.set_transparency = t;
            }
        }
        5 => {
            b.act_count += 1;
            if c == 15 {
                let id = std::mem::replace(&mut x.own.stage_eff_id, -1);
                b.end_stage_effect(cx, id, 0x8000_0000, 15);
                b.act_count = 0;
                b.act_proccess += 1;
            }
        }
        6 => {
            b.act_count += 1;
            if c == 15 {
                entry_brothers(x, cx);
                cx.out(Out::SwitchLayer);
                cx.cams().change(CamId::Battle);
                b.unlock_player(cx);
                b.draw_sw = 0;
                cx.cinema_off();
                change_action(b, x, cx, act::NEUTRAL, 3, true);
            }
        }
        _ => {}
    }
}

/// `OnThinkTornade` (OUT gcmn 0x004ac5d0): a target (type 3), the party
/// held, the brothers untargetable, the cinema (68) and camera 3 on the
/// target; the brothers' own Tornade does the rest ([`Msg::TornadeHidden`],
/// [`Msg::TornadeSpell`], [`Msg::TornadeDone`]).
fn on_tornade(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    if b.act_proccess != 0 {
        return;
    }
    let t = b.select(cx, 3);
    if !cx.target_ok(t) {
        return x.exec_pattern(b, cx, 2, -1);
    }
    b.calc_target_info(cx);
    b.lock_player(cx, true);
    for k in 0..2 {
        on_brother(x, k, cx, |bb, cx| bb.base.erase_cmnd_target(cx));
    }
    cx.cursor(true);
    cx.out(Out::Cinema(Some(68)));
    let mut vp = b.target_pos;
    vp[2] = ee::add(vp[2], 0x4348_0000);
    focus_camera(cx, vp, [0, 0, b.target_dirc, ONE], [CAM_Y, 0, 0, ONE]);
    b.act_count = 0;
    b.act_proccess += 1;
}

/// `OnThinkSkill` (OUT gcmn 0x004ac850): one of `@1777` (157 and 158 the
/// first brother's, 159 and 160 the second's) started under the stage
/// fader, camera 3 and the spell's cinema; once `effSkillStart` ends the
/// caster's `ccItemSkillCompel` on the target; 50 frames on the fader out;
/// 15 more, the next pattern.
fn on_skill(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    let me = cx.me;
    b.set_dirc(b.target_dirc);
    let caster = |sid: i32| usize::from(!matches!(sid, 157 | 158));
    match b.act_proccess {
        0 => {
            let t = b.select(cx, 0);
            if !cx.target_ok(t) {
                return x.exec_pattern(b, cx, 2, -1);
            }
            b.calc_target_info(cx);
            cx.out(Out::SwitchLayer);
            x.own.stage_eff_id = b.begin_stage_effect(cx, 0x6400_0000, [15, 15, 30000]);
            let k = (cx.cc.rand() & 3).unsigned_abs() as usize;
            x.own.skill_id = pick(combat::of(cx.volume()).gorre_skills, k);
            let who = x.brothers[usize::from(k >= 2)].me;
            cx.out(Out::SkillStart { who, sid: x.own.skill_id });
            x.own.skill_start = Some(super::fidchell::eff::SKILL_START_LIFE);
            let mut vp = b.target_pos;
            vp[2] = 0x4348_0000;
            focus_camera(cx, vp, [0, 0, b.target_dirc, ONE], [0x447a_0000, 0, 0, ONE]);
            erase_brothers(x, cx);
            b.lock_player(cx, true);
            cx.out(Out::CinemaSkill(x.own.skill_id));
            b.act_proccess += 1;
        }
        1 => {
            // The start's controller: its endFlag once its life is out.
            if let Some(n) = x.own.skill_start {
                x.own.skill_start = (n > 1).then_some(n - 1);
            }
            if x.own.skill_start.is_some() {
                return;
            }
            let sid = x.own.skill_id;
            let k = caster(sid);
            let target = cx.scene.chars[me].target_char;
            on_brother(x, k, cx, |bb, cx| {
                bb.base.entry_cmnd_target(cx);
                let user = cx.me;
                if let Some(t) = target
                    && let Some(s) =
                        item::item_skill_compel(cx.t, cx.scene, SkillCall::item(user, t, sid, 0), false, cx.rand)
                {
                    cx.out(Out::SkillFrom { user, target: t, skill: s });
                }
                bb.base.erase_cmnd_target(cx);
            });
            b.act_count = 0;
            b.act_proccess += 1;
        }
        2 => {
            let c = b.act_count;
            b.act_count += 1;
            if c == 50 {
                let id = std::mem::replace(&mut x.own.stage_eff_id, -1);
                b.end_stage_effect(cx, id, 0x6400_0000, 15);
                b.act_count = 0;
                b.act_proccess += 1;
            }
        }
        3 => {
            let c = b.act_count;
            b.act_count += 1;
            if c == 15 {
                cx.cinema_off();
                b.unlock_player(cx);
                entry_brothers(x, cx);
                cx.out(Out::SwitchLayer);
                cx.cams().change(CamId::Battle);
                x.change_next_pattern(b, cx);
            }
        }
        _ => {}
    }
}

/// `OnThinkMagic` (OUT gcmn 0x004abb90): one of `@1672` (by
/// `abs(ccRand()) & 3`) named in the cinema under the stage fader and
/// camera 3; at 15 the second brother casts it on the target; 60 on the
/// brothers back; 15 more, the fader out and the next pattern.
fn on_magic(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    let me = cx.me;
    let c = b.act_count;
    match b.act_proccess {
        0 => {
            let t = b.select(cx, 0);
            if !cx.target_ok(t) {
                return x.exec_pattern(b, cx, 2, -1);
            }
            b.calc_target_info(cx);
            cx.out(Out::SwitchLayer);
            x.own.stage_eff_id = b.begin_stage_effect(cx, 0x6400_0000, [15, 15, 30000]);
            b.lock_player(cx, true);
            erase_brothers(x, cx);
            b.act_proccess += 1;
            let mut vp = b.target_pos;
            vp[2] = ee::add(vp[2], 0x4348_0000);
            focus_camera(cx, vp, [0, 0, b.target_dirc, ONE], [CAM_Y, 0, 0x42c8_0000, ONE]);
            let k = (cx.cc.rand().unsigned_abs() & 3) as usize;
            x.own.skill_id = pick(combat::of(cx.volume()).gorre_magic_skills, k);
            cx.out(Out::CinemaSkill(x.own.skill_id));
        }
        1 => {
            b.act_count += 1;
            if c == 15 {
                let br1 = x.brothers[1].me;
                if let Some(t) = cx.scene.chars[me].target_char
                    && let Some(s) = item::item_skill_request(
                        cx.t,
                        cx.scene,
                        SkillCall::item(br1, t, x.own.skill_id, 0),
                        false,
                        cx.rand,
                    )
                {
                    cx.out(Out::SkillFrom { user: br1, target: t, skill: s });
                }
                b.act_count = 0;
                b.act_proccess += 1;
            }
        }
        2 => {
            b.act_count += 1;
            if c == 60 {
                entry_brothers(x, cx);
                b.act_count = 0;
                b.act_proccess += 1;
            }
        }
        3 => {
            b.act_count += 1;
            if c == 15 {
                cx.out(Out::SwitchLayer);
                cx.cinema_off();
                cx.cams().change(CamId::Battle);
                let id = std::mem::replace(&mut x.own.stage_eff_id, -1);
                b.end_stage_effect(cx, id, 0x6400_0000, 15);
                b.unlock_player(cx);
                entry_brothers(x, cx);
                x.change_next_pattern(b, cx);
            }
        }
        _ => {}
    }
}

/// `OnThinkDead` (OUT gcmn 0x004aaaf0): no body, both brothers ordered
/// dead and set 300 either side of Gorre across the way to the centre,
/// camera 3 3000 off Gorre looking at it; their own [`Msg::Dead`] ends
/// the fight.
fn on_dead(b: &mut BossBase, x: &mut G<'_>, cx: &mut Cx) {
    if b.act_proccess != 0 {
        return;
    }
    b.body_hit_sw = 0;
    order_both(x, cx, brother::act::DEAD);
    let sides = [ee::add(HALF_PI, b.center_dirc), ee::sub(b.center_dirc, HALF_PI)];
    for (k, d) in sides.into_iter().map(geom::pi_limit).enumerate() {
        let m = geom::rot_matrix_z(&geom::rot_matrix_z(&geom::UNIT, HALF_PI), d);
        let off = geom::apply(&m, [BROTHER_OFFSET, 0, 0, ONE]);
        let p = &mut x.brothers[k];
        let master = cx.scene.chars[p.x.master_me].pos;
        cx.scene.chars[p.me].pos = geom::apply(&geom::trans_matrix(&geom::UNIT, master), off);
        p.x.offset = off;
    }
    let mut vp = cx.pos();
    vp[2] = ee::add(vp[2], 0x43fa_0000);
    focus_camera(cx, vp, [0, 0, b.center_dirc, ONE], [0x453b_8000, 0, 0x42c8_0000, ONE]);
    b.move_spd = 0;
    b.move_vector = VF0;
    b.act_proccess += 1;
}

// --- Affect ----------------------------------------------------------------------------------
