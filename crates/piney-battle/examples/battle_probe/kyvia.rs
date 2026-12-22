//! `battle_probe` requests for Kyvia (`piney_battle::boss::kyvia`), as
//! `tools/test_battle_kyvia_rs.py` sends them: `kyviaclips F` (the clips of
//! fight F's file, `x01` or `x02`, `xeffect`, `particle`) and `kyvia F ...`:
//! the body made on a scene, then FRAMES frames of the manager's pass and
//! `Main`, the disc and the camera scripted (the disc rides RIDE2 frames
//! after each `Move`), affects before each (0 a hit on the core, 1 on
//! gomora P1, 2 a heal on the core). One JSON line: the state after the
//! constructor, then each frame.

use piney_battle::boss::kyvia::core::Core;
use piney_battle::boss::kyvia::fourth::Places;
use piney_battle::boss::kyvia::gomora::Gomora;
use piney_battle::boss::kyvia::{Disc, Fight, Gen, GenOp, Held, Kyvia, Place, SlaveCore};
use piney_battle::boss::{Boss, BossEnv, Cx, DiscView, EffKind, FadeView, Field, Follow, Fx, FxCall, Out, Picture};
use piney_battle::chara::{AffectFunc, Env};
use piney_battle::enemy::ai::{Genrand, IDENTITY, World};
use piney_battle::event::{Event, Events, Who};
use piney_battle::param::cond;
use piney_battle::rand::Rand;
use piney_battle::rules::affect::{self, AffectCtx};
use piney_battle::rules::exp::Party;
use piney_battle::scene::Scene;
use piney_battle::tables::Tables;
use piney_battle::world::{CharHit, char_push};
use piney_data::field::ee;
use std::cell::RefCell;
use std::collections::HashSet;

use crate::boss::{eff_num, out_json};
use piney_probe::{Counted, Error};

use crate::Toks;
use crate::boss::{CamSet, ProbeBlur};
use crate::probe::{BossProbe, Clips, Fighters, Members, Menu, Point, load_clips};

type V4 = [u32; 4];

/// Its requests: `kyviaclips` and `kyvia`, each after the fight (1 or 2).
pub(crate) struct Cases;

impl BossProbe for Cases {
    const NAME: &'static str = "kyvia";
    const RUNS: &'static [&'static str] = &[""];
    /// The fight and the clips of its file, the effects' and the particles'.
    type Data = (Fight, Clips);

    type Case = Request;

    fn key(t: &mut Toks) -> Result<String, Error> {
        Ok(t.arg::<i32>()?.to_string())
    }

    fn case(_: &str, key: &str, t: &mut Toks) -> Result<Request, Error> {
        Request::read(fight(key)?, t)
    }

    fn load(iso: &str, key: &str) -> (Fight, Clips) {
        let fight = fight(key).expect("a fight's code");
        (fight, load_clips(iso, &[fight.file(), "xeffect", "particle"], |_, _, _| {}))
    }

    fn clips(data: &(Fight, Clips)) -> &Clips {
        &data.1
    }

    fn run(_: &str, tables: &Tables, (fight, clips): &(Fight, Clips), req: Request) -> String {
        run(*fight, tables, clips, req)
    }
}

/// The fight a request's key names.
fn fight(key: &str) -> Result<Fight, Error> {
    key.parse::<i32>()
        .ok()
        .and_then(|k| Fight::of_code(k + 11))
        .ok_or_else(|| Error::Bad { what: "a fight", word: key.into() })
}

/// A run: the fighters, the party, the boss's index, the marker, the
/// generators, the frame count and frames, the second ride, whether Kite
/// moves and his place before each frame, the scripted affects (`FRAME
/// KIND WHO P0 P1`), the menu types, the fourth fight's walks (Kite set
/// down at a place on a frame), the blur and the cameras.
pub(crate) struct Request {
    scene: Scene,
    party: Members,
    me: usize,
    marker: V4,
    rand: Rand,
    cc: Genrand,
    count0: u32,
    frames: usize,
    ride2: i32,
    moving: Vec<bool>,
    prev: Vec<V4>,
    script: Vec<(usize, i32, usize, i16, i16)>,
    menus: Vec<(usize, i32)>,
    walks: Vec<(usize, V4)>,
    blur: ProbeBlur,
    cams: CamSet,
}

impl Request {
    fn read(fight: Fight, t: &mut Toks) -> Result<Request, Error> {
        let Fighters(scene) = t.arg()?;
        let party = t.arg()?;
        let me = t.arg()?;
        let Point(marker) = t.arg()?;
        let rand = Rand(t.arg()?);
        let mut cc = Genrand::seeded(t.arg()?);
        cc.mti = t.arg()?;
        let (count0, frames, ride2) = t.arg()?;
        let moving = (0..frames).map(|_| t.arg()).collect::<Result<_, _>>()?;
        let prev = (0..frames).map(|_| t.arg::<Point>().map(|p| p.0)).collect::<Result<_, _>>()?;
        let Counted(script) = t.arg()?;
        let Counted(menus) = t.arg()?;
        let walks = if fight == Fight::Fourth {
            t.arg::<Counted<(usize, Point)>>()?.0.into_iter().map(|(f, p)| (f, p.0)).collect()
        } else {
            Vec::new()
        };
        let (blur, cams) = t.arg()?;
        Ok(Request {
            scene,
            party,
            me,
            marker,
            rand,
            cc,
            count0,
            frames,
            ride2,
            moving,
            prev,
            script,
            menus,
            walks,
            blur,
            cams,
        })
    }
}

