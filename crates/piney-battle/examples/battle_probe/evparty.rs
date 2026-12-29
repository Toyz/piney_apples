//! `battle_probe` requests for the events' battle instructions
//! (`piney_battle::evparty`), as `tools/test_battle_event_rs.py` sends them,
//! each ending with a world ([`read_world`]): `evp OP ARGS... WORLD` (one
//! instruction: `command`, the walks, the puts, `enemyput`, `turn`, `face`,
//! `remove`, `holdop`, `holdend`), `evhold` (`ccThEvHold` over N + 1 frames,
//! each frame's affects and enemy list given), `evskill` (`player_skill`, each
//! frame's pad and target given) and `battleready`. Replies are the world as
//! the harness reads the game's ([`state`]).

use std::cell::RefCell;

use piney_battle::chara::{Char, spc_flag};
use piney_battle::enemy::ai::Enemy;
use piney_battle::enemy::entry::{EntryCtrl, EvPos, Kind, Link, List, Out};
use piney_battle::evparty::{self, Boss, EvParty, Hold, Roster, SkillMenu};
use piney_battle::geom::{self, V4};
use piney_battle::param::{Base, cond};
use piney_battle::party::ai::{Ai, Crew};
use piney_battle::rand::Rand;
use piney_battle::rules::affect::AffectCtx;
use piney_battle::rules::exp::Party;
use piney_battle::scene::Scene;
use piney_battle::tables::Tables;
use piney_battle::world::{AnmSlot, CharHit, Note, World};

use piney_probe::{Arg, Command, Counted, Error, Radix, Words};

use crate::{Ix, Rec, Record, Toks, list, v4};

