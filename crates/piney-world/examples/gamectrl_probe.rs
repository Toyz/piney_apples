//! Answers `tools/test_gamectrl_rs.py`: the battle half of `ccThGameCtrl`
//! (`piney_world::event::talk`) on the cases it is sent, one JSON line each.
//! Requests: `scene` (`ccGame`'s scene calls), `quit` (`WORLD_MAN::Quit`'s
//! plan), `inbattle` (`ccGame::SetInBattle`), `inarea`
//! (`ccCheckInAreaCmnd`, `ccCheckTargetTypeId`), `select` (`ccSortCmnd`,
//! `ccCheckTargetRange`, `ccSelectTarget`), `ctrl_start` (a new task) and
//! `ctrl_frame` (`Targeting::frame`; see `ctrl_frame` below). Numbers hex,
//! floats their bits, signed values 32-bit two's complement. The one
//! argument is the disc's `volumeNum` (1-4): the distances are its code's
//! root (`sqrtf` on Infection and Mutation, `sqrt.s` from Outbreak on).

use std::collections::HashMap;
use std::io::BufRead;

use piney_data::volume::Volume;
use piney_probe::{Arg, Command, Error, Radix, Words};
use piney_world::area::Scene;
use piney_world::area::SceneTarget;
use piney_world::ee::{self, V4};
use piney_world::event::talk::{
    self, Battle, Cmnd, Cond, Ctrl, Host, InBattle, Input, Leader, LeaderState, Member, Party, RecoveryReqs, Scope,
    Targeting, Who,
};
use piney_world::world::CharId;