/// `scFadeDef`'s four elements as the harness steps them (main fade.cpp:
/// `EntryFlash`, `EntryFlash2`, `EntryFlash3` the first free one, each
/// frame `SendPacket`'s count).
#[derive(Default)]
struct FakeFade {
    elm: [[i16; 5]; 4],
}

impl FakeFade {
    fn entry(&mut self, e: [i16; 5]) {
        if let Some(s) = self.elm.iter_mut().find(|s| s[0] == 0) {
            *s = e;
        }
    }

    fn take(&mut self, o: &Out) {
        match *o {
            Out::Flash { t, .. } => self.entry([3, 0, t as i16, 0, 0]),
            Out::FlashFade { t_in, t_out, hold: None, .. } => self.entry([5, 0, t_in as i16, t_out as i16, 0]),
            Out::FlashFade { t_in, t_out, hold: Some(h), .. } => {
                self.entry([9, 0, t_in as i16, t_out as i16, h as i16]);
            }
            _ => {}
        }
    }

    fn step(&mut self) {
        for e in self.elm.iter_mut().filter(|e| e[0] & 1 != 0) {
            e[1] += 1;
            if e[1] > e[2] {
                if e[0] & 2 != 0 {
                    e[0] = 0;
                } else if e[0] & 4 != 0 {
                    e[0] = (e[0] & !4) | 2;
                    e[1] = 0;
                    e[2] = e[3];
                } else if e[0] & 8 != 0 {
                    e[0] = (e[0] & !8) | 4;
                    e[1] = 0;
                    e[2] = e[4];
                } else {
                    e[1] = e[2];
                }
            }
        }
    }

    fn view(&self) -> [FadeView; 4] {
        self.elm.map(|e| FadeView { status: e[0], cnt: e[1], tcnt: e[2] })
    }
}

/// The collision list (`ccCharHitTop`) as the harness runs it natively:
/// the body's hit from its constructor, then each gomora's as it enables
/// it, in order; no ground (`ccModelHitCheckQ` finds nothing there).
struct HitList {
    volume: piney_data::volume::Volume,
    chars: Vec<(usize, CharHit)>,
}

impl HitList {
    fn sync(&mut self, who: usize, hit: &CharHit) {
        if let Some(e) = self.chars.iter_mut().find(|(w, _)| *w == who) {
            e.1 = *hit;
        }
    }

    fn push_of(&self, who: usize, hit: &CharHit) -> Option<(V4, u32)> {
        let others = self.chars.iter().filter(|(w, _)| *w != who).map(|(_, h)| (h.pos, h.radius, h.kind));
        char_push(self.volume, hit.pos, hit.radius, hit.mask, others)
    }
}

struct Shared<'l>(&'l RefCell<HitList>);

impl Field for Shared<'_> {
    fn switch(&mut self, who: usize, hit: &mut CharHit, on: bool) {
        let mut l = self.0.borrow_mut();
        if on && !hit.sw {
            hit.sw = true;
            l.chars.push((who, *hit));
        } else if !on && hit.sw {
            hit.sw = false;
            l.chars.retain(|(w, _)| *w != who);
        }
    }

    fn collide(&mut self, who: usize, hit: &mut CharHit) -> bool {
        hit.offset = [0; 4];
        let mut l = self.0.borrow_mut();
        l.sync(who, hit);
        let push = if hit.sw { l.push_of(who, hit) } else { None };
        push.map(|(off, _)| hit.offset = off).is_some()
    }

    fn sync(&mut self, who: usize, hit: &CharHit) {
        self.0.borrow_mut().sync(who, hit);
    }
}

fn ee_vadd(a: V4, b: V4) -> V4 {
    std::array::from_fn(|k| ee::add(a[k], b[k]))
}

struct Case {
    moving: Vec<bool>,
    prev: Vec<V4>,
    marker: V4,
}

