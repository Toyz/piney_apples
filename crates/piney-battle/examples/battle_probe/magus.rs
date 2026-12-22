//! `battle_probe` requests for Magus (`piney_battle::boss::magus`), as
//! `tools/test_battle_magus_rs.py` sends them: `magusclips` (the clips of
//! `x31` and `xeffect`) and `magus ...`: the boss and its twelve leaves made
//! on a scene, then FRAMES frames of the manager's pass and `Main` with
//! affects before each (0 a hit on Magus, 1 the gauge, 2 affect 13, 3
//! affect 21, 4 the break count, 5 a hit on a leaf). The leaves hang at the
//! case's places; a shock's beam misses on the case's frames. One JSON line:
//! the state after the constructor, then each frame.

use std::cell::RefCell;

use std::collections::HashMap;

use piney_battle::boss::magus::leaf::Leaf;
use piney_battle::boss::magus::{self, Gen, Held, Laser, Leaves, Magus, Pic, Place};
use piney_battle::boss::systems::wave::Wave;
use piney_battle::boss::{Boss, BossEnv, Cx, EffKind, FxCall, GenOp, LoopOp, Out};
use piney_battle::chara::{AffectFunc, Env};
use piney_battle::enemy::ai::{Genrand, IDENTITY, World};
use piney_battle::event::Events;
use piney_battle::param::cond;
use piney_battle::rand::Rand;
use piney_battle::rules::affect::{self, AffectCtx};
use piney_battle::rules::exp::Party;
use piney_battle::scene::Scene;
use piney_battle::tables::Tables;

use crate::Toks;
use crate::boss::CamSet;
use crate::boss::{eff_num, out_json, with_blur};
use crate::probe::{self, BossProbe, Clips, Fighters, Menu, Point, Start, load_clips};
use piney_probe::{Arg, Counted, Error};

type V4 = [u32; 4];

/// Its requests: `magusclips`, and `magus` (`run`).
pub(crate) struct Cases;

