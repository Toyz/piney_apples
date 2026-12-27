//! `battle_probe` requests for the enemies' AI (`piney_battle::enemy::ai`), as
//! `tools/test_battle_enemy_ai_rs.py` sends them: `escene` (a scene, each foe's
//! `ccEnemy` state by [`read_enemy`], the globals, generators, environment and
//! enemy book, then one operation: `think`, `interrupt`, `begin`, `routine`,
//! `check`, `crisis`, `setact`, `attack`, `skills`, `target`, `target0`,
//! `interval`, `start`, `affect`, `clearcond`, `skilltarget`), `eskills`,
//! `einit`, `genrand`, `drainid`, `race`, and `epatch`/`erestore`,
//! `eprep`/`eunprep` (table rows changed and put back).

use std::cell::RefCell;
use std::collections::HashMap;

use piney_battle::chara::Env;
use piney_battle::chara::{Char, enemy_flag, spc_flag};
use piney_battle::enemy::ai::{
    self, Ai, Begin, Enemy, EnemySkill, EntryParam, Genrand, IDENTITY, Out, SkillRef, SkillUse, World,
};
use piney_battle::param::{EnemyTable, SkillParam};
use piney_battle::rand::Rand;
use piney_battle::scene::Scene;
use piney_battle::tables::Tables;
use piney_data::save::SaveData;

use piney_probe::{Arg, Command, Counted, Error, Radix, Words};

use crate::{Acting, Gen, Ix, Names, Rec, Record, Toks, When, calls, list, read_env, state, v4};

thread_local! {
    static SAVED: RefCell<HashMap<usize, EnemyTable>> = RefCell::new(HashMap::new());
    static SAVED_SKILLS: RefCell<HashMap<usize, SkillParam>> = RefCell::new(HashMap::new());
}

#[derive(Command)]
pub(crate) enum Req {
    /// A scene with each character's place and each foe's state, the
    /// globals, then one operation by its acting foe.
    Escene {
        case: Rec<EScene>,
        op: Acting<Op>,
    },
    Eskills {
        id: i32,
        anm: [bool; 6],
    },
    Einit {
        ent: Ent,
        anm: [bool; 6],
        dust: i16,
        cc: Gen,
    },
    Genrand {
        cc: Gen,
        n: usize,
    },
    Drainid(i32),
    Race(i32),
    Epatch(RowPatch),
    /// A row patched where flagged, and skill rows (`SID SKILL`).
    Eprep {
        row: When<RowPatch>,
        skills: Counted<(usize, Rec<SkillParam>)>,
    },
    /// The row put back where flagged, and the skill rows.
    Eunprep {
        has_row: bool,
        id: usize,
        sids: Counted<usize>,
    },
    Erestore(usize),
}

/// A foe's operation.
#[derive(Command)]
pub(crate) enum Op {
    Think,
    Interrupt,
    Begin,
    Routine,
    Check,
    Crisis,
    Setact(i16),
    Attack,
    Skills,
    Target(i32),
    Target0,
    Interval,
    Start,
    Affect,
    Clearcond,
    Skilltarget(i32),
}

