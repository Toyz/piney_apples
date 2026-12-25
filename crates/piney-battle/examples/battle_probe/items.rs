//! `battle_probe` requests for items (`piney_battle::rules::item`), as
//! `tools/test_battle_items_rs.py` sends them: `useful` (`ccCheckItemUseful`),
//! `skilluseful` (`ccCheckSkillUseful`), `itemskill` (KIND 0
//! `ccItemSkillRequest`, 1 `ccItemSkillRequestParam`, 2 `ccItemSkillCompel`),
//! `useitem` (`ccUseItemRequest`), `give` (`AddSpcItem` with books), `aiuse`
//! (`ccAI::UseItem` past its checks) and `inv` (the item lists). A SCENE is
//! `N CHAR... NPC i... NENE i...`; an ENV is `PLAYER PARTY[3] PAUSE PLWPAUSE
//! DNE PARODY CTRLMODE SYSMSGID RUNNING GRUNTIES[3]` (-1 for none). Characters are `c0`, `c1`, ...

use std::sync::OnceLock;

use piney_battle::event::{Event, Who};
use piney_battle::rand::Rand;
use piney_battle::rules::item::{self, Info, ItemCx, ItemEnv, ItemSkill, SortEntry, Step};
use piney_battle::rules::skill::SkillCall;
use piney_battle::scene::Scene;
use piney_battle::tables::Tables;
use piney_data::iso::Iso;
use piney_data::save::{KEY_ITEMS, STORAGE_SLOTS, SaveData, offset};
use piney_data::volume::{Region, Volume};

use piney_probe::{Arg, Command, Counted, Error, HexBytes, Radix, Words};

use crate::{Ix, Rec, Record, Toks, list, state};

/// Its requests. A SCENE is a [`Scene`] record, an ENV an [`ItemEnv`].
#[derive(Command)]
pub(crate) enum Req {
    Useful {
        c: i32,
        id: i32,
    },
    /// The scene, the party, the characters by distance (`CH DIST INVIEW`),
    /// the skill and whether drains are off.
    Skilluseful {
        scene: Rec<Scene>,
        party: PartyArg,
        sorted: Counted<(usize, u32, bool)>,
        sid: i32,
        drain_off: bool,
    },
    Itemskill {
        scene: Rec<Scene>,
        kind: i64,
        cp: usize,
        tp: usize,
        sid: i32,
        param: i32,
        flag: i32,
        running: bool,
        seed: u64,
    },
    /// The target's place is set before the call.
    Useitem {
        scene: Rec<Scene>,
        env: Rec<ItemEnv>,
        cp: usize,
        tp: usize,
        code: i32,
        pn: i32,
        pos: [u32; 4],
        seed: u64,
    },
    Give {
        scene: Rec<Scene>,
        env: Rec<ItemEnv>,
        ch: usize,
        id: i32,
        num: i32,
        seed: u64,
    },
    /// The user's item list as hex.
    Aiuse {
        scene: Rec<Scene>,
        env: Rec<ItemEnv>,
        ch: usize,
        tp: usize,
        code: i32,
        list: HexBytes,
        seed: u64,
    },
    /// The lists as hex: the character's, the player's and the important.
    Inv {
        op: InvOp,
        ch: i32,
        cat: i32,
        id: i32,
        num: i32,
        list: HexBytes,
        pl: HexBytes,
        imp: HexBytes,
    },
}

/// The inventory's calls.
#[derive(Command, Clone, Copy)]
pub(crate) enum InvOp {
    Add,
    Del,
    Num,
    Slot,
    Addpl,
    Delpl,
    Numpl,
    Slotpl,
    Consume,
}

