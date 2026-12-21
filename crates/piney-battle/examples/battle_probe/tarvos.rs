//! `battle_probe` requests for Tarvos (`piney_battle::boss::tarvos`), as
//! `tools/test_battle_tarvos_rs.py` sends them: `tarvosclips` (the clips of
//! `x71` and `xeffect`) and `tarvos ...`: the boss made on a scene (with
//! the members' addresses, which the phantom's first view reads), then
//! FRAMES frames of `Main` (its manager's pass first) with affects before
//! each (0 a hit, 1 the gauge, 2 affect 13, 3 affect 21, 4 the break count,
//! 6 its own skill over, 7 a member's `dead`, 8 an act forced, 9 a hit of
//! type 3, 10 a hit of type 1 by skill `who`). The camera turns by the
//! case's schedule; `checkCameraShakeRange` answers by its frame.
//! One JSON line: the state after the constructor, then each frame.

use std::cell::RefCell;

use piney_battle::boss::systems::wave::Wave;
use piney_battle::boss::tarvos::{self, Pic, Tarvos};
use piney_battle::boss::{Boss, BossEnv, Cx, EffKind, FxCall, Out};
use piney_battle::chara::{AffectFunc, Env};
use piney_battle::enemy::ai::{Genrand, IDENTITY, World};
use piney_battle::event::Events;
use piney_battle::rand::Rand;
use piney_battle::rules::affect::{self, AffectCtx};
use piney_battle::rules::exp::Party;
use piney_battle::scene::Scene;
use piney_battle::tables::Tables;

use crate::boss::{eff_num, out_json, with_blur};
use crate::probe::{BossProbe, Clips, Fighters, Members, Menu, Start, load_clips};
use piney_probe::{Arg, Counted, Error};

use crate::Toks;
use crate::boss::{CamSet, ProbeBlur};

type V4 = [u32; 4];

/// Its requests: `tarvosclips`, and `tarvos` (`run`).
pub(crate) struct Cases;

impl BossProbe for Cases {
    const NAME: &'static str = "tarvos";
    const RUNS: &'static [&'static str] = &[""];
    type Data = Clips;
    type Case = Case;

    fn load(iso: &str, _: &str) -> Clips {
        load_clips(iso, &[tarvos::FILE, "xeffect"], |_, _, _| {})
    }

    fn clips(data: &Clips) -> &Clips {
        data
    }

    fn case(_: &str, _: &str, t: &mut Toks) -> Result<Case, Error> {
        t.arg()
    }

    fn run(_: &str, tables: &Tables, clips: &Clips, case: Case) -> String {
        run(tables, clips, case)
    }
}

/// The land as the case has it: the plane z 0.
struct Plane;

impl piney_battle::boss::Field for Plane {
    fn switch(&mut self, _: usize, hit: &mut piney_battle::world::CharHit, on: bool) {
        hit.sw = on;
    }

    fn collide(&mut self, _: usize, hit: &mut piney_battle::world::CharHit) -> bool {
        hit.offset = [0; 4];
        false
    }

    fn sync(&mut self, _: usize, _: &piney_battle::world::CharHit) {}

    fn line(&mut self, _sp: V4, ep: V4, _mask: u32) -> Option<V4> {
        (f32::from_bits(ep[2]) <= 0.0).then_some(ep)
    }
}

/// A run's case: the fight, with the party's records' addresses after the
/// party and the push before the script.
#[derive(Arg)]
pub(crate) struct Case {
    fighters: Fighters,
    party: Members,
    party_va: [u32; 3],
    start: Start,
    push: (usize, usize),
    script: Counted<(usize, i32, usize, i16)>,
    menus: Counted<(usize, i32)>,
    blur: ProbeBlur,
    cams: CamSet,
}