fn run(fight: Fight, tables: &Tables, clips: &Clips, req: Request) -> String {
    let Request {
        mut scene,
        party,
        me,
        marker,
        mut rand,
        cc,
        count0,
        frames,
        ride2,
        moving,
        prev,
        script,
        menus,
        walks,
        mut blur,
        cams: CamSet(cams, post),
    } = req;
    let cc = RefCell::new(cc);
    let (members, ids) = (party.members(), party.ids);
    let mut fade = FakeFade::default();
    let case = Case { moving, prev, marker };
    for m in members.iter().flatten() {
        scene.chars[*m].affect.func = AffectFunc::None;
    }
    scene.chars[me].affect.func = AffectFunc::Boss;
    crate::boss::row_size(&mut scene, me, tables);
    let party = Party { members, ids, num: members.iter().flatten().count() as i32 };
    let clip = |name: &str| clips.get(name).copied();
    let mut menu: Menu<7> = Menu::default();
    let mut lines = Vec::new();
    let menu_at = |f: usize| menus.iter().rfind(|(k, _)| *k <= f).map_or(-1, |(_, v)| *v);
    // The frames the disc rides on after the body's `Move`.
    let mut ride = 0;
    let disc = |f: usize, ride: i32, blur: &crate::boss::ProbeBlur, fade: &FakeFade| DiscView {
        moving: case.moving.get(f).copied().unwrap_or(false) || ride > 0,
        prev_pos: case.prev.get(f).copied().unwrap_or(case.marker),
        marker: case.marker,
        blur_abgr: blur.blur.abgr,
        blur_scale: blur.blur.scale,
        blur_exit: blur.blur.exit,
        fades: fade.view(),
    };
    let env0 = Env { count: count0, menu_type: -1, ..Env::default() };
    let check = |_: usize| 0;
    let benv = BossEnv { t: tables, clips: &clip, env: &env0, game_over: false, cc: &cc, cams: &cams };
    let actx =
        AffectCtx { party: &party, menu: true, skill_check: &check, boss: Some(&benv), volume: crate::probe_volume() };
    let list = RefCell::new(HitList { volume: crate::probe_volume(), chars: Vec::new() });
    let mut none = |_| None;
    let mut land = |p: V4| p[2];
    let mut held = cc.borrow_mut();
    let mut cx = Cx {
        t: tables,
        scene: &mut scene,
        party: &party,
        world: World { player: members[0], frame: &IDENTITY, ..World::default() },
        env: &env0,
        actx: &actx,
        rand: &mut rand,
        cc: &mut *held,
        clips: &clip,
        collide: &mut none,
        field: &mut Shared(&list),
        game_over: false,
        land: &mut land,
        disc: disc(0, 0, &blur, &fade),
        gen_alive: &|_| true,
        me,
        out: Vec::new(),
        ev: Events::new(),
    };
    let mut boss = piney_battle::boss::kyvia::new(&mut cx, fight);
    let out = std::mem::take(&mut cx.out);
    drop(cx);
    drop(held);
    // The constructor's SetHitSW: the body first in the list.
    let body = CharHit {
        sw: true,
        kind: scene.chars[me].ty() as u32,
        radius: piney_battle::boss::kyvia::BODY_RADIUS,
        height: scene.chars[me].base().height,
        pos: scene.chars[me].pos,
        ..CharHit::default()
    };
    if boss.base.body_hit_sw != 0 {
        list.borrow_mut().chars.push((me, body));
    }
    // ccBoss::Move's CollisionDetection of the body; after a push its hit
    // stands where the body was put (the push's height dropped).
    let mut body_push = |pos: V4| {
        let mut l = list.borrow_mut();
        let mut h = l.chars.iter().find(|(w, _)| *w == me)?.1;
        h.pos = pos;
        l.sync(me, &h);
        let (off, _) = l.push_of(me, &h)?;
        h.pos = ee_vadd(pos, [off[0], off[1], 0, off[3]]);
        l.sync(me, &h);
        Some(off)
    };
    let mut kept = Kept { roles: roles(&boss, &scene), ..Kept::default() };
    post.apply(&cams, &mut boss.base);
    for o in &out {
        fade.take(o);
    }
    blur.apply(&out);
    let outs: Vec<String> = out.iter().filter_map(|o| kept.out(o)).collect();
    let line = with_ball(
        &frame_json(
            &boss,
            &scene,
            me,
            Rest { kept: &kept, outs: &outs, rand: &rand, cc: &cc.borrow(), menu: &menu.words, blur: &blur.json() },
        ),
        &boss,
    );
    lines.push(crate::boss::with_cams(&line, &cams, &boss.base));
    for f in 0..frames {
        let env =
            Env { count: count0 + 1 + f as u32, menu_type: menu_at(f), menu_forbid: menu.forbid, ..Env::default() };
        let benv = BossEnv { t: tables, clips: &clip, env: &env, game_over: false, cc: &cc, cams: &cams };
        let actx = AffectCtx {
            party: &party,
            menu: true,
            skill_check: &check,
            boss: Some(&benv),
            volume: crate::probe_volume(),
        };
        ride = (ride - 1).max(0);
        for &(_, p) in walks.iter().filter(|w| w.0 == f) {
            if let Some(k) = members[0] {
                scene.chars[k].pos = p;
            }
        }
        scene.chars[me].foe_state_mut().unwrap().boss = Some(Box::new(boss));
        let (core, gomoras) = parts(&scene, me);
        let mut outs = Vec::new();
        let mut out = Vec::new();
        for &(_, kind, who, p0, p1) in script.iter().filter(|s| s.0 == f) {
            let on = match kind {
                1 => gomoras.get(who).copied(),
                _ => core,
            };
            let Some(on) = on else { continue };
            let alive = scene.chars[on].cond[cond::DEAD] == 0
                && scene.chars[on].foe_state().and_then(|x| x.boss.as_ref()).is_some_and(|b| b.base.exit == 0);
            if !alive {
                continue;
            }
            // Kind 3: the core's act forced to `p0` from its start (actNum,
            // actProccess and actCount written), as the harness writes it.
            if kind == 3 {
                if let Some(b) = scene.chars[on].foe_state_mut().and_then(|x| x.boss.as_mut()) {
                    (b.base.act_num, b.base.act_proccess, b.base.act_count) = (p0, 0, 0);
                }
                continue;
            }
            let mut ev = Events::new();
            let kite = members[0];
            let ty = if kind == 2 { 7 } else { 1 };
            affect::entry_affect(
                tables,
                &mut scene,
                &actx,
                on,
                affect::Affect { by: kite, kind: ty, p: [p0, p1, 0] },
                &mut rand,
                &mut ev,
            );
            if let Some(b) = scene.chars[on].foe_state_mut().and_then(|x| x.boss.as_mut()) {
                let p = b.base.take_pending();
                outs.extend(p.iter().filter_map(|o| kept.out(o)));
                out.extend(p);
            }
            for e in ev {
                if let Event::ResistantShield { on: Who::Char(_), magic } = e {
                    outs.push(format!("[\"shield\",{magic}]"));
                }
            }
        }
        boss = *scene.chars[me].foe_state_mut().unwrap().boss.take().unwrap();
        let pending = boss.base.take_pending();
        outs.extend(pending.iter().filter_map(|o| kept.out(o)));
        out.extend(pending);
        // The affects' writes, then the manager's pass (the effects, then
        // the blur's Main), then the boss's.
        blur.apply(&out);
        let mut held = cc.borrow_mut();
        let mut cx = Cx {
            t: tables,
            scene: &mut scene,
            party: &party,
            world: World { player: members[0], frame: &IDENTITY, ..World::default() },
            env: &env,
            actx: &actx,
            rand: &mut rand,
            cc: &mut *held,
            clips: &clip,
            collide: &mut body_push,
            field: &mut Shared(&list),
            game_over: false,
            land: &mut land,
            disc: disc(f, ride, &blur, &fade),
            gen_alive: &|_| true,
            me,
            out: Vec::new(),
            ev: Events::new(),
        };
        boss.effects_pass(&mut cx);
        let fx_out = std::mem::take(&mut cx.out);
        blur.apply(&fx_out);
        blur.frame();
        for o in &fx_out {
            fade.take(o);
        }
        cx.disc.blur_abgr = blur.blur.abgr;
        cx.disc.blur_scale = blur.blur.scale;
        cx.disc.fades = fade.view();
        boss.main(&mut cx);
        let main_out = std::mem::take(&mut cx.out);
        drop(cx);
        drop(held);
        outs.extend(fx_out.iter().chain(&main_out).filter_map(|o| kept.out(o)));
        out.extend(fx_out);
        let pre = out.len();
        out.extend(main_out);
        for o in &out[pre..] {
            fade.take(o);
        }
        for o in &out {
            if !menu.take(o) {
                match o {
                    Out::DummyTarget(t) => menu.words[6] = t.map_or(0, |_| 1),
                    Out::DiscNextStage => ride = ride2,
                    _ => {}
                }
            }
        }
        blur.apply(&out[pre..]);
        fade.step();
        let line = with_ball(
            &frame_json(
                &boss,
                &scene,
                me,
                Rest { kept: &kept, outs: &outs, rand: &rand, cc: &cc.borrow(), menu: &menu.words, blur: &blur.json() },
            ),
            &boss,
        );
        lines.push(crate::boss::with_cams(&line, &cams, &boss.base));
    }
    format!("[{}]", lines.join(","))
}