pub(crate) fn handle(req: Req, tables: &mut Tables) -> String {
    match req {
        Req::Useful { c, id } => item::item_useful(tables.volume, c, id).to_string(),
        Req::Skilluseful { scene: Rec(scene), party: PartyArg(party), sorted, sid, drain_off } => {
            let sorted: Vec<SortEntry> =
                sorted.0.into_iter().map(|(ch, dist, in_view)| SortEntry { ch, dist, in_view }).collect();
            u8::from(item::skill_useful(tables, &scene, &party, &sorted, sid, drain_off)).to_string()
        }
        Req::Itemskill { scene: Rec(scene), kind, cp, tp, sid, param, flag, running, seed } => {
            item_skill(tables, scene, kind, (cp, tp), (sid, param, flag), running, Rand(seed))
        }
        Req::Useitem { scene: Rec(mut scene), env: Rec(mut env), cp, tp, code, pn, pos, seed } => {
            scene.chars[tp].pos = pos;
            let mut rng = Rand(seed);
            let steps = item::use_item_request(
                &mut ItemCx { t: tables, scene: &mut scene, env: &mut env, rng: &mut rng },
                cp,
                tp,
                code,
                pn,
            );
            walk(tables.volume, (&scene, &env), (cp, tp), &steps, &rng, "")
        }
        Req::Aiuse { scene: Rec(mut scene), env: Rec(mut env), ch, tp, code, list, seed } => {
            let at = piney_data::save::by_id::item_list(scene.chars[ch].id() as usize);
            let mut save = SaveData::new();
            hex_in(&mut save, at, &list.0);
            let mut rng = Rand(seed);
            let (steps, _left) = item::ai_use_item(
                &mut ItemCx { t: tables, scene: &mut scene, env: &mut env, rng: &mut rng },
                &mut save,
                ch,
                tp,
                code,
            );
            let extra = format!(",\"list\":\"{}\"", hex_out(&save, at, 160));
            walk(tables.volume, (&scene, &env), (ch, tp), &steps, &rng, &extra)
        }
        Req::Give { scene: Rec(mut scene), env: Rec(mut env), ch, id, num, seed } => {
            let mut rng = Rand(seed);
            let steps = item::give_stat_items(
                &mut ItemCx { t: tables, scene: &mut scene, env: &mut env, rng: &mut rng },
                ch,
                id,
                num,
            );
            // AddSpcItem answers 2 for books.
            walk(tables.volume, (&scene, &env), (ch, ch), &steps, &rng, ",\"ret\":2")
        }
        Req::Inv { op, ch, cat, id, num, list, pl, imp } => inventory(op, (ch, cat, id, num), [list, pl, imp]),
    }
}

/// The party: three members' indices, -1 for none.
pub(crate) struct PartyArg(piney_battle::rules::exp::Party);

impl Arg for PartyArg {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<PartyArg, Error> {
        let members: [Ix; 3] = w.arg(radix)?;
        let members = members.map(|m| m.0);
        let num = members.iter().flatten().count() as i32;
        Ok(PartyArg(piney_battle::rules::exp::Party { members, num, ..Default::default() }))
    }
}

fn name(i: usize) -> String {
    format!("\"c{i}\"")
}

fn who(w: Who, cp: usize, tp: usize) -> String {
    match w {
        Who::Me => name(cp),
        Who::Target => name(tp),
        Who::Char(i) => name(i),
        Who::Nobody => "0".to_string(),
    }
}

/// A character's state as the harness reads it, with `[skillID,
/// skillStatus, noDeath, +0x140, pauseSW, targetChar]` (-1 for none).
fn char_state(s: &Scene, i: usize, pause: bool) -> String {
    let c = &s.chars[i];
    let st = state(c);
    format!(
        "{},\"extra\":{}}}",
        &st[..st.len() - 1],
        list([
            i64::from(c.skill_id),
            i64::from(c.skill_status),
            i64::from(c.no_death),
            i64::from(c.ent_root),
            i64::from(pause),
            c.target_char.map_or(-1, |t| t as i64)
        ])
    )
}

