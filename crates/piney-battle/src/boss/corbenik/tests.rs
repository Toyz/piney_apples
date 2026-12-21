//! Corbenik's first form on a small scene: Kite and a member on
//! Quarantine's tables, every clip 60 frames long, the land everywhere.

use std::cell::RefCell;

use piney_data::volume::Volume;
use piney_data::vu0::ONE;

use super::first::{self, First, act};
use super::seed::{self, Seed};
use super::{Pic, ROW, SEEDS};
use crate::boss::{Boss, BossEnv, Cx, FxCall, Out, Tbl, VF0};
use crate::chara::{AffectFunc, Char, Env};
use crate::enemy::ai::{Genrand, IDENTITY, World};
use crate::event::Events;
use crate::param::{Base, SpcParam};
use crate::rand::Rand;
use crate::rules::affect::{self, AffectCtx};
use crate::rules::exp::Party;
use crate::scene::Scene;
use crate::tables::Tables;
use crate::world::CharHit;

/// Land under every place.
#[derive(Clone)]
struct Land;

impl crate::boss::Field for Land {
    fn switch(&mut self, _: usize, hit: &mut CharHit, on: bool) {
        hit.sw = on;
    }

    fn collide(&mut self, _: usize, hit: &mut CharHit) -> bool {
        hit.offset = [0; 4];
        false
    }

    fn sync(&mut self, _: usize, _: &CharHit) {}

    fn line(&mut self, _: [u32; 4], ep: [u32; 4], _: u32) -> Option<[u32; 4]> {
        Some(ep)
    }
}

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
    let p = SpcParam {
        base: Base { ty, id, level: 70, ..Base::default() },
        max_hp: 1300,
        max_sp: 220,
        ..Default::default()
    };
    let mut c = Char::pc(p);
    c.pos = [x.to_bits(), 0, 0, ONE];
    c.pos_p = c.pos;
    c.affect.func = AffectFunc::None;
    c
}

fn fight() -> Option<Fight> {
    if !piney_data::store::work_tables(Volume::Qua).join("combat.bin").is_file() {
        return None;
    }
    let t = Tables::of(Volume::Qua);
    let mut scene = Scene::default();
    let kite = scene.add(pc(7, 0, 0.0), 0);
    let member = scene.add(pc(6, 1, 300.0), 0);
    let mut ch = Char::foe(t.bosses[ROW].clone());
    ch.condition_num = -1;
    ch.affect.func = AffectFunc::Boss;
    let me = scene.add(ch, 3);
    let party = Party { members: [Some(kite), Some(member), None], ids: [0, 1, -1], num: 2 };
    let mut f = Fight {
        cams: std::cell::RefCell::new(crate::boss::Cams::at_rest(Volume::Qua)),
        t,
        scene,
        party,
        me,
        rand: Rand(11),
        cc: RefCell::new(Genrand::seeded(4357)),
        count: 0,
    };
    let b = f.with_cx(|cx| first::new(cx, [0, 0, 0, ONE], VF0, VF0)).0;
    f.scene.chars[me].foe_state_mut().unwrap().boss = Some(Box::new(b));
    Some(f)
}