pub(crate) fn handle(req: Req, tables: &mut Tables) -> String {
    match req {
        Req::Escene { case: Rec(case), op } => scene_request(tables, case, op),
        Req::Eskills { id, anm } => {
            let mut e = Enemy { ene_id: id, like: id, ..Enemy::default() };
            ai::clear_skill_list(&mut e);
            ai::init_skill_list(tables, &mut e, anm);
            format!("{{\"num\":{},\"list\":{}}}", e.skill_num, skill_list_json(&e))
        }
        Req::Einit { ent: Ent(ent), anm, dust, cc: Gen(mut cc) } => {
            let (ch, e) = ai::init_enemy(tables, &ent, anm, dust, ent.pos, &mut cc);
            format!("{{\"char\":{},\"foe\":{},\"cc\":{}}}", char_json(&ch), enemy_json(&e, &ch), cc_json(&cc))
        }
        Req::Genrand { cc: Gen(mut cc), n } => {
            let v: Vec<u32> = (0..n).map(|_| cc.next_u32()).collect();
            format!("{{\"v\":{},\"cc\":{}}}", list(v), cc_json(&cc))
        }
        Req::Drainid(id) => ai::drain_id(tables, id).to_string(),
        Req::Race(id) => match ai::enemy_race(tables, id) {
            Some((r, k)) => format!("[{r},{k}]"),
            None => "null".into(),
        },
        Req::Epatch(p) => {
            patch_row(tables, p);
            "0".into()
        }
        Req::Eprep { row, skills } => {
            if let When(Some(p)) = row {
                patch_row(tables, p);
            }
            for (sid, Rec(sk)) in skills.0 {
                let row = &mut tables.skills[sid];
                SAVED_SKILLS.with(|s| {
                    s.borrow_mut().entry(sid).or_insert_with(|| row.clone());
                });
                row.atk = sk.atk;
                row.hit = sk.hit;
                row.attr = sk.attr;
                row.condition = sk.condition;
                row.cost = sk.cost;
                row.ty = sk.ty;
                row.dmg_rate = sk.dmg_rate;
                row.trigger_range = sk.trigger_range;
                row.target_range = sk.target_range;
                row.target_type = sk.target_type;
            }
            "0".into()
        }
        Req::Eunprep { has_row, id, sids } => {
            if has_row {
                restore_row(tables, id);
            }
            for sid in sids.0 {
                if let Some(row) = SAVED_SKILLS.with(|s| s.borrow_mut().remove(&sid)) {
                    tables.skills[sid] = row;
                }
            }
            "0".into()
        }
        Req::Erestore(id) => {
            restore_row(tables, id);
            "0".into()
        }
    }
}

/// `ID THINK[10] MAG[2] (TYPE TRIGGER COST)x4 ESIZE TYPE GOLD MAXPP`: the
/// think block's ranges, attack delay, speeds and target type.
#[derive(Arg, Clone, Copy)]
pub(crate) struct RowPatch {
    id: usize,
    ranges: [u32; 6],
    attack_delay: i32,
    spd: [u32; 2],
    target_type: i32,
    mag: [i32; 2],
    skills: [(i32, u32, i32); 4],
    esize: u32,
    ty: i32,
    gold: i32,
    max_pp: i16,
}

fn patch_row(tables: &mut Tables, p: RowPatch) {
    let row = &mut tables.enemies[p.id];
    SAVED.with(|s| {
        s.borrow_mut().entry(p.id).or_insert_with(|| row.clone());
    });
    let th = &mut row.think;
    [th.area, th.territory, th.view_range, th.atk_range_a, th.atk_range_b, th.atk_range_c] = p.ranges;
    th.attack_delay = p.attack_delay;
    [th.max_spd, th.anm_spd] = p.spd;
    th.target_type = p.target_type;
    row.mag = p.mag;
    for (k, (ty, trigger_range, cost)) in p.skills.into_iter().enumerate() {
        let sk = if k < 2 { &mut row.atc[k] } else { &mut row.ski[k - 2] };
        sk.ty = ty;
        sk.trigger_range = trigger_range;
        sk.cost = cost;
    }
    row.esize = p.esize as i32;
    row.param.base.ty = p.ty;
    row.param.base.gold = p.gold;
    row.param.max_pp = p.max_pp;
}

fn restore_row(tables: &mut Tables, id: usize) {
    if let Some(row) = SAVED.with(|s| s.borrow_mut().remove(&id)) {
        tables.enemies[id] = row;
    }
}

/// `mti` and an FNV-1a hash of the 624 words.
fn cc_json(g: &Genrand) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for w in g.mt {
        for b in w.to_le_bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    format!("[{},{}]", g.mti, h)
}

fn idx(v: i64) -> Option<usize> {
    if v < 0 { None } else { Some(v as usize) }
}

fn ix(v: Option<usize>) -> i64 {
    v.map_or(-1, |i| i as i64)
}