/// The core's and the gomoras' characters, from the body.
fn roles(b: &Boss, scene: &Scene) -> (Option<usize>, Vec<usize>) {
    let Some(core) = b.systems.get::<SlaveCore>().map(|c| c.me) else { return (None, Vec::new()) };
    let gs = match scene.chars[core].foe_state().and_then(|f| f.boss.as_ref()).and_then(|b| b.systems.get::<Core>()) {
        Some(c) => c.gomoras.clone(),
        None => Vec::new(),
    };
    (Some(core), gs)
}

/// The core's and the gomoras' characters.
fn parts(scene: &Scene, me: usize) -> (Option<usize>, Vec<usize>) {
    let Some(b) = scene.chars[me].foe_state().and_then(|f| f.boss.as_ref()) else { return (None, Vec::new()) };
    roles(b, scene)
}

fn v3(v: &V4) -> String {
    format!("{},{},{}", v[0], v[1], v[2])
}

/// The core's and the gomoras' characters, and the generators the fight
/// holds (as the game's pointers: kills print only for these) and those
/// of them paused: what one run's lines read back.
#[derive(Default)]
struct Kept {
    roles: (Option<usize>, Vec<usize>),
    held: HashSet<Held>,
    paused: HashSet<Held>,
}

impl Kept {
    /// Who a character is in the fight: the core or gomora `k`.
    fn role(&self, c: usize) -> String {
        match self.roles.1.iter().position(|&g| g == c) {
            Some(k) => format!("[\"gomora\",{k}]"),
            None if self.roles.0 == Some(c) => "\"core\"".into(),
            None => "\"body\"".into(),
        }
    }