impl Fight {
    fn with_cx<R>(&mut self, run: impl FnOnce(&mut Cx) -> R) -> (R, Vec<Out>) {
        let clip = |_: &str| Some((60, false));
        let env = Env { count: self.count, menu_type: -1, ..Env::default() };
        let check = |_: usize| 0;
        let benv = BossEnv { t: &self.t, clips: &clip, env: &env, game_over: false, cc: &self.cc, cams: &self.cams };
        let actx =
            AffectCtx { party: &self.party, menu: true, skill_check: &check, boss: Some(&benv), volume: Volume::Qua };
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
            field: &mut Land,
            game_over: false,
            land: &mut land,
            disc: crate::boss::DiscView::default(),
            gen_alive: &|_| true,
            me: self.me,
            out: Vec::new(),
            ev: Events::new(),
        };
        let r = run(&mut cx);
        (r, cx.out)
    }

    /// One frame of the boss's task: what it asked.
    fn frame(&mut self) -> Vec<Out> {
        self.count += 1;
        let me = self.me;
        let mut b = self.scene.chars[me].foe_state_mut().unwrap().boss.take().unwrap();
        let (_, out) = self.with_cx(|cx| b.main(cx));
        self.scene.chars[me].foe_state_mut().unwrap().boss = Some(b);
        out
    }

    /// `EntryAffect(ty, p0, sid)` on `on` from Kite: what it asked.
    fn affect(&mut self, on: usize, ty: i16, p0: i16, sid: i16) -> Vec<Out> {
        let kite = self.party.members[0];
        let clip = |_: &str| Some((60, false));
        let env = Env { count: self.count, menu_type: -1, ..Env::default() };
        let check = |_: usize| 0;
        let benv = BossEnv { t: &self.t, clips: &clip, env: &env, game_over: false, cc: &self.cc, cams: &self.cams };
        let actx =
            AffectCtx { party: &self.party, menu: true, skill_check: &check, boss: Some(&benv), volume: Volume::Qua };
        let mut ev = Events::new();
        affect::entry_affect(
            &self.t,
            &mut self.scene,
            &actx,
            on,
            affect::Affect { by: kite, kind: ty, p: [p0, sid, 0] },
            &mut self.rand,
            &mut ev,
        );
        self.scene.chars[on].foe_state_mut().unwrap().boss.as_mut().unwrap().base.take_pending()
    }

    fn boss(&mut self) -> &mut Boss {
        self.scene.chars[self.me].foe_state_mut().unwrap().boss.as_mut().unwrap()
    }

    fn first(&mut self) -> First {
        self.boss().systems.get::<First>().expect("the first form's own").clone()
    }

    fn seed(&self, s: usize) -> (Boss, Seed) {
        let b = self.scene.chars[s].foe_state().unwrap().boss.as_ref().unwrap();
        let x = b.systems.get::<Seed>().expect("a seed's own");
        ((**b).clone(), x.clone())
    }
}

#[test]
fn stands_behind_kite_with_its_seeds_put_away() {
    let Some(mut f) = fight() else { return };
    let me = f.me;
    assert_eq!(f.scene.chars[me].pos[1], 0xc3fa_0000, "500 behind Kite");
    assert_eq!(f.scene.chars[me].pos[2], 0x4120_0000, "10 up");
    assert_eq!(f.boss().base.pat_tbl, Tbl::Normal);
    assert_eq!(f.boss().base.stop_time, 60, "the table's first wait");
    let x = f.first();
    assert_eq!(x.entry_seed_num, 1);
    for s in x.seed_me {
        let (b, _) = f.seed(s);
        assert_eq!((b.base.exit, b.base.act_num, b.base.act_forbid), (1, seed::act::WAIT, 3));
        assert!(!f.scene.listed(s), "a seed starts off the lists");
    }
}

#[test]
fn the_seeds_fly_count_down_and_burst() {
    let Some(mut f) = fight() else { return };
    let mut outs = Vec::new();
    for _ in 0..1200 {
        outs.extend(f.frame());
    }
    let thrown = outs.iter().filter(|o| matches!(o, Out::Se3dNote { se: 65, note: 65, .. })).count();
    assert!(thrown >= 3, "the seeds bounce ({thrown})");
    assert!(outs.iter().any(|o| matches!(o, Out::Count { n: 5, .. })), "5 seconds at first");
    let bursts = outs.iter().filter(|o| matches!(o, Out::Fx(FxCall::Corbenik(Pic::Burst { .. })))).count();
    assert!(bursts >= 3, "the seeds burst ({bursts})");
}

#[test]
fn its_death_takes_the_seeds_and_holds_their_counts() {
    let Some(mut f) = fight() else { return };
    for _ in 0..200 {
        f.frame();
    }
    let me = f.me;
    let live: Vec<usize> = f.first().seed_me.into_iter().filter(|&s| f.seed(s).0.base.exit == 0).collect();
    f.scene.chars[me].hp = 1;
    f.affect(me, 1, 10, 0);
    assert_eq!(f.boss().base.act_num, act::DIE);
    assert!(f.first().pause_cnt_down);
    for s in live {
        assert_eq!(f.seed(s).0.base.act_num, seed::act::DEAD);
    }
    let mut stream = false;
    for _ in 0..300 {
        stream |= f.frame().iter().any(|o| matches!(o, Out::StreamMenu { stream: 106, mask: 512 }));
    }
    assert!(stream, "menu 74's stream 106 at 250 frames");
}

