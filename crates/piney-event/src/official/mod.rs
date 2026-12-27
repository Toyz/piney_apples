//! The adapter for the game's own scripts: `short` arrays in the boot
//! executable, with tables of `{emode, name, text}` message records beside
//! them. Play does not read the executable: [`events`] parses a disc's scripts
//! from the text form the build wrote into its port data ([`EVENTS_FILE`],
//! [`events_text`]). [`load_iso`] reads them from a disc's executable for the
//! build and the checks, finding the tables through the code ([`locate()`]).
//! [`decode`] and [`encode`] convert to and from [`Script`] exactly, for every
//! script on the disc; the encoding is on `docs/engine/events.md`.

pub mod elf;
pub mod locate;

use piney_data::le::Le;
use piney_data::sound::number;
use piney_data::volume::PerVolume;
use piney_data::words::{Place, Room, Step, Words};
use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use crate::error::{Error, Result};
use crate::ir::{Block, Cond, CondKind, Event, GameText, MAX_BLOCKS, Message, Op, OpKind, Script, TagKind};
pub use elf::Executable;
pub use locate::{Dialect, Layout, locate};

// ---------------------------------------------------------------------------
// The code tables.

/// Execute's codes, as Infection numbers them (`tools/evscript.py ops`).
/// Codes 99, 168 and 169 depend on the volume ([`op_kind`]); 134's table
/// entry is the loop head, so it is not an instruction.
const OPS: &[(u16, OpKind)] = {
    use OpKind::*;
    &[
        (1, EndEvent),
        (2, SetBlock),
        (3, ClearBlock),
        (4, Repeatable),
        (5, Wait),
        (6, Message),
        (7, ClearAnswer),
        (8, Info),
        (9, InfoNow),
        (10, Stream),
        (11, Entry),
        (12, EntryMc),
        (13, Remove),
        (14, AddOperate),
        (15, DelOperate),
        (16, AddTarget),
        (17, DelTarget),
        (18, MenuBan),
        (19, MenuClear),
        (20, AddAreaCode),
        (21, DelAreaCode),
        (22, CamLookPos),
        (23, CamLookChar),
        (24, CamFollowChar),
        (25, CamLookMarker),
        (26, CamLookPosHalf),
        (27, CamLookCharHalf),
        (28, CamLookMarkerHalf),
        (29, CamPanPos),
        (30, CamPanChar),
        (31, CamPanFollow),
        (32, CamPanMarker),
        (33, CamOrbit),
        (34, CamOrbitMove),
        (35, CamOrbitTurn),
        (36, CamMode4),
        (37, TeachCamera1),
        (38, TeachCamera2),
        (39, TeachCamera3),
        (40, CamzSet),
        (41, CamzMove),
        (42, CamzSpeed),
        (43, CamzPoint),
        (44, CamzPath),
        (45, Radiator),
        (46, BossSmoke),
        (47, DeleteGimmick19),
        (48, Camera),
        (49, CameraEnd),
        (50, CameraEndReset),
        (51, NpcAct),
        (52, NpcWalkPos),
        (53, NpcWalkDir),
        (54, NpcWalkMarker),
        (55, NpcWalkChar),
        (56, NpcPutMarker),
        (57, NpcPut),
        (58, NpcTurn),
        (59, NpcFace),
        (60, PcAct),
        (61, PcWalkPos),
        (62, PcWalkDir),
        (63, PcWalkMarker),
        (64, PcWalkChar),
        (65, PcMode),
        (66, PcCommand),
        (67, PcPutMarker),
        (68, PartyPutMarker),
        (69, PartyPut),
        (70, PcPut),
        (71, PcTurn),
        (72, PcFace),
        (73, PcUseSkill),
        (74, EnemyPut),
        (75, AffectOn),
        (76, AffectOff),
        (77, PartyAdd),
        (78, PartyRemove),
        (79, MemberAdd),
        (80, MemberAddMsg),
        (81, CallOn),
        (82, CallOnLater),
        (83, CallOff),
        (84, CallLock),
        (85, CallUnlock),
        (86, ExpOn),
        (87, ExpOff),
        (88, SaveParty),
        (89, GateAdd),
        (90, GateAddMsg),
        (91, GateMark),
        (92, GateUnmark),
        (93, ItemAdd),
        (94, ItemAddMenu),
        (95, ItemDel),
        (96, GoldAdd),
        (97, Noise2),
        (98, Noise1),
        (100, Scene),
        (101, Mode),
        (102, WallpaperAdd),
        (103, BgmAdd),
        (104, BbsPost),
        (105, BbsRemove),
        (106, BbsPost7),
        (107, Mail),
        (108, MailVol),
        (109, MailMember),
        (110, MailRemove),
        (111, NewsAdd),
        (112, NewsRemove),
        (113, FrameRate),
        (114, Overlay),
        (115, Crisis),
        (116, SetPoint),
        (117, SetPos),
        (118, Area),
        (119, ClearOperate),
        (120, ClearAreaCode),
        (121, MapOn),
        (122, ShowMap),
        (123, RemoveTrap),
        (124, VirusCore),
        (125, TownMove),
        (126, DataDrain),
        (127, PrevRoom),
        (128, AreaBan),
        (129, AreaUnban),
        (130, Room),
        (131, RoomPoint),
        (132, Hold),
        (133, HoldEnd),
        (135, PcTint),
        (136, PcTintOff),
        (137, PirosColour),
        (138, StatusSet),
        (139, StatusAdd),
        (140, StatusSub),
        (141, Protect),
        (142, TalkNum),
        (143, RegistNpc16),
        (144, MarkerPos),
        (145, Fade),
        (146, FadeMore),
        (147, StaffRoll),
        (148, ClearCount),
        (149, Friendship),
        (150, Menu),
        (151, ConditionFxOn),
        (152, ConditionFxOff),
        (153, PlayerSkill),
        (154, TargetForbid),
        (155, LastTown),
        (156, NameEntry),
        (157, GateHackAnim),
        (158, OpenDoor),
        (159, CloseDoor),
        (160, Sound),
        (161, TransOff),
        (162, TransOn),
        (163, BattleReady),
        (164, PcRunPos),
        (165, AddOperateSf),
        (166, DelOperateSf),
        (167, DesktopItem),
    ]
};

