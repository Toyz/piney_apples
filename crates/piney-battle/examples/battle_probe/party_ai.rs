//! `battle_probe` requests for the party's AI (`piney_battle::party::ai`), as
//! `tools/test_battle_party_ai_rs.py` sends them: `pai FN ARGS... WORLD`, and
//! `chat FN N ME ARGS... SAVE220D AREAPREV SERVER K TRICKS[K] L TEXT[L] WORLD`
//! for a chat line ([`piney_battle::party::chat`]). `WORLD` is every character
//! (the `read_char` format and its motion fields), the lists, the party, the
//! game globals, the save's lists, the AIs, the bus, the AI globals, the RNG
//! and the scripts of `ccHitCheckLM` and `CheckGoalBeaconPos`. The answer is
//! everything the call can change (a chat also the headings and the balloon).

use piney_data::cc::MINUS_ONE;
use std::collections::VecDeque;

use crate::first;
use piney_battle::party::ai::SysMsg;
use piney_battle::party::ai::*;
use piney_battle::rand::{Rand, Rng};
use piney_battle::rules::exp::Party;
use piney_battle::scene::Scene;
use piney_battle::tables::Tables;
use piney_data::save::SaveData;

use piney_probe::{Command, Counted, Error};

use crate::{Ix, Rec, Record, Toks, list, read_char};

/// The runtime of a check: the calls recorded as the harness records the
/// game's, the queries answered from the scripts.
struct Script {
    names: Vec<String>,
    hit: VecDeque<u32>,
    goal: VecDeque<i32>,
    calls: Vec<String>,
    /// A chat check's: each character's enemy skills that change
    /// conditions; the characters named `N<index>`.
    tricks: Vec<i32>,
    chat_names: bool,
}

impl Script {
    fn who(&self, c: Option<usize>) -> String {
        match c {
            Some(i) => format!("\"{}\"", self.names[i]),
            None => "0".into(),
        }
    }
}

/// `call` as the disc makes it. Japan's Vol. 1 has the attack line inline
/// where America's has a call to record, so there it is said.
pub(crate) fn on_disc(rt: &mut dyn Runtime, call: Call, p: Parts<'_>) -> i32 {
    match call {
        Call::Chat { me, msg: msg @ Chat::AttackTarget(_) } if first() => p.ctx(rt).chat_line(me, msg),
        _ => rt.call(call, p.scene, p.crew, p.rng),
    }
}

fn floats(v: &[u32]) -> String {
    list(v.iter().copied())
}

impl Runtime for Script {
    fn call(&mut self, c: Call, _scene: &mut Scene, _crew: &mut Crew, _rng: &mut dyn Rng) -> i32 {
        let (line, ret) = match c {
            Call::SkillRequest { me, target, sid } => {
                (format!("[\"ccSkillRequest\",{},{},{}]", self.who(Some(me)), self.who(target), sid), 0)
            }
            Call::UseItemRequest { me, target, item, flag } => (
                format!("[\"ccUseItemRequest\",{},{},{},{}]", self.who(Some(me)), self.who(Some(target)), item, flag),
                0,
            ),
            Call::FollowTarget { me, target } => {
                (format!("[\"FollowTarget\",{},{}]", self.who(Some(me)), self.who(target)), 0)
            }
            Call::FollowTargetDirc { me, target } => {
                (format!("[\"FollowTargetDirc\",{},{}]", self.who(Some(me)), self.who(target)), 0)
            }
            Call::FollowPlayer { me } => (format!("[\"FollowPlayer\",{}]", self.who(Some(me))), 0),
            Call::LeavePlayer { me } => (format!("[\"LeavePlayer\",{}]", self.who(Some(me))), 0),
            Call::PathFinding { me, from, to } => {
                let r = self.goal.pop_front().unwrap_or(0);
                (format!("[\"PathFinding\",{},{},{}]", self.who(Some(me)), floats(&from), floats(&to)), r)
            }
            Call::FollowBeacon { me } => (format!("[\"FollowBeacon\",{}]", self.who(Some(me))), 0),
            Call::GoalBeacon { me, pos } => {
                let r = self.goal.pop_front().unwrap_or(0);
                (format!("[\"CheckGoalBeaconPos\",{},{}]", self.who(Some(me)), floats(&pos)), r)
            }
            Call::PlayerAttack { me, target, n } => {
                (format!("[\"PlayerAttack\",{},{},{}]", self.who(Some(me)), self.who(Some(target)), n), 0)
            }
            Call::HitCheckLm { from, to, mask } => {
                let r = self.hit.pop_front().unwrap_or(MINUS_ONE);
                (format!("[\"ccHitCheckLM\",{},{},{}]", floats(&from), floats(&to), mask), r as i32)
            }
            Call::FaceTalk { me, g_deg } => (format!("[\"FaceTalk\",{},{}]", self.who(Some(me)), g_deg as i16), 0),
            Call::ManualControl { me } => (format!("[\"ManualControl\",{}]", self.who(Some(me))), 0),
            Call::ActInTown { me } => (format!("[\"ActInTown\",{}]", self.who(Some(me))), 0),
            Call::ChatMessageSender { me } => (format!("[\"ChatMessageSender\",{}]", self.who(Some(me))), 0),
            Call::ManualModeAi { ch, ev } => (format!("[\"ManualModeAI\",{},{}]", self.who(Some(ch)), ev), 0),
            Call::TransferOut { ch } => (format!("[\"TransferOut\",{}]", self.who(Some(ch))), 0),
            // navi: the AI's own movers' calls.
            Call::TransferIn { ch } => (format!("[\"TransferIn\",{}]", self.who(Some(ch))), 0),
            Call::ResignParty { id } => (format!("[\"resignParty\",{id}]"), 0),
            Call::DisbandSpc { id } => (format!("[\"disbandSpc\",{id}]"), 0),
            Call::HitEnable { ch } => (format!("[\"HitEnable\",{}]", self.who(Some(ch))), 0),
            Call::Chat { me, msg: Chat::DeadOtherFellow(_) } => {
                (format!("[\"ChatMessageDeadOtherFellow\",{},\"s\"]", self.who(Some(me))), 0)
            }
            Call::Chat { me, msg } => {
                let mut arg = msg.arg().map_or(String::new(), |v| format!(",{v}"));
                if let Some(c) = msg.who() {
                    arg = format!(",{}", self.who(c));
                }
                (format!("[\"{}\",{}{}]", msg.name(), self.who(Some(me)), arg), 0)
            }
        };
        self.calls.push(line);
        ret
    }

