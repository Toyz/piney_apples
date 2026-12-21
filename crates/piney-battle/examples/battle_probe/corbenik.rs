//! `battle_probe` requests for Corbenik's first form
//! (`piney_battle::boss::corbenik`), as `tools/test_battle_corbenik_rs.py`
//! sends them: `corbenikclips` (the clips of `x81` and `xeffect`) and
//! `corbenik ...`: the body and its seeds made on a scene, then FRAMES
//! frames of `Main` (its manager's pass first) with affects before each
//! (0 a hit, 5 and 6 the stop's affects, 7 a member's `dead`, 8 an act
//! forced, 9 a hit of type 3, 10 a hit of type 1 by skill `who`, 11 and 12
//! a hit of type 1 or 3 on seed `who % 8` by skill `who / 8`, 13 its own
//! skill over). The cameras keep what is set on them.
//! One JSON line: the state after the constructor, then each frame.

use std::cell::RefCell;

use piney_battle::boss::corbenik::first::First;
use piney_battle::boss::corbenik::seed::Seed;
use piney_battle::boss::corbenik::{self, Gen, Pic};
use piney_battle::boss::{Boss, BossEnv, Cx, EffKind, FxCall, Out};
use piney_battle::chara::{AffectFunc, Env};
use piney_battle::enemy::ai::{Genrand, IDENTITY, World};
use piney_battle::event::Events;
use piney_battle::rand::Rand;
use piney_battle::rules::affect::{self, AffectCtx};
use piney_battle::rules::exp::Party;
use piney_battle::scene::Scene;
use piney_battle::tables::Tables;

use crate::Toks;
use crate::boss::CamSet;
use crate::boss::{eff_num, out_json, with_blur};
use crate::probe::{self, BossProbe, Clips, Fighters, Menu, Start, load_clips};
use piney_probe::{Counted, Error};

type V4 = [u32; 4];

/// Its requests: `corbenikclips`, `corbenik` (`run`), `corbenikb` and
/// `corbenikc` (the second and third forms) and `corbenikdummy`.
pub(crate) struct Cases;

impl BossProbe for Cases {
    const NAME: &'static str = "corbenik";
    const RUNS: &'static [&'static str] = &["", "b", "c", "dummy"];
    /// The clips of Corbenik's file and the effects', and `DMY_dummy1`'s
    /// place in its file (w 1, as `Decode_DummyPos` leaves it): the third
    /// form's eye dummy.
    type Data = (Clips, V4);
    type Case = Run;

    fn load(iso: &str, _: &str) -> (Clips, V4) {
        let mut dummy = [0, 0, 0, 0x3f80_0000];
        let clips = load_clips(iso, &[corbenik::FILE, "xeffect"], |stem, ccs, scene| {
            for (obj, d) in &scene.dummies {
                if ccs.object_name(*obj) == Some("DMY_dummy1") && stem == corbenik::FILE {
                    dummy = [d.pos.x.to_bits(), d.pos.y.to_bits(), d.pos.z.to_bits(), 0x3f80_0000];
                }
            }
        });
        (clips, dummy)
    }

    fn clips(data: &(Clips, V4)) -> &Clips {
        &data.0
    }

    fn case(suffix: &str, _: &str, t: &mut Toks) -> Result<Run, Error> {
        Ok(match suffix {
            "b" => Run::B(t.arg()?),
            "c" => Run::C(t.arg()?),
            "dummy" => Run::Dummy,
            _ => Run::A(t.arg()?),
        })
    }

    fn run(_: &str, tables: &Tables, (clips, dummy): &(Clips, V4), run: Run) -> String {
        match run {
            Run::A(case) => self::run(tables, clips, case),
            Run::B(case) => crate::corbenik_b::run(tables, clips, case),
            Run::C(case) => crate::corbenik_c::run(tables, clips, *dummy, case),
            Run::Dummy => format!("[{},{},{}]", dummy[0], dummy[1], dummy[2]),
        }
    }
}

/// The land as the case has it: the plane z 0, none past x `hole`.
struct Plane {
    hole: f32,
}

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
        (f32::from_bits(ep[2]) <= 0.0 && f32::from_bits(ep[0]) <= self.hole).then_some(ep)
    }
}