fn skill_ref(code: i32) -> Option<SkillRef> {
    match code {
        -1 => None,
        1000..=1005 => Some(SkillRef::Row((code - 1000) as u8)),
        c => Some(SkillRef::Table(c)),
    }
}

fn code(r: Option<SkillRef>) -> i32 {
    match r {
        None => -1,
        Some(SkillRef::Row(k)) => 1000 + i32::from(k),
        Some(SkillRef::Table(s)) => s,
    }
}

/// An entry: `pos[4] dirc[4] type id area areaNum floor block x y entRoot
/// land param[..]`.
pub(crate) struct Ent(pub(crate) EntryParam);

impl Arg for Ent {
    fn take(w: &mut Words<'_>, _: Radix) -> Result<Ent, Error> {
        read_ent(&mut Toks(w)).map(Ent)
    }
}

pub(crate) fn read_ent(t: &mut Toks) -> Result<EntryParam, Error> {
    Ok(EntryParam {
        pos: v4(t)?,
        dirc: v4(t)?,
        ty: t.arg::<i32>()?,
        id: t.arg::<i32>()?,
        area: t.arg::<i32>()?,
        area_num: t.arg::<i32>()?,
        floor: t.arg::<i32>()?,
        block: t.arg::<i32>()?,
        x: t.arg::<i32>()?,
        y: t.arg::<i32>()?,
        ent_root: t.arg::<i32>()?,
        land: t.arg::<i32>()?,
        param: t.arg()?,
    })
}

fn ent_json(e: &EntryParam) -> String {
    let mut v: Vec<i64> = e.pos.iter().chain(e.dirc.iter()).map(|&x| i64::from(x)).collect();
    v.extend([e.ty, e.id, e.area, e.area_num, e.floor, e.block, e.x, e.y, e.ent_root, e.land].map(i64::from));
    v.extend(e.param.map(i64::from));
    list(v)
}