thread_local! {
    static CALLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn record(s: String) {
    CALLS.with(|c| c.borrow_mut().push(s));
}

fn take_calls() -> Vec<String> {
    CALLS.with(|c| std::mem::take(&mut *c.borrow_mut()))
}

#[derive(Command)]
pub(crate) enum Req {
    Evp { op: Op, world: Rec<W> },
    Evhold(Rec<HoldRun>),
    Evskill(Rec<SkillRun>),
    Battleready,
}

/// One instruction and its arguments.
#[derive(Command, Clone, Copy)]
pub(crate) enum Op {
    Command(i16, i16),
    Walkpos(i16, i16, i16, i16, bool),
    Walkdir(i16, i16, i16),
    Walkmarker(i16, i16),
    Walkchar(i16, i16, i16, i16, i16),
    Put(i16, i16, i16, i16),
    Partyput(i16, i16, i16, i16),
    Putmarker(i16, i16),
    Partyputmarker(i16, i16),
    Enemyput(i16, i16),
    Turn(i16, i16, i16),
    Face(i16, i16, i16, i16),
    Remove(i16, i16),
    /// The last argument: a task runs already (type 99, code 99).
    Holdop {
        ty: i16,
        code: i16,
        running: bool,
    },
    Holdend {
        running: bool,
    },
}

pub(crate) fn handle(req: Req, tables: &mut Tables) -> String {
    match req {
        Req::Evp { op, world: Rec(w) } => one(op, w),
        Req::Evhold(Rec(r)) => hold_run(r, tables),
        Req::Evskill(Rec(r)) => skill_run(r),
        Req::Battleready => {
            let mut d = 0x4509_8000;
            evparty::battle_ready(&mut d);
            format!("{{\"dist\":{d}}}")
        }
    }
}

/// The world of a check: the player's frame is the world moved by `d`
/// (`ccTransPosW2P` adds it, `ccTransPosP2W` takes it off, lane by lane);
/// `HitEnable` is recorded.
struct Probe {
    d: V4,
}

impl World for Probe {
    fn w2p(&mut self, pos: V4) -> V4 {
        std::array::from_fn(|i| geom::add(pos[i], self.d[i]))
    }
    fn p2w(&mut self, pos: V4) -> V4 {
        std::array::from_fn(|i| geom::sub(pos[i], self.d[i]))
    }
    fn land(&mut self, _: V4, _: u32) -> u32 {
        0
    }
    fn hit_attribute(&mut self) -> u32 {
        0
    }
    fn line(&mut self, _: V4, _: V4, _: u32, _: i32) -> u32 {
        geom::MINUS_ONE
    }
    fn collide(&mut self, _: usize, _: &mut CharHit) -> i32 {
        0
    }
    fn hit_char_type(&mut self) -> u32 {
        0
    }
    fn hit_switch(&mut self, who: usize, hit: &mut CharHit, on: bool) {
        record(format!("[\"{}\",{who}]", if on { "HitEnable" } else { "HitDisable" }));
        hit.sw = on;
    }
    fn camera_deg(&mut self, _: V4, _: i16) -> bool {
        true
    }
    fn camera_transparency(&mut self, _: V4, _: u32, _: u32, _: u32, _: u32) -> u32 {
        geom::ONE
    }
    fn anim_set(&mut self, _: usize, _: AnmSlot, _: &str) {}
    fn anim_frame(&mut self, _: usize, _: AnmSlot) -> u16 {
        0
    }
    fn anim_forward(&mut self, _: usize, _: AnmSlot, _: u16) -> i16 {
        0
    }
    fn anim_notes(&mut self, _: usize, _: AnmSlot) -> Vec<Note> {
        Vec::new()
    }
}

/// A check's state.
pub(crate) struct W {
    area: i32,
    kite: Option<usize>,
    target: Option<usize>,
    d: V4,
    roster: Roster,
    scene: Scene,
    crew: Crew,
    foes: Vec<Option<Enemy>>,
    ctrl: EntryCtrl,
    /// The NPC list (`g_entCtrl` +0x34), the world's in the port.
    npcs: Vec<usize>,
    positions: Vec<EvPos>,
    markers: Vec<(V4, u32)>,
}

fn idx_list(t: &mut Toks) -> Result<Vec<usize>, Error> {
    Ok(t.arg::<Counted<usize>>()?.0)
}

/// `AREA KITE TARGET D[4]`, the roster (`ids[5] chars[5] members[3]
/// memberIDs[3] num`), `N` characters (`type id dead hold affectType pos[4]
/// posP[4] dirc[4] act actOld flagword cloak hitSW param2 enemy hasAI [ai
/// flags remoteCmd gDeg gRotSp gPoint gPos[4]]`), the command lists (party,
/// foes, objects: `n idx...` each), the entry control's enemy and NPC lists,
/// the event positions (`n (floor block num dirc pos[4])...`) and the town
/// markers (`n (pos[4] rotz)...`, by marker number).
impl Record for W {
    fn read(t: &mut Toks) -> Result<W, Error> {
        read_world(t)
    }
}

fn read_world(t: &mut Toks) -> Result<W, Error> {
    let area = t.arg::<i32>()?;
    let kite = t.arg::<Ix>()?.0;
    let target = t.arg::<Ix>()?.0;
    let d = v4(t)?;
    let mut roster = Roster::default();
    for id in roster.ids.iter_mut().take(5) {
        *id = t.arg::<i32>()?;
    }
    for c in roster.chars.iter_mut().take(5) {
        *c = t.arg::<Ix>()?.0;
    }
    let members = t.arg::<[Ix; 3]>()?.map(|m| m.0);
    let ids: [i32; 3] = t.arg()?;
    roster.party = Party { members, ids, num: t.arg::<i32>()?, lead: 0 };
    let n = t.arg::<usize>()?;
    let mut scene = Scene::default();
    let mut crew = Crew::of(crate::probe_volume());
    let mut foes = Vec::new();
    for i in 0..n {
        let base = Base { ty: t.arg::<i32>()?, id: t.arg::<i16>()?, ..Base::default() };
        let mut c = Char::other(base, [0; 16]);
        c.cond[cond::DEAD] = t.arg::<i16>()?;
        c.cond[cond::HOLD] = t.arg::<i16>()?;
        c.affect.ty = t.arg::<i16>()?;
        c.pos = v4(t)?;
        c.pos_p = v4(t)?;
        let dirc = v4(t)?;
        c.spc_char.act_num = t.arg::<i16>()?;
        c.spc_char.act_num_old = t.arg::<i16>()?;
        let w = t.arg::<u32>()?;
        c.spc_char.flags = w & !(1 << 7 | 7 << 14);
        c.no_death = w >> 7 & 1 != 0;
        c.party_flag = (w >> 14 & 7) as i32;
        c.spc_char.cloak = t.arg::<u32>()?;
        let sw = t.arg::<bool>()?;
        c.spc_char.hit_enabled = sw;
        let param2 = t.arg::<i32>()?;
        let enemy = t.arg::<bool>()?;
        let has_ai = t.arg::<bool>()?;
        c.has_ai = has_ai;
        let f = c.spc_char.flags;
        let s = crew.spc.entry(i).or_default();
        s.dirc = dirc;
        s.act_num = c.spc_char.act_num;
        s.move_flag = f & spc_flag::MOVE != 0;
        s.stop_flag = f & spc_flag::STOP != 0;
        s.ghost = f & spc_flag::GHOST != 0;
        s.body_hit.sw = sw;
        let mut e = None;
        if enemy {
            let mut en = Enemy { dirc, ..Enemy::default() };
            en.ent.param[2] = param2;
            e = Some(en);
        }
        foes.push(e);
        if has_ai {
            let mut a = Ai::new(crate::probe_volume(), i, 0, 0, 150, &mut Rand(1));
            a.set_flags(t.arg::<u32>()?);
            a.remote_cmd = t.arg::<i16>()?;
            a.g_deg = t.arg::<u16>()?;
            a.g_rot_sp = t.arg::<i16>()?;
            a.g_point = t.arg::<i16>()?;
            a.g_pos = v4(t)?;
            crew.ais.insert(i, a);
        }
        scene.chars.push(c);
    }
    scene.pc_list = idx_list(t)?;
    scene.ene_list = idx_list(t)?;
    scene.obj_list = idx_list(t)?;
    let mut ctrl = EntryCtrl { links: vec![Link::default(); n], ..EntryCtrl::default() };
    set_list(&mut ctrl, Kind::Enemy, &idx_list(t)?);
    let npcs = idx_list(t)?;
    let positions = t.arg::<Counted<EvPosArg>>()?.0.into_iter().map(|p| p.0).collect();
    let Counted(markers) = t.arg()?;
    Ok(W { area, kite, target, d, roster, scene, crew, foes, ctrl, npcs, positions, markers })
}

/// An event position: `floor block num dirc pos[4]`.
pub(crate) struct EvPosArg(pub(crate) EvPos);

impl Arg for EvPosArg {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<EvPosArg, Error> {
        let (floor, block, num, dirc, pos) = w.arg(radix)?;
        Ok(EvPosArg(EvPos { floor, block, num, dirc, pos }))
    }
}

/// A list of the entry control, head to foot, linked through `pre`/`next`.
fn set_list(ctrl: &mut EntryCtrl, k: Kind, v: &[usize]) {
    for (i, &c) in v.iter().enumerate() {
        ctrl.links[c] = Link { pre: i.checked_sub(1).map(|j| v[j]), next: v.get(i + 1).copied() };
    }
    ctrl.lists[k as usize] = List { num: v.len() as i32, head: v.first().copied(), foot: v.last().copied() };
}

fn ix(o: Option<usize>) -> i64 {
    o.map_or(-1, |v| v as i64)
}

/// Every character (the fields the instructions touch), the command lists
/// and the command target.
fn state(w: &W) -> String {
    let chars: Vec<String> = w
        .scene
        .chars
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let s = w.crew.spc.get(&i).copied().unwrap_or_default();
            let dirc = match &w.foes[i] {
                Some(e) => e.dirc,
                None => s.dirc,
            };
            let word = c.spc_char.flags | u32::from(c.no_death) << 7 | ((c.party_flag & 7) as u32) << 14;
            let ai = match w.crew.ais.get(&i) {
                Some(a) => format!(
                    "[{},{},{},{},{},{}]",
                    a.flags() & 0xff,
                    a.remote_cmd,
                    a.g_deg,
                    a.g_rot_sp,
                    a.g_point,
                    list(a.g_pos)
                ),
                None => "null".into(),
            };
            let param2 = w.foes[i].as_ref().map_or(0, |e| e.ent.param[2]);
            format!(
                "{{\"dead\":{},\"hold\":{},\"pos\":{},\"dirc\":{},\"act\":{},\"actold\":{},\"flags\":{},\
                 \"cloak\":{},\"hitsw\":{},\"param2\":{},\"ai\":{}}}",
                c.cond[cond::DEAD],
                c.cond[cond::HOLD],
                list(c.pos),
                list(dirc),
                c.spc_char.act_num,
                c.spc_char.act_num_old,
                word,
                c.spc_char.cloak,
                u8::from(s.body_hit.sw),
                param2,
                ai
            )
        })
        .collect();
    format!(
        "{{\"chars\":[{}],\"lists\":[{},{},{}],\"target\":{}}}",
        chars.join(","),
        list(w.scene.pc_list.iter()),
        list(w.scene.ene_list.iter()),
        list(w.scene.obj_list.iter()),
        ix(w.target)
    )
}