#[test]
fn a_spell_on_a_seed_shows_its_shield() {
    let Some(mut f) = fight() else { return };
    // A seed lying still, back on the lists.
    let mut s = None;
    for _ in 0..600 {
        f.frame();
        s = f.first().seed_me.into_iter().find(|&k| f.scene.listed(k));
        if s.is_some() {
            break;
        }
    }
    let s = s.expect("a seed counts down");
    let spell = (1..f.t.skills.len() as i32).find(|&k| crate::rules::skill::check_type_of(&f.t, k) == 1).unwrap();
    let out = f.affect(s, 1, 5, spell as i16);
    assert!(out.contains(&Pic::SeedShield { seed: s }.into()));
    let out = f.affect(s, 1, 5, 1);
    assert!(!out.iter().any(|o| matches!(o, Out::Fx(FxCall::Corbenik(Pic::SeedShield { .. })))));
    assert_eq!(f.seed(s).0.base.act_num, seed::act::COUNT_DOWN, "its count goes on");
    assert_eq!(f.first().seed_me.len(), SEEDS);
}

#[test]
fn a_flush_shrinks_in_ten_steps() {
    let mut fl = super::eff::Flush::new(VF0, 0x447a_0000, 0);
    let Some(mut f) = fight() else { return };
    let mut n = 0;
    while f.with_cx(|cx| fl.draw(cx)).0 {
        n += 1;
        assert!(n < 100);
    }
    assert_eq!(n, 10, "ten draws on, off at the eleventh");
}

// --- the second form ----------------------------------------------------------------------------

fn fight_b() -> Option<Fight> {
    let mut f = fight()?;
    let me = f.me;
    let t = f.t.bosses[super::second::ROW].clone();
    let mut ch = Char::foe(t);
    ch.condition_num = -1;
    ch.affect.func = AffectFunc::Boss;
    f.scene.chars[me] = ch;
    let b = f.with_cx(|cx| super::second::new(cx, [0, 0, 0, ONE], VF0, VF0, Default::default())).0;
    f.scene.chars[me].foe_state_mut().unwrap().boss = Some(Box::new(b));
    Some(f)
}

impl Fight {
    fn second(&mut self) -> super::second::Second {
        self.boss().systems.get::<super::second::Second>().expect("the second form's own").clone()
    }
}

#[test]
fn the_second_form_stands_with_its_roots_put_away() {
    let Some(mut f) = fight_b() else { return };
    let x = f.second();
    assert!(!x.barrier);
    assert_eq!(f.boss().base.pat_tbl, Tbl::Normal);
    for r in x.root_me {
        let b = f.scene.chars[r].foe_state().unwrap().boss.as_ref().unwrap();
        assert_eq!(b.base.exit, 1, "a root starts exited");
    }
}

#[test]
fn its_hp_brings_the_super_table_and_asks_for_the_barrier() {
    let Some(mut f) = fight_b() else { return };
    let me = f.me;
    let max = f.scene.chars[me].max_hp;
    f.scene.chars[me].hp = max / 2 + 1;
    f.affect(me, 1, 2, 0);
    assert_eq!(f.boss().base.pat_tbl, Tbl::Super);
    let before = f.scene.chars[me].hp;
    f.affect(me, 1, before - max / 5, 0);
    let x = f.second();
    assert!(x.reserve_setup_barrier);
    assert_eq!(x.life_counter, i32::from(before), "the barrier's count is the HP before the blow");
}

#[test]
fn the_barrier_takes_the_blows_and_its_count_kills() {
    let Some(mut f) = fight_b() else { return };
    let me = f.me;
    let hp = f.scene.chars[me].hp;
    if let Some(x) = f.boss().systems.get_mut::<super::second::Second>() {
        x.barrier = true;
        x.life_counter = 4100;
    }
    let out = f.affect(me, 1, 200, 0);
    assert!(out.contains(&Out::FlyFont { kind: 2, n: 0 }), "a blow on the barrier shows 0");
    assert_eq!(f.scene.chars[me].hp, hp, "the body's HP untouched");
    let x = f.second();
    assert!(x.msg_shown && x.msg_count == 3630, "under 4000 the message and its wait");
    assert_eq!(f.boss().base.act_num, super::second::act::BARRIER_MSG);
    f.affect(me, 1, 30000, 0);
    assert_eq!(f.boss().base.act_num, super::second::act::DIE, "the count out: the death");
}

// --- the third form -----------------------------------------------------------------------------

fn fight_c() -> Option<Fight> {
    let mut f = fight()?;
    let me = f.me;
    let t = f.t.bosses[super::third::ROW].clone();
    let mut ch = Char::foe(t);
    ch.condition_num = -1;
    ch.affect.func = AffectFunc::Boss;
    f.scene.chars[me] = ch;
    let dummy = [0, 0, 0x4396_0000, ONE];
    let b = f.with_cx(|cx| super::third::new(cx, [0, 0, 0, ONE], VF0, VF0, dummy)).0;
    f.scene.chars[me].foe_state_mut().unwrap().boss = Some(Box::new(b));
    Some(f)
}

