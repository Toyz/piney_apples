//! Magus's rules on a small scene: Kite and a member on Mutation's tables,
//! every clip 60 frames long.

use std::cell::RefCell;

use super::leaf::{Leaf, act as leaf_act};
use super::*;
use crate::boss::{BossEnv, FxCall, VF0};
use crate::camera::CamId;
use crate::chara::{AffectFunc, Char, Env};
use crate::enemy::ai::{Genrand, IDENTITY, World};
use crate::event::Events;
use crate::param::{Base, SpcParam};
use crate::rand::Rand;
use crate::rules::affect::{self, AffectCtx};
use crate::rules::exp::Party;
use crate::scene::Scene;
use crate::tables::Tables;
use piney_data::volume::Volume;

#[derive(Clone)]
struct Fight {
    cams: std::cell::RefCell<crate::boss::Cams>,
    t: Tables,
    scene: Scene,
    party: Party,
    me: usize,
    rand: Rand,
    cc: RefCell<Genrand>,
    count: u32,
}

fn pc(ty: i32, id: i16, x: f32) -> Char {
    let p =
        SpcParam { base: Base { ty, id, level: 50, ..Base::default() }, max_hp: 900, max_sp: 90, ..Default::default() };
    let mut c = Char::pc(p);
    c.pos = [x.to_bits(), 0, 0, ONE];
    c.pos_p = c.pos;
    c.affect.func = AffectFunc::None;
    c
}

fn fight() -> Option<Fight> {
    if !piney_data::store::work_tables(Volume::Mut).join("combat.bin").is_file() {
        return None;
    }
    let t = Tables::of(Volume::Mut);
    let mut scene = Scene::default();
    let kite = scene.add(pc(7, 0, 0.0), 0);
    let member = scene.add(pc(6, 1, 300.0), 0);
    let mut ch = Char::foe(t.bosses[ROW].clone());
    ch.condition_num = -1;
    ch.affect.func = AffectFunc::Boss;
    let me = scene.add(ch, 3);
    let party = Party { members: [Some(kite), Some(member), None], ids: [0, 1, -1], num: 2 };
    let mut f = Fight {
        cams: std::cell::RefCell::new(crate::boss::Cams::at_rest(Volume::Mut)),
        t,
        scene,
        party,
        me,
        rand: Rand(11),
        cc: RefCell::new(Genrand::seeded(4357)),
        count: 0,
    };
    let b = f.with_cx(|cx| new(cx, [0, 0, 0, ONE], VF0, VF0));
    f.scene.chars[me].foe_state_mut().unwrap().boss = Some(Box::new(b));
    Some(f)
}

/// The field as the tests have it: the body's leaves hung in a row 500
/// behind and 300 up.
#[derive(Clone)]
struct Hangs;

impl crate::boss::Field for Hangs {
    fn switch(&mut self, _: usize, hit: &mut crate::world::CharHit, on: bool) {
        hit.sw = on;
    }

    fn collide(&mut self, _: usize, hit: &mut crate::world::CharHit) -> bool {
        hit.offset = [0; 4];
        false
    }

    fn sync(&mut self, _: usize, _: &crate::world::CharHit) {}

    fn node(&mut self, _who: usize, name: &str) -> Option<V4> {
        let k = LEAF_OBJS.iter().position(|&n| n == name)?;
        Some([(k as f32 * 40.0 - 200.0).to_bits(), (-500.0f32).to_bits(), 300.0f32.to_bits(), ONE])
    }
}

impl Fight {
    fn with_cx<R>(&mut self, run: impl FnOnce(&mut Cx) -> R) -> R {
        let clip = |n: &str| Some((60, n.contains("nut")));
        let env = Env { count: self.count, menu_type: -1, ..Env::default() };
        let check = |_: usize| 0;
        let benv = BossEnv { t: &self.t, clips: &clip, env: &env, game_over: false, cc: &self.cc, cams: &self.cams };
        let actx =
            AffectCtx { party: &self.party, menu: true, skill_check: &check, boss: Some(&benv), volume: Volume::Mut };
        let mut none = |_| None;
        let mut land = |_| 0;
        let mut held = self.cc.borrow_mut();
        let mut cx = Cx {
            t: &self.t,
            scene: &mut self.scene,
            party: &self.party,
            world: World { player: self.party.members[0], frame: &IDENTITY, ..World::default() },
            env: &env,
            actx: &actx,
            rand: &mut self.rand,
            cc: &mut *held,
            clips: &clip,
            collide: &mut none,
            field: &mut Hangs,
            game_over: false,
            land: &mut land,
            disc: crate::boss::DiscView::default(),
            gen_alive: &|_| true,
            me: self.me,
            out: Vec::new(),
            ev: Events::new(),
        };
        run(&mut cx)
    }