/// A run's case: the fight with its own words and scripted affects.
/// A run: the first fight's, the second's, the third's, or the dummy's
/// place.
pub(crate) enum Run {
    A(Case),
    B(crate::corbenik_b::Case),
    C(crate::corbenik_c::Case),
    Dummy,
}

pub(crate) type Case = probe::Fight<u32, (usize, i32, usize, i16)>;

fn run(tables: &Tables, clips: &Clips, case: Case) -> String {
    let probe::Fight {
        fighters: Fighters(mut scene),
        party,
        start: Start { me, center, kpos, kdirc, mut rand, cc, count0, frames },
        own: hole,
        script: Counted(script),
        menus: Counted(menus),
        after: (),
        mut blur,
        cams: CamSet(cams, post),
    } = case;
    let cc = RefCell::new(cc);
    let (members, ids) = (party.members(), party.ids);
    let hole = f32::from_bits(hole);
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
    let env0 = Env { count: count0, menu_type: -1, ..Env::default() };
    let check = |_: usize| 0;
    let volume = crate::probe_volume();
    let benv = BossEnv { t: tables, clips: &clip, env: &env0, game_over: false, cc: &cc, cams: &cams };
    let actx = AffectCtx { party: &party, menu: true, skill_check: &check, boss: Some(&benv), volume };
    let mut none = |_| None;
    let mut land = |p: V4| p[2];
    let mut plane = Plane { hole };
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
        field: &mut plane,
        game_over: false,
        land: &mut land,
        disc: piney_battle::boss::DiscView::default(),
        gen_alive: &|_| true,
        me,
        out: Vec::new(),
        ev: Events::new(),
    };
    let mut boss = corbenik::first::new(&mut cx, kpos, kdirc, center);
    let out = std::mem::take(&mut cx.out);
    drop(cx);
    drop(held);
    post.apply(&cams, &mut boss.base);
    let outs: Vec<String> = out.iter().filter_map(mout).collect();
    blur.apply(&out);
    let line = with_blur(&frame_json(&boss, &scene, me, &outs, &rand, &cc.borrow(), &menu.words), &blur);
    lines.push(crate::boss::with_cams(&line, &cams, &boss.base));
    for f in 0..frames {
        let env =
            Env { count: count0 + 1 + f as u32, menu_type: menu_at(f), menu_forbid: menu.forbid, ..Env::default() };
        let benv = BossEnv { t: tables, clips: &clip, env: &env, game_over: false, cc: &cc, cams: &cams };
        let actx = AffectCtx { party: &party, menu: true, skill_check: &check, boss: Some(&benv), volume };
        scene.chars[me].foe_state_mut().unwrap().boss = Some(Box::new(boss));
        let seeds = seed_chars(&scene, me);
        let mut out = Vec::new();
        for &(_, kind, who, p0) in script.iter().filter(|s| s.0 == f) {
            let actx = &actx;
            let mut ev = Events::new();
            let kite = members[0];
            let on_seed = seeds[who % 8];
            let sid = (who / 8) as i16;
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
                5 | 6 => affect::entry_affect(
                    tables,
                    &mut scene,
                    actx,
                    me,
                    affect::Affect { by: kite, kind: kind as i16, p: [0; 3] },
                    &mut rand,
                    &mut ev,
                ),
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
                11 => affect::entry_affect(
                    tables,
                    &mut scene,
                    actx,
                    on_seed,
                    affect::Affect { by: kite, kind: 1, p: [p0, sid, 0] },
                    &mut rand,
                    &mut ev,
                ),
                12 => affect::entry_affect(
                    tables,
                    &mut scene,
                    actx,
                    on_seed,
                    affect::Affect { by: kite, kind: 3, p: [p0, sid, 0] },
                    &mut rand,
                    &mut ev,
                ),
                13 => {
                    scene.chars[me].skill_id = 0;
                    scene.chars[me].skill_status = 0;
                }
                _ => {}
            }
        }
        for &s in std::iter::once(&me).chain(seeds.iter()) {
            if let Some(b) = scene.chars[s].foe_state_mut().and_then(|x| x.boss.as_mut()) {
                out.extend(b.base.take_pending());
            }
        }
        boss = *scene.chars[me].foe_state_mut().unwrap().boss.take().unwrap();
        let mut all = out;
        blur.apply(&all);
        blur.frame();
        let pre = all.len();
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
            collide: &mut none,
            field: &mut plane,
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
            if !menu.take(o)
                && let Out::PanelStatus(p) = o
            {
                menu.words[6] = i32::from(*p);
            }
        }
        let outs: Vec<String> = all.iter().filter_map(mout).collect();
        let line = with_blur(&frame_json(&boss, &scene, me, &outs, &rand, &cc.borrow(), &menu.words), &blur);
        lines.push(crate::boss::with_cams(&line, &cams, &boss.base));
    }
    format!("[{}]", lines.join(","))
}