fn list(v: &[i64]) -> String {
    format!("[{}]", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

/// A cursor over a request's numbers.
struct Args<'w, 'a>(&'w mut Words<'a>);

impl Args<'_, '_> {
    fn u(&mut self) -> Result<u32, Error> {
        self.0.arg(Radix::Hex)
    }
    fn i(&mut self) -> Result<i32, Error> {
        self.0.arg(Radix::Hex)
    }
    fn s(&mut self) -> Result<i16, Error> {
        self.0.arg(Radix::Hex)
    }
    fn b(&mut self) -> Result<bool, Error> {
        self.0.arg(Radix::Hex)
    }
    fn v3(&mut self) -> Result<V4, Error> {
        Ok([self.u()?, self.u()?, self.u()?, ee::ONE])
    }
    fn cond(&mut self) -> Result<Cond, Error> {
        Ok(Cond { dead: self.s()?, sleep: self.s()?, confusion: self.s()?, charm: self.s()?, paralysis: self.s()? })
    }
}

#[derive(Command)]
#[command(hex)]
enum Req {
    /// `inbattle IN CNT SET`.
    Inbattle(i32, i32, i32),
    /// The 14 scene words and the 4 clocks, then the calls.
    Scene([i32; 18], Vec<SceneCall>),
    /// `quit AREA DUNGEON DUNGEONPREV EVENTAREA TOWNTYPE`.
    Quit {
        scene: [i32; 4],
        /// The Root Town's type: every Quit frees the town, whatever it is.
        _town_type: i32,
    },
    Inarea(Box<InArea>),
    Select(Box<Select>),
    CtrlStart,
    CtrlFrame(Box<Frame>),
}

/// `I` (ccGame::Init), `R mode` (ChangeRequest), `A a n` (ChangeArea), `S a
/// t fd d f b` (ChangeScene).
enum SceneCall {
    Init,
    Request(i32),
    Area(i32, i32),
    Scene([i32; 6]),
}

impl Arg for SceneCall {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<SceneCall, Error> {
        Ok(match w.word("a scene call")? {
            "I" => SceneCall::Init,
            "R" => SceneCall::Request(i32::take(w, radix)?),
            "A" => SceneCall::Area(i32::take(w, radix)?, i32::take(w, radix)?),
            _ => SceneCall::Scene(<[i32; 6]>::take(w, radix)?),
        })
    }
}

/// `inarea`: the leader, Kite, the character asked about, the test, the
/// candidates.
struct InArea {
    pos_p: V4,
    kite: LeaderState,
    ckind: u32,
    cidx: usize,
    cxy: [u32; 2],
    ty: u32,
    mode: i32,
    dist: u32,
    tid: i16,
    cands: Vec<Cmnd>,
}

impl Arg for InArea {
    fn take(w: &mut Words<'_>, _: Radix) -> Result<InArea, Error> {
        let a = &mut Args(w);
        let pos_p = a.v3()?;
        let (flags, listed, at, id, dead) = (a.u()?, a.b()?, a.u()? as usize, a.s()?, a.s()?);
        let cond = Cond { dead, ..Cond::default() };
        let kite = LeaderState { flags, listed, at, id, cond, ..LeaderState::default() };
        let (ckind, cidx, cxy) = (a.u()?, a.u()? as usize, [a.u()?, a.u()?]);
        let (ty, mode, dist, tid) = (a.u()?, a.i()?, a.u()?, a.s()?);
        let cands = (0..a.u()? as usize)
            .map(|k| {
                let (flags, id, dead) = (a.u()?, a.s()?, a.s()?);
                let mut c = Cmnd::new(cand(k as i32), flags, 0, a.v3()?);
                c.id = id;
                c.cond.dead = dead;
                Ok(c)
            })
            .collect::<Result<_, Error>>()?;
        Ok(InArea { pos_p, kite, ckind, cidx, cxy, ty, mode, dist, tid, cands })
    }
}

/// `select`: the leader, Kite, the scope, the candidates.
struct Select {
    pos_p: V4,
    dircz: u32,
    width: u32,
    kite: LeaderState,
    eye: bool,
    mode: i32,
    pri: i32,
    in_battle: bool,
    field: i32,
    cands: Vec<Cmnd>,
}

impl Arg for Select {
    fn take(w: &mut Words<'_>, _: Radix) -> Result<Select, Error> {
        let a = &mut Args(w);
        let (pos_p, dircz, width) = (a.v3()?, a.u()?, a.u()?);
        let kite = LeaderState { listed: a.b()?, cond: a.cond()?, ..LeaderState::default() };
        let (eye, mode, pri, in_battle, field) = (a.b()?, a.i()?, a.i()?, a.b()?, a.i()?);
        let cands = (0..a.u()? as usize)
            .map(|k| {
                let (flags, width) = (a.u()?, a.u()?);
                let mut c = Cmnd::new(cand(k as i32), flags, width, a.v3()?);
                c.cond = a.cond()?;
                c.act = a.s()?;
                Ok(c)
            })
            .collect::<Result<_, Error>>()?;
        Ok(Select { pos_p, dircz, width, kite, eye, mode, pri, in_battle, field, cands })
    }
}

/// The test's candidate `k` (its index, or the game's idx).
fn cand(k: i32) -> CharId {
    CharId::Scene(k as u32 as usize)
}

/// The index a [`cand`] names.
fn code(who: CharId) -> i32 {
    match who {
        CharId::Scene(k) => k as u32 as i32,
        _ => -1,
    }
}

/// The frame's host: `ccEvent::CheckOperate` from a mask, `ccSkillCheck`
/// as the test's plan has it (SKILL, then AFTER once the normal attack is
/// requested), the recoveries against who is listed and standing.
struct Plan<'a> {
    mask: u32,
    skill: i32,
    after: i32,
    attacks: Vec<i64>,
    reqs: &'a mut RecoveryReqs<i32>,
    alive: HashMap<i32, bool>,
    heals: Vec<(i32, i16)>,
}

impl Host for Plan<'_> {
    fn check_operate(&mut self, n: i32) -> bool {
        (self.mask >> n) & 1 != 0
    }
    fn skill_check(&mut self) -> i32 {
        self.skill
    }
    fn skill_request(&mut self, who: CharId) {
        self.attacks.push(i64::from(code(who)));
        self.skill = self.after;
    }
    fn recovery(&mut self) {
        let alive = &self.alive;
        let heals = &mut self.heals;
        self.reqs.ctrl(|ch| alive.get(&ch).copied().unwrap_or(false), |ch, n| heals.push((ch, n)));
    }
}

struct Task {
    t: Targeting,
    game: InBattle,
    reqs: RecoveryReqs<i32>,
}

fn new_task() -> Task {
    Task { t: Targeting::default(), game: InBattle::default(), reqs: RecoveryReqs::default() }
}