/// An enemy's state, in the order the harness sends it: `dirc[4]`, the affect,
/// the entry, the row and race, the acts and counts, the target, the movement,
/// the animation, the life rate and the skill slots (`(flags atkId skiId
/// percentage skiParam skiTarget)x6`). Pointers are scene indices (-1 none),
/// skill pointers codes (-1 none, 1000 + slot for the row's own, else the
/// `skillTbl` id).
pub(crate) fn read_enemy(t: &mut Toks) -> Result<(Enemy, OnChar), Error> {
    let mut e = Enemy { dirc: v4(t)?, ..Enemy::default() };
    let mut on = OnChar { ty: t.arg::<i16>()?, p0: t.arg::<i16>()?, by: idx(t.arg::<i64>()?), ..OnChar::default() };
    let f = t.arg::<i64>()?;
    e.obj_flag = f & 1 != 0;
    e.init_flag = f & 2 != 0;
    e.freeze_flag = f & 4 != 0;
    on.flag = f & 8 != 0;
    e.disp_sw = f & 0x10 != 0;
    e.dest_flag = f & 0x20 != 0;
    e.cmnd_flag = f & 0x40 != 0;
    e.ccs2_flag = f & 0x80 != 0;
    e.fade_flag = t.arg::<i16>()?;
    e.fade_cnt = t.arg::<i16>()?;
    e.ent = read_ent(t)?;
    e.ene_id = t.arg::<i32>()?;
    e.like = e.ene_id;
    e.race = t.arg::<i32>()?;
    e.race_id = t.arg::<i32>()?;
    let f = t.arg::<i64>()?;
    e.target_flag = f & 1 != 0;
    e.action_flag = f & 2 != 0;
    on.drain = f & 4 != 0;
    e.move_flag = ((f >> 3) & 3) as u8;
    e.mad_flag = f & 0x20 != 0;
    e.virus_flag = f & 0x40 != 0;
    on.virus = e.virus_flag;
    e.opt_flag0 = f & 0x80 != 0;
    e.opt_flag1 = f & 0x100 != 0;
    e.ene_type = t.arg::<i16>()?;
    e.ene_rand = t.arg::<i16>()?;
    e.ene_smoke = t.arg::<i16>()?;
    e.ene_part = t.arg::<i16>()?;
    e.act_num = t.arg::<i16>()?;
    e.act_cnt = t.arg::<i16>()?;
    e.atk_num = t.arg::<i16>()?;
    e.atk_cnt = t.arg::<i16>()?;
    e.atk_dellay = t.arg::<i16>()?;
    e.drain_cnt = t.arg::<i16>()?;
    e.damage_cnt = t.arg::<i16>()?;
    e.target = idx(t.arg::<i64>()?);
    e.target_dirc = t.arg::<u32>()?;
    e.target_dist = t.arg::<u32>()?;
    e.crisis_rate = t.arg::<u32>()?;
    e.base_dirc = t.arg::<u32>()?;
    e.base_dist = t.arg::<u32>()?;
    e.bpos = v4(t)?;
    e.mdirc = v4(t)?;
    e.max_spd = t.arg::<u32>()?;
    e.rad_cnt = t.arg::<u32>()?;
    e.hit_cnt = t.arg::<i32>()?;
    e.hit_spd = t.arg::<u32>()?;
    e.speed = t.arg::<u32>()?;
    e.yoffs = t.arg::<u32>()?;
    e.zoffs = t.arg::<u32>()?;
    e.anm_num = t.arg::<i16>()?;
    e.anm_num_old = t.arg::<i16>()?;
    e.frame_num = t.arg::<u16>()?;
    e.anm_flag = t.arg::<i16>()?;
    e.life_rate = t.arg::<u32>()?;
    e.skill_id = t.arg::<i32>()?;
    e.skill_param = skill_ref(t.arg::<i32>()?);
    e.skill_target = idx(t.arg::<i64>()?);
    e.skill_num = t.arg::<i32>()?;
    for s in e.skill_list.iter_mut() {
        let f = t.arg::<i64>()?;
        *s = EnemySkill {
            atk_flag: f & 1 != 0,
            int_flag: f & 2 != 0,
            range_flag: f & 4 != 0,
            cost_flag: f & 8 != 0,
            atk_id: t.arg::<i8>()?,
            ski_id: t.arg::<i16>()?,
            percentage: t.arg::<u32>()?,
            ski_param: skill_ref(t.arg::<i32>()?),
            ski_target: idx(t.arg::<i64>()?),
        };
    }
    Ok((e, on))
}

/// The words of `ccEnemy` the port keeps on the enemy's character only:
/// `affectType`, `affectParam[0]`, `affectPerson` (sent, where the caller
/// knows it), `affectFlag` (`spc_flag::AFFECT`), and the copies of
/// `drainFlag` and `virusFlag` in `enemy_flag`.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct OnChar {
    ty: i16,
    p0: i16,
    by: Option<usize>,
    flag: bool,
    drain: bool,
    virus: bool,
}

impl OnChar {
    fn of(c: &Char) -> OnChar {
        OnChar {
            ty: c.affect.ty,
            p0: c.affect.param[0],
            by: c.affect.person,
            flag: c.enemy_affected(),
            drain: c.enemy_drained(),
            virus: c.spc_char.enemy_flags & enemy_flag::VIRUS != 0,
        }
    }

    /// Onto the enemy's character, read before or after it.
    pub(crate) fn put(self, c: &mut Char) {
        c.affect.ty = self.ty;
        c.affect.param[0] = self.p0;
        c.affect.person = self.by.or(c.affect.person);
        c.spc_char.flags = (c.spc_char.flags & !spc_flag::AFFECT) | if self.flag { spc_flag::AFFECT } else { 0 };
        let d = c.spc_char.enemy_flags & !(enemy_flag::DRAIN | enemy_flag::VIRUS);
        c.spc_char.enemy_flags =
            d | if self.drain { enemy_flag::DRAIN } else { 0 } | if self.virus { enemy_flag::VIRUS } else { 0 };
    }
}