/// CheckOpen's conditions: code `i + 1` is `CONDS[i]`.
const CONDS: &[CondKind] = {
    use CondKind::*;
    &[
        EventDone,
        BlockDone,
        Phase,
        GameStatus,
        InPoint,
        Scene,
        InTown,
        InField,
        InDungeon,
        Status,
        StatusRange,
        GateWords,
        TalkedTo,
        Operate,
        NearMarker,
        Answer,
        BbsRead,
        MailGot,
        Mail4,
        Mail5,
        Mail6,
        NewsRead,
        InParty,
        NotInParty,
        InPartyOf2,
        PartyOther,
        Callable,
        Present,
        Absent,
        NoActive,
        NoEntries,
        NoMenu,
        HasItem,
        Friendship,
        Pad,
        EnemyPp,
        Member,
        MemberSaved,
        Volume,
        InRoom,
    ]
};

/// SetCurrentOpen's tags: tag `i + 2` is `TAGS[i]` (0 and 1 set nothing).
const TAGS: &[TagKind] = {
    use TagKind::*;
    &[BlockDone, Phase, GameStatus, InPoint, Scene, InTown, InField, InDungeon, Status, StatusRange]
};

/// Infection's codes Japanese Vol. 1's interpreter has not: its own run on
/// without them, to its 156, Infection's 163 (INFJ main 0x001a18cc). Two that
/// remain do something else there: [`OLDER_OPS`].
const LATER_CODES: [i16; 7] = [46, 47, 82, 99, 109, 129, 152];