    fn held_json(&self, h: Held) -> String {
        match h {
            Held::Light => "\"light\"".into(),
            Held::BeamHead(k) => format!("[\"head\",{k}]"),
            Held::BeamTail(k) => format!("[\"tail\",{k}]"),
            Held::Smoke(k) => format!("[\"smoke\",{k}]"),
            Held::CoreAura(c, k) => format!("[{},\"aura\",{k}]", self.role(c)),
            Held::GomoraAura(c) => format!("[{},\"aura\"]", self.role(c)),
            Held::Wall(k) => format!("[\"wall\",{k}]"),
            Held::Wall2(k) => format!("[\"wall2\",{k}]"),
            Held::CoreApp(k) => format!("[\"coreapp\",{k}]"),
            Held::CoreApp2(k) => format!("[\"coreapp2\",{k}]"),
            Held::Soul(k, j) => format!("[\"soul\",{k},{j}]"),
            Held::LastSoul => "\"lastsoul\"".into(),
        }
    }

    /// A start as the harness reads it: the table and row (a gomora aura's
    /// level), then, but for the missiles' own, the force fields' rows,
    /// `distSW`, where it stands and who holds it.
    fn gen_json(&mut self, which: Gen, at: &Place, held: Option<Held>) -> String {
        let r = which.rows();
        let head = match which {
            Gen::GomoraAura(attr, lv) => format!("\"particles\",\"GomoraAura\",{attr},{lv}"),
            Gen::GomoraAttack(attr) => format!("\"particles\",\"GomoraAura\",{},0", 4 + attr),
            _ => format!("\"particles\",\"{}\",{}", r.table.name(), r.row),
        };
        if matches!(which, Gen::Trail(_) | Gen::Burst(_) | Gen::Ball(_) | Gen::Hell(_))
            || matches!(which, Gen::Fourth(piney_battle::boss::kyvia::fourth::Make::Skill))
        {
            return format!("[{head}]");
        }
        let ff: Vec<String> = r.ff.iter().map(|f| f.to_string()).collect();
        let place = match *at {
            Place::At(p) => format!("[\"at\",{}]", v3(&p)),
            Place::Follows(f, off) => {
                let f = match f {
                    Follow::Char(c) => format!("[{},\"pos\"]", self.role(c)),
                    Follow::DeadSmoke => "\"dead\"".into(),
                    Follow::BeamHead(k) => format!("[\"head\",{k}]"),
                    Follow::BeamTail(k) => format!("[\"tail\",{k}]"),
                    Follow::Aura(c) => format!("[{},\"aura\"]", self.role(c)),
                    Follow::Plasma(k) => format!("[\"plasma\",{k}]"),
                    Follow::Plasma2(k) => format!("[\"plasma2\",{k}]"),
                    Follow::Soul(k) => format!("[\"soul\",{k}]"),
                    Follow::Marker(c) => format!("[{},\"marker\"]", self.role(c)),
                };
                format!("[\"follow\",{f},{}]", v3(&off))
            }
            Place::Line(p, p2) => format!("[\"line\",{},{}]", v3(&p), v3(&p2)),
        };
        let held = held.map_or("null".into(), |h| {
            self.held.insert(h);
            self.held_json(h)
        });
        format!("[{head},[{}],{},{place},{held}]", ff.join(","), u8::from(r.dist_sw))
    }

    /// A kept generator killed (printed when the fight holds one there), or
    /// let go.
    fn gen_op_json(&mut self, held: Held, op: GenOp) -> Option<String> {
        match op {
            GenOp::Kill => self.held.contains(&held).then(|| format!("[\"kill\",{}]", self.held_json(held))),
            GenOp::Forget => {
                self.held.remove(&held);
                None
            }
            GenOp::Pause(true) => {
                self.paused.insert(held);
                None
            }
            GenOp::Pause(false) => {
                self.paused.remove(&held);
                None
            }
        }
    }

    /// Whether the fight holds a generator there (the game's pointer set).
    fn holds(&self, h: Held) -> String {
        u8::from(self.held.contains(&h)).to_string()
    }

    /// Whether a held generator is paused (`pauseFlag`, +5 bit 0).
    fn paused(&self, h: Held) -> String {
        u8::from(self.held.contains(&h) && self.paused.contains(&h)).to_string()
    }