/// `n` foes (each flagged present first) onto `chars`, read already.
pub(crate) fn read_foes(t: &mut Toks, chars: &mut [Char]) -> Result<Vec<Option<Enemy>>, Error> {
    let mut foes = Vec::with_capacity(chars.len());
    for c in chars {
        let foe = if t.arg::<bool>()? {
            let (e, on) = read_enemy(t)?;
            on.put(c);
            Some(e)
        } else {
            None
        };
        foes.push(foe);
    }
    Ok(foes)
}

fn skill_list_json(e: &Enemy) -> String {
    list(e.skill_list.iter().map(|s| {
        let f =
            u8::from(s.atk_flag) | u8::from(s.int_flag) << 1 | u8::from(s.range_flag) << 2 | u8::from(s.cost_flag) << 3;
        format!("[{},{},{},{},{},{}]", f, s.atk_id, s.ski_id, s.percentage, code(s.ski_param), ix(s.ski_target))
    }))
}

pub(crate) fn enemy_json(e: &Enemy, c: &Char) -> String {
    let on = OnChar::of(c);
    let ef = u8::from(e.obj_flag)
        | u8::from(e.init_flag) << 1
        | u8::from(e.freeze_flag) << 2
        | u8::from(on.flag) << 3
        | u8::from(e.disp_sw) << 4
        | u8::from(e.dest_flag) << 5
        | u8::from(e.cmnd_flag) << 6
        | u8::from(e.ccs2_flag) << 7;
    let fl = u16::from(e.target_flag)
        | u16::from(e.action_flag) << 1
        | u16::from(on.drain) << 2
        | u16::from(e.move_flag & 3) << 3
        | u16::from(e.mad_flag) << 5
        | u16::from(e.virus_flag) << 6
        | u16::from(e.opt_flag0) << 7
        | u16::from(e.opt_flag1) << 8;
    let shorts = [
        e.ene_type,
        e.ene_rand,
        e.ene_smoke,
        e.ene_part,
        e.act_num,
        e.act_cnt,
        e.atk_num,
        e.atk_cnt,
        e.atk_dellay,
        e.drain_cnt,
        e.damage_cnt,
    ];
    format!(
        "{{\"dirc\":{},\"affect\":{},\"eflags\":{},\"fade\":{},\"ent\":{},\"ids\":{},\"flags\":{},\"shorts\":{},\
         \"target\":{},\"f5\":{},\"bpos\":{},\"mdirc\":{},\"move\":{},\"anm\":{},\"life\":{},\"skill\":{},\"list\":{}}}",
        list(e.dirc),
        list([on.ty, on.p0]),
        ef,
        list([e.fade_flag, e.fade_cnt]),
        ent_json(&e.ent),
        list([e.ene_id, e.race, e.race_id]),
        fl,
        list(shorts),
        ix(e.target),
        list([e.target_dirc, e.target_dist, e.crisis_rate, e.base_dirc, e.base_dist]),
        list(e.bpos),
        list(e.mdirc),
        list([
            i64::from(e.max_spd),
            i64::from(e.rad_cnt),
            i64::from(e.hit_cnt),
            i64::from(e.hit_spd),
            i64::from(e.speed),
            i64::from(e.yoffs),
            i64::from(e.zoffs)
        ]),
        list([i32::from(e.anm_num), i32::from(e.anm_num_old), i32::from(e.frame_num), i32::from(e.anm_flag)]),
        e.life_rate,
        list([i64::from(e.skill_id), i64::from(code(e.skill_param)), ix(e.skill_target), i64::from(e.skill_num)]),
        skill_list_json(e)
    )
}

/// A character as the harness reads it, with its positions.
fn char_json(c: &Char) -> String {
    let st = state(c);
    format!(
        "{},\"pos\":{},\"posP\":{},\"skill\":{}}}",
        &st[..st.len() - 1],
        list(c.pos),
        list(c.pos_p),
        list([c.skill_id, c.skill_status])
    )
}