    fn call_ctx(&mut self, call: Call, p: Parts<'_>) -> i32 {
        on_disc(self, call, p)
    }

    fn w2p(&mut self, pos: [u32; 4]) -> [u32; 4] {
        pos
    }

    fn char_name(&mut self, t: &Tables, save: &SaveData, scene: &Scene, ch: usize) -> Vec<u8> {
        if self.chat_names {
            format!("N{ch}").into_bytes()
        } else {
            piney_battle::party::chat::char_name(t, save, scene, ch)
        }
    }

    fn foe_condition_skills(&mut self, ch: usize) -> i32 {
        self.tricks.get(ch).copied().unwrap_or(0)
    }
}

pub(crate) fn opt(t: &mut Toks) -> Result<Option<usize>, Error> {
    Ok(t.arg::<Ix>()?.0)
}

pub(crate) fn show(c: Option<usize>) -> i64 {
    c.map_or(-1, |c| c as i64)
}

pub(crate) fn read_msg(t: &mut Toks) -> Result<SysMsg, Error> {
    Ok(SysMsg {
        name: t.arg::<i32>()?,
        param: t.arg::<i32>()?,
        pointer: opt(t)?,
        state: t.arg::<i16>()?,
        sender: t.arg::<u16>()?,
        receiver: t.arg::<u16>()?,
        priority: t.arg::<u16>()?,
        delivery_time: t.arg::<u32>()?,
    })
}

pub(crate) fn msg_json(m: &SysMsg) -> String {
    format!(
        "[{},{},{},{},{},{},{},{}]",
        m.name,
        m.param,
        show(m.pointer),
        m.state,
        m.sender,
        m.receiver,
        m.priority,
        m.delivery_time
    )
}

pub(crate) fn read_ai(t: &mut Toks, key: usize) -> Result<Ai, Error> {
    let mut rng = || 0;
    let mut a = Ai::new(crate::probe_volume(), key, 0, 0, 0, &mut rng);
    a.set_flags(t.arg::<u32>()?);
    a.strategy_cmd = t.arg::<i16>()?;
    a.strategy = t.arg::<i16>()?;
    a.mode = t.arg::<i32>()?;
    a.mode_old = t.arg::<i32>()?;
    a.count = t.arg::<i32>()?;
    a.param = t.arg::<usize>()?;
    a.body = t.arg::<usize>()?;
    a.target = opt(t)?;
    a.target_ccmd = opt(t)?;
    a.remote_cmd = t.arg::<i16>()?;
    a.chat_cmd = t.arg::<i16>()?;
    a.chat_cmd_new = t.arg::<i16>()?;
    a.chat_cmd_skill = t.arg::<i16>()?;
    a.chat_cmd_item = t.arg::<i32>()?;
    a.arrival_chat_cnt = t.arg::<i16>()?;
    a.chat_cmd_time = t.arg::<i16>()?;
    a.atk_dellay = t.arg::<i16>()?;
    a.act_type = t.arg::<i16>()?;
    a.act_type_old = t.arg::<i16>()?;
    a.act_time = t.arg::<i16>()?;
    a.act_step = t.arg::<i16>()?;
    a.act_cnt = t.arg::<i16>()?;
    a.atk_msg_cnt = t.arg::<i8>()?;
    a.dmg_msg_cnt = t.arg::<i8>()?;
    a.act_dummy = t.arg::<i16>()?;
    a.act_skill = t.arg::<i16>()?;
    a.last_marker = t.arg::<i16>()?;
    a.no_move_cnt = t.arg::<i16>()?;
    a.g_deg = t.arg::<u16>()?;
    a.g_rot_sp = t.arg::<i16>()?;
    a.g_point = t.arg::<i16>()?;
    a.dist_pl = t.arg::<u32>()?;
    a.dirc_pl = t.arg::<u32>()?;
    a.dist_tg = t.arg::<u32>()?;
    a.dirc_tg = t.arg::<u32>()?;
    a.attack_cycle = t.arg::<i16>()?;
    a.atk_target_cnt = t.arg::<i16>()?;
    a.detour_cnt = t.arg::<i16>()?;
    a.level_old = t.arg::<i16>()?;
    a.territory = t.arg::<u32>()?;
    a.attack_range = t.arg::<u32>()?;
    a.stop_range = t.arg::<u32>()?;
    a.no_turn_range = t.arg::<u32>()?;
    a.pos_old = t.arg()?;
    a.g_pos = t.arg()?;
    a.navi_finish = t.arg::<i16>()?;
    let e = &mut a.sys_msg;
    e.id = t.arg::<i16>()?;
    e.msg_max = t.arg::<i16>()?;
    e.msg_num = t.arg::<i16>()?;
    e.msg_top = t.arg::<i16>()?;
    e.msg_tail = t.arg::<i16>()?;
    for m in e.msg.iter_mut() {
        *m = read_msg(t)?;
    }
    if crate::probe_volume().after_inf() {
        a.hit_recent = t.arg::<i16>()?;
        a.hit_max = t.arg::<i16>()?;
        a.cmd_attack_target = opt(t)?;
    }
    Ok(a)
}