fn run(tables: &Tables, clips: &Clips, case: Case) -> String {
    let Case {
        fighters: Fighters(mut scene),
        party,
        party_va,
        start: Start { me, center, kpos, kdirc, mut rand, cc, count0, frames },
        push,
        script: Counted(script),
        menus: Counted(menus),
        mut blur,
        cams: CamSet(cams, post),
    } = case;
    let cc = RefCell::new(cc);
    let (members, ids) = (party.members(), party.ids);
    for m in members.iter().flatten() {
        scene.chars[*m].affect.func = AffectFunc::None;
    }
    scene.chars[me].affect.func = AffectFunc::Boss;
    crate::boss::row_size(&mut scene, me, tables);
    let party = Party { members, ids, num: members.iter().flatten().count() as i32 };
    let clip = |name: &str| clips.get(name).copied();
    let mut menu: Menu = Menu::default();
    let mut lines = Vec::new();
    let menu_at = |f: usize| menus.iter().rfind(|(k, _)| *k <= f).map_or(-1, |(_, v)| *v);
    let env0 = Env { count: count0, menu_type: -1, party_va, ..Env::default() };
    let check = |_: usize| 0;
    let volume = crate::probe_volume();
    let benv = BossEnv { t: tables, clips: &clip, env: &env0, game_over: false, cc: &cc, cams: &cams };
    let actx = AffectCtx { party: &party, menu: true, skill_check: &check, boss: Some(&benv), volume };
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
        field: &mut Plane,
        game_over: false,
        land: &mut land,
        disc: piney_battle::boss::DiscView::default(),
        gen_alive: &|_| true,
        me,
        out: Vec::new(),
        ev: Events::new(),
    };
    let mut boss = tarvos::new(&mut cx, kpos, kdirc, center);
    let out = std::mem::take(&mut cx.out);
    drop(cx);
    drop(held);
    post.apply(&cams, &mut boss.base);
    let outs: Vec<String> = out.iter().filter_map(mout).collect();
    blur.apply(&out);
    let line = with_blur(&frame_json(&boss, &scene, me, &outs, &rand, &cc.borrow(), &menu.words), &blur);
    lines.push(crate::boss::with_cams(&line, &cams, &boss.base));
    for f in 0..frames {
        let env = Env {
            count: count0 + 1 + f as u32,
            menu_type: menu_at(f),
            menu_forbid: menu.forbid,
            party_va,
            ..Env::default()
        };
        let benv = BossEnv { t: tables, clips: &clip, env: &env, game_over: false, cc: &cc, cams: &cams };
        let actx = AffectCtx { party: &party, menu: true, skill_check: &check, boss: Some(&benv), volume };
        scene.chars[me].foe_state_mut().unwrap().boss = Some(Box::new(boss));
        let mut out = Vec::new();
        // The hits draw the fight's ccRand.
        for &(_, kind, who, p0) in script.iter().filter(|s| s.0 == f) {
            let actx = &actx;
            let mut ev = Events::new();
            let kite = members[0];
            if let Some(b) = scene.chars[me].foe_state_mut().and_then(|x| x.boss.as_mut()) {
                out.extend(b.base.take_pending());
            }
            match kind {
                0 => affect::entry_affect(
                    tables,
                    &mut scene,
                    actx,
                    me,
                    affect::Affect { by: kite, kind: 1, p: [p0, 0, 0] },
                    &mut rand,
                    &mut ev,
                ),
                1 => scene.param_mut(me).unwrap().pp = p0,
                2 => affect::entry_affect(
                    tables,
                    &mut scene,
                    actx,
                    me,
                    affect::Affect { by: kite, kind: 13, p: [0; 3] },
                    &mut rand,
                    &mut ev,
                ),
                3 => affect::entry_affect(
                    tables,
                    &mut scene,
                    actx,
                    me,
                    affect::Affect { by: kite, kind: 21, p: [0; 3] },
                    &mut rand,
                    &mut ev,
                ),
                4 => scene.param_mut(me).unwrap().pp_count = p0,
                6 => {
                    scene.chars[me].skill_id = 0;
                    scene.chars[me].skill_status = 0;
                }
                7 => {
                    if let Some(m) = members.get(who).copied().flatten() {
                        scene.chars[m].cond[0] = p0;
                    }
                }
                8 => {
                    if let Some(b) = scene.chars[me].foe_state_mut().and_then(|x| x.boss.as_mut()) {
                        (b.base.act_num, b.base.act_proccess, b.base.act_count) = (p0, 0, 0);
                    }
                }
                9 => affect::entry_affect(
                    tables,
                    &mut scene,
                    actx,
                    me,
                    affect::Affect { by: kite, kind: 3, p: [p0, 0, 0] },
                    &mut rand,
                    &mut ev,
                ),
                10 => {
                    let p = [p0, who as i16, 0];
                    affect::entry_affect(
                        tables,
                        &mut scene,
                        actx,
                        me,
                        affect::Affect { by: kite, kind: 1, p },
                        &mut rand,
                        &mut ev,
                    )
                }
                _ => {}
            }
        }
        boss = *scene.chars[me].foe_state_mut().unwrap().boss.take().unwrap();
        let mut all = out;
        all.extend(boss.base.take_pending());
        // The affects' writes, then the manager's pass, then the boss's.
        blur.apply(&all);
        blur.frame();
        let pre = all.len();
        let pushing = (push.0..push.1).contains(&f);
        let mut pushed = move |_: V4| pushing.then_some([0u32; 4]);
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
            collide: &mut pushed,
            field: &mut Plane,
            game_over: false,
            land: &mut land,
            disc: piney_battle::boss::DiscView { blur_exit: blur.blur.exit, ..Default::default() },
            gen_alive: &|_| true,
            me,
            out: Vec::new(),
            ev: Events::new(),
        };
        boss.main(&mut cx);
        all.extend(std::mem::take(&mut cx.out));
        drop(cx);
        drop(held);
        blur.apply(&all[pre..]);
        for o in &all {
            menu.take(o);
        }
        let outs: Vec<String> = all.iter().filter_map(mout).collect();
        let line = with_blur(&frame_json(&boss, &scene, me, &outs, &rand, &cc.borrow(), &menu.words), &blur);
        lines.push(crate::boss::with_cams(&line, &cams, &boss.base));
    }
    format!("[{}]", lines.join(","))
}