fn skill_json(k: Option<&ItemSkill>, cp: usize, tp: usize) -> String {
    let Some(k) = k else { return "null".into() };
    let Some(r) = &k.request else { return "null".into() };
    format!(
        "{{\"sid\":{},\"stype\":{},\"param\":{},\"ac\":{},\"modify\":{},\"hold\":{},\"compel\":{},\"creator\":{},\
         \"target\":{}}}",
        k.sid,
        k.stype,
        k.param.unwrap_or(0),
        r.ac_flag,
        u8::from(r.modify),
        u8::from(r.hold),
        u8::from(k.compel),
        name(cp),
        name(tp)
    )
}

/// The calls `_ccSkillRequest` makes, as the harness records them.
fn skill_calls(k: &ItemSkill, cp: usize, tp: usize, out: &mut Vec<String>) {
    let Some(r) = &k.request else { return };
    for &(w, a, b) in &r.skill_start {
        out.push(format!("[\"effSkillStart\",{},{},{},{}]", who(w, cp, tp), k.sid, a, b));
    }
    if r.words {
        out.push(format!("[\"ccWordsPlay\",{},{}]", k.sid, name(cp)));
    }
}

fn item_skill(
    tables: &Tables,
    mut scene: Scene,
    kind: i64,
    (cp, tp): (usize, usize),
    (sid, param, flag): (i32, i32, i32),
    running: bool,
    mut rng: Rand,
) -> String {
    let k = match kind {
        0 => item::item_skill_request(tables, &mut scene, SkillCall::item(cp, tp, sid, flag), running, &mut rng),
        1 => item::item_skill_request_param(
            tables,
            &mut scene,
            SkillCall::item(cp, tp, sid, flag),
            param,
            running,
            &mut rng,
        ),
        _ => item::item_skill_compel(tables, &mut scene, SkillCall::item(cp, tp, sid, flag), running, &mut rng),
    };
    let mut calls = Vec::new();
    if let Some(k) = &k {
        skill_calls(k, cp, tp, &mut calls);
    }
    let chars: Vec<String> = (0..scene.chars.len()).map(|i| char_state(&scene, i, false)).collect();
    format!(
        "{{\"calls\":[{}],\"chars\":[{}],\"skill\":{},\"rand\":{}}}",
        calls.join(","),
        chars.join(","),
        skill_json(k.as_ref(), cp, tp),
        rng.0
    )
}

fn info(i: Info, volume: Volume) -> String {
    let sep = |s: &str, n: i32| format!("<{s}:{n}>");
    match i {
        Info::StatusUp { stat, amount } if volume.region() == Region::Japan => format!(
            "[\"OpenInfo\",\"{}#{}{}\",0,0,0,-1,-1]",
            sep("statusUpStr", stat),
            amount.abs(),
            sep("statusUpStr", i32::from(amount < 0))
        ),
        Info::StatusUp { stat, amount } => format!(
            "[\"OpenInfo\",\"{}{}#{}.\",0,0,0,-1,-1]",
            sep("statusUpStr", stat),
            sep("statusUpStr", i32::from(amount < 0)),
            amount.abs()
        ),
        Info::TrapDischarge => "[\"OpenInfo\",\"trapDischargeStr\",0,0,0,-1,-1]".into(),
        Info::ShowMap => "[\"OpenInfo\",\"showMapInfo\",0,0,0,-1,-1]".into(),
        Info::EpitaphUnknown => format!("[\"OpenInfo\",\"{}\",0,0,0,-1,-1]", sep("epitaphStr0X", 0)),
        Info::InstallWarn if volume.japan() => {
            format!("[\"OpenInfo\",\"{}\",\"{}\",0,0,-1,-1]", sep("installWarnStr", 0), sep("installWarnStr", 1))
        }
        Info::NoGrunty => format!(
            "[\"OpenInfo\",\"{}\",\"{}\",0,0,-1,-1]",
            sep("puccigusoCallWarnStr", 0),
            sep("puccigusoCallWarnStr", 1)
        ),
        Info::InstallWarn => format!(
            "[\"OpenInfo\",\"{}\",\"{}\",\"{}\",0,-1,-1]",
            sep("installWarnStr", 0),
            sep("installWarnStr", 1),
            sep("installWarnStr", 2)
        ),
    }
}