/// The command target after the `ccDeleteCmnd`s: `ccChangeCmndTarget(0)`
/// when the character taken off was it.
fn apply_outs(w: &mut W, outs: &[Out]) {
    for o in outs {
        if let Out::DeleteCmnd(c) = o
            && w.target == Some(*c)
        {
            w.target = None;
        }
    }
}

fn one(op: Op, mut w: W) -> String {
    let mut outs = Vec::new();
    let mut extra = String::new();
    take_calls();
    {
        let markers = w.markers.clone();
        let town = move |m: i16| {
            record(format!("[\"marker\",{m}]"));
            usize::try_from(m).ok().and_then(|k| markers.get(k).copied())
        };
        let mut world = Probe { d: w.d };
        // The NPC list as the world's one list answers GetNpc.
        let npcs: Vec<(u32, i32, V4)> =
            w.npcs.iter().map(|&c| &w.scene.chars[c]).map(|ch| (ch.ty() as u32, i32::from(ch.id()), ch.pos)).collect();
        let npc_pos = |code| evparty::get_npc(npcs.iter().map(|n| (n.0, n.1)), code).map(|k| npcs[k].2);
        let mut ev = EvParty {
            scene: &mut w.scene,
            crew: &mut w.crew,
            roster: &w.roster,
            ctrl: &w.ctrl,
            foes: &mut w.foes,
            world: &mut world,
            area: w.area,
            positions: &w.positions,
            town_marker: &town,
            npc_pos: &npc_pos,
            out: &mut outs,
            volume: crate::probe_volume(),
        };
        // The task's start (ccStartThread(ccThEvHold, 33, 2048)) and stop
        // (ccDeleteThread) are the runtime's; recorded as the harness
        // records them.
        let task = |running: bool| running.then_some(Hold { ty: 99, code: 99, armed: true });
        let task_json = |task: Option<Hold>| match task {
            Some(h) => format!(",\"task\":[{},{}]", h.ty, h.code),
            None => ",\"task\":null".into(),
        };
        match op {
            Op::Command(a, b) => {
                ev.pc_command(a, b);
            }
            Op::Walkpos(a, b, c, d, e) => {
                ev.pc_walk_pos(a, b, c, d, e);
            }
            Op::Walkdir(a, b, c) => {
                ev.pc_walk_dir(a, b, c);
            }
            Op::Walkmarker(a, b) => {
                ev.pc_walk_marker(a, b);
            }
            Op::Walkchar(a, b, c, d, e) => {
                ev.pc_walk_char(a, b, c, d, e);
            }
            Op::Put(a, b, c, d) => {
                ev.pc_put(a, b, c, d);
            }
            Op::Partyput(a, b, c, d) => {
                ev.party_put(a, b, c, d);
            }
            Op::Putmarker(a, b) => {
                ev.pc_put_marker(a, b);
            }
            Op::Partyputmarker(a, b) => {
                ev.party_put_marker(a, b);
            }
            Op::Enemyput(a, b) => {
                ev.enemy_put(a, b);
            }
            Op::Turn(a, b, c) => {
                ev.pc_turn(a, b, c);
            }
            Op::Face(a, b, c, d) => {
                ev.pc_face(a, b, c, d);
            }
            Op::Remove(kind, code) => {
                // deleteEnemy's choice (the deletion is EntryCtrl::delete_enemy's).
                if (kind == 5 || kind == 6)
                    && let Some(e) = evparty::get_enemy(ev.ctrl, ev.scene, i32::from(code))
                {
                    record(format!("[\"deleteEnemy\",{e}]"));
                }
            }
            Op::Holdop { ty, code, running } => {
                let mut task = task(running);
                evparty::hold(&mut task, ty, code);
                if !running {
                    record("[\"start\",33,2048]".into());
                }
                extra = task_json(task);
            }
            Op::Holdend { running } => {
                let mut task = task(running);
                evparty::hold_end(&mut task);
                if running {
                    record("[\"delete\"]".into());
                }
                extra = task_json(task);
            }
        }
    }
    apply_outs(&mut w, &outs);
    let s = state(&w);
    let calls = take_calls();
    format!("{{\"state\":{s},\"calls\":[{}]{extra}}}", calls.join(","))
}