pub(crate) fn ai_json(a: &Ai) -> String {
    format!("[{}]", ai_fields(a).join(","))
}

/// The AI's fields as [`ai_json`] lists them (the navigation harness adds
/// its own after them).
pub(crate) fn ai_fields(a: &Ai) -> Vec<String> {
    let e = &a.sys_msg;
    [
        i64::from(a.flags()),
        a.strategy_cmd.into(),
        a.strategy.into(),
        a.mode.into(),
        a.mode_old.into(),
        a.count.into(),
        a.param as i64,
        a.body as i64,
        show(a.target),
        show(a.target_ccmd),
        a.remote_cmd.into(),
        a.chat_cmd.into(),
        a.chat_cmd_new.into(),
        a.chat_cmd_skill.into(),
        a.chat_cmd_item.into(),
        a.arrival_chat_cnt.into(),
        a.chat_cmd_time.into(),
        a.atk_dellay.into(),
        a.act_type.into(),
        a.act_type_old.into(),
        a.act_time.into(),
        a.act_step.into(),
        a.act_cnt.into(),
        a.atk_msg_cnt.into(),
        a.dmg_msg_cnt.into(),
        a.act_dummy.into(),
        a.act_skill.into(),
        a.last_marker.into(),
        a.no_move_cnt.into(),
        a.g_deg.into(),
        a.g_rot_sp.into(),
        a.g_point.into(),
        a.dist_pl.into(),
        a.dirc_pl.into(),
        a.dist_tg.into(),
        a.dirc_tg.into(),
        a.attack_cycle.into(),
        a.atk_target_cnt.into(),
        a.detour_cnt.into(),
        a.level_old.into(),
        a.territory.into(),
        a.attack_range.into(),
        a.stop_range.into(),
        a.no_turn_range.into(),
        a.pos_old[0].into(),
        a.pos_old[1].into(),
        a.pos_old[2].into(),
        a.pos_old[3].into(),
        a.g_pos[0].into(),
        a.g_pos[1].into(),
        a.g_pos[2].into(),
        a.g_pos[3].into(),
        a.navi_finish.into(),
        e.id.into(),
        e.msg_max.into(),
        e.msg_num.into(),
        e.msg_top.into(),
        e.msg_tail.into(),
    ]
    .iter()
    .map(|x| x.to_string())
    .chain(e.msg.iter().map(msg_json))
    .chain(later_ai(a))
    .collect()
}

/// Mutation's new ccAI fields, after the entry.
fn later_ai(a: &Ai) -> Vec<String> {
    if !crate::probe_volume().after_inf() {
        return Vec::new();
    }
    vec![a.hit_recent.to_string(), a.hit_max.to_string(), show(a.cmd_attack_target).to_string()]
}

fn sys_json(s: &AiSystem) -> String {
    format!(
        "[{},{},{},{},{},{},{}]",
        s.time,
        s.entry_num,
        s.history_top,
        s.next_id,
        list(s.msg_buff.iter().map(msg_json)),
        list(s.msg_history.iter().map(msg_json)),
        list(s.entry.iter().map(|&e| show(e)))
    )
}

fn spc_json(s: &Spc) -> String {
    format!(
        "[{},{},{},{},{},{},{},{},{},{},{},{}]",
        s.act_num,
        show(s.target_char),
        u8::from(s.move_flag),
        s.now_speed,
        s.cycle,
        s.dist_tg,
        s.spc_list_num,
        u8::from(s.run_flag),
        u8::from(s.ghost),
        u8::from(s.stop_flag),
        s.stop_cnt,
        crate::walk_run_cnt(s)
    )
}

/// Everything a check sets up.
pub(crate) struct World {
    scene: Scene,
    ents: Vec<usize>,
    party: Party,
    game: Game,
    save: SaveData,
    ids: Vec<i16>,
    crew: Crew,
    rng: Rand,
    script: Script,
}

impl Record for World {
    fn read(t: &mut Toks) -> Result<World, Error> {
        read_world(t)
    }
}

