//! `battle_probe` requests for the enemies' motion
//! (`piney_battle::enemy::motion`), as `tools/test_battle_enemy_motion_rs.py`
//! sends them: `mhelp FN ARGS` (one of the helpers: `setrad`, `setdist`,
//! `dircchgf`, `setdirc`, `getdirc`, `getdist`, `disperse`, `pilimit`, the
//! rotations, `boss`) and `mscene`: `enemy_ai`'s `escene`, each foe's motion
//! members, the world's script (the answers of the collision, camera and
//! animation calls in order), then one operation (`move`, `anim`, `note`,
//! `disp`, `act`, the escapes, `action`, the races' movers, `main FRAMES`...).

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};

use piney_battle::chara::{AffectFunc, Char, enemy_flag, spc_flag};
use piney_battle::enemy::ai::{self, Ai, Enemy, Frame, Out, SkillRef};
use piney_battle::enemy::blocks::InfoRef;
use piney_battle::enemy::motion::Steer;
use piney_battle::enemy::motion::{self, At, Call, Kind, Motion, MotionData, MotionWorld};
use piney_battle::event::Event;
use piney_battle::geom::{self, F, M4, V4};
use piney_battle::rand::Genrand;
use piney_battle::rules::affect::AffectCtx;
use piney_battle::rules::exp::Party;
use piney_battle::scene::Scene;
use piney_battle::tables::Tables;
use piney_battle::world::{AnmSlot, CharHit, Note, World};
use piney_data::save::SaveData;

use piney_probe::{Arg, Command, Counted, Error};

use crate::enemy_ai::EScene;
use crate::{Acting, Gen, Names, Rec, Record, Toks, When, calls, list, state, v4};

thread_local! {
    static DATA: RefCell<Option<MotionData>> = const { RefCell::new(None) };
}

/// One request a line, parsed and consumed at once: sizes never matter.
#[derive(Command)]
#[allow(clippy::large_enum_variant)]
pub(crate) enum Req {
    Mhelp(Help),
    /// The acting row's attacks' targetRanges changed for the case where
    /// flagged (`ID RANGE[4]`), the scene, then one operation by its
    /// acting enemy.
    Mscene {
        ranges: When<(usize, [u32; 4])>,
        case: Rec<MScene>,
        op: Acting<Op>,
    },
}

/// One of the helpers.
#[derive(Command)]
#[allow(clippy::large_enum_variant)]
pub(crate) enum Help {
    Setrad { r: u32, to: u32, rate: u32 },
    Setdist { v: u32, to: u32, rate: u32 },
    Dircchgf { a: u32, b: u32, m: i32 },
    Setdirc { r: u32, to: u32, m: i32 },
    Getdirc(V4, V4),
    Getdist(V4, V4),
    Disperse { v: u32, x: u32, cc: Gen },
    Pilimit(u32),
    Pilimitp(u32),
    Rotz(M4, u32),
    Rotx(M4, u32),
    Roty(M4, u32),
    Rot(M4, V4),
    Apply(M4, V4),
    Trans(M4, V4),
    Unit,
}

/// An enemy's motion operation.
#[derive(Command)]
pub(crate) enum Op {
    Move,
    Anim,
    Note(Counted<NoteArg>),
    Disp,
    /// 0 `act_move`, 1 `act_follow`, else `act_slide`, on seven words.
    Act {
        which: i64,
        a: [u32; 7],
    },
    Escape,
    Escapeby {
        ty: i32,
        red: u32,
    },
    Escapex,
    Action,
    Moveeg,
    Moveegg,
    Moveeb,
    Excl,
    Rnote(NoteArg),
    Freeze,
    /// Frames of every live enemy's main, each after its moves and events.
    Main(Counted<MainFrame>),
}

/// A frame's input: the party's moves (`I POS[4] POSP[4] COND0`), then
/// events on the enemies (`I KIND A B`, see [`apply_event`]).
#[derive(Arg)]
pub(crate) struct MainFrame {
    moves: Counted<(usize, V4, V4, i16)>,
    events: Counted<(usize, i64, i32, i32)>,
}