/// A frame's changes: each `WHO KIND VALUE...` ([`Change`]), then the
/// entry control's enemy list.
pub(crate) struct Delta {
    changes: Vec<(usize, Change)>,
    enemies: Vec<usize>,
}

impl Arg for Delta {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Delta, Error> {
        let Counted(changes) = w.arg(radix)?;
        let Counted(enemies) = w.arg(radix)?;
        Ok(Delta { changes, enemies })
    }
}

/// 0 `hold` v, 1 `pos` v[4], 2 `affectType` v, 3 off the foes' command
/// list, 4 onto it (at its end).
pub(crate) enum Change {
    Hold(i16),
    Pos(V4),
    Affect(i16),
    Off,
    On,
}

impl Arg for Change {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Change, Error> {
        Ok(match w.arg::<i64>(radix)? {
            0 => Change::Hold(w.arg(radix)?),
            1 => Change::Pos(w.arg(radix)?),
            2 => Change::Affect(w.arg(radix)?),
            3 => Change::Off,
            4 => Change::On,
            k => return Err(Error::Bad { what: "a change 0-4", word: k.to_string() }),
        })
    }
}

fn apply_delta(w: &mut W, d: Delta) {
    for (who, c) in d.changes {
        match c {
            Change::Hold(v) => w.scene.chars[who].cond[cond::HOLD] = v,
            Change::Pos(v) => w.scene.chars[who].pos = v,
            Change::Affect(v) => w.scene.chars[who].affect.ty = v,
            Change::Off => w.scene.ene_list.retain(|&c| c != who),
            Change::On => {
                if !w.scene.listed(who) {
                    w.scene.ene_list.push(who);
                }
            }
        }
    }
    set_list(&mut w.ctrl, Kind::Enemy, &d.enemies);
}