fn read_world(t: &mut Toks) -> Result<World, Error> {
    let n = t.arg::<usize>()?;
    let mut scene = Scene::default();
    let mut crew = Crew::of(crate::probe_volume());
    for i in 0..n {
        let mut c = read_char(t)?;
        c.pos = t.arg()?;
        c.base_mut().height = t.arg::<u32>()?;
        let s = Spc {
            act_num: t.arg::<i16>()?,
            target_char: opt(t)?,
            move_flag: t.arg::<bool>()?,
            now_speed: t.arg::<u32>()?,
            cycle: t.arg::<i32>()?,
            dist_tg: t.arg::<u32>()?,
            spc_list_num: t.arg::<i32>()?,
            run_flag: t.arg::<bool>()?,
            ghost: t.arg::<bool>()?,
            stop_flag: t.arg::<bool>()?,
            stop_cnt: t.arg::<i16>()?,
            walk_run_cnt: t.arg::<i32>()?,
            ..Spc::default()
        };
        crew.spc.insert(i, s);
        scene.chars.push(c);
    }
    let [pcs, enes, ents]: [Counted<usize>; 3] = t.arg()?;
    scene.pc_list = pcs.0;
    scene.ene_list = enes.0;
    let ents = ents.0;
    let mut party = Party::default();
    for m in party.members.iter_mut() {
        *m = opt(t)?;
    }
    for i in party.ids.iter_mut() {
        *i = t.arg::<i32>()?;
    }
    party.num = t.arg::<i32>()?;
    let game = Game {
        in_battle: t.arg::<i32>()?,
        area: t.arg::<i32>()?,
        field: t.arg::<i32>()?,
        field_type: t.arg::<i32>()?,
        field_attr: t.arg::<i32>()?,
        menu_type: t.arg::<i32>()?,
        event_lock: t.arg::<i32>()?,
        spc_battle_condition: t.arg::<i16>()?,
        party_strategy: t.arg::<i32>()?,
        player: opt(t)?,
        field_24: t.arg::<i32>()?,
        pg_ride_flag: t.arg::<i32>()?,
        area_prev: 0,
        server: 0,
    };
    let mut save = SaveData::new();
    let k = t.arg::<i64>()?;
    let mut ids = Vec::new();
    for _ in 0..k {
        let id = t.arg::<i16>()?;
        ids.push(id);
        let at = SAVE_SKILL_LIST + 2 * SKILLS_PER_MEMBER * id as usize;
        for j in 0..SKILLS_PER_MEMBER {
            save.set_i16(at + 2 * j, t.arg::<i16>()?);
        }
        let at = SAVE_ITEM_LIST + 4 * ITEMS_PER_MEMBER * id as usize;
        for j in 0..ITEMS_PER_MEMBER {
            save.set_i16(at + 4 * j, t.arg::<i16>()?);
            save.set_u8(at + 4 * j + 2, t.arg::<u8>()?);
            save.set_u8(at + 4 * j + 3, t.arg::<u8>()?);
        }
    }
    let k = t.arg::<i64>()?;
    for _ in 0..k {
        let key = t.arg::<usize>()?;
        let a = read_ai(t, key)?;
        crew.ais.insert(key, a);
    }
    let s = &mut crew.sys;
    s.time = t.arg::<u32>()?;
    s.entry_num = t.arg::<i16>()?;
    s.history_top = t.arg::<i16>()?;
    s.next_id = t.arg::<i16>()?;
    for m in s.msg_buff.iter_mut() {
        *m = read_msg(t)?;
    }
    for m in s.msg_history.iter_mut() {
        *m = read_msg(t)?;
    }
    for e in s.entry.iter_mut() {
        *e = opt(t)?;
    }
    crew.select_attack_skill_result = t.arg::<i32>()?;
    crew.check_skill_other_flag = t.arg::<i32>()?;
    crew.check_heal_skill_other_flag = t.arg::<i32>()?;
    crew.ocarina_use_flag = t.arg::<i32>()?;
    let rng = Rand(t.arg::<u64>()?);
    let hit = t.arg::<Counted<u32>>()?.0.into();
    let goal = t.arg::<Counted<i32>>()?.0.into();
    let names = (0..n).map(|i| format!("c{i}")).collect();
    let script = Script { names, hit, goal, calls: vec![], tricks: Vec::new(), chat_names: first() };
    Ok(World { scene, ents, party, game, save, ids, crew, rng, script })
}

impl World {
    fn ctx<'a>(&'a mut self, t: &'a Tables) -> Ctx<'a> {
        Ctx {
            t,
            scene: &mut self.scene,
            party: &self.party,
            save: &mut self.save,
            crew: &mut self.crew,
            game: &self.game,
            ents: &self.ents,
            rng: &mut self.rng,
            rt: &mut self.script,
        }
    }

    /// The text each AI keeps for the next `ChatMessageSender`.
    fn texts(&self) -> String {
        let texts = self.crew.ais.iter().map(|(k, x)| {
            let text = list(x.chat_text.iter().map(|&b| i64::from(b)));
            format!("\"{k}\":{text}")
        });
        format!("\"texts\":{{{}}}", texts.collect::<Vec<_>>().join(","))
    }

    fn answer(&self, ret: i64) -> String {
        let ais: Vec<String> = self.crew.ais.iter().map(|(k, a)| format!("\"{k}\":{}", ai_json(a))).collect();
        let spc: Vec<String> = self.crew.spc.iter().map(|(k, s)| format!("\"{k}\":{}", spc_json(s))).collect();
        let items: Vec<String> = self
            .ids
            .iter()
            .map(|&id| {
                let at = SAVE_ITEM_LIST + 4 * ITEMS_PER_MEMBER * id as usize;
                let v = (0..ITEMS_PER_MEMBER).flat_map(|j| {
                    let b = at + 4 * j;
                    [
                        i64::from(self.save.i16(b)),
                        i64::from(self.save.u8(b + 2) as i8),
                        i64::from(self.save.u8(b + 3) as i8),
                    ]
                });
                format!("\"{id}\":{}", list(v))
            })
            .collect();
        format!(
            "{{\"ret\":{},\"rand\":{},\"calls\":[{}],\"ais\":{{{}}},\"sys\":{},\"spc\":{{{}}},\"items\":{{{}}},{},\"globals\":{}}}",
            ret,
            self.rng.0,
            self.script.calls.join(","),
            ais.join(","),
            sys_json(&self.crew.sys),
            spc.join(","),
            items.join(","),
            self.texts(),
            list([
                // Japan's Vol. 1 returns the skill instead.
                if first() { 0 } else { self.crew.select_attack_skill_result },
                self.crew.check_skill_other_flag,
                self.crew.check_heal_skill_other_flag,
                self.crew.ocarina_use_flag
            ])
        )
    }
}