impl BossProbe for Cases {
    const NAME: &'static str = "magus";
    const RUNS: &'static [&'static str] = &[""];
    type Data = Clips;
    type Case = Case;

    fn load(iso: &str, _: &str) -> Clips {
        load_clips(iso, &["x31", "xeffect"], |_, _, _| {})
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

/// Whether shock `k`'s beam meets the ground on frame `f`: all but every
/// `miss`th (none for 0), as the harness's `ccHitCheckLM` answers.
fn hits(miss: i64, f: usize) -> [bool; 12] {
    std::array::from_fn(|k| !(miss > 0 && (f as i64 + k as i64) % miss == 0))
}

/// The body as the case has it: where each leaf hangs, the laser clip's
/// shocks at the case's places (each leaf's matrix the identity), and
/// each shock's beam meeting the ground at its place on the frame's hits
/// (`ccHitCheckLM`, asked shock by shock in order).
struct Body {
    leaf_pos: [V4; 12],
    shock_pos: [V4; 12],
    hit: [bool; 12],
    asked: usize,
}

impl piney_battle::boss::Field for Body {
    fn switch(&mut self, _: usize, hit: &mut piney_battle::world::CharHit, on: bool) {
        hit.sw = on;
    }

    fn collide(&mut self, _: usize, hit: &mut piney_battle::world::CharHit) -> bool {
        hit.offset = [0; 4];
        false
    }

    fn sync(&mut self, _: usize, _: &piney_battle::world::CharHit) {}

    fn node(&mut self, _who: usize, name: &str) -> Option<V4> {
        magus::LEAF_OBJS.iter().position(|&n| n == name).map(|k| self.leaf_pos[k])
    }

    fn clip_entries(
        &mut self,
        _who: usize,
        _clip: &str,
        _time: [u32; 2],
        names: &[&str],
        out: &mut [Option<(V4, piney_battle::geom::M4)>],
    ) -> bool {
        let one = piney_battle::geom::UNIT;
        for (o, name) in out.iter_mut().zip(names) {
            *o = match magus::SHOCK_OBJS.iter().position(|n| n == name) {
                Some(k) => Some((self.shock_pos[k], one)),
                None => Some(([0, 0, 0, 0x3f80_0000], one)),
            };
        }
        true
    }

    fn line(&mut self, sp: V4, _ep: V4, _mask: u32) -> Option<V4> {
        let k = self.asked % 12;
        self.asked += 1;
        self.hit[k].then_some(sp)
    }
}

/// A run's case: the fight with its own words and scripted affects.
/// Magus's own words: the miss, the push, the leaves' places and their
/// shocks'.
#[derive(Arg)]
pub(crate) struct Own {
    miss: i64,
    push: (usize, usize),
    leaf_pos: [Point; 12],
    shock_pos: [Point; 12],
}

pub(crate) type Case = probe::Fight<Own, (usize, i32, usize, i16)>;

fn run(tables: &Tables, clips: &Clips, case: Case) -> String {
    let probe::Fight {
        fighters: Fighters(mut scene),
        party,
        start: Start { me, center, kpos, kdirc, mut rand, cc, count0, frames },
        own: Own { miss, push, leaf_pos, shock_pos },
        script: Counted(script),
        menus: Counted(menus),
        after: (),
        mut blur,
        cams: CamSet(cams, post),
    } = case;
    let cc = RefCell::new(cc);
    let (members, ids) = (party.members(), party.ids);
    let (leaf_pos, shock_pos) = (leaf_pos.map(|p| p.0), shock_pos.map(|p| p.0));
    let mut body = Body { leaf_pos, shock_pos, hit: [true; 12], asked: 0 };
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
    let env0 = Env { count: count0, menu_type: -1, ..Env::default() };
    let check = |_: usize| 0;
    let benv = BossEnv { t: tables, clips: &clip, env: &env0, game_over: false, cc: &cc, cams: &cams };
    let actx =
        AffectCtx { party: &party, menu: true, skill_check: &check, boss: Some(&benv), volume: crate::probe_volume() };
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
        field: &mut body,
        game_over: false,
        land: &mut land,
        disc: piney_battle::boss::DiscView::default(),
        gen_alive: &|_| true,
        me,
        out: Vec::new(),
        ev: Events::new(),
    };
    let mut boss = magus::new(&mut cx, kpos, kdirc, center);
    let out = std::mem::take(&mut cx.out);
    drop(cx);
    drop(held);
    post.apply(&cams, &mut boss.base);
    let leaves = boss.systems.get::<Leaves>().expect("Magus's leaves").me.clone();
    let mut kept = Kept { leaves, held: HashMap::new() };
    let outs: Vec<String> = out.iter().filter_map(|o| kept.out(o)).collect();
    blur.apply(&out);
    let line = with_blur(
        &frame_json(
            &boss,
            &scene,
            me,
            Rest { kept: &kept, outs: &outs, rand: &rand, cc: &cc.borrow(), menu: &menu.words },
        ),
        &blur,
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
        (body.hit, body.asked) = (hits(miss, f), 0);
        kept.leaves.clone_from(&boss.systems.get::<Leaves>().expect("Magus's leaves").me);
        scene.chars[me].foe_state_mut().unwrap().boss = Some(Box::new(boss));
        let mut out = Vec::new();
        for &(_, kind, who, p0) in script.iter().filter(|s| s.0 == f) {
            let mut ev = Events::new();
            let kite = members[0];
            if let Some(b) = scene.chars[me].foe_state_mut().and_then(|x| x.boss.as_mut()) {
                out.extend(b.base.take_pending());
            }
            match kind {
                0 => affect::entry_affect(
                    tables,
                    &mut scene,
                    &actx,
                    me,
                    affect::Affect { by: kite, kind: 1, p: [p0, 0, 0] },
                    &mut rand,
                    &mut ev,
                ),
                1 => scene.param_mut(me).unwrap().pp = p0,
                2 => affect::entry_affect(
                    tables,
                    &mut scene,
                    &actx,
                    me,
                    affect::Affect { by: kite, kind: 13, p: [0; 3] },
                    &mut rand,
                    &mut ev,
                ),
                3 => affect::entry_affect(
                    tables,
                    &mut scene,
                    &actx,
                    me,
                    affect::Affect { by: kite, kind: 21, p: [0; 3] },
                    &mut rand,
                    &mut ev,
                ),
                4 => scene.param_mut(me).unwrap().pp_count = p0,
                5 => {
                    let Some(&l) = kept.leaves.get(who) else { continue };
                    let up = scene.listed(l)
                        && scene.chars[l].cond[cond::DEAD] == 0
                        && scene.chars[l].foe_state().and_then(|x| x.boss.as_ref()).is_some_and(|b| b.base.exit == 0);
                    if !up {
                        continue;
                    }
                    affect::entry_affect(
                        tables,
                        &mut scene,
                        &actx,
                        l,
                        affect::Affect { by: kite, kind: 1, p: [p0, 0, 0] },
                        &mut rand,
                        &mut ev,
                    );
                    if let Some(b) = scene.chars[l].foe_state_mut().and_then(|x| x.boss.as_mut()) {
                        out.extend(b.base.take_pending());
                    }
                }
                // Magus's own skill over.
                6 => {
                    scene.chars[me].skill_id = 0;
                    scene.chars[me].skill_status = 0;
                }
                // Forced, outside the game's reach: m_bDropping 0, the
                // laser reserved (act 30's way).
                7 => {
                    if let Some(x) = scene.chars[me]
                        .foe_state_mut()
                        .and_then(|f| f.boss.as_mut())
                        .and_then(|b| b.systems.get_mut::<Magus>())
                    {
                        x.dropping = 0;
                        x.reserve_laser = 1;
                    }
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
            field: &mut body,
            game_over: false,
            land: &mut land,
            disc: piney_battle::boss::DiscView::default(),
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
        let outs: Vec<String> = all.iter().filter_map(|o| kept.out(o)).collect();
        let line = with_blur(
            &frame_json(
                &boss,
                &scene,
                me,
                Rest { kept: &kept, outs: &outs, rand: &rand, cc: &cc.borrow(), menu: &menu.words },
            ),
            &blur,
        );
        lines.push(crate::boss::with_cams(&line, &cams, &boss.base));
    }
    format!("[{}]", lines.join(","))
}

fn v3(v: &V4) -> String {
    format!("{},{},{}", v[0], v[1], v[2])
}

fn magus_json(b: &Boss, x: &Magus, l: &Laser) -> String {
    let v: Vec<String> = vec![
        x.act_cnt.to_string(),
        x.is_neutral_anm.to_string(),
        x.atk_wait.to_string(),
        x.prev_rise.to_string(),
        x.laser_flash.to_string(),
        x.grow_interval.to_string(),
        x.epitaph.to_string(),
        x.cam_id.to_string(),
        l.shock_idx.to_string(),
        x.prepare_explode_all.to_string(),
        x.dropping.to_string(),
        x.reserve_laser.to_string(),
        x.explosion.to_string(),
        x.dmg_count.to_string(),
        x.high_drive.to_string(),
        x.reserve_leaf_drop.to_string(),
        x.explode_leaf_num.to_string(),
        x.laser_count.to_string(),
        u8::from(x.grow_se).to_string(),
        x.stuck.to_string(),
        x.pushed.to_string(),
        x.stage_id.to_string(),
        x.regrow.to_string(),
        x.blur_rad.to_string(),
        x.blur_scale.to_string(),
        x.no_leaf.to_string(),
        x.cam_count.to_string(),
        v3(&x.prev_laser),
        v3(&x.prev_dirc),
        v3(&x.act_pos),
        v3(&b.base.act_dirc),
        x.animate_chase.transparency.to_string(),
        b.base.stop_time.to_string(),
        b.base.stop_counter.to_string(),
        b.base.pat_index.to_string(),
        b.base.pat_num.to_string(),
    ];
    v.join(",")
}

fn leaf_json(b: &Boss, x: &Leaf, scene: &Scene, who: usize, kept: &Kept) -> String {
    let ch = &scene.chars[who];
    let d = |s: &piney_battle::boss::magus::leaf::DrawStatus| {
        format!("{},{},{},{},{},{}", s.alpha, s.base_alpha, s.alpha_spd, s.scale_max, s.scale_spd, s.scale)
    };
    format!(
        "[{},{},{},{},{},{},{},{},{},{},{},{},\"{}\",{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},\
         {},{},{},{},{},{},{},{},{},{},{},{}]",
        b.base.exit,
        b.base.draw_sw,
        b.base.act_num,
        b.base.act_proccess,
        b.base.act_count,
        v3(&ch.pos),
        v3(&b.base.dirc),
        ch.hp,
        ch.max_hp,
        b.base.act_forbid,
        b.base.anm_status,
        u8::from(scene.listed(who)),
        b.base.anm.clip.as_deref().unwrap_or(""),
        b.base.anm.frame(),
        b.base.transparency,
        b.base.set_transparency,
        x.order_num,
        x.act_cnt,
        x.anm_end,
        x.exp_cntr,
        x.exp_alpha,
        x.exp_alpha_spd,
        x.exp_base_alpha,
        x.exp_scale,
        x.exp_scale_spd,
        v3(&x.vec_rot),
        x.prepare_explode,
        x.drop,
        x.blink_interval,
        x.blink_base_time,
        x.blink,
        x.explode,
        x.shock_scale,
        x.transparency,
        x.trans_spd,
        x.exit_alpha,
        x.marker_forbid,
        u8::from(x.marker_init),
        x.marker_alpha,
        d(&x.exp.eff),
        d(&x.exp.exp),
        u8::from(x.charge),
        v3(&x.marker_pos),
        kept.paused(Held::Marker(who, 0)),
        kept.paused(Held::Marker(who, 1)),
    )
}

/// The leaves' characters by slave, and the generators the leaves keep
/// with their `pauseFlag` (kills print only for those kept): what one
/// run's lines read back.
struct Kept {
    leaves: Vec<usize>,
    held: HashMap<Held, bool>,
}

impl Kept {
    fn leaf_no(&self, c: usize) -> i64 {
        self.leaves.iter().position(|&x| x == c).map_or(-1, |k| k as i64)
    }

    fn held_json(&self, h: Held) -> String {
        match h {
            Held::Marker(c, j) => format!("[\"marker\",{},{j}]", self.leaf_no(c)),
            Held::Charge(c) => format!("[\"charge\",{}]", self.leaf_no(c)),
        }
    }

    /// A kept generator's `pauseFlag` as the fight's calls left it.
    fn paused(&self, h: Held) -> u8 {
        u8::from(self.held.get(&h).copied().unwrap_or(false))
    }

    /// A start as the harness reads it: the table and row, the force fields'
    /// rows, distSW, gSync (1 where the maker sets it), pTexMod, where it stands
    /// and who keeps it.
    fn gen_json(&mut self, which: Gen, at: &Place, held: Option<Held>) -> String {
        let r = which.rows();
        let ff: Vec<String> = r.ff.iter().map(|f| f.to_string()).collect();
        let place = match *at {
            Place::At(p) => format!("[\"at\",{}]", v3(&p)),
            Place::Marker(c) => format!("[\"marker\",{}]", self.leaf_no(c)),
        };
        let held = held.map_or("null".into(), |h| {
            self.held.insert(h, false);
            self.held_json(h)
        });
        let g_sync = r.g_sync.map_or(0, i32::from);
        format!(
            "[\"particles\",\"{}\",{},[{}],{},{g_sync},{},{place},{held}]",
            r.table,
            r.row,
            ff.join(","),
            u8::from(r.dist_sw),
            r.tex.unwrap_or(-1)
        )
    }

    fn gen_op_json(&mut self, held: Held, op: GenOp) -> Option<String> {
        match op {
            GenOp::Kill => self.held.contains_key(&held).then(|| format!("[\"kill\",{}]", self.held_json(held))),
            GenOp::Pause(on) => {
                if let Some(p) = self.held.get_mut(&held) {
                    *p = on;
                }
                None
            }
            GenOp::Forget => {
                self.held.remove(&held);
                None
            }
        }
    }

    /// A call as the harness records it.
    fn out(&mut self, o: &Out) -> Option<String> {
        Some(match o {
            Out::Fx(FxCall::Magus(p)) => match p {
                Pic::Particles { which, at, held } => self.gen_json(*which, at, *held),
                Pic::Gen { held, op } => return self.gen_op_json(*held, *op),
                Pic::Dust { .. } => "[\"dust\"]".into(),
                Pic::ShockBurst { turn, .. } => format!("[\"shock_burst\",{turn}]"),
                Pic::Shocks { .. } => return None,
            },
            Out::Count { n, .. } => format!("[\"count\",{n}]"),
            Out::AfterImagePart { frame, .. } => format!("[\"afterimage_leaf\",{frame}]"),
            Out::Skill(_, s) => format!("[\"skill\",{},{}]", s.sid, u8::from(s.stype == 2)),
            Out::FlashFade { t_in, t_out, hold: None, colour } => format!("[\"flash2\",{t_in},{t_out},{colour}]"),
            Out::FlashFade { t_in, t_out, hold: Some(h), colour } => {
                format!("[\"flash3\",{t_in},{t_out},{h},{colour}]")
            }
            Out::SeNote { se, note } => format!("[\"senote\",{se},{note}]"),
            Out::SeLoop { se, op: LoopOp::On(_), .. } => format!("[\"seloop\",{se}]"),
            Out::SeLoop { se, op: LoopOp::Off { .. }, .. } => format!("[\"seoff\",{se}]"),
            // The needles run natively in the harness: seen in the slots.
            Out::Effect { kind: EffKind::Needle { .. }, .. } => return None,
            _ => return out_json(o),
        })
    }
}

/// The rest of what a frame's line shows, past the boss and its scene.
#[derive(Clone, Copy)]
struct Rest<'a> {
    kept: &'a Kept,
    outs: &'a [String],
    rand: &'a Rand,
    cc: &'a Genrand,
    menu: &'a [i32; 6],
}

fn frame_json(b: &Boss, scene: &Scene, me: usize, rest: Rest) -> String {
    let Rest { kept, outs, rand, cc, menu } = rest;
    let Some(x) = b.systems.get::<Magus>() else { return "{}".into() };
    let l = b.systems.get::<Laser>().expect("Magus's laser");
    let wave = &b.systems.get::<Wave>().expect("Magus's wave").anm;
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
    let shocks: Vec<String> =
        l.shocks.iter().map(|s| format!("[{},{},{},{}]", s.index, s.transparency, s.draw, s.act_count)).collect();
    let leaves: Vec<String> = b
        .systems
        .get::<Leaves>()
        .expect("Magus's leaves")
        .me
        .iter()
        .map(|&l| {
            let lb = scene.chars[l].foe_state().and_then(|f| f.boss.as_ref()).unwrap();
            let Some(lx) = lb.systems.get::<Leaf>() else { return "[]".into() };
            leaf_json(lb, lx, scene, l, kept)
        })
        .collect();
    format!(
        "{{\"act\":[{},{},{}],\"move\":[{},{},{}],\"tgt\":[{},{},{}],\"pos\":[{}],\"posp\":[{}],\"dirc\":[{}],\
         \"hp\":[{},{}],\"pp\":[{},{}],\"flags\":[{},{},{},{},{},{},{},{},{},{},{},{},{}],\"tr\":[{},{}],\
         \"anm\":[\"{}\",{},{},\"{}\",{},{}],\"magus\":[{}],\"shocks\":[{}],\"leaves\":[{}],\"eff\":[{}],\
         \"party\":[{}],\"out\":[{}],\"menu\":[{},{},{},{},{},{}],\"rand\":{},\"cc\":{}}}",
        b.base.act_num,
        b.base.act_proccess,
        b.base.act_count,
        b.base.move_spd,
        b.base.move_dirc,
        v3(&b.base.move_vector),
        ch.target_char.map_or(-1, |t| t as i64),
        b.base.target_dist,
        b.base.target_dirc,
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
        magus_json(b, x, l),
        shocks.join(","),
        leaves.join(","),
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