/// `evhold TYPE CODE ENTRY TASKPARAM N WORLD` (task param -1 for none),
/// then N frames' [`Delta`]s.
pub(crate) struct HoldRun {
    ty: i16,
    code: i16,
    boss: Boss,
    w: W,
    deltas: Vec<Delta>,
}

impl Record for HoldRun {
    fn read(t: &mut Toks) -> Result<HoldRun, Error> {
        let (ty, code, entry) = t.arg()?;
        let p: i64 = t.arg()?;
        let boss = Boss { entry, task_param: if p == -1 { None } else { Some(p as i32) } };
        let n: usize = t.arg()?;
        let w = read_world(t)?;
        let deltas = (0..n).map(|_| t.arg()).collect::<Result<_, _>>()?;
        Ok(HoldRun { ty, code, boss, w, deltas })
    }
}

fn hold_run(r: HoldRun, tables: &Tables) -> String {
    let HoldRun { ty, code, boss, mut w, deltas } = r;
    let mut deltas = deltas.into_iter();
    let mut task = None;
    evparty::hold(&mut task, ty, code);
    let mut task = task.expect("started");
    let party = w.roster.party;
    let skill_check = |_: usize| 0;
    let ctx =
        AffectCtx { party: &party, menu: true, skill_check: &skill_check, boss: None, volume: crate::probe_volume() };
    let mut rng = Rand(1);
    let mut frames = Vec::new();
    for f in 0..=deltas.len() {
        if f > 0
            && let Some(d) = deltas.next()
        {
            apply_delta(&mut w, d);
        }
        let mut ev = Vec::new();
        let reach = evparty::HoldReach { ctrl: &w.ctrl, foes: &mut w.foes, kite: w.kite, boss };
        evparty::hold_frame(&mut task, tables, &mut w.scene, reach, &ctx, &mut rng, &mut ev);
        frames.push(state(&w));
    }
    format!("{{\"frames\":[{}]}}", frames.join(","))
}