fn v3(v: &V4) -> String {
    format!("{},{},{}", v[0], v[1], v[2])
}

/// A call as the harness records it.
fn mout(o: &Out) -> Option<String> {
    Some(match o {
        Out::Fog { blend, .. } => format!("[\"fog\",{},{}]", blend.rate, blend.colour),
        Out::Fx(FxCall::Tarvos(p)) => match p {
            // Drawn: the runtime's; the eruption's particles start in its
            // Create, which runs natively (its slot is seen).
            Pic::Spike { .. }
            | Pic::PhantomSprite { .. }
            | Pic::PhantomStart
            | Pic::PhantomLights(_)
            | Pic::Eruption { .. } => return None,
            Pic::TransEffect { .. } => "[\"trans\"]".into(),
            Pic::Burst { kind, .. } => format!("[\"burst\",{kind}]"),
            Pic::Radiate { .. } => "[\"radiate\"]".into(),
            Pic::Explode { .. } => "[\"explode2\"]".into(),
            Pic::Shield { magic } => format!("[\"shield\",{magic}]"),
        },
        Out::Noise(n) => format!("[\"noise\",{n}]"),
        Out::AfterImageWith(p) => format!("[\"afterimage\",{},{}]", p.color, p.trans_spd),
        Out::BlurSinRot(_) => return None,
        Out::CinemaSkill(sid) => format!("[\"cinema_skill\",{sid}]"),
        // Tarvos's own effects run natively in the harness: seen in the slots.
        Out::Effect { kind: EffKind::SpikeRain | EffKind::Phantom | EffKind::Eruption, .. } => return None,
        Out::Skill(_, s) => format!("[\"skill\",{},{}]", s.sid, u8::from(s.stype == 2)),
        Out::SkillStart { sid, .. } => format!("[\"skill_start\",{sid}]"),
        Out::SeNote { se, note } => format!("[\"senote\",{se},{note}]"),
        _ => return out_json(o),
    })
}