/// Infection's codes that Japanese Vol. 1 gives another instruction. 134 is a
/// hole in Infection's table, and 151 only shows the conditions again there.
const OLDER_OPS: [(i16, OpKind); 2] = [(134, OpKind::ClearConditions), (151, OpKind::RestoreConditions)];

/// The last of Infection's codes Japanese Vol. 1 has: `BattleReady`.
const LAST_OLDER_CODE: i16 = 163;

/// The first of Infection's codes Japanese Vol. 2 lacks.
const SECOND_CODES_END: i16 = 165;

/// Japanese Vol. 1's `code` as Infection numbers it.
fn from_older(code: i16) -> Option<i16> {
    let same = LATER_CODES.into_iter().fold(code, |c, later| if c >= later { c + 1 } else { c });
    (1..=LAST_OLDER_CODE).contains(&same).then_some(same)
}

/// Infection's `code` as Japanese Vol. 1 numbers it.
fn to_older(code: i16) -> Option<i16> {
    (code <= LAST_OLDER_CODE && !LATER_CODES.contains(&code))
        .then(|| code - LATER_CODES.iter().filter(|&&later| later < code).count() as i16)
}

/// The instruction a code stands for in `d`.
pub fn op_kind(d: Dialect, code: i16) -> Option<OpKind> {
    if d == Dialect::InfectionJp {
        let code = from_older(code)?;
        let own = OLDER_OPS.iter().find(|&&(c, _)| c == code).map(|&(_, k)| k);
        return own.or_else(|| op_kind(Dialect::Infection, code));
    }
    match (code, d) {
        (SECOND_CODES_END.., Dialect::MutationJp) => None,
        (99, Dialect::MutationJp | Dialect::Infection | Dialect::OutbreakJp) => Some(OpKind::Noise3),
        (99, _) => Some(OpKind::Noise),
        (168, Dialect::Infection) => None,
        (168, _) => Some(OpKind::GruntyMail),
        (169, Dialect::Outbreak | Dialect::Quarantine) => Some(OpKind::EndingKanji),
        _ => OPS.iter().find(|(c, _)| *c as i16 == code).map(|&(_, k)| k),
    }
}

/// The code for an instruction in `d`, if that volume has it.
pub fn op_code(d: Dialect, k: OpKind) -> Option<i16> {
    let older = OLDER_OPS.iter().find(|&&(_, own)| own == k).map(|&(c, _)| c);
    if d == Dialect::InfectionJp {
        let code = older.or_else(|| op_code(Dialect::Infection, k))?;
        return to_older(code).filter(|&c| op_kind(d, c) == Some(k));
    }
    let first = matches!(d, Dialect::MutationJp | Dialect::Infection);
    let plain = first || d == Dialect::OutbreakJp;
    match k {
        OpKind::Noise3 => plain.then_some(99),
        OpKind::Noise => (!plain).then_some(99),
        OpKind::GruntyMail => (!first).then_some(168),
        OpKind::EndingKanji => matches!(d, Dialect::Outbreak | Dialect::Quarantine).then_some(169),
        _ => OPS.iter().find(|(_, x)| *x == k).map(|&(c, _)| c as i16).filter(|&c| op_kind(d, c) == Some(k)),
    }
}

/// The last operands `d`'s own instruction does not take, as the values it acts
/// by: Japanese Vol. 1's `entry_mc` always opens one circle (INFJ main
/// 0x001adbf0).
fn implied(d: Dialect, k: OpKind) -> &'static [i16] {
    match (d, k) {
        (Dialect::InfectionJp, OpKind::EntryMc) => &[1],
        _ => &[],
    }
}

/// `sound`'s command that plays the sound effect its next operand numbers.
const PLAY_SE: i16 = 4;

/// The instruction with `d`'s own sound effect number as the engine's
/// (`piney_data::sound::number`).
fn from_own_sound(d: Dialect, op: Op) -> Op {
    match op {
        Op::Sound { cmd: PLAY_SE, p0, p1, p2 } => {
            Op::Sound { cmd: PLAY_SE, p0: number::from_own(d.disc(), p0.into()) as i16, p1, p2 }
        }
        op => op,
    }
}