fn main() {
    let volume =
        std::env::args().nth(1).and_then(|n| Volume::from_id(n.parse().ok()?)).expect("the disc's volumeNum, 1-4");
    let mut task = new_task();
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        match Req::parse(&line) {
            Err(e) => println!("{{\"error\": \"{e}\"}}"),
            Ok(Req::Inbattle(in_battle, cnt, set)) => {
                let mut g = InBattle { in_battle, cnt, dist: InBattle::DIST };
                g.set(set);
                println!("[{}, {}]", g.in_battle, g.cnt);
            }
            Ok(Req::Scene(v, calls)) => {
                let mut sc = Scene::init(volume);
                [
                    sc.area,
                    sc.area_prev,
                    sc.server,
                    sc.town,
                    sc.field,
                    sc.dungeon,
                    sc.floor,
                    sc.block,
                    sc.server_prev,
                    sc.town_prev,
                    sc.field_prev,
                    sc.dungeon_prev,
                    sc.floor_prev,
                    sc.block_prev,
                ] = v[..14].try_into().unwrap();
                sc.game_cnt = v[14..].try_into().unwrap();
                // The game comes to town 5 (Lia Fail) in event 301 alone, and
                // there the scene is its own; off the story it is the port's
                // (`town::lia_fail::off_the_story`).
                let mut save = piney_data::save::SaveData::default();
                save.set_event_status(51, 1);
                for call in calls {
                    match call {
                        SceneCall::Init => sc = Scene::init(volume),
                        SceneCall::Request(mode) => sc.change_request(mode),
                        SceneCall::Area(a, n) => sc.change_area(a, n, &mut save),
                        SceneCall::Scene([a, t, fd, d, f, b]) => sc.change_scene(
                            SceneTarget { area: a, town: t, field: fd, dungeon: d, floor: f, block: b },
                            &mut save,
                        ),
                    }
                }
                let out = [
                    sc.area,
                    sc.area_prev,
                    sc.server,
                    sc.town,
                    sc.field,
                    sc.dungeon,
                    sc.floor,
                    sc.block,
                    sc.server_prev,
                    sc.town_prev,
                    sc.field_prev,
                    sc.dungeon_prev,
                    sc.floor_prev,
                    sc.block_prev,
                ];
                let all: Vec<i64> = out.iter().chain(&sc.game_cnt).map(|&x| i64::from(x)).collect();
                println!("{}", list(&all));
            }
            Ok(Req::Quit { scene: [area, dungeon, dungeon_prev, event_area], .. }) => {
                // WORLD_MAN::Quit at a set-up: game.area, dungeon,
                // dungeonPrev, eventAreaNumber and the Root Town's type
                // (every Quit frees the town, whatever its type).
                let mut sc = Scene::init(volume);
                (sc.area, sc.dungeon, sc.dungeon_prev) = (area, dungeon, dungeon_prev);
                let q = piney_world::carry::Quit::by(&sc, event_area);
                let [d0, d1, d2] = q.dungeons.map(i64::from);
                println!("{}", list(&[i64::from(q.field), i64::from(q.event_map), d0, d1, d2, 1, 1]));
            }
            Ok(Req::Inarea(r)) => {
                let InArea { pos_p, kite, ckind, cidx, cxy: [cx, cy], ty, mode, dist, tid, cands } = *r;
                let leader = Leader { volume, pos_p, dirc: [0; 4], width: 0 };
                let ch = match ckind {
                    0 => Member { pos_p: leader.pos_p, dead: 0, who: Who::Leader },
                    1 => Member { pos_p: cands[cidx].pos_p, dead: 0, who: Who::Cand(cidx) },
                    _ => Member { pos_p: [cx, cy, 0, ee::ONE], dead: 0, who: Who::Unlisted },
                };
                let inside = talk::in_area(&leader, &kite, &cands, &ch, ty, mode, dist);
                let found = talk::type_id_listed(&kite, &cands, ty, tid);
                println!("[{}, {}]", u8::from(inside), u8::from(found));
            }
            Ok(Req::Select(r)) => {
                let Select { pos_p, dircz, width, kite, eye, mode, mut pri, in_battle, field, mut cands } = *r;
                let leader = Leader { volume, pos_p, dirc: [0, 0, dircz, 0], width };
                let sorted = talk::sort(&leader, &mut cands);
                let ranges: Vec<i64> =
                    cands.iter().map(|c| i64::from(talk::check_range(&leader, c, eye, in_battle))).collect();
                let scope = Scope { eye, in_battle, field };
                let t = talk::select_target(&leader, &kite, &cands, &sorted, mode, &mut pri, scope);
                let dd: Vec<String> = cands.iter().map(|c| format!("[{}, {}]", c.dist, c.dirc)).collect();
                println!(
                    "{{\"dd\": [{}], \"sorted\": {}, \"range\": {}, \"target\": {}, \"pri\": {}}}",
                    dd.join(", "),
                    list(&sorted.iter().map(|&i| i as i64).collect::<Vec<_>>()),
                    list(&ranges),
                    t.map_or(-1, |i| i as i64),
                    pri
                );
            }
            Ok(Req::CtrlStart) => {
                task = new_task();
                println!("{{}}");
            }
            // `ctrl_frame POWL EYE PUSH MENUIDLE FORBID FCE PLATT MENU
            // MENUCLOSED LOADDISP GTHACK COMPUL MENUCLEAR OPMASK SKILL AFTER
            // AREA FIELD DTYPE DIST PAUSE`, Kite `LISTED AT ID (DEAD SLEEP
            // CONF CHARM PARA) ACT CONTROL X Y Z DIRCZ WIDTH`, the party `NUM
            // (PRESENT IDX X Y Z DEAD)*3`, the recoveries asked before the
            // frame `N (IDX AMOUNT)*N`, the candidates in list order `N (IDX
            // FLAGS ID WIDTH X Y Z (DEAD SLEEP CONF CHARM PARA) ACT)*N`.
            // PUSH: 1 action, 2 personal, 4 chat, 8 option.
            Ok(Req::CtrlFrame(f)) => ctrl_frame(volume, &mut task, *f),
        }
    }
}