impl Fight {
    fn third(&mut self) -> super::third::Third {
        self.boss().systems.get::<super::third::Third>().expect("the third form's own").clone()
    }

    fn part(&self, c: usize) -> &Boss {
        self.scene.chars[c].foe_state().unwrap().boss.as_ref().unwrap()
    }
}

#[test]
fn the_third_form_rides_its_eyes_on_the_dummy() {
    let Some(mut f) = fight_c() else { return };
    let x = f.third();
    for &k in &x.killer_me {
        assert_eq!(f.part(k).base.exit, 1, "a killer eye starts out");
    }
    f.frame();
    let x = f.third();
    // The body drew: the dummy is 300 over its place, and each eye rides
    // it on its offset.
    let pos = f.scene.chars[f.me].pos;
    for &e in &x.eye_me {
        assert_eq!(f.part(e).base.exit, 0, "an eye is in");
        let (ep, b) = (f.scene.chars[e].pos, f.part(e));
        let y = b.systems.get::<super::eye::Eye>().expect("an eye's own");
        let want = crate::geom::vadd([pos[0], pos[1], piney_data::field::ee::add(pos[2], 0x4396_0000), ONE], y.pos_b);
        assert_eq!(ep[..3], want[..3], "on the dummy plus its offset");
    }
}

#[test]
fn half_its_hp_turns_the_table_with_stream_88() {
    let Some(mut f) = fight_c() else { return };
    let me = f.me;
    let max = f.scene.chars[me].max_hp;
    f.scene.chars[me].hp = max / 2 + 1;
    let out = f.affect(me, 1, 2, 0);
    let _ = out;
    assert_eq!(f.boss().base.pat_tbl, Tbl::Super);
    assert!(f.third().half);
    f.affect(me, 1, 2, 0);
    assert!(f.third().half, "only once");
}

#[test]
fn the_eye_entry_throws_the_killer_eyes() {
    let Some(mut f) = fight_c() else { return };
    f.frame();
    {
        let b = f.boss();
        (b.base.act_num, b.base.act_proccess, b.base.act_count) = (super::third::act::ENTRY_EYE, 0, 0);
    }
    f.frame();
    let x = f.third();
    for &k in &x.killer_me {
        let b = f.part(k);
        assert_eq!((b.base.exit, b.base.act_num), (0, super::eye::killer_act::GENERATE), "born and thrown");
    }
    for _ in 0..400 {
        f.frame();
    }
    let x = f.third();
    for &k in &x.killer_me {
        assert!(f.scene.listed(k), "on the lists once landed");
        assert!(super::eye::KILLER_ROW as i16 <= f.scene.chars[k].id(), "its own row");
    }
}

#[test]
fn the_camera_fades_the_body_as_ccboss_draw_does() {
    let Some(mut f) = fight_c() else { return };
    f.frame();
    // Camera 3 made active at the eye (CamMain moves camera 2 only).
    let at = |f: &mut Fight, dx: f32, eye_view: bool| {
        let pos = f.scene.chars[f.me].pos;
        let e = f.cams.get_mut().list.cam_mut(crate::camera::CamId::Event);
        e.pos = [piney_data::field::ee::add(pos[0], dx.to_bits()), pos[1], pos[2], ONE];
        e.deg = [0; 2];
        e.kind = if eye_view { crate::camera::kind::EYE } else { crate::camera::kind::FOLLOW };
        f.cams.get_mut().list.change(crate::camera::CamId::Event);
    };
    // Far past 7000 and its 600: gone, not drawn.
    at(&mut f, 9000.0, false);
    f.frame();
    let b = f.boss();
    assert_eq!((b.base.transparency, b.base.drawn), (0, false), "faded out past the far end");
    // The eye view never fades.
    at(&mut f, 9000.0, true);
    f.frame();
    let b = f.boss();
    assert_eq!((b.base.transparency, b.base.drawn), (b.base.set_transparency, true), "the eye view: setTransparency");
    // Inside the far end: setTransparency as it is.
    at(&mut f, 2000.0, false);
    f.frame();
    let b = f.boss();
    assert_eq!(b.base.transparency, b.base.set_transparency, "near enough: no fade");
}