/// The line `f` names, with its arguments (`a(1)` on).
fn chat_of(f: ChatFn, a: &dyn Fn(usize) -> i64, hp: i16) -> Option<Chat> {
    let o = |v: i64| if v < 0 { None } else { Some(v as usize) };
    let i = |k: usize| a(k) as i32;
    Some(match f {
        ChatFn::ChatMessageConditionMinus => Chat::ConditionMinus,
        ChatFn::ChatMessageGhost => Chat::Ghost,
        ChatFn::ChatMessageCanNot => Chat::CanNot,
        ChatFn::ChatMessageOOM => Chat::Oom,
        ChatFn::ChatMessageNoBattleModeDeny => Chat::NoBattleModeDeny,
        ChatFn::ChatMessageAccept => Chat::Accept,
        ChatFn::ChatMessageDisableOcarinaDeny => Chat::DisableOcarinaDeny,
        ChatFn::ChatMessageNoOcarinaDeny => Chat::NoOcarinaDeny,
        ChatFn::ChatMessageEquipNOT => Chat::EquipNot(i(1)),
        ChatFn::ChatMessageChatCmdAccept => Chat::ChatCmdAccept(i(1)),
        ChatFn::ChatMessageVictory => Chat::Victory,
        ChatFn::ChatMessageUseOcarina => Chat::UseOcarina,
        ChatFn::ChatMessageHealStart => Chat::HealStart,
        ChatFn::ChatMessageCureStart => Chat::CureStart,
        ChatFn::ChatMessageResurrectStart => Chat::ResurrectStart,
        ChatFn::ChatMessageLevelDown => Chat::LevelDown,
        ChatFn::ChatMessageLevelUp => Chat::LevelUp,
        ChatFn::ChatMessageGratsLevelUp => Chat::GratsLevelUp(o(a(1))),
        ChatFn::ChatMessageDeadOtherFellow => Chat::DeadOtherFellow(o(a(1))),
        ChatFn::ChatMessageGhostCondition => Chat::GhostCondition,
        ChatFn::ChatMessageQuitPucciguso => Chat::QuitPucciguso,
        ChatFn::ChatMessageOpenTrapBox => Chat::OpenTrapBox,
        ChatFn::ChatMessageOpenTreasureBox => Chat::OpenTreasureBox,
        ChatFn::ChatMessagePresentOtherFellow => Chat::PresentOtherFellow(o(a(1))),
        ChatFn::ChatMessageTreatmentPlz => Chat::TreatmentPlz,
        ChatFn::ChatMessageWaitPlz => Chat::WaitPlz,
        ChatFn::ChatMessageWalkingTalk => Chat::WalkingTalk,
        ChatFn::ChatMessageNeutral => Chat::Neutral,
        ChatFn::ChatMessageHealPlz => Chat::HealPlz,
        ChatFn::ChatMessageAttackTarget => Chat::AttackTarget(o(a(1))),
        ChatFn::ChatMessageReencounter => Chat::Reencounter,
        ChatFn::ChatMessage => {
            use piney_battle::party::ai_move::TownLine as L;
            let table = [
                L::Byebye,
                L::GotoWeaponShop,
                L::GotoMagicShop,
                L::GotoRecordShop,
                L::GotoGoodsShop,
                L::GotoFairyShop,
                L::GotoEtc,
            ]
            .into_iter()
            .find(|l| i64::from(l.table()) == a(1))?;
            Chat::Line(table, i(2))
        }
        ChatFn::ChatMessageEnteredField => Chat::EnteredField,
        ChatFn::ChatMessageEnteredTown => Chat::EnteredTown,
        ChatFn::ChatMessageEquipOK => Chat::EquipOk,
        ChatFn::ChatMessageAttributeCritical => Chat::AttributeCritical,
        ChatFn::ChatMessageAttack => Chat::Attack(o(a(1)), i(2), i(3)),
        ChatFn::ChatMessageDamage => Chat::Damage(i(1), hp),
        ChatFn::ChatMessageResurrectPlz => Chat::ResurrectPlz,
        ChatFn::AffectMessages => Chat::Affect(i(1), o(a(2)), i(3), hp),
        ChatFn::ChatMessageConditionModify => Chat::ConditionModify(i(1)),
        ChatFn::ChatMessageAttributeGuard => Chat::AttributeGuard(i(1)),
        ChatFn::ChatMessageAttributeFollow => Chat::AttributeFollow(i(1)),
        ChatFn::ChatMessageSender | ChatFn::Greeting => return None,
    })
}

/// What a `chat` request sets in the world first.
struct ChatState {
    save220d: u8,
    area_prev: i32,
    server: i32,
    tricks: Vec<i32>,
    text: Vec<u8>,
}