fn out_json(o: &Out, me: usize, names: &Names) -> Option<String> {
    let n = |i: usize| format!("\"c{i}\"");
    Some(match *o {
        Out::Rule(ev) => {
            let s = calls(&[ev], names);
            s[1..s.len() - 1].to_string()
        }
        Out::Hold { target } => {
            format!("[\"EntryAffect\",{},{},5,0,0,0]", target.map_or("0".into(), n), n(me))
        }
        Out::Exp { level } => format!("[\"ccExpDistributor\",{level}]"),
        Out::SkillStart(r) => format!("[\"effSkillStart\",{},{},0,0]", n(me), code(r)),
        Out::Remove => format!("[\"entryEnemyObject\",{}]", n(me)),
        Out::DrainSpawn(s) => format!("[\"entryObject\",{},1],[\"effAfterDrain\",\"new\",-1]", ent_json(&s.ent)),
        Out::ClearConditionEffect | Out::DeleteCmnd | Out::KillRecord { .. } | Out::InBattleDist(_) => return None,
    })
}

/// `escene`'s scene: every character's place after it, each foe's state,
/// then `PUPPETSHOW RIDE ACTIVE PLAYER RAND GENRAND ENV KILLCOUNT SERVER
/// AREA[3]`.
pub(crate) struct EScene {
    pub(crate) s: Scene,
    pub(crate) foes: Vec<Option<Enemy>>,
    pub(crate) puppet_show: bool,
    pub(crate) ride: bool,
    pub(crate) active_enemies: i32,
    pub(crate) player: Option<usize>,
    pub(crate) rand: Rand,
    pub(crate) cc: Genrand,
    pub(crate) env: Env,
    pub(crate) kill_count: u8,
    pub(crate) server: i32,
    pub(crate) area: [i32; 3],
}

impl Record for EScene {
    fn read(t: &mut Toks) -> Result<EScene, Error> {
        let mut s = Scene::read(t)?;
        for c in s.chars.iter_mut() {
            c.pos = t.arg()?;
        }
        let foes = read_foes(t, &mut s.chars)?;
        Ok(EScene {
            s,
            foes,
            puppet_show: t.arg()?,
            ride: t.arg()?,
            active_enemies: t.arg()?,
            player: t.arg::<Ix>()?.0,
            rand: Rand(t.arg()?),
            cc: t.arg::<Gen>()?.0,
            env: read_env(t)?,
            kill_count: t.arg()?,
            server: t.arg()?,
            area: t.arg()?,
        })
    }
}