    /// An output's line, or None for one the harness does not see.
    fn out(&mut self, o: &Out) -> Option<String> {
        Some(match o {
            Out::Fx(FxCall::KyviaParticles { which, at, held }) => self.gen_json(*which, at, *held),
            Out::Fx(FxCall::KyviaGen { held, op }) => return self.gen_op_json(*held, *op),
            Out::SkillFrom { skill, .. } => format!("[\"skill\",{}]", skill.sid),
            Out::SkillStart { sid, .. } => format!("[\"skill_start\",{sid}]"),
            Out::DiscNextStage => "[\"disc_next\"]".into(),
            Out::SeNote { se, note } => format!("[\"senote\",{se},{note}]"),
            Out::SmokeRock { .. } => "[\"smoke_rock\"]".into(),
            Out::MusicFade { t } => format!("[\"music_fade\",{t}]"),
            // The meteors run natively in the harness: their making is seen in
            // the effects' slots.
            Out::Effect {
                kind:
                    EffKind::Meteorite { .. } | EffKind::Thunderbolt { .. } | EffKind::MagicalBall | EffKind::HellExpress,
                ..
            } => {
                return None;
            }
            Out::FieldBodyHit { n, on } => format!("[\"gate\",{n},{}]", u8::from(*on)),
            // DrawParts(anmw, 0) at the arm's frame (its place is tesPOS).
            Out::Picture(Picture::Anm { time, .. }) | Out::Wave { time, .. } => {
                format!("[\"draw_parts\",{},0]", time >> 8)
            }
            // A core's or a gomora's own EntryAfterImage(&m_eai).
            Out::AfterImagePart { frame, params: e, .. } => format!(
                "[\"afterimage\",{frame},{},{},{},{},{},{}]",
                e.color, e.color_alpha, e.color_spd, e.max_frame, e.transparency, e.trans_spd
            ),
            Out::AfterImageAnm { frame, pos, dirc, params: e, .. } => format!(
                "[\"afterimage_anm\",{frame},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}]",
                v3(pos),
                v3(dirc),
                e.color,
                e.color_alpha,
                e.color_spd,
                e.max_frame,
                e.transparency,
                e.trans_spd,
                e.ss[0],
                e.ss[1],
                e.ss[2],
                e.ss[3],
                e.es[0],
                e.es[1],
                e.es[2],
                e.es[3],
                e.scale_time
            ),
            _ => return out_json(o),
        })
    }
}

fn boss_json(b: &Boss, scene: &Scene, who: usize) -> String {
    let ch = &scene.chars[who];
    format!(
        "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},\"{}\",{},{},{}",
        b.base.exit,
        b.base.draw_sw,
        b.base.act_num,
        b.base.act_proccess,
        b.base.act_count,
        v3(&ch.pos),
        v3(&b.base.dirc),
        ch.hp,
        ch.max_hp,
        ch.target_char.map_or(-1, |t| t as i64),
        b.base.act_forbid,
        b.base.stop,
        b.base.cheat_hp,
        b.base.erase_target,
        u8::from(scene.listed(who)),
        b.base.anm.clip.as_deref().unwrap_or(""),
        b.base.anm.frame(),
        b.base.transparency,
        b.base.set_transparency,
    )
}

fn core_json(c: &Core) -> String {
    let v: Vec<String> = vec![
        c.attr.to_string(),
        c.no.to_string(),
        c.end_flg.to_string(),
        c.core_state.to_string(),
        c.temp_state.to_string(),
        c.dead_flg.to_string(),
        c.dead_count.to_string(),
        c.k_atk_flg.to_string(),
        c.k_dmg_flg.to_string(),
        c.kyvia_lv.to_string(),
        c.cone_voice_cou.to_string(),
        c.now_gomora_num.to_string(),
        c.gomora_count.to_string(),
        c.gs_count.to_string(),
        c.gomora_hold.to_string(),
        c.gomora_meter.to_string(),
        c.gomora_lock.to_string(),
        c.time.to_string(),
        c.time_count.to_string(),
        c.time_flg.to_string(),
        c.time_mode.to_string(),
        c.temp_time.to_string(),
        v3(&c.sp_vec[0]),
        v3(&c.sp_vec[1]),
        v3(&c.sp_vec[2]),
        v3(&c.sp_vec[3]),
        v3(&c.dead_pos),
        c.st_flg.to_string(),
        c.alpha.to_string(),
        v3(&c.disc_pos),
        c.escape_cou.to_string(),
        c.dmg_count.to_string(),
        c.dmg_wait.to_string(),
        c.now_dmg_time.to_string(),
        c.dmg_time.to_string(),
        c.think_proccess.to_string(),
        c.af_cou.to_string(),
        c.fade_flg.to_string(),
        u8::from(c.aura).to_string(),
        u8::from(c.aura2).to_string(),
        // The auras' pauseFlag, as the game's generators carry it.
        u8::from(c.aura && c.aura_stop).to_string(),
        u8::from(c.aura2 && c.aura2_stop).to_string(),
        // CoreInit's stream (+0xcc): its level's (level 5 is the EX turn's
        // row, set after).
        format!("\"{}\"", piney_battle::boss::kyvia::stream(c.kyvia_lv.min(4)).unwrap_or("")),
    ];
    v.join(",")
}

fn gomora_json(g: &Gomora, me: usize, kept: &Kept) -> String {
    let mut v: Vec<String> = vec![
        g.life_flg.to_string(),
        g.eny_int.to_string(),
        g.eny_float.to_string(),
        g.atk_flg.to_string(),
        g.tmp_atk_flg.to_string(),
        g.my_attribute.to_string(),
        g.aura_lv.to_string(),
        v3(&g.aura_pos),
        g.ripus_num.to_string(),
        g.af_cou.to_string(),
        g.atk_wait.to_string(),
        g.atk_time.to_string(),
        g.atk_tmp_flg.to_string(),
        v3(&g.atk_tar_pos),
        g.dp_cou.to_string(),
        g.stop_move_count.to_string(),
        g.time.to_string(),
        g.time_count.to_string(),
        g.time_mode.to_string(),
        g.time_flg.to_string(),
        g.fade_flg.to_string(),
        g.now_list_num.to_string(),
        g.kyvia_step.to_string(),
    ];
    v.extend(g.sp_vec.iter().map(v3));
    v.extend(g.atk_vec.iter().map(v3));
    v.extend(g.dp_vec.iter().map(v3));
    v.extend([
        v3(&g.disc_pos),
        g.move_pattern.to_string(),
        g.dead_voice_flg.to_string(),
        g.alpha.to_string(),
        g.st_flg.to_string(),
        g.state.to_string(),
        g.tmp_state.to_string(),
    ]);
    v.push(kept.holds(Held::GomoraAura(me)));
    let h = &g.hit;
    v.extend([
        u8::from(h.sw).to_string(),
        (h.mask as i32).to_string(),
        (h.mask2 as i32).to_string(),
        h.kind.to_string(),
        h.radius.to_string(),
        h.height.to_string(),
        v3(&h.pos),
        v3(&h.offset),
    ]);
    // GomoraInit's stream (+0xcc): what it draws from.
    v.push(format!("\"{}\"", piney_battle::boss::kyvia::stream(g.kyvia_lv).unwrap_or("")));
    v.join(",")
}