fn some(id: Option<i32>) -> String {
    u8::from(id.is_some_and(|k| k >= 0)).to_string()
}

fn tarvos_json(b: &Boss, x: &Tarvos) -> String {
    let v: Vec<String> = vec![
        some(x.eff_aura),
        some(x.eff_spike),
        some(x.eff_dead),
        some(x.eff_phantom),
        u8::from(x.eff_start.is_some()).to_string(),
        x.skill_id.to_string(),
        x.stage_eff.to_string(),
        x.pattern_mode.to_string(),
        x.def_mode.to_string(),
        x.blend_rate.to_string(),
        b.base.stop_time.to_string(),
        b.base.stop_counter.to_string(),
        b.base.pat_index.to_string(),
        b.base.pat_num.to_string(),
        b.base.epitaph.to_string(),
        v3(&b.base.dash_pos),
        b.base.act_dirc[2].to_string(),
    ];
    v.join(",")
}

#[allow(clippy::too_many_arguments)]
fn frame_json(
    b: &Boss,
    scene: &Scene,
    me: usize,
    outs: &[String],
    rand: &Rand,
    cc: &Genrand,
    menu: &[i32; 6],
) -> String {
    let Some(x) = b.systems.get::<Tarvos>() else { return "{}".into() };
    let wave = &b.systems.get::<Wave>().expect("its wave").anm;
    let ch = &scene.chars[me];
    let f = scene.param(me).unwrap();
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
    format!(
        "{{\"act\":[{},{},{}],\"move\":[{},{},{}],\"tgt\":[{},{},{},{}],\"pos\":[{}],\"posp\":[{}],\"dirc\":[{}],\
         \"hp\":[{},{}],\"pp\":[{},{}],\"flags\":[{},{},{},{},{},{},{},{},{},{},{},{},{}],\"tr\":[{},{}],\
         \"anm\":[\"{}\",{},{},\"{}\",{},{}],\"tarvos\":[{}],\"eff\":[{}],\"party\":[{}],\"out\":[{}],\
         \"menu\":[{},{},{},{},{},{}],\"rand\":{},\"cc\":{}}}",
        b.base.act_num,
        b.base.act_proccess,
        b.base.act_count,
        b.base.move_spd,
        b.base.move_dirc,
        v3(&b.base.move_vector),
        ch.target_char.map_or(-1, |t| t as i64),
        b.base.target_dist,
        b.base.target_dirc,
        v3(&b.base.target_pos),
        v3(&ch.pos),
        v3(&ch.pos_p),
        v3(&b.base.dirc),
        ch.hp,
        ch.max_hp,
        f.pp,
        f.pp_count,
        b.base.act_forbid,
        b.base.anm_status,
        b.base.stop,
        b.base.cheat_hp,
        b.base.exit,
        b.base.draw_sw,
        b.base.body_hit_sw,
        b.base.lock_player,
        b.base.erase_target,
        b.base.reserve_forbid_menu,
        u8::from(b.base.reserve_forbid_chat_except != 0),
        b.base.stop_count,
        u8::from(scene.listed(me)),
        b.base.transparency,
        b.base.set_transparency,
        b.base.anm.clip.as_deref().unwrap_or(""),
        b.base.anm.frame(),
        b.base.anm.speed,
        wave.clip.as_deref().unwrap_or(""),
        wave.frame(),
        wave.speed,
        tarvos_json(b, x),
        effs.join(","),
        party.join(","),
        outs.join(","),
        menu[0],
        menu[1],
        menu[2],
        menu[3],
        menu[4],
        menu[5],
        rand.0,
        cc.mti,
    )
}