/// `ctrl_frame`'s numbers, in the order the comment above `main` gives.
struct Frame {
    pow_l: u8,
    eye: bool,
    push: u32,
    menu_idle: bool,
    forbid: bool,
    fce: bool,
    pl_attack: bool,
    menu: i16,
    menu_closed: bool,
    load_disp: bool,
    gt_hack: bool,
    compul: bool,
    menu_clear: bool,
    mask: u32,
    skill: i32,
    after: i32,
    area: i32,
    field: i32,
    dungeon_type: i32,
    dist: u32,
    pause: bool,
    kite: LeaderState,
    pos_p: V4,
    dircz: u32,
    width: u32,
    num: i32,
    slots: Vec<Option<(i32, V4, i16)>>,
    reqs: Vec<(i32, i32)>,
    cands: Vec<Cmnd>,
}

impl Arg for Frame {
    fn take(w: &mut Words<'_>, _: Radix) -> Result<Frame, Error> {
        let a = &mut Args(w);
        let (pow_l, eye, push, menu_idle) = (a.u()? as u8, a.b()?, a.u()?, a.b()?);
        let (forbid, fce, pl_attack, menu, menu_closed) = (a.b()?, a.b()?, a.b()?, a.s()?, a.b()?);
        let (load_disp, gt_hack, compul, menu_clear) = (a.b()?, a.b()?, a.b()?, a.b()?);
        let (mask, skill, after) = (a.u()?, a.i()?, a.i()?);
        let (area, field, dungeon_type, dist, pause) = (a.i()?, a.i()?, a.i()?, a.u()?, a.b()?);
        let kite = LeaderState {
            listed: a.b()?,
            at: a.u()? as usize,
            flags: 7,
            id: a.s()?,
            cond: a.cond()?,
            act: a.s()?,
            control: a.b()?,
        };
        let (pos_p, dircz, width) = (a.v3()?, a.u()?, a.u()?);
        let num = a.i()?;
        let slots = (0..3)
            .map(|_| {
                let (present, idx, pos_p, dead) = (a.b()?, a.i()?, a.v3()?, a.s()?);
                Ok(present.then_some((idx, pos_p, dead)))
            })
            .collect::<Result<_, Error>>()?;
        let reqs = (0..a.u()?).map(|_| Ok((a.i()?, a.i()?))).collect::<Result<_, Error>>()?;
        let cands = (0..a.u()? as usize)
            .map(|_| {
                let (idx, flags, id, width) = (a.i()?, a.u()?, a.s()?, a.u()?);
                let mut c = Cmnd::new(cand(idx), flags, width, a.v3()?);
                c.id = id;
                c.cond = a.cond()?;
                c.act = a.s()?;
                Ok(c)
            })
            .collect::<Result<_, Error>>()?;
        Ok(Frame {
            pow_l,
            eye,
            push,
            menu_idle,
            forbid,
            fce,
            pl_attack,
            menu,
            menu_closed,
            load_disp,
            gt_hack,
            compul,
            menu_clear,
            mask,
            skill,
            after,
            area,
            field,
            dungeon_type,
            dist,
            pause,
            kite,
            pos_p,
            dircz,
            width,
            num,
            slots,
            reqs,
            cands,
        })
    }
}