/// The seeds' characters, by slot.
fn seed_chars(scene: &Scene, me: usize) -> [usize; 8] {
    let b = scene.chars[me].foe_state().and_then(|f| f.boss.as_ref());
    b.and_then(|b| b.systems.get::<First>()).map_or([0; 8], |x| x.seed_me)
}

pub(crate) fn v3(v: &V4) -> String {
    format!("{},{},{}", v[0], v[1], v[2])
}

/// A call as the harness records it.
pub(crate) fn mout(o: &Out) -> Option<String> {
    Some(match o {
        Out::Fx(FxCall::Corbenik(p)) => match p {
            Pic::Particles { which, .. } => format!("[\"gen\",\"{}\"]", gen_name(*which)),
            Pic::Charge { on: true, .. } => "[\"gen\",\"charge\"]".into(),
            Pic::Charge { on: false, .. } => "[\"gen_del\"]".into(),
            Pic::Burst { kind, .. } => format!("[\"burst\",{kind}]"),
            Pic::SeedShield { .. } => "[\"shield\",1]".into(),
            Pic::Gen { which, .. } => format!("[\"gen\",\"{}\"]", gen_name(*which)),
            Pic::TransformLay { .. } | Pic::Flush { .. } => return None,
            Pic::ElementSmoke { .. } | Pic::Smoke { .. } => "[\"smoke\"]".into(),
            Pic::LaserRadiate { .. } => "[\"radiate2\"]".into(),
            Pic::Star { .. } | Pic::StarCore { .. } | Pic::Thunder { .. } | Pic::LaserHead { .. } => return None,
            Pic::Radiate { .. } => "[\"radiate\"]".into(),
            Pic::Killer { .. }
            | Pic::TeraBeam { .. }
            | Pic::Spark { .. }
            | Pic::RefrectHead { .. }
            | Pic::GenMove { .. } => return None,
            Pic::KillerShield { magic, .. } => format!("[\"shield\",{magic}]"),
            Pic::GenKill { .. } => "[\"gen_kill\"]".into(),
            Pic::Explode2 { .. } => "[\"explode2\"]".into(),
        },
        Out::Count { n, .. } => format!("[\"count\",{n}]"),
        Out::StageClump(on) => format!("[\"clump\",{}]", u8::from(*on)),
        // Drawn: the runtime's.
        Out::Picture(_) | Out::Fog { .. } => return None,
        Out::AfterImageAnm { .. } => "[\"afterimage_anm\"]".into(),
        Out::EntryFade { t, from, to } => format!("[\"fade\",{t},{from},{to}]"),
        Out::CinemaSkill(sid) => format!("[\"cinema_skill\",{sid}]"),
        Out::SeNote { se, note } => format!("[\"senote\",{se},{note}]"),
        Out::AfterImageWith(p) => format!("[\"afterimage\",{},{}]", p.color, p.trans_spd),
        Out::FlashFade { t_in, t_out, hold, colour } => {
            format!("[\"flash3\",{t_in},{t_out},{},{colour}]", hold.unwrap_or(-1))
        }
        // Corbenik's own effects run natively in the harness: seen in the slots.
        Out::Effect {
            kind:
                EffKind::CorbenikWave
                | EffKind::Flush
                | EffKind::StarDustFlash
                | EffKind::Transform
                | EffKind::RootDrain
                | EffKind::Thunder3
                | EffKind::TeraLaser
                | EffKind::RefrectionLaser,
            ..
        } => return None,
        Out::Skill(_, s) => format!("[\"skill\",{},{}]", s.sid, u8::from(s.stype == 2)),
        _ => return out_json(o),
    })
}