/// [`from_own_sound`] undone.
fn to_own_sound(d: Dialect, op: &Op) -> Result<Op> {
    match *op {
        Op::Sound { cmd: PLAY_SE, p0, p1, p2 } => {
            let own = number::to_own(d.disc(), p0.into())
                .ok_or_else(|| Error::format(format!("sound effect {p0} does not exist in {d:?}")))?;
            Ok(Op::Sound { cmd: PLAY_SE, p0: own as i16, p1, p2 })
        }
        _ => Ok(*op),
    }
}

/// The conditions `d` has: Japanese Vol. 1 lacks the last two, the volume
/// and the room (INFJ main 0x001a01a0).
fn conds(d: Dialect) -> &'static [CondKind] {
    if d == Dialect::InfectionJp { &CONDS[..CONDS.len() - 2] } else { CONDS }
}

pub fn cond_kind(d: Dialect, code: i16) -> Option<CondKind> {
    usize::try_from(code).ok().and_then(|c| c.checked_sub(1)).and_then(|i| conds(d).get(i)).copied()
}

pub fn cond_code(d: Dialect, k: CondKind) -> Option<i16> {
    conds(d).iter().position(|&x| x == k).map(|i| i as i16 + 1)
}

pub fn tag_kind(code: i16) -> Option<TagKind> {
    usize::try_from(code).ok().and_then(|c| c.checked_sub(2)).and_then(|i| TAGS.get(i)).copied()
}

pub fn tag_code(k: TagKind) -> i16 {
    TAGS.iter().position(|&x| x == k).unwrap() as i16 + 2
}

// ---------------------------------------------------------------------------
// Decoding and encoding.

const END: i16 = -1;
const CURRENT: i16 = -2;

#[derive(Clone)]
struct Reader<'a> {
    d: Dialect,
    s: &'a [i16],
    pos: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[i16]> {
        let at = self.pos;
        let got = self.s.get(at..at + n).ok_or(Error::Short { at, msg: "runs past the end".into() })?;
        self.pos += n;
        Ok(got)
    }
    fn one(&mut self) -> Result<i16> {
        Ok(self.take(1)?[0])
    }
    fn peek(&self) -> Result<i16> {
        self.s.get(self.pos).copied().ok_or(Error::Short { at: self.pos, msg: "runs past the end".into() })
    }
    fn err<T>(&self, at: usize, msg: String) -> Result<T> {
        Err(Error::Short { at, msg })
    }

    fn conds(&mut self) -> Result<Vec<Cond>> {
        let mut out = Vec::new();
        loop {
            let at = self.pos;
            let code = self.one()?;
            if code == 0 {
                return Ok(out);
            }
            let Some(k) = cond_kind(self.d, code) else { return self.err(at, format!("condition {code} has no case")) };
            let args = self.take(k.arity())?;
            out.push(k.build(args).unwrap());
        }
    }
}

/// A script from the start of its array. Returns the script and the number
/// of shorts it takes, up to and including the -1.
pub fn decode(d: Dialect, shorts: &[i16]) -> Result<(Script, usize)> {
    let mut r = Reader { d, s: shorts, pos: 0 };
    let mut script = Script { open: r.conds()?, blocks: Vec::new() };
    for _ in 0..MAX_BLOCKS {
        if r.peek()? == END {
            return Ok((script, r.pos + 1));
        }
        let mut b = Block::default();
        while r.peek()? == CURRENT {
            let at = r.pos;
            let tag = r.take(2)?[1];
            let Some(k) = tag_kind(tag) else { return r.err(at, format!("setting {tag} is not decoded")) };
            let args = r.take(k.arity())?;
            b.tags.push(k.build(args).unwrap());
        }
        b.conds = r.conds()?;
        loop {
            let at = r.pos;
            let code = r.one()?;
            if code == 0 {
                break;
            }
            let Some(k) = op_kind(d, code) else { return r.err(at, format!("instruction {code} has no case")) };
            let implied = implied(d, k);
            let args = [r.take(k.arity() - implied.len())?, implied].concat();
            b.ops.push(from_own_sound(d, k.build(&args).unwrap()));
        }
        script.blocks.push(b);
    }
    if r.peek()? == END {
        return Ok((script, r.pos + 1));
    }
    r.err(r.pos, format!("no -1 after {MAX_BLOCKS} blocks"))
}

