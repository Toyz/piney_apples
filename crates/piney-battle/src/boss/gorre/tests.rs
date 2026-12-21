//! Gorre's rules on a small scene: Kite and a member on Outbreak's tables,
//! every clip 60 frames long.

use std::cell::RefCell;

use super::*;
use crate::boss::BossEnv;
use crate::chara::{AffectFunc, Char, Env};
use crate::enemy::ai::{Genrand, IDENTITY, World};
use crate::event::Events;
use crate::param::{Base, SpcParam};
use crate::rand::Rand;
use crate::rules::affect::AffectCtx;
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
    if !piney_data::store::work_tables(Volume::Out).join("combat.bin").is_file() {
        return None;
    }
    let t = Tables::of(Volume::Out);
    let mut scene = Scene::default();
    let kite = scene.add(pc(7, 0, 0.0), 0);
    let member = scene.add(pc(6, 1, 300.0), 0);
    let mut ch = Char::foe(t.bosses[ROW].clone());
    ch.condition_num = -1;
    ch.affect.func = AffectFunc::Boss;
    let me = scene.add(ch, 3);
    let party = Party { members: [Some(kite), Some(member), None], ids: [0, 1, -1], num: 2 };
    let mut f = Fight {
        cams: std::cell::RefCell::new(crate::boss::Cams::at_rest(Volume::Out)),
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

impl Fight {
    fn with_cx<R>(&mut self, run: impl FnOnce(&mut Cx) -> R) -> R {
        let clip = |n: &str| Some((60, n.contains("nut")));
        let env = Env { count: self.count, menu_type: -1, ..Env::default() };
        let check = |_: usize| 0;
        let benv = BossEnv { t: &self.t, clips: &clip, env: &env, game_over: false, cc: &self.cc, cams: &self.cams };
        let actx =
            AffectCtx { party: &self.party, menu: true, skill_check: &check, boss: Some(&benv), volume: Volume::Out };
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
            field: &mut crate::boss::NoField,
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

    /// `EntryAffect(on, Kite, kind, p0)` between frames.
    fn entry(&mut self, on: usize, kind: i16, p0: i16) {
        let clip = |n: &str| Some((60, n.contains("nut")));
        let env = Env { count: self.count, menu_type: -1, ..Env::default() };
        let check = |_: usize| 0;
        let benv = BossEnv { t: &self.t, clips: &clip, env: &env, game_over: false, cc: &self.cc, cams: &self.cams };
        let actx =
            AffectCtx { party: &self.party, menu: true, skill_check: &check, boss: Some(&benv), volume: Volume::Out };
        let mut ev = Events::new();
        let kite = self.party.members[0];
        crate::rules::affect::entry_affect(
            &self.t,
            &mut self.scene,
            &actx,
            on,
            crate::rules::affect::Affect { by: kite, kind, p: [p0, 0, 0] },
            &mut self.rand,
            &mut ev,
        );
    }

    /// A frame of the manager's pass and `Main`. Its own skills end at
    /// once.
    fn frame(&mut self) -> Vec<Out> {
        self.count += 1;
        let me = self.me;
        self.scene.chars[me].skill_id = 0;
        let mut b = self.scene.chars[me].foe_state_mut().unwrap().boss.take().unwrap();
        let mut out = b.base.take_pending();
        out.extend(self.with_cx(|cx| {
            b.main(cx);
            std::mem::take(&mut cx.out)
        }));
        self.scene.chars[me].foe_state_mut().unwrap().boss = Some(b);
        out
    }

    fn boss(&mut self) -> &mut Boss {
        self.scene.chars[self.me].foe_state_mut().unwrap().boss.as_mut().unwrap()
    }

    fn gorre(&mut self) -> &mut Gorre {
        self.boss().systems.get_mut::<Gorre>().expect("Gorre's own")
    }

    /// The brothers' characters.
    fn brothers(&mut self) -> [usize; 2] {
        self.boss().systems.get::<Brothers>().expect("Gorre's brothers").me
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
fn stands_behind_kite_with_two_brothers_beside_it() {
    let Some(mut f) = fight() else { return };
    let me = f.me;
    assert_eq!(f.scene.chars[me].pos[1], (-500.0f32).to_bits(), "500 behind Kite");
    assert!(!f.scene.ene_list.contains(&me), "Gorre itself is never listed");
    assert_eq!(f.boss().base.pat_tbl, Tbl::Normal);
    assert_eq!(f.boss().base.act_num, act::NEUTRAL);
    let br = f.brothers();
    assert_ne!(br[0], br[1], "two distinct brothers");
    for m in br {
        assert!(f.scene.ene_list.contains(&m), "each brother entered");
        let Some(bb) = f.scene.chars[m].foe_state().unwrap().boss.as_ref() else { panic!("no boss on the brother") };
        assert!(bb.def == &crate::boss::defs::BROTHER && bb.systems.get::<Brother>().is_some());
    }
}

#[test]
fn runs_its_first_pattern_without_panicking() {
    let Some(mut f) = fight() else { return };
    f.until(400, |_| false);
    // Reaching here (no panic, no infinite recursion) is the assertion:
    // the pattern table, Think's dispatch and both brothers' frames all
    // ran across several act changes.
    assert!(f.boss().base.pat_num != 0 || f.boss().base.act_num != act::NEUTRAL);
}

/// An `EntryAffect` on a brother (Kite's), as a hit, a drain or a heal.
fn affect_brother(f: &mut Fight, k: usize, kind: i16, p0: i16) {
    let on = f.brothers()[k];
    f.entry(on, kind, p0);
}

#[test]
fn a_hit_on_a_brother_takes_the_three_s_one_hp() {
    let Some(mut f) = fight() else { return };
    let br = f.brothers();
    let (hp, mhp) = (f.scene.chars[br[0]].hp, f.scene.chars[br[0]].max_hp);
    affect_brother(&mut f, 0, 1, 1000);
    // cheatHP: a tenth, never under half.
    let want = (hp - 100).max(mhp / 2);
    for c in [f.me, br[0], br[1]] {
        assert_eq!(f.scene.chars[c].hp, want);
    }
}

#[test]
fn a_drain_on_a_brother_drains_gorre() {
    let Some(mut f) = fight() else { return };
    affect_brother(&mut f, 1, 13, 0);
    f.frame();
    assert_eq!(f.gorre().pat_mode, 2);
    let b = f.boss();
    assert_eq!(b.base.epitaph, 1);
    assert_eq!(b.base.pat_tbl, Tbl::Epitaph);
    assert_eq!(b.base.cheat_hp, 0);
}

#[test]
fn the_three_fall_together_and_the_fight_ends() {
    let Some(mut f) = fight() else { return };
    affect_brother(&mut f, 1, 13, 0);
    f.frame();
    affect_brother(&mut f, 0, 1, i16::MAX);
    assert_eq!(f.boss().base.act_num, act::DEAD);
    let br = f.brothers();
    f.until(600, |f| f.boss().base.exit != 0);
    assert_ne!(f.boss().base.exit, 0, "both brothers' dead effects over");
    for m in br {
        assert!(!f.scene.ene_list.contains(&m), "the brothers off the lists");
    }
}

#[test]
fn the_tables_run_to_their_closing_minus_one() {
    if fight().is_none() {
        return;
    }
    let c = combat::of(Volume::Out);
    // Pattern 10's operand is a -1 too; Outbreak's Super table is four
    // words longer than its symbol's size (Infection's).
    for (t, n) in [(c.gorre_normal, 39), (c.gorre_super, 51), (c.gorre_epitaph, 26)] {
        assert_eq!(t.len(), n);
        assert_eq!(t.last(), Some(&-1));
    }
    let four = |v: &[i32]| -> [i32; 4] { std::array::from_fn(|k| pick(v, k)) };
    assert_eq!(four(c.gorre_skills), [157, 158, 159, 160]);
    assert_eq!(four(c.gorre_magic_skills), [200, 212, 232, 264]);
    assert_eq!(four(c.gorre_tornade_skills), [200, 212, 232, 264]);
}