/// A `chat` request (see the module doc).
fn chat(tables: &Tables, f: ChatFn, args: &[i64], state: ChatState, mut w: World) -> String {
    let ChatState { save220d, area_prev, server, tricks, text } = state;
    w.save.set_u8(0x220d, save220d);
    w.game.area_prev = area_prev;
    w.game.server = server;
    w.script.tricks = tricks;
    w.script.chat_names = true;
    let me = args[0] as usize;
    if let Some(x) = w.crew.ais.get_mut(&me) {
        x.chat_text = text;
    }
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    let body = w.crew.ais.get(&me).map_or(me, |x| x.body);
    let hp = w.scene.chars.get(body).map_or(0, |c| c.hp);
    let mut opened: Option<Vec<u8>> = None;
    let ret: i64 = {
        let mut c = w.ctx(tables);
        match f {
            ChatFn::ChatMessageSender => {
                opened = c.chat_sender(me);
                0
            }
            ChatFn::Greeting => {
                c.greeting(me, if a(1) < 0 { None } else { Some(a(1) as usize) });
                0
            }
            _ => match chat_of(f, &a, hp) {
                Some(line) => c.chat_line(me, line).into(),
                None => return format!("{{\"error\":\"no line for chat argument {}\"}}", a(1)),
            },
        }
    };
    let mut out = w.answer(ret);
    out.pop();
    let dircs = list((0..w.scene.chars.len()).map(|i| w.crew.spc.get(&i).map_or(0, |s| s.dirc[2])));
    let opened = opened.map_or("null".to_string(), |v| list(v.iter().map(|&b| i64::from(b))));
    out.push_str(&format!(",\"dircs\":{dircs},\"opened\":{opened}}}"));
    out
}

/// A `pai` function, by the game's name.
#[derive(Command, Clone, Copy, PartialEq, Eq)]
#[command(verbatim)]
pub(crate) enum Func {
    SearchHistoryMessage,
    SearchHistoryMessageP,
    CalcEstimateDamage,
    DeleteDelayMessage,
    SendMessage,
    #[command(name = "ccAISysMsgSendP")]
    CcAISysMsgSendP,
    AddEntry,
    #[command(name = "ccAISysMsgWithdrawal")]
    CcAISysMsgWithdrawal,
    CheckSkillList,
    CheckSkillList2,
    CheckBuffSkillListNum,
    CheckDebuffSkillListNum,
    CheckHealHpSkill,
    CheckHealParty,
    SearchHealSkill,
    CheckItemList,
    CheckItemList2,
    ConsumeItemList,
    SearchItemListBySkill,
    SearchItemListByHeal,
    SearchItemListByBuff,
    SearchItemListByDebuff,
    SearchItemListByMagicAttack,
    CheckNeedHealing,
    CheckConditionMinus,
    CheckBossEntry,
    CheckHealingSchedule,
    CheckSchedule,
    CheckSolution,
    SysMsgFromMeToMe,
    CheckSkillOtherSPC,
    CheckHealSkillOtherSPC,
    SearchTarget,
    SearchTargetNear,
    CountTargetInArea,
    #[command(name = "levelCheck")]
    LevelCheck,
    SearchDebuffUnusedEnemy,
    SearchBuffUnusedFellow,
    DebuffForUnusedEnemy,
    BuffForUnusedFellow,
    CheckTargetConditionBySkill,
    ChangeMode,
    ChangeStrategy,
    ChangeStrategyCMD,
    StopNormalAttack,
    UseSkill,
    UseItem,
    SelectAttackSkill,
    CureSPC,
    CureOtherSPC,
    CureOnlyCharmConfusionOtherSPC,
    CureOnlyParalysisSleepOtherSPC,
    CurePoisonSPC,
    CurePoisonCurseSPC,
    ItemFirst,
    LiveMembers,
    HealSPC,
    ResurrectSPC,
    HealPlzNormalMode,
    HealPlzBattleMode,
    ChatCommandHealPlz,
    AttackTarget,
    RequestChatCmd,
    ChatCommandFulfilCheck,
    ChatCommand,
    ChatCommandExecute,
    ChatCommandDeBuffPlz,
    ChatCommandBuffPlz,
    Brains,
    ReadSysMsg,
    Reconnoiter,
    ActInField,
    ActInDungeon,
    CheckEyeLineToTarget,
    FellowUseSkill,
    FellowAttack,
}

/// A `chat` function, by the game's name.
#[derive(Command, Clone, Copy, PartialEq, Eq)]
#[command(verbatim)]
pub(crate) enum ChatFn {
    ChatMessageConditionMinus,
    ChatMessageGhost,
    ChatMessageCanNot,
    ChatMessageOOM,
    ChatMessageNoBattleModeDeny,
    ChatMessageAccept,
    ChatMessageDisableOcarinaDeny,
    ChatMessageNoOcarinaDeny,
    ChatMessageEquipNOT,
    ChatMessageChatCmdAccept,
    ChatMessageVictory,
    ChatMessageUseOcarina,
    ChatMessageHealStart,
    ChatMessageCureStart,
    ChatMessageResurrectStart,
    ChatMessageLevelDown,
    ChatMessageLevelUp,
    ChatMessageGratsLevelUp,
    ChatMessageDeadOtherFellow,
    ChatMessageGhostCondition,
    ChatMessageQuitPucciguso,
    ChatMessageOpenTrapBox,
    ChatMessageOpenTreasureBox,
    ChatMessagePresentOtherFellow,
    ChatMessageTreatmentPlz,
    ChatMessageWaitPlz,
    ChatMessageWalkingTalk,
    ChatMessageNeutral,
    ChatMessageHealPlz,
    ChatMessageAttackTarget,
    ChatMessageReencounter,
    ChatMessage,
    ChatMessageEnteredField,
    ChatMessageEnteredTown,
    ChatMessageEquipOK,
    ChatMessageAttributeCritical,
    ChatMessageAttack,
    ChatMessageDamage,
    ChatMessageResurrectPlz,
    AffectMessages,
    ChatMessageConditionModify,
    ChatMessageAttributeGuard,
    ChatMessageAttributeFollow,
    ChatMessageSender,
    Greeting,
}