/// The game's shorts for a script.
pub fn encode(d: Dialect, s: &Script) -> Result<Vec<i16>> {
    if s.blocks.len() > MAX_BLOCKS {
        return Err(Error::format(format!("{} blocks; the game walks at most {MAX_BLOCKS}", s.blocks.len())));
    }
    let mut out = Vec::new();
    let conds = |out: &mut Vec<i16>, cs: &[Cond]| -> Result<()> {
        for c in cs {
            let code = cond_code(d, c.kind())
                .ok_or_else(|| Error::format(format!("the condition {} does not exist in {d:?}", c.name())))?;
            out.push(code);
            out.extend(c.args());
        }
        out.push(0);
        Ok(())
    };
    conds(&mut out, &s.open)?;
    for b in &s.blocks {
        for t in &b.tags {
            out.push(CURRENT);
            out.push(tag_code(t.kind()));
            out.extend(t.args());
        }
        conds(&mut out, &b.conds)?;
        for o in &b.ops {
            let code =
                op_code(d, o.kind()).ok_or_else(|| Error::format(format!("{} does not exist in {d:?}", o.name())))?;
            let args = to_own_sound(d, o)?.args();
            let own = args.strip_suffix(implied(d, o.kind())).ok_or_else(|| {
                Error::format(format!("{} always ends with {:?} in {d:?}", o.name(), implied(d, o.kind())))
            })?;
            out.push(code);
            out.extend(own);
        }
        out.push(0);
    }
    out.push(END);
    Ok(out)
}

// ---------------------------------------------------------------------------
// Reading the tables.

/// One script as it sits in the executable.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RawScript {
    pub event: u16,
    pub va: u32,
    /// The array up to the next script or table, less trailing zero padding.
    pub shorts: Vec<i16>,
    pub label: GameText,
}

/// The ten `ccEvTbl` group arrays: (group, array address).
fn groups(exe: &Executable, table: u32) -> Vec<(u16, u32)> {
    (0..10u16).filter_map(|g| exe.u32(table + 4 * g as u32).filter(|&a| a != 0).map(|a| (g, a))).collect()
}

/// Every script in `eventTbl`, by event number.
pub fn raw_scripts(exe: &Executable, layout: &Layout) -> Vec<RawScript> {
    let mut entries = Vec::new();
    for (g, base) in groups(exe, layout.event_tbl) {
        for i in 0..50u16 {
            let (Some(script), Some(label)) = (exe.u32(base + 8 * i as u32), exe.u32(base + 8 * i as u32 + 4)) else {
                continue;
            };
            if script != 0 {
                entries.push((50 * g + i, script, label));
            }
        }
    }
    let mut starts: BTreeSet<u32> = entries.iter().map(|e| e.1).collect();
    starts.insert(layout.event_tbl);
    starts.extend(groups(exe, layout.event_tbl).iter().map(|g| g.1));
    let mut out = Vec::new();
    for (event, va, label) in entries {
        let end = starts.range(va + 1..).next().copied().unwrap_or(va + 0x10000);
        let Some(bytes) = exe.read(va, (end - va) as usize) else { continue };
        let mut shorts: Vec<i16> = bytes.le_iter::<i16>().collect();
        while shorts.last() == Some(&0) {
            shorts.pop();
        }
        let label = if label != 0 { exe.cstr(label, 512).unwrap_or_default() } else { Vec::new() };
        out.push(RawScript { event, va, shorts, label: GameText(label) });
    }
    out.sort_by_key(|r| r.event);
    out
}