    /// A frame of the manager's pass and `Main`: what it asked.
    fn frame(&mut self) -> Vec<Out> {
        self.count += 1;
        let me = self.me;
        let mut b = self.scene.chars[me].foe_state_mut().unwrap().boss.take().unwrap();
        let mut out = b.base.take_pending();
        out.extend(self.with_cx(|cx| {
            b.main(cx);
            std::mem::take(&mut cx.out)
        }));
        self.scene.chars[me].foe_state_mut().unwrap().boss = Some(b);
        out
    }

    /// `EntryAffect(ty, p0)` on `on` from Kite.
    fn affect_on(&mut self, on: usize, ty: i16, p0: i16) {
        let kite = self.party.members[0];
        let clip = |n: &str| Some((60, n.contains("nut")));
        let env = Env { count: self.count, menu_type: -1, ..Env::default() };
        let check = |_: usize| 0;
        let benv = BossEnv { t: &self.t, clips: &clip, env: &env, game_over: false, cc: &self.cc, cams: &self.cams };
        let actx =
            AffectCtx { party: &self.party, menu: true, skill_check: &check, boss: Some(&benv), volume: Volume::Mut };
        let mut ev = Events::new();
        affect::entry_affect(
            &self.t,
            &mut self.scene,
            &actx,
            on,
            affect::Affect { by: kite, kind: ty, p: [p0, 0, 0] },
            &mut self.rand,
            &mut ev,
        );
    }

    fn boss(&self) -> &Boss {
        self.scene.chars[self.me].foe_state().unwrap().boss.as_ref().unwrap()
    }

    fn magus(&mut self) -> &mut Magus {
        let b = self.scene.chars[self.me].foe_state_mut().unwrap().boss.as_mut().unwrap();
        b.systems.get_mut::<Magus>().expect("Magus's own")
    }

    fn leaves(&mut self) -> Vec<usize> {
        self.scene.chars[self.me]
            .foe_state()
            .unwrap()
            .boss
            .as_ref()
            .unwrap()
            .systems
            .get::<Leaves>()
            .unwrap()
            .me
            .clone()
    }

    fn leaf(&self, l: usize) -> (&Boss, &Leaf) {
        let b = self.scene.chars[l].foe_state().unwrap().boss.as_ref().unwrap();
        (b, b.systems.get::<Leaf>().expect("a leaf's own"))
    }

    /// Frames until `done` holds (at most `n`).
    fn until(&mut self, n: usize, mut done: impl FnMut(&mut Fight) -> bool) -> Vec<Out> {
        let mut outs = Vec::new();
        for _ in 0..n {
            outs.extend(self.frame());
            if done(self) {
                break;
            }
        }
        outs
    }
}

#[test]
fn stands_behind_kite_with_twelve_leaves_off_the_lists() {
    let Some(mut f) = fight() else { return };
    let me = f.me;
    assert_eq!(f.scene.chars[me].pos[1], (-500.0f32).to_bits(), "500 behind Kite");
    assert!(f.scene.ene_list.contains(&me));
    let leaves = f.leaves();
    assert_eq!(leaves.len(), LEAVES);
    for &l in &leaves {
        assert!(!f.scene.listed(l));
        assert_eq!(f.leaf(l).0.base.exit, 1);
        assert_eq!(f.leaf(l).0.base.act_num, leaf_act::NEUTRAL);
    }
    assert_eq!(f.magus().reserve_leaf_drop, 1);
    assert_eq!(f.magus().dmg_count, 100);
    f.frame();
    assert_eq!(f.boss().base.act_num, act::LEAF_DROP, "the first neutral drops the leaves");
}