fn ctrl_frame(volume: Volume, task: &mut Task, f: Frame) {
    let Frame {
        pow_l,
        eye,
        push,
        menu_idle,
        forbid,
        fce,
        pl_attack,
        menu,
        menu_closed,
        load_disp,
        gt_hack,
        compul,
        menu_clear,
        mask,
        skill,
        after,
        area,
        field,
        dungeon_type,
        dist,
        pause,
        kite,
        pos_p,
        dircz,
        width,
        num,
        slots,
        reqs,
        mut cands,
    } = f;
    let leader = Leader { volume, pos_p, dirc: [0, 0, dircz, 0], width };
    for (idx, amount) in reqs {
        task.reqs.entry(idx, amount);
    }
    let party = Party {
        slots: std::array::from_fn(|k| {
            slots[k].map(|(idx, pos_p, dead)| Member {
                pos_p,
                dead,
                who: match cands.iter().position(|c| code(c.who) == idx) {
                    _ if idx == 0 => Who::Leader,
                    Some(i) => Who::Cand(i),
                    None => Who::Unlisted,
                },
            })
        }),
        num,
    };
    let input = Input {
        pow_l,
        eye,
        action: push & 1 != 0,
        personal: push & 2 != 0,
        chat: push & 4 != 0,
        option: push & 8 != 0,
        menu_idle,
        forbid,
        forbid_chat_except: fce,
        pl_attack,
        area,
        field,
        dungeon_type,
    };
    let b = Battle { kite, party, menu, menu_closed, load_disp, gt_hack, compulsion_game_over: compul };
    if menu_clear {
        task.t.menu_clear();
    }
    task.game.dist = dist;
    let mut alive: HashMap<i32, bool> = cands.iter().map(|c| (code(c.who), c.cond.dead == 0)).collect();
    alive.insert(0, kite.listed && kite.cond.dead == 0);
    let mut host = Plan { mask, skill, after, attacks: vec![], reqs: &mut task.reqs, alive, heals: vec![] };
    let out = task.t.frame(&leader, &mut cands, &input, &b, &mut task.game, &mut host);
    let who = |t: Option<CharId>| t.map_or(-1, |c| i64::from(code(c)));
    let req = match out.step {
        Some(Ctrl::Open(m)) => vec![i64::from(m), 0],
        Some(Ctrl::Action(x)) => vec![i64::from(x.menu), i64::from(talk::action_mode(x.menu, area))],
        _ => vec![],
    };
    // The game over's step, whether it forbids the menus, and the party's
    // characters it takes off the lists.
    let over = match out.step {
        Some(Ctrl::GameOver(step)) => {
            let held = slots.iter().flatten().filter_map(|&(idx, _, dead)| {
                let listed = if idx == 0 { kite.listed } else { cands.iter().any(|c| code(c.who) == idx) };
                step.holds(volume, listed, dead).map(|manual| format!("[{idx}, {}]", u8::from(manual)))
            });
            let held: Vec<String> = held.collect();
            format!("[\"{step:?}\", {}, [{}]]", u8::from(step.forbids(volume)), held.join(", "))
        }
        _ => "[]".to_string(),
    };
    let heals: Vec<String> = host.heals.iter().map(|(c, n)| format!("[{c}, {n}]")).collect();
    let t = &task.t;
    println!(
        "{{\"target\": {}, \"prev\": {}, \"pri\": {}, \"fix\": {}, \"pl_attack\": {}, \"pause\": {}, \
         \"in_battle\": {}, \"cnt\": {}, \"req\": {}, \"attack\": {}, \"heals\": [{}], \"over\": {}, \
         \"sorted\": {}}}",
        who(t.target),
        who(t.prev),
        t.pri,
        u8::from(t.fix),
        u8::from(out.pl_attack),
        u8::from(out.pause.unwrap_or(pause)),
        task.game.in_battle,
        task.game.cnt,
        list(&req),
        list(&host.attacks),
        heals.join(", "),
        over,
        list(&t.sorted.iter().map(|&(c, _, _)| i64::from(code(c))).collect::<Vec<_>>()),
    );
}