/// A note: its event and parameter.
#[derive(Arg)]
pub(crate) struct NoteArg {
    event: u32,
    param: u32,
}

pub(crate) fn handle(req: Req, tables: &mut Tables) -> String {
    match req {
        Req::Mhelp(h) => helper(h),
        Req::Mscene { ranges: When(ranges), case: Rec(case), op } => {
            let saved = ranges.map(|(id, r)| {
                let row = &mut tables.enemies[id];
                let old = [
                    row.atc[0].target_range,
                    row.atc[1].target_range,
                    row.ski[0].target_range,
                    row.ski[1].target_range,
                ];
                [row.atc[0].target_range, row.atc[1].target_range, row.ski[0].target_range, row.ski[1].target_range] =
                    r;
                (id, old)
            });
            let r = scene_request(tables, case, op);
            if let Some((id, old)) = saved {
                let row = &mut tables.enemies[id];
                row.atc[0].target_range = old[0];
                row.atc[1].target_range = old[1];
                row.ski[0].target_range = old[2];
                row.ski[1].target_range = old[3];
            }
            r
        }
    }
}

fn data(tables: &Tables) -> MotionData {
    DATA.with(|d| {
        let mut d = d.borrow_mut();
        if d.is_none() {
            let path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
            let mut iso = piney_data::iso::Iso::open(&path).expect("the ISO");
            *d = Some(MotionData::read_iso(&mut iso, tables).expect("the motion data"));
        }
        d.clone().unwrap()
    })
}

/// Values separated by commas, for a flat JSON list.
fn flat<T: std::fmt::Display>(v: impl IntoIterator<Item = T>) -> String {
    v.into_iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}

fn m4_json(m: &M4) -> String {
    list(m.iter().flatten())
}