fn gen_name(g: Gen) -> &'static str {
    match g {
        Gen::WaveRing => "ring",
        Gen::WaveSquare => "square",
        Gen::SeedShot => "smoke",
        Gen::RootDrain0 => "drain0",
        Gen::RootDrain1a => "drain1a",
        Gen::RootDrain1b => "drain1b",
        Gen::RootDrain2 => "drain2",
        Gen::Transform => "transform",
        Gen::GenerateEye => "generate_eye",
        Gen::BossDead0 => "dead0",
        Gen::BossDead1a => "dead1a",
        Gen::BossDead1b => "dead1b",
        Gen::LaserCharge => "laser_charge",
        Gen::TeraCharge => "tera_charge",
        Gen::TeraChargeGlow => "tera_glow",
        Gen::TeraFall => "tera_fall",
    }
}

pub(crate) fn some(id: Option<i32>) -> String {
    u8::from(id.is_some_and(|k| k >= 0)).to_string()
}

fn first_json(b: &Boss, x: &First) -> String {
    let j = &x.jump;
    let v: Vec<String> = vec![
        some(x.boss_eff),
        x.stage_eff.to_string(),
        x.dmg_count.to_string(),
        x.pat_mode.to_string(),
        u8::from(x.dead_flag).to_string(),
        u8::from(x.pause_cnt_down).to_string(),
        x.entry_seed_num.to_string(),
        v3(&j.sp),
        v3(&j.ep),
        v3(&j.cp),
        j.time.to_string(),
        x.act_pos[2].to_string(),
        b.base.stop_time.to_string(),
        b.base.stop_counter.to_string(),
        b.base.pat_index.to_string(),
        b.base.pat_num.to_string(),
        b.base.act_dirc[2].to_string(),
    ];
    v.join(",")
}

fn seed_json(scene: &Scene, s: usize) -> String {
    let ch = &scene.chars[s];
    let Some(b) = ch.foe_state().and_then(|f| f.boss.as_ref()) else { return "[]".into() };
    let Some(x) = b.systems.get::<Seed>() else { return "[]".into() };
    format!(
        "[{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},\"{}\",{},{},{},{},{},{},{},{},{}]",
        b.base.act_num,
        b.base.act_proccess,
        b.base.act_count,
        v3(&ch.pos),
        v3(&ch.pos_p),
        v3(&b.base.dirc),
        v3(&b.base.move_vector),
        ch.hp,
        ch.max_hp,
        b.base.act_forbid,
        b.base.anm_status,
        b.base.exit,
        b.base.draw_sw,
        b.base.body_hit_sw,
        b.base.erase_target,
        u8::from(scene.listed(s)),
        ch.cond[0],
        b.base.transparency,
        b.base.set_transparency,
        b.base.anm.clip.as_deref().unwrap_or(""),
        b.base.anm.frame(),
        x.exp_count,
        x.blink_time,
        x.rot_speed[0],
        x.rot_speed[1],
        u8::from(x.range_out),
        u8::from(x.explode),
        u8::from(x.charge),
        some(x.eff_flush),
    )
}

#[allow(clippy::too_many_arguments)]
fn frame_json(
    b: &Boss,
    scene: &Scene,
    me: usize,
    outs: &[String],
    rand: &Rand,
    cc: &Genrand,
    menu: &[i32; 7],
) -> String {
    let Some(x) = b.systems.get::<First>() else { return "{}".into() };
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
    let seeds: Vec<String> = x.seed_me.iter().map(|&s| seed_json(scene, s)).collect();
    format!(
        "{{\"act\":[{},{},{}],\"move\":[{},{},{}],\"tgt\":[{},{},{},{}],\"pos\":[{}],\"posp\":[{}],\"dirc\":[{}],\
         \"hp\":[{},{}],\"flags\":[{},{},{},{},{},{},{},{},{},{},{},{},{}],\"tr\":[{},{}],\
         \"anm\":[\"{}\",{},{}],\"first\":[{}],\"seeds\":[{}],\"eff\":[{}],\"party\":[{}],\"out\":[{}],\
         \"menu\":[{},{},{},{},{},{},{}],\"rand\":{},\"cc\":{}}}",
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
        first_json(b, x),
        seeds.join(","),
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