/// Message arrays are measured the way `tools/evscript.py` does: an array
/// runs to the next array or table of either message table, less trailing
/// all-zero records.
#[derive(Clone)]
pub struct MessageTables<'a> {
    exe: &'a Executable,
    normal: u32,
    parody: u32,
    starts: Vec<u32>,
}

const RECORD: u32 = 12;

impl<'a> MessageTables<'a> {
    pub fn new(exe: &'a Executable, layout: &Layout) -> Self {
        let mut starts = BTreeSet::new();
        for t in [layout.msg_tbl, layout.msg_tbl_parody] {
            starts.insert(t);
            for (_, grp) in groups(exe, t) {
                starts.insert(grp);
                for i in 0..50 {
                    if let Some(a) = exe.u32(grp + 4 * i).filter(|&a| a != 0) {
                        starts.insert(a);
                    }
                }
            }
        }
        MessageTables {
            exe,
            normal: layout.msg_tbl,
            parody: layout.msg_tbl_parody,
            starts: starts.into_iter().collect(),
        }
    }

    fn count(&self, va: u32) -> u32 {
        let i = self.starts.partition_point(|&s| s <= va);
        let end = self.starts.get(i).copied().unwrap_or(va + RECORD * 256);
        let mut n = (end - va) / RECORD;
        while n > 0 && self.exe.read(va + RECORD * (n - 1), RECORD as usize).is_none_or(|r| r.iter().all(|&b| b == 0)) {
            n -= 1;
        }
        n
    }

    /// `evMsgTbl[event / 50][event % 50]`, or the Parody Mode table's.
    pub fn messages(&self, event: u16, parody: bool) -> Vec<Message> {
        let exe = self.exe;
        let table = if parody { self.parody } else { self.normal };
        let Some(grp) = exe.u32(table + 4 * (event / 50) as u32).filter(|&g| g != 0) else { return Vec::new() };
        let Some(base) = exe.u32(grp + 4 * (event % 50) as u32).filter(|&b| b != 0) else { return Vec::new() };
        (0..self.count(base))
            .filter_map(|k| {
                let r = exe.read(base + RECORD * k, RECORD as usize)?;
                let mode = r.read_le::<i32>(0);
                let name = r.read_le::<u32>(4);
                let text = r.read_le::<u32>(8);
                let name = (name != 0).then(|| GameText(exe.cstr(name, 128).unwrap_or_default()));
                let mut lines: Vec<GameText> =
                    if text != 0 { (0..3).map(|j| GameText(split_line(exe, text, j))).collect() } else { Vec::new() };
                while lines.last().is_some_and(|l| l.0.is_empty()) {
                    lines.pop();
                }
                Some(Message { mode, name, lines })
            })
            .collect()
    }
}

/// `ccKanjiStrSeparate(text, k)`: skip `k` NUL-ended lines, where a byte
/// below 0x20 or above 0x7f takes the byte after it along.
fn split_line(exe: &Executable, text: u32, k: u32) -> Vec<u8> {
    let mut va = text;
    for _ in 0..k {
        loop {
            let Some(c) = exe.read(va, 1).map(|b| b[0]) else { return Vec::new() };
            if c == 0 {
                va += 1;
                break;
            }
            va += if (0x20..0x80).contains(&c) { 1 } else { 2 };
        }
    }
    exe.cstr(va, 256).unwrap_or_default()
}

/// Every event of an executable: decoded scripts, labels, both message
/// tables.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Official {
    pub layout: Layout,
    pub events: Vec<Event>,
}

pub fn load(exe: &Executable) -> Result<Official> {
    let layout = locate(exe)?;
    let msgs = MessageTables::new(exe, &layout);
    let mut events = Vec::new();
    for raw in raw_scripts(exe, &layout) {
        let (script, _) = decode(layout.dialect, &raw.shorts)
            .map_err(|e| Error::Format(format!("event {} at 0x{:08x}: {e}", raw.event, raw.va)))?;
        events.push(Event {
            number: raw.event,
            label: raw.label,
            script,
            messages: msgs.messages(raw.event, false),
            parody: msgs.messages(raw.event, true),
        });
    }
    Ok(Official { layout, events })
}