/// What the probe tracks while it turns steps into the harness's records.
struct Walk {
    volume: Volume,
    cp: usize,
    tp: usize,
    player: Option<usize>,
    boxent: Vec<u32>,
    no_death: Vec<bool>,
    panel: i16,
    bg: i16,
    page: i32,
    out: Vec<String>,
}

impl Walk {
    fn push(&mut self, s: String) {
        self.out.push(s);
    }

    fn frames(&mut self, n: u32) {
        // Adjacent frame runs read as one in the harness.
        if let Some(last) = self.out.last_mut()
            && let Some(rest) = last.strip_prefix("[\"frames\",")
        {
            let k: u32 = rest.trim_end_matches(']').parse().unwrap();
            *last = format!("[\"frames\",{}]", k + n);
            return;
        }
        self.out.push(format!("[\"frames\",{n}]"));
    }

    fn step(&mut self, s: &Step) {
        let (cp, tp) = (self.cp, self.tp);
        let idx = |w: Who| match w {
            Who::Me => cp,
            Who::Target => tp,
            Who::Char(i) => i,
            // (no item rule names a null character)
            Who::Nobody => usize::MAX,
        };
        match s {
            Step::Affect(Event::Affect { on, by, kind, p }) => self.push(format!(
                "[\"EntryAffect\",{},{},{},{},{},{}]",
                who(*on, cp, tp),
                who(*by, cp, tp),
                kind,
                p[0],
                p[1],
                p[2]
            )),
            Step::Affect(e) => self.push(format!("[\"event\",\"{e:?}\"]")),
            Step::Skill(k) => {
                let mut v = Vec::new();
                skill_calls(k, cp, tp, &mut v);
                self.out.extend(v);
            }
            Step::Se(n) => self.push(format!("[\"ccSeOn\",{n}]")),
            Step::SeNote(n, c) => self.push(format!("[\"ccSeOnNote\",{n},{c}]")),
            Step::EffHeal(w) => self.push(format!("[\"effHeal\",{},1]", who(*w, cp, tp))),
            Step::CloseMenuDisp => self.push("[\"CloseMenuDisp\"]".into()),
            Step::Frames(n) => self.frames(*n),
            Step::OpenInfo(i) => self.push(info(*i, self.volume)),
            Step::PanelStatus(v) => self.panel = *v,
            Step::BgStatus(v) => self.bg = *v,
            Step::WaitMessage => self.push("[\"WaitMessage\"]".into()),
            Step::CloseMessage => self.push("[\"Close\"]".into()),
            Step::CloseMessageInstant => self.push("[\"CloseInstant\"]".into()),
            Step::ClearCmndTarget => self.push("[\"ccChangeCmndTarget\",0]".into()),
            Step::RemoveTrap(p) => self.push(format!("[\"effRemoveTrap\",{},{},{},{},-1,-1]", p[0], p[1], p[2], p[3])),
            Step::BoxEnt { on, value } => self.boxent[idx(*on)] = *value,
            // Stores the harness does not read back (ccSnd +0x139,
            // worldman->warpFlag).
            Step::VoicesOff | Step::WarpFlagOff => {}
            Step::UseItemRemark { last, code } => {
                let name = if *last { "ChatMessageUseLastItem" } else { "ChatMessageUseItem" };
                self.push(format!("[\"{name}\",{code}]"))
            }
            Step::SleepAllThread => {
                let v = self.boxent[tp];
                self.push(format!("[\"ccSleepAllThread\",{v}]"))
            }
            Step::WakeAllThread => self.push("[\"ccWakeAllThread\"]".into()),
            Step::StillOn => self.push("[\"StillOn\"]".into()),
            Step::StillOff => self.push("[\"StillOff\"]".into()),
            Step::DisableThEvent => self.push("[\"ccDisableThEvent\"]".into()),
            Step::ManualModeAI(ev) => {
                let p = self.player.map_or("0".into(), name);
                self.push(format!("[\"ManualModeAI\",{p},{ev}]"))
            }
            Step::SysMsg { kind, id, param } => {
                self.push(format!("[\"ccAISysMsgSend\",{kind},-1,{id},65535,0,{param}]"))
            }
            Step::ChangeMenu(n) => self.push(format!("[\"ChangeMenu\",{n}]")),
            Step::WaitMap => self.push("[\"WaitMap\"]".into()),
            Step::NoDeath { on, value } => self.no_death[idx(*on)] = *value,
            Step::WaitParty => {
                let nd = self.player.is_some_and(|p| self.no_death[p]);
                self.push(format!("[\"WaitParty\",{}]", u8::from(nd)))
            }
            Step::ClearConditionAllEnemy => self.push("[\"ccClearConditionAllEnemy\"]".into()),
            Step::Pucciguso(n) => self.push(format!("[\"ccPuccigusoStart\",{n}]")),
            Step::PlwPause(_) | Step::Pause { .. } => {}
            Step::WaitRide => self.push("[\"WaitRide\"]".into()),
            Step::Epitaph { item, parody } => {
                let (strs, pages) = epitaph_table(*item, *parody);
                self.push(format!("[\"ccEpitaphMsg\",{strs},{pages}]"))
            }
            Step::BookStart(page) => {
                self.page = *page;
                self.push("[\"ccStartThread\",\"ccThBook\",35,4096]".into())
            }
            Step::CloseChat => self.push("[\"CloseChat\"]".into()),
            Step::WaitBook => {
                let p = self.page;
                self.push(format!("[\"WaitBook\",{p}]"))
            }
        }
    }
}