fn helper(h: Help) -> String {
    match h {
        Help::Setrad { mut r, to, rate } => {
            geom::set_rad(&mut r, to, rate);
            r.to_string()
        }
        Help::Setdist { mut v, to, rate } => {
            geom::set_dist(&mut v, to, rate);
            v.to_string()
        }
        Help::Dircchgf { a, b, m } => geom::get_dirc_chg_f(a, b, m).to_string(),
        Help::Setdirc { r, to, m } => geom::set_dirc(r, to, m).to_string(),
        Help::Getdirc(a, b) => geom::get_dirc(a, b).to_string(),
        Help::Getdist(a, b) => geom::get_dist(crate::probe_volume(), a, b).to_string(),
        Help::Disperse { v, x, cc: Gen(mut cc) } => {
            let r = geom::rad_disperse(v, x, &mut cc);
            format!("[{},{}]", r, cc_json(&cc))
        }
        Help::Pilimit(v) | Help::Pilimitp(v) => geom::pi_limit(v).to_string(),
        Help::Rotz(m, r) => m4_json(&geom::rot_matrix_z(&m, r)),
        Help::Rotx(m, r) => m4_json(&geom::rot_matrix_x(&m, r)),
        Help::Roty(m, r) => m4_json(&geom::rot_matrix_y(&m, r)),
        Help::Rot(m, r) => m4_json(&geom::rot_matrix(&m, r)),
        Help::Apply(m, v) => list(geom::apply(&m, v)),
        Help::Trans(m, v) => m4_json(&geom::trans_matrix(&m, v)),
        Help::Unit => m4_json(&geom::UNIT),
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

// The scripted world -----------------------------------------------------------------

/// What the harness answers the game's world functions with, in the order
/// they are asked, and the calls, as the harness records them.
#[derive(Default)]
struct Script {
    ox: F,
    oy: F,
    land: VecDeque<F>,
    collide: VecDeque<(i32, V4, u32)>,
    line: VecDeque<F>,
    shake: VecDeque<bool>,
    trans: VecDeque<F>,
    anim: VecDeque<(i16, u32, Vec<Note>)>,
    frame_now: HashMap<(usize, u8), u32>,
    notes: HashMap<usize, Vec<Note>>,
    log: Vec<String>,
    /// The rules' outputs are named by the acting enemy.
    names: Vec<String>,
}

struct SWorld(RefCell<Script>);

fn slot_no(s: AnmSlot) -> u8 {
    match s {
        AnmSlot::Main => 0,
        AnmSlot::Second => 1,
    }
}

impl Script {
    fn w2p(&self, v: V4) -> V4 {
        [geom::sub(v[0], self.ox), geom::sub(v[1], self.oy), v[2], v[3]]
    }
    fn p2w(&self, v: V4) -> V4 {
        [geom::add(v[0], self.ox), geom::add(v[1], self.oy), v[2], v[3]]
    }
    fn n(&self, i: usize) -> String {
        format!("\"c{i}\"")
    }
}

impl Frame for SWorld {
    fn w2p(&self, v: [u32; 4]) -> [u32; 4] {
        self.0.borrow().w2p(v)
    }
    fn p2w(&self, v: [u32; 4]) -> [u32; 4] {
        self.0.borrow().p2w(v)
    }
}

impl World for &SWorld {
    fn w2p(&mut self, pos: V4) -> V4 {
        let mut s = self.0.borrow_mut();
        s.log.push(format!("[\"w2p\",{}]", flat(pos)));
        s.w2p(pos)
    }
    fn p2w(&mut self, pos: V4) -> V4 {
        let mut s = self.0.borrow_mut();
        s.log.push(format!("[\"p2w\",{}]", flat(pos)));
        s.p2w(pos)
    }
    fn land(&mut self, pos: V4, mask: u32) -> F {
        let mut s = self.0.borrow_mut();
        s.log.push(format!("[\"land\",{},{}]", flat(pos), mask));
        s.land.pop_front().unwrap_or(0)
    }
    fn hit_attribute(&mut self) -> u32 {
        0
    }
    fn line(&mut self, from: V4, to: V4, mask: u32, kind: i32) -> F {
        let mut s = self.0.borrow_mut();
        s.log.push(format!("[\"line\",{},{},{},{}]", flat(from), flat(to), mask, kind));
        s.line.pop_front().unwrap_or(geom::MINUS_ONE)
    }
    fn collide(&mut self, who: usize, hit: &mut CharHit) -> i32 {
        let mut s = self.0.borrow_mut();
        let n = s.n(who);
        s.log.push(format!("[\"collide\",{},{},{},{}]", n, hit.radius, hit.height, flat(hit.pos)));
        let (r, off, attr) = s.collide.pop_front().unwrap_or((0, [0; 4], 0));
        hit.offset = off;
        hit.attribute = attr;
        r
    }
    fn hit_char_type(&mut self) -> u32 {
        0
    }
    fn hit_switch(&mut self, _who: usize, hit: &mut CharHit, on: bool) {
        hit.sw = on;
    }
    fn camera_deg(&mut self, _pos: V4, _deg: i16) -> bool {
        false
    }
    fn camera_transparency(&mut self, pos: V4, width: F, height: F, far: F, len: F) -> F {
        let mut s = self.0.borrow_mut();
        s.log.push(format!("[\"transparency\",{},{},{},{},{}]", flat(pos), width, height, far, len));
        s.trans.pop_front().unwrap_or(geom::ONE)
    }
    fn anim_set(&mut self, who: usize, slot: AnmSlot, name: &str) {
        let mut s = self.0.borrow_mut();
        let n = s.n(who);
        s.log.push(format!("[\"anim_set\",{},{},\"{}\"]", n, slot_no(slot), name));
        s.frame_now.insert((who, slot_no(slot)), 0);
    }
    fn anim_frame(&mut self, who: usize, slot: AnmSlot) -> u16 {
        self.0.borrow().frame_now.get(&(who, slot_no(slot))).copied().unwrap_or(0) as u16
    }
    fn anim_forward(&mut self, who: usize, slot: AnmSlot, step: u16) -> i16 {
        let mut s = self.0.borrow_mut();
        let n = s.n(who);
        s.log.push(format!("[\"anim_forward\",{},{},{}]", n, slot_no(slot), step));
        let (r, next, notes) = s.anim.pop_front().unwrap_or((0, 0, Vec::new()));
        s.frame_now.insert((who, slot_no(slot)), next);
        if slot == AnmSlot::Main {
            s.notes.insert(who, notes);
        }
        r
    }
    fn anim_notes(&mut self, who: usize, slot: AnmSlot) -> Vec<Note> {
        if slot != AnmSlot::Main {
            return Vec::new();
        }
        self.0.borrow_mut().notes.remove(&who).unwrap_or_default()
    }
}

fn code(r: Option<SkillRef>) -> i32 {
    match r {
        None => -1,
        Some(SkillRef::Row(k)) => 1000 + i32::from(k),
        Some(SkillRef::Table(s)) => s,
    }
}

fn ent_json(e: &ai::EntryParam) -> String {
    let mut v: Vec<i64> = e.pos.iter().chain(e.dirc.iter()).map(|&x| i64::from(x)).collect();
    v.extend([e.ty, e.id, e.area, e.area_num, e.floor, e.block, e.x, e.y, e.ent_root, e.land].map(i64::from));
    v.extend(e.param.map(i64::from));
    list(v)
}

/// An output of the rules as the harness's hooks record it (as
/// `enemy_ai`'s requests print them); None for those that call nothing.
fn out_json(o: &Out, me: usize, names: &Names) -> Option<String> {
    let n = |i: usize| format!("\"c{i}\"");
    Some(match *o {
        Out::Rule(ev) => {
            let s = calls(&[ev], names);
            s[1..s.len() - 1].to_string()
        }
        Out::Hold { target } => format!("[\"EntryAffect\",{},{},5,0,0,0]", target.map_or("0".into(), n), n(me)),
        Out::Exp { level } => format!("[\"ccExpDistributor\",{level}]"),
        Out::SkillStart(r) => format!("[\"effSkillStart\",{},{},0,0]", n(me), code(r)),
        Out::Remove => format!("[\"entryEnemyObject\",{}]", n(me)),
        Out::DrainSpawn(s) => format!("[\"entryObject\",{},1],[\"effAfterDrain\",\"new\",-1]", ent_json(&s.ent)),
        Out::ClearConditionEffect | Out::DeleteCmnd | Out::KillRecord { .. } | Out::InBattleDist(_) => return None,
    })
}

/// The side effects the probe keeps of the rules' outputs: the enemy book
/// and the drained form.
#[derive(Default)]
struct Book {
    kills: Vec<i32>,
    new: Option<String>,
}

impl MotionWorld for &SWorld {
    fn shake_range(&mut self, pos: V4) -> bool {
        let mut s = self.0.borrow_mut();
        s.log.push(format!("[\"shake\",{}]", flat(pos)));
        s.shake.pop_front().unwrap_or(false)
    }
    fn call(&mut self, who: usize, c: Call, _at: &mut At) {
        let mut s = self.0.borrow_mut();
        let n = s.n(who);
        let line = match c {
            // ccSkillRequest(ch, 0, 0): the harness records the request it
            // makes.
            Call::Rule(Out::Rule(Event::CancelAttack(w))) => {
                let w = match w {
                    piney_battle::event::Who::Char(i) => s.n(i),
                    _ => n,
                };
                format!("[\"request\",{w},0,0,0]")
            }
            // ClearConditionEffect runs: it deletes an effect only when one
            // is shown, which no case sets up.
            Call::Rule(Out::Rule(Event::ClearConditionEffect(_))) => return,
            Call::Rule(o) => {
                if let Out::KillRecord { ene_id } = o {
                    BOOK.with(|b| b.borrow_mut().kills.push(ene_id));
                }
                if let Out::DrainSpawn(sp) = o {
                    let mut e = Enemy::default();
                    let mut ch = Char::foe(Default::default());
                    ai::after_drain_spawn(&mut e, &mut ch, &sp);
                    BOOK.with(|b| b.borrow_mut().new = Some(list([i32::from(ch.cond[0]), i32::from(e.drain_cnt)])));
                }
                let me_name = format!("c{who}");
                let names = Names { me: &me_name, target: "c?", chars: s.names.clone(), ai: false };
                match out_json(&o, who, &names) {
                    Some(j) => j,
                    None => return,
                }
            }
            Call::SkillRequest { target, sid } => {
                format!("[\"request\",{},{},{},0]", n, target.map_or("0".into(), |i| s.n(i)), sid)
            }
            Call::Sound { param, category } => format!("[\"sound\",{},{},{}]", param, n, category),
            Call::CameraShake { kind } => format!("[\"cameraShake\",{kind},2,20,2]"),
            Call::WeaponNote { note, .. } => format!("[\"weaponNote\",{},{},{}]", n, note.event, note.param),
            Call::WeaponCtrl(_) => format!("[\"weaponCtrl\",{n}]"),
            Call::DustCtrl { flag, .. } => format!("[\"dustCtrl\",{n},{flag}]"),
            Call::GenerateDust(at) => {
                format!("[\"dustOf\",{},{},{}]", n, at.n, at.info.map_or(0, crate::spawn::info_va))
            }
            Call::DrawSecond { matrix, alpha } => {
                format!("[\"drawSecond\",{},{},{}]", n, flat(matrix.iter().flatten()), alpha)
            }
            Call::Draw { matrix, .. } => format!("[\"draw\",{},{}]", n, flat(matrix.iter().flatten())),
            Call::Sound3d { id, pos } => format!("[\"se3d\",{},{}]", id, flat(pos)),
            Call::Dust { pos, size, smoke } => format!("[\"dust\",{},1,{},6,{}]", flat(pos), size, smoke),
            Call::EffDust { pos, n: k, size, life, smoke } => {
                format!("[\"dust\",{},{},{},{},{}]", flat(pos), k, size, life, smoke)
            }
            Call::BreathCtrl { slot } => format!("[\"breathCtrl\",{},{}]", n, slot),
            // the harness hooks GetObjAdrsF and sees the foot's name
            Call::FootDust { foot, .. } => format!("[\"footDust\",{foot}]"),
            Call::BreathSet { slot, param, .. } => {
                format!("[\"breathSet\",{},{},{}]", n, slot, crate::spawn::info_va(param))
            }
            // A box's trap: no box in the enemies' checks.
            Call::TrapDamage { .. } | Call::TrapSkill { .. } => return,
        };
        s.log.push(line);
    }
}

thread_local! {
    static BOOK: RefCell<Book> = RefCell::new(Book::default());
}

// The scene ---------------------------------------------------------------------------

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

fn hit_json(h: &CharHit) -> String {
    let mut v: Vec<u32> = vec![u32::from(h.sw), h.mask, h.mask2, h.kind, h.radius, h.height];
    v.extend(h.pos);
    v.extend(h.offset);
    v.push(h.attribute);
    list(v)
}

fn read_hit(t: &mut Toks) -> Result<CharHit, Error> {
    Ok(CharHit {
        sw: t.arg::<bool>()?,
        mask: t.arg::<u32>()?,
        mask2: t.arg::<u32>()?,
        kind: t.arg::<u32>()?,
        radius: t.arg::<u32>()?,
        height: t.arg::<u32>()?,
        pos: v4(t)?,
        offset: v4(t)?,
        attribute: t.arg::<u32>()?,
    })
}

impl From<NoteArg> for Note {
    fn from(n: NoteArg) -> Note {
        Note { event: n.event, param: n.param }
    }
}

/// `mscene`'s scene: `enemy_ai`'s `escene` scene, every character's
/// height, each foe's motion members (body hit, animation table,
/// transparency, weapon, dust, gold, breath, its two animation slots'
/// frames), the world's script (the answers of the collision, camera and
/// animation calls in order), then what the affects read: ccSkillCheck's
/// answer, ccMenu, the party's ids.
pub(crate) struct MScene {
    base: EScene,
    script: Script,
    running: i32,
    menu: bool,
    ids: [i32; 3],
}

impl Record for MScene {
    fn read(t: &mut Toks) -> Result<MScene, Error> {
        let mut base = EScene::read(t)?;
        let n = base.s.chars.len();
        for (c, f) in base.s.chars.iter_mut().zip(&base.foes) {
            if let Some(f) = f {
                c.ent_root = f.ent.ent_root as u32;
            }
        }
        for c in base.s.chars.iter_mut() {
            c.base_mut().height = t.arg()?;
        }
        let mut script = Script { names: (0..n).map(|i| format!("c{i}")).collect(), ..Script::default() };
        for (i, f) in base.foes.iter_mut().enumerate() {
            if let Some(e) = f {
                e.hit = read_hit(t)?;
                e.anm_tbl = t.arg()?;
                e.set_transparency = t.arg()?;
                // Only whether the race made its controllers matters here.
                let made = InfoRef::new("", 0);
                e.weapon = t.arg::<bool>()?.then_some((made, 0));
                e.dust = t.arg::<bool>()?.then_some((made, 0));
                e.gold.flag = t.arg()?;
                e.breath = t.arg()?;
                script.frame_now.insert((i, 0), t.arg()?);
                script.frame_now.insert((i, 1), t.arg()?);
            }
        }
        script.ox = t.arg()?;
        script.oy = t.arg()?;
        script.land = t.arg::<Counted<F>>()?.0.into();
        script.collide = t.arg::<Counted<(i32, V4, u32)>>()?.0.into();
        script.line = t.arg::<Counted<F>>()?.0.into();
        script.shake = t.arg::<Counted<bool>>()?.0.into();
        script.trans = t.arg::<Counted<F>>()?.0.into();
        let anim: Counted<(i16, u32, Counted<NoteArg>)> = t.arg()?;
        script.anim = anim
            .0
            .into_iter()
            .map(|(r, next, notes)| (r, next, notes.0.into_iter().map(Note::from).collect()))
            .collect();
        let (running, menu, ids) = t.arg()?;
        Ok(MScene { base, script, running, menu, ids })
    }
}

fn scene_request(tables: &Tables, case: MScene, Acting { me, op }: Acting<Op>) -> String {
    let data = data(tables);
    let MScene {
        base:
            EScene {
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
            },
        script,
        running,
        menu,
        ids,
    } = case;
    let n = s.chars.len();
    let party = Party { ids, ..Party::default() };
    let check = move |_: usize| running;
    let actx = AffectCtx { party: &party, menu, skill_check: &check, boss: None, volume: crate::probe_volume() };
    // an enemy's copies of its ccChar and ccEnemy words
    for (c, f) in s.chars.iter_mut().zip(&foes) {
        if let Some(e) = f {
            let drain = c.spc_char.enemy_flags & enemy_flag::DRAIN;
            c.spc_char.enemy_flags = u16::from(e.virus_flag) << 6 | drain;
            if c.affect.func == AffectFunc::None {
                c.affect.func = AffectFunc::Enemy;
            }
        }
    }
    let ene_id = foes[me].as_ref().map_or(0, |e| e.ene_id);
    let mut save = SaveData::new();
    save.set_u8(ai::SAVE_ENEMY_KILL_COUNT + ene_id as usize, kill_count);
    BOOK.with(|b| *b.borrow_mut() = Book::default());
    let sw = SWorld(RefCell::new(script));
    let world = ai::World { puppet_show, ride, active_enemies, player, frame: &sw };
    let mut ret: i64 = 0;
    let mut frames: Vec<String> = Vec::new();
    let main = matches!(op, Op::Main(_));
    if let Op::Main(Counted(steps)) = op {
        let mut live: Vec<usize> = (0..n)
            .filter(|&i| foes[i].as_ref().is_some_and(|e| !matches!(Kind::of_row(tables, e.ene_id), Kind::Other(_))))
            .collect();
        for MainFrame { moves, events } in steps {
            // the party's moves, then events on the enemies
            for (i, pos, pos_p, cond0) in moves.0 {
                let c = &mut s.chars[i];
                c.pos = pos;
                c.pos_p = pos_p;
                c.cond[0] = cond0;
            }
            for (i, kind, a, b) in events.0 {
                apply_event(&mut s, &mut foes, i, kind, a, b);
            }
            let mut rets = Vec::new();
            {
                let mut ai = Ai {
                    t: tables,
                    scene: &mut s,
                    foes: &mut foes,
                    world,
                    rand: &mut rand,
                    cc: &mut cc,
                    out: Vec::new(),
                };
                let mut w = &sw;
                let mut m = Motion { ai: &mut ai, w: &mut w, data: &data, affect: &actx, env: &env };
                for &i in live.clone().iter() {
                    let r = m.enemy_main(i);
                    rets.push(format!("[{i},{r}]"));
                    if r == 1 {
                        // removed, drained or frozen off the lists: the
                        // harness stops calling it
                        live.retain(|&x| x != i);
                    }
                }
            }
            let log = std::mem::take(&mut sw.0.borrow_mut().log);
            frames.push(format!(
                "{{\"rets\":[{}],\"calls\":[{}],\"rand\":{},\"cc\":{},\"state\":{}}}",
                rets.join(","),
                log.join(","),
                rand.0,
                cc_json(&cc),
                state_json(&s, &foes)
            ));
        }
    } else {
        let mut ai =
            Ai { t: tables, scene: &mut s, foes: &mut foes, world, rand: &mut rand, cc: &mut cc, out: Vec::new() };
        let mut w = &sw;
        let mut m = Motion { ai: &mut ai, w: &mut w, data: &data, affect: &actx, env: &env };
        match op {
            Op::Move => m.move_enemy(me),
            Op::Anim => m.anim_enemy(me),
            Op::Note(notes) => {
                for note in notes.0 {
                    m.check_note(me, note.into());
                }
            }
            Op::Disp => m.disp_enemy(me),
            Op::Act { which, a } => {
                let e = m.ai.foes[me].as_mut().unwrap();
                match which {
                    0 => motion::act_move(
                        e,
                        Steer { md: (a[0], a[1]), dd: (a[2], a[3]), spd: (a[4], a[5]), reduce: a[6] },
                    ),
                    1 => motion::act_follow(e, a[0], a[1], a[2], a[3], a[4]),
                    _ => motion::act_slide(e, a[0], a[1], a[2], a[3], a[4]),
                }
            }
            Op::Escape => m.act_escape(me),
            Op::Escapeby { ty, red } => m.act_escape_by(me, ty, red),
            Op::Escapex => m.act_escape_x(me),
            Op::Action => m.action(me),
            Op::Moveeg => m.move_eg(me),
            Op::Moveegg => m.move_egg(me),
            Op::Moveeb => m.move_eb(me),
            Op::Excl => m.exclusive(me),
            Op::Rnote(note) => m.race_note(me, note.into()),
            Op::Freeze => {
                let mut e = m.ai.foes[me].take().unwrap();
                ret = i64::from(motion::freeze_g(m.ai.scene, me, &mut e));
                m.ai.foes[me] = Some(e);
            }
            Op::Main(_) => unreachable!("run above"),
        }
        // what the rules pushed outside a flush (the act helpers' own calls)
        m.flush(me);
    }
    let log = std::mem::take(&mut sw.0.borrow_mut().log);
    let book = BOOK.with(|b| std::mem::take(&mut *b.borrow_mut()));
    for id in &book.kills {
        ai::record_kill(&mut save, *id, server, area);
    }
    let at = ai::SAVE_ENEMY_KILL_AREA + 8 * ene_id as usize;
    let kill = list([
        i32::from(save.u8(ai::SAVE_ENEMY_KILL_COUNT + ene_id as usize) as i8),
        i32::from(save.i16(at)),
        i32::from(save.i16(at + 2)),
        i32::from(save.i16(at + 4)),
        i32::from(save.i16(at + 6)),
    ]);
    if main {
        return format!("{{\"frames\":[{}],\"kill\":{}}}", frames.join(","), kill);
    }
    format!(
        "{{\"ret\":{},\"rand\":{},\"cc\":{},\"calls\":[{}],\"state\":{},\"kill\":{},\"new\":{}}}",
        ret,
        rand.0,
        cc_json(&cc),
        log.join(","),
        state_json(&s, &foes),
        kill,
        book.new.unwrap_or_else(|| "null".into())
    )
}

/// The state the harness compares: every character, every foe's
/// `ccEnemy` fields and body hit, the command lists.
fn state_json(s: &Scene, foes: &[Option<Enemy>]) -> String {
    let chars = list(s.chars.iter().zip(foes).map(|(c, f)| {
        let a = &c.affect;
        let sc = &c.spc_char;
        let spc = if f.is_some() {
            "null".to_string()
        } else {
            list([
                i64::from(sc.act_num),
                i64::from(sc.flags),
                i64::from(sc.fellow_flags),
                i64::from(sc.enemy_flags),
                i64::from(sc.arms_effect_sw),
                i64::from(sc.attack),
                i64::from(sc.cnt),
                i64::from(sc.cloak),
            ])
        };
        let st = char_json(c);
        format!(
            "{},\"affect\":{},\"spc\":{},\"target\":{}}}",
            &st[..st.len() - 1],
            list([
                i64::from(a.ty),
                i64::from(a.param[0]),
                i64::from(a.param[1]),
                i64::from(a.param[2]),
                a.person.map_or(-1, |i| i as i64),
                i64::from(a.color_cnt),
                i64::from(a.color_rate),
                i64::from(a.color),
                i64::from(a.cond_color_cnt),
                i64::from(a.cond_color_rate),
                i64::from(a.cond_color)
            ]),
            spc,
            c.target_char.map_or(-1, |i| i as i64)
        )
    }));
    let foes_json = list(
        foes.iter().zip(&s.chars).map(|(f, c)| f.as_ref().map_or("null".into(), |e| crate::enemy_ai::enemy_json(e, c))),
    );
    let hits = list(foes.iter().map(|f| f.as_ref().map_or("null".into(), |e| hit_json(&e.hit))));
    format!(
        "{{\"chars\":{},\"foes\":{},\"hits\":{},\"lists\":[{},{}]}}",
        chars,
        foes_json,
        hits,
        list(s.pc_list.iter()),
        list(s.ene_list.iter())
    )
}

/// An event the harness applies to an enemy between frames: 0 its HP, 1
/// an affect taken (kind, first parameter), 2 a condition's timer
/// (index, value), 3 a Data Drain, 4 `freezeFlag`.
fn apply_event(s: &mut Scene, foes: &mut [Option<Enemy>], i: usize, kind: i64, a: i32, b: i32) {
    let e = foes[i].as_mut().expect("an enemy");
    let ch = &mut s.chars[i];
    match kind {
        0 => ch.hp = a as i16,
        1 => {
            // ccEnemyInfluence's marks, on the enemy's ccChar
            ch.spc_char.flags |= spc_flag::AFFECT;
            ch.affect.ty = a as i16;
            ch.affect.param[0] = b as i16;
        }
        2 => ch.cond[a as usize] = b as i16,
        3 => ch.spc_char.enemy_flags |= enemy_flag::DRAIN,
        _ => e.freeze_flag = a != 0,
    }
}