#[derive(Command)]
pub(crate) enum Req {
    /// A function, its arguments (`N ARGS..`, the acting AI first) and the
    /// world.
    Pai { f: Func, args: Counted<i64>, world: Rec<World> },
    /// A chat function, its arguments, then `SAVE220D AREAPREV SERVER K
    /// TRICKS[K] L TEXT[L] WORLD`.
    Chat {
        f: ChatFn,
        args: Counted<i64>,
        save220d: u8,
        area_prev: i32,
        server: i32,
        tricks: Counted<i32>,
        text: Counted<u8>,
        world: Rec<World>,
    },
}

pub(crate) fn handle(req: Req, tables: &mut Tables) -> String {
    match req {
        Req::Pai { f, args, world: Rec(w) } => pai(tables, f, &args.0, w),
        Req::Chat { f, args, save220d, area_prev, server, tricks, text, world: Rec(w) } => {
            chat(tables, f, &args.0, ChatState { save220d, area_prev, server, tricks: tricks.0, text: text.0 }, w)
        }
    }
}

fn pai(tb: &Tables, f: Func, args: &[i64], mut w: World) -> String {
    let o = |v: i64| if v < 0 { None } else { Some(v as usize) };
    let a = |i: usize| args[i];
    let sys: Option<i64> = {
        let c = &mut w.crew;
        match f {
            Func::SearchHistoryMessage => Some(show(c.sys.search_history(a(1) as i32, a(2) as i32))),
            Func::SearchHistoryMessageP => {
                let search = if crate::first() { AiSystem::search_history_about } else { AiSystem::search_history_p };
                Some(show(search(&c.sys, a(1) as i32, a(2) as i32, a(3) as i32, o(a(4)))))
            }
            Func::CalcEstimateDamage => Some(c.sys.calc_estimate_damage(a(1) as usize, a(2) as i32).into()),
            Func::DeleteDelayMessage => Some(c.sys.delete_delay(a(1) as i32, a(2) as u16, a(3) as u16).into()),
            Func::SendMessage => Some(c.send_message(a(1) as usize).into()),
            Func::CcAISysMsgSendP => Some(
                c.send(
                    SysMsg {
                        priority: a(4) as u16,
                        ..SysMsg::new(a(1) as i32, a(2) as u16, a(3) as u16).carrying(a(6) as i32, o(a(7)))
                    },
                    a(5) as u16,
                )
                .into(),
            ),
            Func::AddEntry => Some(c.add_entry(a(1) as usize).into()),
            Func::CcAISysMsgWithdrawal => {
                c.withdraw(a(1) as i16);
                Some(0)
            }
            _ => None,
        }
    };
    if let Some(r) = sys {
        return w.answer(r);
    }
    let ret: i64 = {
        let mut c = w.ctx(tb);
        let me = a(0) as usize;
        match f {
            Func::CheckSkillList => i64::from(c.check_skill_list(me, a(1) as i32)),
            Func::CheckSkillList2 => c.check_skill_list2(me, a(1) as i32, a(2) as i32).into(),
            Func::CheckBuffSkillListNum => c.check_buff_skill_list_num(me).into(),
            Func::CheckDebuffSkillListNum => c.check_debuff_skill_list_num(me).into(),
            Func::CheckHealHpSkill => c.check_heal_hp_skill(me).into(),
            Func::CheckHealParty => c.check_heal_party(me, a(1) as i32).into(),
            Func::SearchHealSkill => c.search_heal_skill(me, a(1) as usize).into(),
            Func::CheckItemList => c.check_item_list(me, a(1) as i32).into(),
            Func::CheckItemList2 => c.check_item_list2(me, a(1) as i32).into(),
            Func::ConsumeItemList => c.consume_item_list(me, a(1) as i32).into(),
            Func::SearchItemListBySkill => c.search_item_list_by_skill(me, a(1) as i32).into(),
            Func::SearchItemListByHeal => c.search_item_list_by_heal(me, a(1) as i32).into(),
            Func::SearchItemListByBuff => i64::from(c.search_item_list_by_buff(me)),
            Func::SearchItemListByDebuff => i64::from(c.search_item_list_by_debuff(me)),
            Func::SearchItemListByMagicAttack => i64::from(c.search_item_list_by_magic_attack(me)),
            Func::CheckNeedHealing => i64::from(c.check_need_healing(me, o(a(1)), a(2) as i32)),
            Func::CheckConditionMinus => c.check_condition_minus(me, o(a(1)), a(2) as i32).into(),
            Func::CheckBossEntry => show(c.check_boss_entry(a(1) as i32)),
            Func::CheckHealingSchedule => c.check_healing_schedule(me).into(),
            Func::CheckSchedule => c.check_schedule(me).into(),
            Func::CheckSolution => i64::from(c.check_solution(a(1) as i32, o(a(2)))),
            Func::SysMsgFromMeToMe => {
                c.sys_msg_from_me_to_me(me, a(1) as i32, a(2) as usize, a(3) as u16, a(4) as i32, o(a(5))).into()
            }
            Func::CheckSkillOtherSPC => show(c.check_skill_other_spc(me, a(1) as i32)),
            Func::CheckHealSkillOtherSPC => show(c.check_heal_skill_other_spc(me, a(1) as i32)),
            Func::SearchTarget => show(c.search_target(me, a(1) as i32, a(2) as i32)),
            Func::SearchTargetNear => show(c.search_target_near(me, a(1) as i32, a(2) as i32)),
            Func::CountTargetInArea => c.count_target_in_area(me, a(1) as i32, a(2) as u32).into(),
            Func::LevelCheck => c.level_check(me).into(),
            Func::SearchDebuffUnusedEnemy => show(c.search_debuff_unused_enemy(me, a(1) as i32)),
            Func::SearchBuffUnusedFellow => show(c.search_buff_unused_fellow(me, a(1) as i32)),
            Func::DebuffForUnusedEnemy => c.debuff_for_unused_enemy(me, a(1) as i32, a(2) as i32).into(),
            Func::BuffForUnusedFellow => c.buff_for_unused_fellow(me, a(1) as i32, a(2) as i32).into(),
            Func::CheckTargetConditionBySkill => c.check_target_condition_by_skill(a(1) as usize, a(2) as i32).into(),
            Func::ChangeMode => {
                c.change_mode(me, a(1) as i32, a(2) as i32);
                0
            }
            Func::ChangeStrategy => {
                c.change_strategy(me, a(1) as i16);
                0
            }
            Func::ChangeStrategyCMD => {
                c.change_strategy_cmd(me, a(1) as i16);
                0
            }
            Func::StopNormalAttack => c.stop_normal_attack(me).into(),
            Func::UseSkill => c.use_skill(me, a(1) as i32, o(a(2))).into(),
            Func::UseItem => c.use_item(me, a(1) as i32, o(a(2))).into(),
            Func::SelectAttackSkill => match c.select_attack_skill(me, a(1) as usize) {
                1 if first() => c.crew.select_attack_skill_result.into(),
                r => r.into(),
            },
            Func::CureSPC => c.cure_spc(me, a(1) as usize, a(2) as i32).into(),
            Func::CureOtherSPC => c.cure_other_spc(me, a(1) as i32).into(),
            Func::CureOnlyCharmConfusionOtherSPC => {
                c.cure_only_charm_confusion_other_spc(me, args.get(1).copied().unwrap_or(0) as i32).into()
            }
            Func::CureOnlyParalysisSleepOtherSPC => {
                c.cure_only_paralysis_sleep_other_spc(me, args.get(1).copied().unwrap_or(0) as i32).into()
            }
            Func::CurePoisonSPC => c.cure_poison_spc(me).into(),
            Func::CurePoisonCurseSPC => c.cure_poison_curse_spc(me, args.get(1).copied().unwrap_or(0) as i32).into(),
            Func::ItemFirst => c.item_first(me).into(),
            Func::LiveMembers => c.live_members().into(),
            Func::HealSPC => c.heal_spc(me, o(a(1)), a(2) as u32, args.get(3).copied().unwrap_or(0) as i32).into(),
            Func::ResurrectSPC => c.resurrect_spc(me, args.get(1).copied().unwrap_or(0) as i32).into(),
            Func::HealPlzNormalMode => c.heal_plz_normal_mode(me).into(),
            Func::HealPlzBattleMode => c.heal_plz_battle_mode(me).into(),
            Func::ChatCommandHealPlz => c.chat_command_heal_plz(me).into(),
            Func::AttackTarget => {
                c.attack_target(me, a(1) as usize);
                0
            }
            Func::RequestChatCmd => {
                c.request_chat_cmd(me, a(1) as i32, o(a(2)), a(3) as i32);
                0
            }
            Func::ChatCommandFulfilCheck => c.chat_command_fulfil_check(me).into(),
            Func::ChatCommand => {
                c.chat_command(me);
                0
            }
            Func::ChatCommandExecute => c.chat_command_execute(me).into(),
            Func::ChatCommandDeBuffPlz => c.chat_command_debuff_plz(me).into(),
            Func::ChatCommandBuffPlz => c.chat_command_buff_plz(me).into(),
            Func::Brains => c.brains(me).into(),
            Func::ReadSysMsg => c.read_sys_msg(me).into(),
            Func::Reconnoiter => c.reconnoiter(me).into(),
            Func::ActInField => c.act_in_field(me).into(),
            Func::ActInDungeon => c.act_in_dungeon(me).into(),
            Func::CheckEyeLineToTarget => i64::from(c.check_eye_line_to_target(me, a(1) as usize)),
            Func::FellowUseSkill => c.fellow_use_skill(me, a(1) as i32, a(2) as usize).into(),
            Func::FellowAttack => c.fellow_attack(me, a(1) as usize, a(2) as i32).into(),
            Func::SearchHistoryMessage
            | Func::SearchHistoryMessageP
            | Func::CalcEstimateDamage
            | Func::DeleteDelayMessage
            | Func::SendMessage
            | Func::CcAISysMsgSendP
            | Func::AddEntry
            | Func::CcAISysMsgWithdrawal => unreachable!("the bus's, answered above"),
        }
    };
    w.answer(ret)
}