/// `PLAYER PARTY[3] PAUSE PLWPAUSE DNE PARODY CTRLMODE SYSMSGID RUNNING
/// GRUNTIES[3]` (-1 for none).
impl Record for ItemEnv {
    fn read(t: &mut Toks) -> Result<ItemEnv, Error> {
        Ok(ItemEnv {
            player: t.arg::<Ix>()?.0,
            party: t.arg::<PartyArg>()?.0,
            player_pause: t.arg()?,
            plw_pause: t.arg()?,
            dne_flag: t.arg()?,
            parody: t.arg()?,
            control_mode: t.arg()?,
            sys_msg_id: t.arg()?,
            running_attack: t.arg()?,
            grunties: t.arg::<[i32; 3]>()?.map(|n| Some(n).filter(|&n| n >= 0)),
        })
    }
}

/// The calls an item's use made, walked from its steps, and every
/// character's state after.
fn walk(
    volume: Volume,
    (scene, env): (&Scene, &ItemEnv),
    (cp, tp): (usize, usize),
    steps: &[Step],
    rng: &Rand,
    extra: &str,
) -> String {
    // The walk starts from the state before the call: every temporary
    // write in the steps is put back by the end, so the final state serves.
    let mut w = Walk {
        volume,
        cp,
        tp,
        player: env.player,
        boxent: scene.chars.iter().map(|c| c.ent_root).collect(),
        no_death: scene.chars.iter().map(|c| c.no_death).collect(),
        panel: 0,
        bg: 0,
        page: 0,
        out: Vec::new(),
    };
    for s in steps {
        w.step(s);
    }
    let chars: Vec<String> =
        (0..scene.chars.len()).map(|i| char_state(scene, i, env.player == Some(i) && env.player_pause)).collect();
    format!(
        "{{\"calls\":[{}],\"chars\":[{}],\"skill\":{},\"rand\":{},\"env\":{},\"menu\":{}{}}}",
        w.out.join(","),
        chars.join(","),
        skill_json(item::skill_of(steps), cp, tp),
        rng.0,
        list([i32::from(env.plw_pause), env.dne_flag]),
        list([w.panel, w.bg]),
        extra
    )
}