#[test]
fn a_dropped_leaf_lands_on_the_lists_and_counts_down() {
    let Some(mut f) = fight() else { return };
    let leaves = f.leaves();
    let l0 = leaves[0];
    f.until(200, |f| f.leaf(l0).1.drop != 0);
    assert_eq!(f.leaf(l0).0.base.act_num, leaf_act::DROP);
    assert_eq!(f.scene.chars[l0].pos[2], 0, "on the ground under its place");
    f.until(100, |f| f.leaf(l0).0.base.act_num == leaf_act::COUNT_DOWN);
    assert!(f.scene.listed(l0), "landed: on the lists");
    assert_eq!(f.leaf(l0).1.exp_cntr, 450);
}

#[test]
fn a_leaf_hit_to_death_fades_and_goes() {
    let Some(mut f) = fight() else { return };
    let l0 = f.leaves()[0];
    f.until(400, |f| f.scene.listed(l0));
    f.affect_on(l0, 1, 30000);
    assert_eq!(f.scene.chars[l0].hp, 0);
    assert_eq!(f.leaf(l0).0.base.act_num, leaf_act::DIE);
    let outs = f.until(60, |f| f.leaf(l0).0.base.exit != 0);
    assert_eq!(f.leaf(l0).0.base.exit, 1);
    assert!(!f.scene.listed(l0));
    assert!(outs.iter().any(|o| matches!(o, Out::Effect { kind: EffKind::LeafRing, .. })));
}

#[test]
fn a_leaf_left_alone_bursts_and_magus_rises_then_falls() {
    let Some(mut f) = fight() else { return };
    let l0 = f.leaves()[0];
    let mut rose = false;
    let outs = f.until(2000, |f| {
        rose |= f.boss().base.act_num == act::RISE;
        rose && f.boss().base.act_num == act::NEUTRAL
    });
    assert!(rose, "the countdown's end lifts Magus");
    assert_eq!(f.boss().base.act_num, act::NEUTRAL);
    assert_eq!(f.leaf(l0).1.explode, 1);
    assert_eq!(f.leaf(l0).0.base.exit, 1);
    assert!(outs.contains(&Out::Cinema(Some(10))));
    assert_eq!(f.cams.get_mut().list.id(), CamId::Field, "camera 1 once down");
}

#[test]
fn drained_to_the_epitaph_then_dies_and_exits() {
    let Some(mut f) = fight() else { return };
    f.frame();
    let me = f.me;
    f.affect_on(me, 13, 0);
    f.frame();
    assert_eq!(f.boss().base.act_num, act::EPITAPH);
    assert_eq!(f.magus().epitaph, 1);
    assert_eq!(f.boss().base.cheat_hp, 0);
    for l in f.leaves() {
        assert_eq!(f.leaf(l).0.base.exit, 1, "the leaves go");
    }
    f.affect_on(me, 21, 0);
    assert_eq!(f.scene.chars[me].hp, 4500);
    let mut dead = false;
    for _ in 0..400 {
        if f.boss().base.act_num != act::DIE {
            f.affect_on(me, 1, 1000);
        }
        f.frame();
        dead |= f.boss().base.act_num == act::DIE;
        if f.boss().base.exit != 0 {
            break;
        }
    }
    assert!(dead, "hit to death");
    assert_eq!(f.boss().base.exit, 1, "the dead effect over, the task's exit");
    assert!(!f.scene.ene_list.contains(&me));
}

#[test]
fn past_half_the_gauge_the_laser_comes() {
    let Some(mut f) = fight() else { return };
    let me = f.me;
    let max = f.t.bosses[ROW].max_pp;
    f.scene.param_mut(me).unwrap().pp = max;
    f.affect_on(me, 1, 10);
    assert_eq!(f.magus().reserve_laser, 1);
    assert_eq!(f.magus().high_drive, 1);
    f.frame();
    assert_eq!(f.boss().base.act_num, act::LASER, "no leaf down: the laser");
    let outs = f.until(600, |f| f.boss().base.act_num == act::NEUTRAL);
    assert_eq!(f.boss().base.act_num, act::NEUTRAL);
    assert_eq!(f.magus().cam_id, 1);
    assert!(outs.contains(&Out::Cinema(Some(9))));
    assert_eq!(
        outs.iter()
            .filter(|o| matches!(o, Out::Fx(FxCall::Magus(Pic::Particles { which: super::Gen::Thunder, .. }))))
            .count(),
        12
    );
    assert_eq!(f.boss().base.lock_player, 0);
}