fn kyvia_json(b: &Boss, kept: &Kept) -> String {
    let (Some(x), Some(d)) = (b.systems.get::<Kyvia>(), b.systems.get::<Disc>()) else { return String::new() };
    let mut v: Vec<String> = vec![
        d.st_flg.to_string(),
        d.wait_count.to_string(),
        d.lv.to_string(),
        x.live_flg.to_string(),
        x.atk_pat_mode.to_string(),
        x.dmg_anm_flg.to_string(),
        x.hp_proccess.to_string(),
        x.af_cou.to_string(),
        x.cinema.to_string(),
        x.time_mode.to_string(),
        x.max_hp.to_string(),
        x.switch_hp.to_string(),
        v3(&d.pos),
        v3(&x.l_offset),
        v3(&x.atk_vec),
        x.z.to_string(),
        v3(&x.s_point),
        x.btime.to_string(),
        x.add_time.to_string(),
        x.sub_btime.to_string(),
    ];
    v.extend(x.l_bpos.iter().map(v3));
    v.extend(x.l_bpos_sub.iter().map(v3));
    v.extend(x.l_char.iter().map(v3));
    v.extend(x.l_point.iter().map(v3));
    v.extend([
        v3(&x.tes_pos),
        v3(&x.tes_dirc),
        v3(&x.snd_pos_l),
        v3(&x.snd_pos_r),
        v3(&x.ded_dmg_vec),
        v3(&x.quake_vector),
        v3(&x.move_transfer),
    ]);
    v.extend(x.dmg_gp.iter().map(|&g| u8::from(g).to_string()));
    v.push(u8::from(x.dead_gp).to_string());
    v.push(kept.holds(Held::Light));
    v.extend((0..3).map(|k| kept.holds(Held::BeamHead(k))));
    v.extend((0..3).map(|k| kept.holds(Held::BeamTail(k))));
    if let Some(t) = &x.thunder {
        v.extend([t.kind as i32, t.time, i32::from(t.num), t.range, t.stage_id].map(|n| n.to_string()));
    }
    if x.fight == Fight::Third {
        v.push(x.pat_count.to_string());
    }
    if let (Some(f), Some(p)) = (&x.fourth, b.systems.get::<Places>()) {
        v.extend([f.fight_flg, p.rising].map(|n| n.to_string()));
        v.push(p.core_lv_count.to_string());
        v.extend(p.core_appear_pos.iter().map(v3));
        v.push(v3(&f.dead_set_pos));
        v.extend([f.rebirth_flg, f.rebirth_cnt, p.wall_gp_flg].map(|n| n.to_string()));
        for k in 0..4u8 {
            for h in [Held::Wall(k), Held::Wall2(k), Held::CoreApp(k), Held::CoreApp2(k)] {
                v.push(kept.holds(h));
                v.push(kept.paused(h));
            }
        }
        v.push(f.fade_num.to_string());
    }
    v.join(",")
}

/// The frame's line with the ball's and hell's express's members before
/// `rand`.
fn with_ball(line: &str, b: &Boss) -> String {
    line.replacen("\"rand\":", &format!("\"ball\":{},\"hell\":{},\"rand\":", ball_json(b), hell_json(b)), 1)
}

/// Hell's express's members as the harness reads them (null without one):
/// `HellAct`, `HellCou`, `EndCount`, `SoulNum`, `BungStartFlg`, `KyviaLV`,
/// the target, `BungAnm`'s frame, the spline, the eye, and each soul's
/// `Pos`, `time` and `ActProccess`.
fn hell_json(b: &Boss) -> String {
    let Some(h) = b.base.effects.slots.iter().flatten().find_map(|e| match &e.fx {
        Some(Fx::Hell(h)) => Some(h),
        _ => None,
    }) else {
        return "null".into();
    };
    let mut v: Vec<String> = [h.hell_act, h.hell_cou, h.end_count, h.soul_num, i32::from(h.bung_start), h.kyvia_lv]
        .iter()
        .map(|n| n.to_string())
        .collect();
    v.push(h.target.map_or(-1, |t| t as i64).to_string());
    v.push(h.bung_anm.frame().to_string());
    v.extend(h.spoint.iter().map(v3));
    v.push(v3(&h.target_cam_pos));
    for k in 0..3 {
        v.push(v3(&h.pos[k]));
        v.push(h.time[k].to_string());
        v.push(h.act_proccess[k].to_string());
    }
    format!("[{}]", v.join(","))
}