/// `addItemCategoryTbl`, read once from the disc the probe was given.
fn order() -> &'static item::CategoryOrder {
    static ORDER: OnceLock<item::CategoryOrder> = OnceLock::new();
    ORDER.get_or_init(|| {
        let path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
        let volume = Iso::open(&path).and_then(|mut iso| iso.volume()).expect("the disc");
        item::category_order(volume)
    })
}

fn hex_in(save: &mut SaveData, at: usize, bytes: &[u8]) {
    for (k, &b) in bytes.iter().enumerate() {
        save.set_u8(at + k, b);
    }
}

fn hex_out(save: &SaveData, at: usize, n: usize) -> String {
    save.record()[at..at + n].iter().map(|b| format!("{b:02x}")).collect()
}

fn inventory(op: InvOp, (ch, cat, id, num): (i32, i32, i32, i32), [list, pl, imp]: [HexBytes; 3]) -> String {
    let list_at = offset::ITEM_LIST + 160 * ch as usize;
    let mut save = SaveData::new();
    hex_in(&mut save, list_at, &list.0);
    hex_in(&mut save, offset::PL_ITEM_LIST, &pl.0);
    hex_in(&mut save, offset::IMP_ITEM_LIST, &imp.0);
    let ret = match op {
        InvOp::Add => {
            item::add_item(&mut save, order(), ch, cat, id, num);
            0
        }
        InvOp::Del => {
            item::del_item(&mut save, ch, cat, id, num);
            0
        }
        InvOp::Num => item::get_item_num(&save, ch, cat, id),
        InvOp::Slot => item::get_item_slot(&save, ch),
        InvOp::Addpl => {
            item::add_pl_item(&mut save, order(), cat, id, num);
            0
        }
        InvOp::Delpl => {
            item::del_pl_item(&mut save, cat, id, num);
            0
        }
        InvOp::Numpl => item::get_pl_item_num(&save, cat, id),
        InvOp::Slotpl => item::get_pl_item_slot(&save),
        InvOp::Consume => item::consume_item_list(&mut save, ch, (cat << 16) | (id & 0xffff)),
    };
    format!(
        "{{\"ret\":{},\"list\":\"{}\",\"pl\":\"{}\",\"imp\":\"{}\"}}",
        ret,
        hex_out(&save, list_at, 160),
        hex_out(&save, offset::PL_ITEM_LIST, 4 * STORAGE_SLOTS),
        hex_out(&save, offset::IMP_ITEM_LIST, KEY_ITEMS)
    )
}

/// The `ccEpitaphMsg(strs, pages)` call of an important item's use, as
/// Infection's addresses (the harness records the game's through
/// `volume.inf_of`): `epitaphStr00` .. `epitaphStrM3`, a parody table after
/// each normal one.
fn epitaph_table(item: i32, parody: bool) -> (u32, i32) {
    let (normal, parody_table, pages) = match item {
        42 => (0x0037_8270, 0x0037_8278, 2),
        43 => (0x0037_8280, 0x0037_8284, 1),
        44 => (0x0065_1a30, 0x0065_1a40, 3),
        45 => (0x0037_8288, 0x0037_8290, 2),
        46 => (0x0065_1a50, 0x0065_1a60, 3),
        48 => (0x0065_1a70, 0x0065_1a80, 3),
        68 => (0x0065_1a90, 0x0065_1aa0, 4),
        287 => (0x0065_1ab0, 0x0065_1ab0, 3),
        288 => (0x0065_1ac0, 0x0065_1ac0, 3),
        289 => (0x0065_1ad0, 0x0065_1ad0, 3),
        290 => (0x0037_8298, 0x0037_8298, 2),
        _ => (0, 0, 0),
    };
    (if parody { parody_table } else { normal }, pages)
}