/// The boot executable named by `SYSTEM.CNF` (`BOOT2 = cdrom0:\SLUS_202.67;1`).
pub fn boot_executable(iso: &mut piney_data::iso::Iso) -> Result<Executable> {
    let cnf = iso.read_path("SYSTEM.CNF")?;
    let cnf = String::from_utf8_lossy(&cnf);
    let path = cnf
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once('=')?;
            (k.trim() == "BOOT2").then(|| v.trim().to_string())
        })
        .ok_or_else(|| Error::Format("SYSTEM.CNF has no BOOT2".into()))?;
    let name = path.rsplit(['\\', ':']).next().unwrap_or(&path);
    let name = name.split(';').next().unwrap_or(name);
    Executable::parse(iso.read_path(name)?)
}

/// Every event on a disc image, read from its executable (the generator's
/// and the checks' path; the port uses [`events`]).
pub fn load_iso(iso: &mut piney_data::iso::Iso) -> Result<Official> {
    load(&boot_executable(iso)?)
}

/// The port's file of a disc's scripts and messages, in the text form.
pub const EVENTS_FILE: &str = "PINEY/EVENTS.EVS";

/// The text form of a volume's events, as the build writes
/// [`EVENTS_FILE`]: a comment line, then every event.
pub fn events_text(v: piney_data::volume::Volume, events: &[Event]) -> String {
    let mut s = format!(
        "# {} {}: the event scripts and messages, read from the disc by piney-build.\n",
        v.title(),
        v.executable()
    );
    for e in events {
        s.push_str(&crate::text::print_event(e));
    }
    s
}

/// Each volume's events once read ([`events`]); a read that failed is not
/// kept, so the next call tries again.
static PARSED: PerVolume<OnceLock<Arc<[Event]>>> = PerVolume::new([const { OnceLock::new() }; 8]);

/// Every event of the disc's volume, from its port data ([`EVENTS_FILE`]);
/// a disc without it (a tool's or a check's image) from its executable.
/// Read once a run; later calls share it.
pub fn events(iso: &mut piney_data::iso::Iso) -> Result<Arc<[Event]>> {
    let v = iso.volume()?;
    let slot = &PARSED[v];
    if let Some(read) = slot.get() {
        return Ok(read.clone());
    }
    let mut read = read_events(iso)?;
    if let Some(words) = piney_data::words::of(v) {
        said(&mut read, &*words);
    }
    Ok(slot.get_or_init(|| read.into()).clone())
}

/// The messages of `events` said in `words`: a speaker's name, and the lines
/// of a message, which its window has room for three of.
pub fn said(events: &mut [Event], words: &dyn Words) {
    for e in events {
        for (table, messages) in [("messages", &mut e.messages), ("parody", &mut e.parody)] {
            for (n, m) in messages.iter_mut().enumerate() {
                let say = |field, room, bytes: &[u8]| {
                    let place = [Step::Name("event"), Step::Row(e.number.into()), Step::Name(table), Step::Row(n)];
                    let text = crate::text::read(bytes).filter(|t| !t.trim().is_empty())?;
                    crate::text::write(&words.say(&Place([&place[..], &[Step::Name(field)]].concat()), room, &text)?)
                };
                if let Some(name) = &mut m.name
                    && let Some(own) = say("name", Room::Line, &name.0)
                {
                    name.0 = own;
                }
                let lines: Vec<&[u8]> = m.lines.iter().map(GameText::as_bytes).collect();
                if let Some(own) = say("lines", Room::Lines(3), &lines.join(&b'\n')) {
                    m.lines = own.split(|&b| b == b'\n').take(3).map(|l| GameText(l.to_vec())).collect();
                }
            }
        }
    }
}