/// The magical ball's members as the harness reads them (null without
/// one): `EffMode`, `Delay`, `ScalePoint`, `MaxScale`, `Count`, `CFLG`,
/// `ABGR`, `DePoint`, `BlurDelay`, `EffAnm`'s transparency, `Rot`, then
/// each plasma's `time`, `Mode`, `SetT`, `TempT`, three `SBpoint`s,
/// `PlaPos` and `PlaPos2`.
fn ball_json(b: &Boss) -> String {
    let Some(ball) = b.base.effects.slots.iter().flatten().find_map(|e| match &e.fx {
        Some(Fx::Ball(b)) => Some(b),
        _ => None,
    }) else {
        return "null".into();
    };
    let mut v: Vec<String> = [
        ball.eff_mode,
        ball.delay,
        ball.scale_point as i32,
        ball.max_scale as i32,
        ball.count,
        ball.cflg,
        ball.abgr as i32,
        ball.de_point,
        ball.blur_delay,
        ball.anm_transparency as i32,
    ]
    .iter()
    .map(|n| (*n as u32).to_string())
    .collect();
    v.push(v3(&ball.rot));
    for k in 0..ball.time.len() {
        v.extend([ball.time[k], ball.mode[k] as u32, ball.set_t[k], ball.temp_t[k]].map(|n| n.to_string()));
        v.extend(ball.sb.iter().map(|s| v3(&s[k])));
        v.push(v3(&ball.pla_pos[k]));
        v.push(v3(&ball.pla_pos2[k]));
    }
    format!("[{}]", v.join(","))
}

/// The rest of what a frame's line shows, past the boss and its scene.
#[derive(Clone, Copy)]
struct Rest<'a> {
    kept: &'a Kept,
    outs: &'a [String],
    rand: &'a Rand,
    cc: &'a Genrand,
    menu: &'a [i32; 7],
    blur: &'a str,
}

fn frame_json(b: &Boss, scene: &Scene, me: usize, rest: Rest) -> String {
    let Rest { kept, outs, rand, cc, menu, blur } = rest;
    let (Some(x), Some(core)) = (b.systems.get::<Kyvia>(), b.systems.get::<SlaveCore>().map(|c| c.me)) else {
        return "{}".into();
    };
    let ch = &scene.chars[me];
    let effs: Vec<String> = b
        .base
        .effects
        .slots
        .iter()
        .enumerate()
        .filter_map(|(k, s)| s.as_ref().map(|e| format!("[{k},{},{}]", eff_num(e.kind), u8::from(e.enabled))))
        .collect();
    let party: Vec<String> = scene
        .pc_list
        .iter()
        .map(|&c| format!("[{},{},{}]", scene.chars[c].hp, scene.chars[c].cond[1], scene.chars[c].cond[0]))
        .collect();
    let cb = scene.chars[core].foe_state().and_then(|f| f.boss.as_ref());
    let (core_s, gs) = match cb.and_then(|cb| Some((cb, cb.systems.get::<Core>()?))) {
        Some((cb, c)) => {
            let gs: Vec<String> = c
                .gomoras
                .iter()
                .map(|&g| {
                    let gb = scene.chars[g].foe_state().and_then(|f| f.boss.as_ref()).unwrap();
                    let Some(gx) = gb.systems.get::<Gomora>() else { return "[]".into() };
                    format!("[{},{}]", boss_json(gb, scene, g), gomora_json(gx, g, kept))
                })
                .collect();
            (format!("[{},{}]", boss_json(cb, scene, core), core_json(c)), gs)
        }
        None => ("[]".into(), Vec::new()),
    };
    format!(
        "{{\"act\":[{},{},{}],\"pos\":[{}],\"flags\":[{},{},{},{},{},{},{},{}],\"tr\":[{},{}],\"anm\":[\"{}\",{},\"{}\",{}],\
         \"kyvia\":[{}],\"core\":{},\"gomoras\":[{}],\"blur\":{},\
         \"eff\":[{}],\"party\":[{}],\"out\":[{}],\"menu\":[{},{},{},{},{},{},{}],\"rand\":{},\"cc\":{}}}",
        b.base.act_num,
        b.base.act_proccess,
        b.base.act_count,
        v3(&ch.pos),
        b.base.act_forbid,
        b.base.anm_status,
        b.base.stop,
        b.base.exit,
        b.base.draw_sw,
        b.base.lock_player,
        b.base.reserve_forbid_menu,
        b.base.reserve_forbid_chat_except,
        b.base.transparency,
        b.base.set_transparency,
        b.base.anm.clip.as_deref().unwrap_or(""),
        b.base.anm.frame(),
        x.anm_w.clip.as_deref().unwrap_or(""),
        x.anm_w.frame(),
        kyvia_json(b, kept),
        core_s,
        gs.join(","),
        blur,
        effs.join(","),
        party.join(","),
        outs.join(","),
        menu[0],
        menu[1],
        menu[2],
        menu[3],
        menu[4],
        menu[5],
        menu[6],
        rand.0,
        cc.mti,
    )
}