/// `evskill N ASSIGNOK MENU[5] WORLD`, then N frames' `PUSH CHECK DEAD
/// NEWTARGET` (-1 for none).
pub(crate) struct SkillRun {
    assign_ok: i16,
    menu: SkillMenu,
    w: W,
    steps: Vec<(u32, i32, i16, i64)>,
}

impl Record for SkillRun {
    fn read(t: &mut Toks) -> Result<SkillRun, Error> {
        let n: usize = t.arg()?;
        let assign_ok = t.arg()?;
        let menu = SkillMenu {
            panel_status: t.arg()?,
            map_status: t.arg()?,
            pl_attack: t.arg()?,
            target_forbid: t.arg()?,
            cmnd_target_fix: t.arg()?,
        };
        let w = read_world(t)?;
        let steps = (0..n).map(|_| t.arg()).collect::<Result<_, _>>()?;
        Ok(SkillRun { assign_ok, menu, w, steps })
    }
}

fn skill_run(r: SkillRun) -> String {
    let SkillRun { assign_ok, mut menu, mut w, steps } = r;
    let mut frames = Vec::new();
    let snap = |w: &W, menu: &SkillMenu, calls: &[String]| {
        let p2 = w.target.and_then(|c| w.foes[c].as_ref()).map_or(0, |e| e.ent.param[2]);
        format!(
            "{{\"menu\":[{},{},{},{},{}],\"target\":{},\"param2\":{},\"calls\":[{}]}}",
            menu.panel_status,
            menu.map_status,
            menu.pl_attack,
            menu.target_forbid,
            menu.cmnd_target_fix,
            ix(w.target),
            p2,
            calls.join(",")
        )
    };
    evparty::player_skill_begin(&mut menu, w.target, &mut w.ctrl, &mut w.foes);
    let mut calls = Vec::new();
    let mut done = !evparty::player_skill_busy(&w.scene, w.target);
    if done {
        evparty::player_skill_end(&mut menu);
    }
    frames.push(snap(&w, &menu, &calls));
    for (f, (push, check, dead, new_target)) in (1..).zip(steps) {
        if done {
            continue;
        }
        if new_target >= 0 {
            w.target = Some(new_target as usize);
        }
        if let Some(c) = w.target {
            w.scene.chars[c].cond[cond::DEAD] = dead;
        }
        calls.push(format!("[\"ccSkillCheck\",{}]", ix(w.kite)));
        let step = evparty::player_skill_step(check, push, assign_ok);
        if evparty::player_skill_apply(&mut menu, step) {
            calls.push(format!("[\"ccSkillRequest\",{},{},1,{f}]", ix(w.kite), ix(w.target)));
        }
        if !evparty::player_skill_busy(&w.scene, w.target) {
            evparty::player_skill_end(&mut menu);
            done = true;
        }
        frames.push(snap(&w, &menu, &calls));
    }
    format!("{{\"frames\":[{}]}}", frames.join(","))
}