/// [`events`]' read, not kept: the disc's [`EVENTS_FILE`], else its
/// executable's scripts (for a reader that wants them once, such as the
/// player's reference).
pub fn read_events(iso: &mut piney_data::iso::Iso) -> Result<Vec<Event>> {
    let v = iso.volume()?;
    match iso.read_path(EVENTS_FILE) {
        Ok(bytes) => String::from_utf8(bytes)
            .map_err(|e| e.to_string())
            .and_then(|t| crate::text::parse_events(&t).map_err(|e| e.to_string()))
            .map_err(|e| Error::Format(format!("{v}'s {EVENTS_FILE}: {e}"))),
        Err(_) => Ok(load_iso(iso).map_err(|e| Error::Format(format!("{v}'s scripts: {e}")))?.events),
    }
}

/// A volume's events as [`events`] read them earlier this run.
pub fn events_of(v: piney_data::volume::Volume) -> Result<Arc<[Event]>> {
    PARSED[v].get().cloned().ok_or_else(|| Error::Format(format!("{v}'s scripts are not read yet")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Japanese Vol. 2's 164 codes are Infection's; it lacks 165 to 167.
    #[test]
    fn the_second_volumes_codes_stop_early() {
        for code in 0..=170 {
            let want = op_kind(Dialect::Infection, code).filter(|_| code < 165);
            assert_eq!(op_kind(Dialect::MutationJp, code), want, "{code}");
        }
    }

    #[test]
    fn code_tables_cover_every_kind() {
        for &k in OpKind::ALL {
            let codes = Dialect::ALL.map(|d| (d, op_code(d, k)));
            assert!(codes.iter().any(|(_, c)| c.is_some()), "{k:?} has no code");
            for (d, c) in codes {
                assert!(c.is_none_or(|c| op_kind(d, c) == Some(k)), "{k:?} in {d:?}");
            }
        }
        assert_eq!(OPS.len(), 165);
        for d in Dialect::ALL {
            for &k in CondKind::ALL {
                assert!(cond_code(d, k).is_none_or(|c| cond_kind(d, c) == Some(k)), "{k:?} in {d:?}");
            }
        }
        assert_eq!(cond_code(Dialect::Infection, CondKind::InRoom), Some(40));
        assert_eq!(cond_code(Dialect::InfectionJp, CondKind::InRoom), None);
        assert_eq!(tag_code(TagKind::StatusRange), 11);
        for &k in TagKind::ALL {
            assert_eq!(tag_kind(tag_code(k)), Some(k));
        }
    }

    /// Japanese Vol. 1's 156 codes: each has an instruction, and one alone.
    #[test]
    fn the_older_codes_run_on() {
        let d = Dialect::InfectionJp;
        for code in 1..=156 {
            let k = op_kind(d, code).unwrap_or_else(|| panic!("no instruction {code}"));
            assert_eq!(op_code(d, k), Some(code), "{k:?}");
        }
        assert_eq!((op_kind(d, 0), op_kind(d, 157)), (None, None));
        for (code, k) in [
            (45, OpKind::Radiator),
            (46, OpKind::Camera),
            (81, OpKind::CallLock),
            (128, OpKind::ClearConditions),
            (145, OpKind::RestoreConditions),
            (146, OpKind::PlayerSkill),
            (156, OpKind::BattleReady),
        ] {
            assert_eq!(op_kind(d, code), Some(k), "{code}");
        }
    }

    #[test]
    fn decode_encode_small() {
        let s = [1, 0, 4, 2, 0, -2, 3, 0, 0, 0, 113, 2, 6, 1, 0, -1];
        let (script, n) = decode(Dialect::Infection, &s).unwrap();
        assert_eq!(n, s.len());
        assert_eq!(encode(Dialect::Infection, &script).unwrap(), s);
        assert!(decode(Dialect::Infection, &[0, 134, 0, -1]).is_err());
    }
}