fn scene_request(tables: &Tables, case: EScene, Acting { me, op }: Acting<Op>) -> String {
    let EScene {
        mut s,
        mut foes,
        puppet_show,
        ride,
        active_enemies,
        player,
        mut rand,
        mut cc,
        env,
        kill_count,
        server,
        area,
    } = case;
    let n = s.chars.len();
    for (c, f) in s.chars.iter_mut().zip(&foes) {
        // A foe's entRoot and ccChar word +0x140 are one.
        if let Some(f) = f {
            c.ent_root = f.ent.ent_root as u32;
        }
    }
    let ene_id = foes[me].as_ref().map_or(0, |e| e.ene_id);
    let mut save = SaveData::new();
    save.set_u8(ai::SAVE_ENEMY_KILL_COUNT + ene_id as usize, kill_count);
    let world = World { puppet_show, ride, active_enemies, player, frame: &IDENTITY };
    let mut ai = Ai { t: tables, scene: &mut s, foes: &mut foes, world, rand: &mut rand, cc: &mut cc, out: Vec::new() };
    let mut extra: Vec<String> = Vec::new();
    let ret: i64 = match op {
        Op::Think => {
            ai.default_think(me);
            0
        }
        Op::Interrupt => {
            ai.interrupt_think(me);
            0
        }
        Op::Begin => match ai.begin_frame(me, &env) {
            Begin::Continue => {
                // The rest of main: think() (empty on ccEnemy), then the
                // stubbed interruptThink, action() (empty), hold cleared,
                // moveEnemy, animEnemy, dispEnemy when displayed.
                extra.push(format!("[\"interruptThink\",\"c{me}\"]"));
                ai.end_action(me);
                extra.push(format!("[\"moveEnemy\",\"c{me}\"]"));
                extra.push(format!("[\"animEnemy\",\"c{me}\"]"));
                if ai.foes[me].as_ref().is_some_and(|e| e.disp_sw) {
                    extra.push(format!("[\"dispEnemy\",\"c{me}\"]"));
                }
                0
            }
            Begin::Removed | Begin::Drained => 1,
            Begin::Frozen { ret } => i64::from(ret),
        },
        Op::Routine => {
            ai.routine_enemy(me, &env);
            0
        }
        Op::Check => {
            ai.check_enemy(me);
            0
        }
        Op::Crisis => {
            ai.check_crisis_rate(me);
            0
        }
        Op::Setact(a) => {
            ai.set_act(me, a);
            0
        }
        Op::Attack => i64::from(ai.select_attack(me)),
        Op::Skills => i64::from(ai.check_skill_list(me)),
        Op::Target(lt) => i64::from(ai.select_target_by(me, lt)),
        Op::Target0 => i64::from(ai.select_target(me)),
        Op::Interval => {
            ai.set_interval(me);
            0
        }
        Op::Start => {
            if let SkillUse::Request { target, sid } = ai.start_skill(me) {
                extra.push(format!(
                    "[\"request\",\"c{}\",{},{},0]",
                    me,
                    target.map_or("0".into(), |i| format!("\"c{i}\"")),
                    sid
                ));
            }
            0
        }
        Op::Affect => {
            if let Some((tg, r)) = ai.affect_skill(me) {
                extra.push(format!("[\"ccSkillDamage\",\"c{me}\",\"c{tg}\",{},0]", code(Some(r))));
            }
            0
        }
        Op::Clearcond => {
            ai.clear_condition_enemy(me);
            0
        }
        Op::Skilltarget(sid) => {
            let sk = tables.skills[sid as usize].clone();
            ix(ai.select_skill_target(me, sid, &sk))
        }
    };
    let me_name = format!("c{me}");
    let names = Names { me: &me_name, target: "c?", chars: (0..n).map(|i| format!("c{i}")).collect(), ai: false };
    let mut new = "null".to_string();
    let mut cl: Vec<String> = Vec::new();
    for o in &ai.out {
        if let Some(j) = out_json(o, me, &names) {
            cl.push(j);
        }
        match o {
            Out::KillRecord { ene_id } => ai::record_kill(&mut save, *ene_id, server, area),
            Out::DrainSpawn(sp) => {
                let mut e = Enemy::default();
                let mut c = Char::foe(Default::default());
                ai::after_drain_spawn(&mut e, &mut c, sp);
                new = list([i32::from(c.cond[0]), i32::from(e.drain_cnt)]);
            }
            _ => {}
        }
    }
    cl.extend(extra);
    let at = ai::SAVE_ENEMY_KILL_AREA + 8 * ene_id as usize;
    let kill = list([
        i32::from(save.u8(ai::SAVE_ENEMY_KILL_COUNT + ene_id as usize) as i8),
        i32::from(save.i16(at)),
        i32::from(save.i16(at + 2)),
        i32::from(save.i16(at + 4)),
        i32::from(save.i16(at + 6)),
    ]);
    let chars = list(s.chars.iter().map(char_json));
    let foes_json =
        list(foes.iter().zip(&s.chars).map(|(f, c)| f.as_ref().map_or("null".into(), |e| enemy_json(e, c))));
    format!(
        "{{\"ret\":{},\"rand\":{},\"cc\":{},\"calls\":[{}],\"chars\":{},\"foes\":{},\"lists\":[{},{}],\"kill\":{},\"new\":{}}}",
        ret,
        rand.0,
        cc_json(&cc),
        cl.join(","),
        chars,
        foes_json,
        list(s.pc_list.iter()),
        list(s.ene_list.iter()),
        kill,
        new
    )
}
