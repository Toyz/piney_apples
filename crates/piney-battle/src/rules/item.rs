//! Items (`useitem.cpp`, gcmn 0x0057a6d0-0x0057c5e4): what using an item does
//! ([`use_item_request`], `ccUseItemRequest`), which items the menu offers
//! ([`item_useful`], [`skill_useful`]), the skill an item casts
//! ([`item_skill_request`]) and the save's item lists. `ccUseItemRequest` is
//! one blocking call in the game; the port applies its rules to the [`Scene`]
//! and the [`ItemEnv`] and returns the rest as a script of [`Step`]s in the
//! game's order (waits included), which a runtime plays frame by frame. What
//! each category does is in docs/engine/battle.md ("Items").

use piney_data::field::ee;
use piney_data::save::SaveData;
pub use piney_data::save::bag::{
    CategoryOrder, add_item, add_pl_item, category_order, consume_item_list, del_item, del_pl_item, get_item_num,
    get_item_slot, get_pl_item_num, get_pl_item_slot, stack_num,
};
use piney_data::volume::Revision;

use crate::chara::{Body, Char};
use crate::event::{Event, Who};
use crate::heal::{self, Origin};
use crate::param::{cond, elm, ty};
use crate::rand::Rng;
use crate::rules::exp::Party;
use crate::rules::flow::stype::ITEM_CAST;
use crate::rules::skill::{self, Request, SkillCall};
use crate::scene::Scene;
use crate::tables::Tables;

/// The item categories, the code's high half.
pub mod category {
    /// Recovery: potions, cures, the bloods (buffs), the souls (SP), wine.
    pub const RECOVERY: i32 = 10;
    /// Spell scrolls: attack, condition and summon spells.
    pub const SPELL: i32 = 11;
    /// Books that raise a stat for good.
    pub const BOOK: i32 = 12;
    /// Tools: the trap wire, the gate-out ocarina, the map orb.
    pub const TOOL: i32 = 13;
    /// Trade items.
    pub const TRADE: i32 = 14;
    /// Important items, the player's alone, counted in `impItemList`.
    pub const IMPORTANT: i32 = 15;
}

/// Where `BuyMenu`'s count of a shop's stock stops: at a code of 0 or
/// below on Infection (`blez`, INF gcmn 0x005565a8); from Mutation on only
/// below 0 (`bltz`, MUT 0x00575728, OUT 0x0057141c, QUA 0x00463d5c), so
/// item 0 of category 0 (Quarantine's weapon shop opens with it) is sold.
pub fn stock_end(v: piney_data::volume::Volume) -> fn(i32) -> bool {
    if v.later() { |c| c < 0 } else { |c| c <= 0 }
}

/// Whether `PcMenu` (gcmn 0x00541e90) gives PC `id` Talk and a line at
/// random: the walking PCs 30-65, and from Mutation on (MUT gcmn
/// 0x00560bf4) PCs 120 and 121 and the four sign PCs (180-183).
pub fn pc_talks(v: piney_data::volume::Volume, id: i32) -> bool {
    (30..66).contains(&id) || (v.later() && matches!(id, 120 | 121 | 180..=183))
}

/// Whether `PcMenu` shows PC `id` both its rows, Talk and Trade: the
/// trading PCs 66-79 and those [`pc_talks`] names; anyone else gets one
/// row, Talk.
pub fn pc_trades(v: piney_data::volume::Volume, id: i32) -> bool {
    (66..80).contains(&id) || pc_talks(v, id)
}

/// A PC's row of `npcTradeList` and `npcTradeRateTbl` by its id
/// (`TradeMenu`): the grown Grunties 145-153 rows 36-44, from Mutation on
/// the six NPCs of `ext::NPC_TRADE_CODES` rows 48-53 (MUT main
/// 0x0017aa60, the same in Outbreak and Quarantine), anyone else `id -
/// 30`. Ids 66-79 are the trading PCs, whose lists are `tpcTradeList`'s.
pub fn npc_trade_row(v: piney_data::volume::Volume, id: i32) -> i32 {
    use piney_data::save::ext::NPC_TRADE_CODES;
    if (145..154).contains(&id) {
        return id - 109;
    }
    match NPC_TRADE_CODES.iter().position(|&c| c == id) {
        Some(k) if v.later() => 48 + k as i32,
        _ => id - 30,
    }
}

/// Which of a trade rate row's 14 rates (`spcTradeRateTbl`,
/// `npcTradeRateTbl`, the gift rates) `ccGetItemTradeRate` (main
/// 0x00178fb0) reads for an item of category `cat`, `class` the
/// equipment's weight class (+0x38): items 10-14 the first five, armour
/// of class 1-3 the next three, the six weapons the last six; None for
/// the rest, which rate 10.
pub fn trade_rate_slot(cat: i32, class: i32) -> Option<usize> {
    let k = match (cat, class) {
        (10..=14, _) => cat - 10,
        (6..=9, 1..=3) => 4 + class,
        (0..=5, _) => 8 + cat,
        _ => return None,
    };
    usize::try_from(k).ok()
}

/// What a wanted gift is worth to the member (`PresentMenu` proccess 6).
pub const GIFT_WANTED: i32 = 50_000;

/// How `PresentMenu` weighs a gift: Infection by its price at the
/// member's rate alone (proccess 6, INF gcmn 0x00554920), with one wanted
/// gift written in its code; from Mutation on against what the member
/// has, with a table of wanted gifts (MUT gcmn 0x00573660).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GiftRule {
    Price,
    Weighed,
}

impl GiftRule {
    pub fn of(v: piney_data::volume::Volume) -> GiftRule {
        if v.after_inf() { GiftRule::Weighed } else { GiftRule::Price }
    }
}

/// Infection's one wanted gift, member 1's item 14 10 (its code compares
/// the three).
pub const INF_GIFT_WANTED: (i32, i32, i32) = (1, 14, 10);

/// Whether member `sid` wants item (`cat`, `id`) as a gift: Infection's
/// one, or from Mutation on an entry of `gift_wants[sid - 1]` (any entry,
/// the blank ones too: the code compares category and id alone).
pub fn gift_wanted(v: piney_data::volume::Volume, sid: i32, cat: i32, id: i32) -> bool {
    match GiftRule::of(v) {
        GiftRule::Price => (sid, cat, id) == INF_GIFT_WANTED,
        GiftRule::Weighed => usize::try_from(sid - 1)
            .ok()
            .and_then(|r| piney_data::tables::fieldui::of(v).gift_wants.get(r))
            .is_some_and(|w| w.iter().any(|e| i32::from(e.category) == cat && i32::from(e.id) == id)),
    }
}

/// The runtime's globals the item code reads text from (main): each is a
/// `char *` to a `ccKanjiStrSeparate` list. `statusUpStr` holds "up",
/// "down" and the stat names a book's message is made of (see
/// [`Info::StatusUp`]); the others are one message each.
pub const STATUS_UP_STR: u32 = 0x0037_7e74;
pub const TRAP_DISCHARGE_STR: u32 = 0x0037_7e78;
pub const SHOW_MAP_INFO: u32 = 0x0037_7e70;
pub const INSTALL_WARN_STR: u32 = 0x0037_7e80;
pub const EPITAPH_STR_0X: u32 = 0x0037_7e94;
/// The full stop a book's message ends with (gcmn 0x006e1fb8).
pub const STATUS_UP_STOP: u32 = 0x006e_1fb8;

/// `ccCheckItemUseful(category, id)` (gcmn 0x0057a6d0): how the item menu
/// uses an item: 0 never, 1 on a target chosen next (`TargetMenu`), 2 at
/// once, on the player. Recovery items and spells take a target, as the trap
/// wire (tool 0) does; books and the other tools are used at once; trade
/// items never; of the important items those [`use_item_request`] acts on
/// (Japan's Vol. 1 has no notes 68 and 287-290).
pub fn item_useful(volume: piney_data::volume::Volume, category: i32, id: i32) -> i32 {
    match category {
        category::RECOVERY | category::SPELL => 1,
        category::BOOK => 2,
        category::TOOL => {
            if id == 0 {
                1
            } else {
                2
            }
        }
        category::IMPORTANT => match id {
            68 | 287..=290 if volume.first() => 0,
            42..=49 | 60 | 61 | 68 | 69 | 273..=280 | 287..=290 => 2,
            _ => 0,
        },
        _ => 0,
    }
}

/// A character on the targeting list `ccCheckSkillUseful` walks
/// (`cmndSortRoot`, linked through `ccChar.cmndSort`, nearest first), with
/// what the runtime keeps for it: `cmndDist` (float bits, its distance
/// from the player) and whether it is in the camera's view
/// (`ccCheckCameraDeg(pos, 5120)`, main 0x001da710).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SortEntry {
    pub ch: usize,
    pub dist: u32,
    pub in_view: bool,
}

/// `ccCheckSkillUseful(sid)` (gcmn 0x0057a890): whether the skill (or an
/// item's skill) has anyone to use it on, which the skill and item menus show:
/// a party member for a party skill (a fallen one for Resurrect, 180), else
/// someone of its target type alive, in view and in range; the drain skills
/// (2-5) need a broken protect gauge, and from Mutation on the bracelet on
/// (`drain_off`). An id below 1 or past the skill table has no use.
pub fn skill_useful(t: &Tables, scene: &Scene, party: &Party, sorted: &[SortEntry], sid: i32, drain_off: bool) -> bool {
    if sid <= 0 {
        return false;
    }
    let Some(sk) = t.skill(sid) else { return false };
    if sk.target_type & 3 != 0 {
        return party.members.iter().flatten().any(|&m| {
            let d = scene.chars[m].cond[cond::DEAD];
            t.skill_like(sid) != skill::RESURRECT || (d != 0 && d != 5)
        });
    }
    for e in sorted {
        let ch = &scene.chars[e.ch];
        let base = ch.base();
        if sk.target_type & base.ty == 0
            || !ee::le(e.dist, ee::add(sk.trigger_range, base.width))
            || ch.cond[cond::DEAD] != 0
            || !e.in_view
        {
            continue;
        }
        if !(2..=5).contains(&sid) {
            return true;
        }
        if drain_off && t.volume.later() {
            continue;
        }
        if base.ty & ty::FOE == 0 {
            return true;
        }
        if scene.param(e.ch).map_or(0, |p| p.pp_count) != 0 {
            return true;
        }
    }
    false
}

/// A skill an item starts: `_ccSkillRequest(cp, tp, sid, stype)` through
/// `ccItemSkillRequest` (gcmn 0x00572790), `ccItemSkillRequestParam`
/// (0x005727d0) or `ccItemSkillCompel` (0x00572730).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ItemSkill {
    pub sid: i32,
    /// 1: the item's effect on the target alone; 2: cast through the user.
    pub stype: i32,
    /// `ccSkill.param` (+0x2c), the heal of skill 295, when the request
    /// set it.
    pub param: Option<i32>,
    /// `ccSkill`'s compel bit (byte 13 bit 1), which only
    /// `ccItemSkillCompel` sets.
    pub compel: bool,
    /// What `_ccSkillRequest` did; None when it made no skill (sid 0).
    pub request: Option<Request>,
}

fn item_skill(
    t: &Tables,
    scene: &mut Scene,
    call: SkillCall,
    running_attack: bool,
    rng: &mut dyn Rng,
) -> Option<ItemSkill> {
    if call.sid == -1 {
        return None;
    }
    let request = skill::request(t, scene, call, running_attack, rng);
    // Cast through the user, `_ccSkillRequest` also sets its `targetChar`
    // (+0x78) to `tp` (gcmn 0x00572b80): the act that casts (Kite's
    // AnimCtrl, 0x005995c0) waits on it, and the skill on the act's end.
    if call.stype == ITEM_CAST && request.is_some() {
        scene.chars[call.cp].target_char = call.tp;
    }
    Some(ItemSkill { sid: call.sid, stype: i32::from(call.stype), param: None, compel: false, request })
}

/// `ccItemSkillRequest(cp, tp, sid, flag)` (gcmn 0x00572790): an item's
/// skill, on the target alone (`flag` 0, stype 1) or cast through `cp`
/// (stype 2), as [`SkillCall::item`] makes the call. None for sid -1 (an
/// item with no skill). `running_attack` is whether `cp` has a normal
/// attack running (see [`skill::request`]).
pub fn item_skill_request(
    t: &Tables,
    scene: &mut Scene,
    call: SkillCall,
    running_attack: bool,
    rng: &mut dyn Rng,
) -> Option<ItemSkill> {
    item_skill(t, scene, call, running_attack, rng)
}

/// `ccItemSkillRequestParam(cp, tp, sid, param, flag)` (gcmn
/// 0x005727d0): the same, the new skill's `param` set (the Recovery
/// Drink's heal).
pub fn item_skill_request_param(
    t: &Tables,
    scene: &mut Scene,
    call: SkillCall,
    param: i32,
    running_attack: bool,
    rng: &mut dyn Rng,
) -> Option<ItemSkill> {
    let mut s = item_skill(t, scene, call, running_attack, rng)?;
    if s.request.is_some() {
        s.param = Some(param);
    }
    Some(s)
}

/// `ccItemSkillCompel(cp, tp, sid, flag)` (gcmn 0x00572730): the same, the
/// new skill marked compelled (bosses and events use it). Japan's Vol. 1
/// has no such mark: they call `ccItemSkillRequest`.
pub fn item_skill_compel(
    t: &Tables,
    scene: &mut Scene,
    call: SkillCall,
    running_attack: bool,
    rng: &mut dyn Rng,
) -> Option<ItemSkill> {
    let mut s = item_skill(t, scene, call, running_attack, rng)?;
    s.compel = s.request.is_some() && t.volume.revision() != Revision::InfJp;
    Some(s)
}

/// The globals and runtime state `ccUseItemRequest` reads and writes
/// besides the characters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ItemEnv {
    /// The player (`plw.pw`, gcmn 0x00730300), by scene index.
    pub player: Option<usize>,
    /// `ccPartyManager` (gcmn 0x00730310).
    pub party: Party,
    /// The player's `ccSpcChar.pauseSW`: set while the player uses an item.
    pub player_pause: bool,
    /// `plw.pauseSW` (gcmn 0x007302e0 bit 0).
    pub plw_pause: bool,
    /// `dneFlag` (main 0x00378cd8): set by the gate-out ocarina.
    pub dne_flag: i32,
    /// `saveData.parodyFlag` (+0x842b): the epitaphs' other texts.
    pub parody: bool,
    /// The player's `ccSpcChar::CheckControlMode()`.
    pub control_mode: i32,
    /// The player's `ccSpcChar::CheckSysMsgID()`.
    pub sys_msg_id: u16,
    /// Whether the user has a normal attack running (`_ccSkillRequest`).
    pub running_attack: bool,
    /// `ccPgAdultCheck` for the server's three pens: the kinds of the grown
    /// Grunties, of which Japan's Vol. 1 calls one here.
    pub grunties: [Option<i32>; 3],
}

/// The Grunty the flute brings when the pens decide: the first grown one
/// from a pen at random (`roll`, a `rand()`) on.
pub fn grunty_called(grunties: &[Option<i32>; 3], roll: i32) -> Option<i32> {
    let first = roll.rem_euclid(3) as usize;
    (0..3).find_map(|k| grunties[(first + k) % 3].filter(|&n| n >= 0))
}

/// A message `ccMessage::OpenInfo` shows, by where its text comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Info {
    /// A book's: `statusUpStr` piece `stat` (the stat's name), piece 0
    /// ("up") or, for a negative amount, 1 ("down"), the amount's digits
    /// (`dec2sjis(|amount|, buf, 16, 0)`) and [`STATUS_UP_STOP`], in one
    /// line. `stat` is the `elm` field + 2 (2-15), 16 maxHP, 17 maxSP; a
    /// row past the books says stat 0, amount 0.
    StatusUp { stat: i32, amount: i32 },
    /// `trapDischargeStr`.
    TrapDischarge,
    /// `showMapInfo`.
    ShowMap,
    /// `epitaphStr0X` piece 0.
    EpitaphUnknown,
    /// `installWarnStr` pieces 0, 1 and 2, as three lines (two on Japan's
    /// Vol. 1).
    InstallWarn,
    /// `puccigusoCallWarnStr` pieces 0 and 1: no grown Grunty here (Japan's
    /// Vol. 1; the menu says it elsewhere).
    NoGrunty,
}

/// One step of an item's use, in the game's order: an effect on the rules
/// (applied already by [`use_item_request`]; the runtime turns affects and
/// the skill into effects) or a call the runtime makes.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Step {
    /// `ccChar::EntryAffect`: [`Event::Affect`].
    Affect(Event),
    /// A skill request, with its `effSkillStart` and `ccWordsPlay` calls.
    Skill(ItemSkill),
    /// `ccSeOn(n)`, `ccSeOnNote(n, note)`.
    Se(i32),
    SeNote(i32, i32),
    /// `effHeal(ch, 1)` (main 0x001ccd20).
    EffHeal(Who),
    /// `ccMenuCtrl::CloseMenuDisp()`.
    CloseMenuDisp,
    /// From Japan's Vol. 3 on, `ccSnd` +0x139 set: the skill words and voices
    /// stay silent (`ccWordsPlay`, `ccVoiceRequest`) until the Grunty is
    /// left (`ccThPucciguso`) or the next file list loads.
    VoicesOff,
    /// From Mutation on, `worldman->warpFlag = 0` as the gate-out ocarina
    /// opens its menu.
    WarpFlagOff,
    /// From Mutation on, after `ccAI::UseItem`'s use: the member's remark
    /// on item `code` ([`crate::party::chat::Remark::UseItem`], or
    /// `UseLastItem` when it was the last).
    UseItemRemark {
        last: bool,
        code: i32,
    },
    /// `n` frames with the menu drawn: `ccMenuCtrl::Disp()`,
    /// `ccBreathThread(1)`.
    Frames(u32),
    /// `ccMessage::OpenInfo(text, ..., 0, -1, -1)`.
    OpenInfo(Info),
    /// `ccMenu->panelStatus`, `ccMenu->bgStatus` set.
    PanelStatus(i16),
    BgStatus(i16),
    /// `while (!ccMsg->Check(0))` a menu frame: until the message is
    /// dismissed.
    WaitMessage,
    /// `ccMessage::Close()`, `ccMessage::CloseInstant()`.
    CloseMessage,
    CloseMessageInstant,
    /// `ccChangeCmndTarget(NULL)`: no command target.
    ClearCmndTarget,
    /// `effRemoveTrap(pos, -1, -1)` (main 0x001d0980) at the target's
    /// `pos`.
    RemoveTrap([u32; 4]),
    /// The target's word at +0x140 (a trap box's entry, `boxent`) set: -1
    /// while the trap's message shows, then put back.
    BoxEnt {
        on: Who,
        value: u32,
    },
    /// `ccSleepAllThread()`, `ccWakeAllThread()`, `ccMenuCtrl::StillOn()`,
    /// `StillOff()`, `ccDisableThEvent()` (main 0x001b5360).
    SleepAllThread,
    WakeAllThread,
    StillOn,
    StillOff,
    DisableThEvent,
    /// `plw.pw->ManualModeAI(ev)`.
    ManualModeAI(i32),
    /// `ccAISysMsgSend(kind, -1, id, 0xffff, 0, param)`.
    SysMsg {
        kind: i32,
        id: u16,
        param: i32,
    },
    /// `ccMenuCtrl::ChangeMenu(n)`.
    ChangeMenu(i32),
    /// Menu frames until `worldman->ShowMap()` is done, at least 20 in all.
    WaitMap,
    /// A character's `noDeathFlag` set (the player's, while the Grunty
    /// comes; put back after).
    NoDeath {
        on: Who,
        value: bool,
    },
    /// While `checkPartyAnnihilation() || compulsionGameOver`, a field
    /// frame (`ccDamUprStr::CtrlAll()`, `ccChat->Disp(0)`, the menu's and
    /// `menuWin`'s `ccSprite::Trans()`, `ccBreathThread(1)`).
    WaitParty,
    /// `ccClearConditionAllEnemy()` (gcmn 0x0042e4f0).
    ClearConditionAllEnemy,
    /// `ccPuccigusoStart(n)` (gcmn 0x005109c0): a Grunty of kind `n`.
    Pucciguso(i32),
    /// `plw.pauseSW` set.
    PlwPause(bool),
    /// While `pgRideFlag`, a field frame: the Grunty ride.
    WaitRide,
    /// `ccEpitaphMsg(strs, pages)` (gcmn 0x0057c3e0): the pages of an
    /// important item's epitaph or note (the build's `fieldui`
    /// `epitaph_*`), the parody mode's when `parody`, each until dismissed.
    Epitaph {
        item: i32,
        parody: bool,
    },
    /// `ccStartThread(ccThBook, 35, 0x1000)` with the book's page (tcb
    /// +0x14) and its state 1 (+0x18).
    BookStart(i32),
    /// `ccChat->CloseChat()`.
    CloseChat,
    /// Frames (the menu drawn while the book's state is 1) until the book
    /// thread's state is 0, then `ccDeleteThread`.
    WaitBook,
    /// The user's `pauseSW` (when the user is the player): set for the
    /// whole use.
    Pause {
        on: Who,
        value: bool,
    },
}

impl Step {
    fn affect_mut(&mut self) -> Option<&mut Event> {
        match self {
            Step::Affect(e) => Some(e),
            _ => None,
        }
    }
}

/// A book's effect: the `elm` field raised (or lowered), or maxHP/maxSP.
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
enum Up {
    Stat(usize, i16),
    MaxHp(i16),
    MaxSp(i16),
}

/// The books (category 12, rows 0-33): the effect, the stat the message
/// names and the amount it says.
const BOOKS: [(Up, i32, i32); 34] = {
    use Up::*;
    use elm::*;
    [
        (Stat(P_ATK, 10), 2, 1),
        (Stat(P_DEF, 10), 3, 1),
        (Stat(M_ATK, 10), 6, 1),
        (Stat(M_DEF, 10), 7, 1),
        (Stat(P_HIT, 10), 4, 1),
        (Stat(P_EVA, 10), 5, 1),
        (Stat(SOIL, 10), 10, 1),
        (Stat(WATER, 10), 11, 1),
        (Stat(FIRE, 10), 12, 1),
        (Stat(WIND, 10), 13, 1),
        (Stat(THUNDER, 10), 14, 1),
        (Stat(DARK, 10), 15, 1),
        (Stat(P_ATK, 20), 2, 2),
        (Stat(P_DEF, 20), 3, 2),
        (Stat(M_ATK, 20), 6, 2),
        (Stat(M_DEF, 20), 7, 2),
        (Stat(P_HIT, 20), 4, 2),
        (Stat(P_EVA, 20), 5, 2),
        (Stat(SOIL, 20), 10, 2),
        (Stat(WATER, 20), 11, 2),
        (Stat(FIRE, 20), 12, 2),
        (Stat(WIND, 20), 13, 2),
        (Stat(THUNDER, 20), 14, 2),
        (Stat(DARK, 20), 15, 2),
        (Stat(M_ATK, -10), 6, -1),
        (Stat(WATER, 30), 11, 3),
        (Stat(M_HIT, 10), 8, 1),
        (Stat(M_EVA, 10), 9, 1),
        (Stat(M_HIT, 20), 8, 2),
        (Stat(M_EVA, 20), 9, 2),
        (MaxHp(30), 16, 30),
        (MaxSp(15), 17, 15),
        (MaxHp(10), 16, 10),
        (MaxSp(5), 17, 5),
    ]
};

/// The important items with an epitaph or note to read (`ccEpitaphMsg`).
fn epitaph(id: i32) -> bool {
    matches!(id, 42..=46 | 48 | 68 | 287..=290)
}

/// The short at `off` in what `ch.personality` points at: a party
/// member's `ccSpcParam` (maxHP +0x24, maxSP +0x26, `elm` +0x28), a foe's
/// `ccEnemyParam`/`ccBossParam` (`real` +0x00, `temp` +0x20, `time`
/// +0x40); None past those, or for an object.
fn personality_short(ch: &mut Char, off: usize) -> Option<&mut i16> {
    let i = off / 2;
    match &mut ch.body {
        Body::Spc(p) => match i {
            0x12 => Some(&mut p.max_hp),
            0x13 => Some(&mut p.max_sp),
            0x14..=0x23 => Some(&mut p.elm[i - 0x14]),
            _ => None,
        },
        Body::Foe(f) => {
            let (_, p) = crate::chara::row_and_param(f);
            match i {
                0..=15 => Some(&mut p.real[i]),
                16..=31 => Some(&mut p.temp[i - 16]),
                32..=47 => Some(&mut p.time[i - 32]),
                _ => None,
            }
        }
        Body::Other { .. } => None,
    }
}

/// A book's effect on `tp`. The game writes through `tp->personality` as
/// a `ccSpcParam`: a party member's own stats, maxHP or maxSP; on a foe
/// (the AI can use any item it carries on any target) the same offsets
/// land in its `ccEnemyParam` (`temp` and `time`). An object's is not
/// modelled and is left alone. HP and SP rise on the `ccChar` whatever
/// the target. From Mutation on maxHP stops at 9999 and maxSP at 999.
/// Japan's Vol. 1 has the first 30 books alone, and holds no stat to 0-999.
fn book(scene: &mut Scene, tp: usize, id: i32, volume: piney_data::volume::Volume) -> (i32, i32) {
    let known = if volume.first() { &BOOKS[..30] } else { &BOOKS[..] };
    let Some(&(up, stat, amount)) = usize::try_from(id).ok().and_then(|i| known.get(i)) else { return (0, 0) };
    // Through `tp`'s `param`, a sharer's lent it.
    scene.lend(tp, |ch| book_on(ch, up, volume));
    (stat, amount)
}

fn book_on(ch: &mut Char, up: Up, volume: piney_data::volume::Volume) {
    let later = volume.later();
    match up {
        Up::Stat(f, d) => {
            if let Some(x) = personality_short(ch, 0x28 + 2 * f) {
                let v = x.wrapping_add(d);
                *x = if volume.first() {
                    v
                } else if d < 0 {
                    v.max(0)
                } else if v >= 1000 {
                    999
                } else {
                    v
                };
            }
        }
        Up::MaxHp(d) => {
            if let Some(x) = personality_short(ch, 0x24) {
                *x = x.wrapping_add(d);
                if later && *x >= 10000 {
                    *x = 9999;
                }
            }
            let v = i32::from(ch.hp) + i32::from(d);
            ch.hp = if v < 10000 { v as i16 } else { 9999 };
        }
        Up::MaxSp(d) => {
            if let Some(x) = personality_short(ch, 0x26) {
                *x = x.wrapping_add(d);
                if later && *x >= 1000 {
                    *x = 999;
                }
            }
            let v = i32::from(ch.sp) + i32::from(d);
            ch.sp = if v < 1000 { v as i16 } else { 999 };
        }
    }
}

/// A book read by a party member outside a fight: `AddSpcItem`'s
/// `ccUseItemRequest(spc, spc, code, 0)` for a book given in a town, where
/// what lasts is the member's record (`ccChar` +4 is the save's
/// `spcParam[id]`). [`book`] on the record; (stat, amount) for its
/// message.
pub fn book_on_record(p: &mut crate::param::SpcParam, id: i32, volume: piney_data::volume::Volume) -> (i32, i32) {
    let mut scene = Scene { chars: vec![Char::pc(*p)], ..Scene::default() };
    let r = book(&mut scene, 0, id, volume);
    if let Some(q) = scene.chars[0].spc() {
        *p = *q;
    }
    r
}

/// What the item rules work on: the tables, the characters, the globals
/// ([`ItemEnv`]) and the random numbers.
pub struct ItemCx<'a> {
    pub t: &'a Tables,
    pub scene: &'a mut Scene,
    pub env: &'a mut ItemEnv,
    pub rng: &'a mut dyn Rng,
}

/// On whom, for whoever listens.
fn used_on(ch: &Char) -> Option<piney_events::On> {
    if ch.ty() & ty::PC != 0 {
        return u8::try_from(ch.id()).ok().map(piney_events::On::Member);
    }
    crate::chara::foe_of(ch).map(piney_events::On::Foe)
}

/// `ccUseItemRequest(cp, tp, code, pn)` (gcmn 0x0057aa80): `cp` uses item
/// `code` on `tp`; `pn` is the kind of Grunty the flute calls (0-8, else
/// 0; Japan's Vols. 1 and 2 pick it here instead). Applies the item's effects
/// (see the module's overview) and returns the whole use as [`Step`]s. A negative code does nothing. A recovery
/// item needs `tp` on a command list (`ccCheckTarget`). An item code
/// outside categories 10-15, or a recovery or spell row past its table,
/// casts no skill here (the game reads a skill id from unrelated memory).
pub fn use_item_request(cx: &mut ItemCx, cp: usize, tp: usize, code: i32, pn: i32) -> Vec<Step> {
    let (t, scene, env, rng) = (cx.t, &mut *cx.scene, &mut *cx.env, &mut *cx.rng);
    let mut out = Vec::new();
    if code < 0 {
        return out;
    }
    if let (Ok(member), Some(item)) = (u8::try_from(scene.chars[cp].id()), piney_events::Item::of_code(code)) {
        let on = used_on(&scene.chars[tp]);
        piney_events::raise_of(tp, piney_events::Event::UsedItem { member, item, on });
    }
    let by_player = env.player == Some(cp);
    if by_player {
        env.player_pause = true;
        out.push(Step::Pause { on: Who::Char(cp), value: true });
    }
    let cat = code >> 16;
    let id = code & 0xffff;
    let pos = scene.chars[tp].pos;
    let (ctp, ccp) = (Who::Char(tp), Who::Char(cp));
    let item_sid = |t: &Tables| t.item(code).map(|p| p.skill_id);
    let (first, early, later) = (t.volume.first(), t.volume.early(), t.volume.later());
    let running = env.running_attack;
    match cat {
        category::RECOVERY => {
            if scene.listed(tp) {
                let (max_hp, max_sp) = (scene.chars[tp].max_hp, scene.chars[tp].max_sp);
                match id {
                    18..=20 => {
                        let amount = [100, if first { 500 } else { 250 }, max_sp][(id - 18) as usize];
                        out.push(Step::Affect(Event::affect(ctp, ccp, 8, amount, 0, 0)));
                        out.push(Step::EffHeal(ctp));
                    }
                    21 | 22 => {
                        out.push(Step::EffHeal(ctp));
                        out.push(Step::Affect(Event::affect(ctp, ccp, 7, max_hp, 0, 0)));
                        // From Mutation on the SP follows at once.
                        if !later {
                            out.push(Step::CloseMenuDisp);
                            out.push(Step::Frames(10));
                        }
                        out.push(Step::Affect(Event::affect(ctp, ccp, 8, max_sp, 0, 0)));
                    }
                    23 if !first => {
                        if let Some(sid) = item_sid(t)
                            && let Some(s) =
                                item_skill_request_param(t, scene, SkillCall::item(cp, tp, sid, 0), 800, running, rng)
                        {
                            out.push(Step::Skill(s));
                        }
                    }
                    _ => {
                        if let Some(sid) = item_sid(t)
                            && let Some(s) = item_skill_request(t, scene, SkillCall::item(cp, tp, sid, 0), running, rng)
                        {
                            out.push(Step::Skill(s));
                        }
                    }
                }
                heal::mark(scene, Origin::Item, 0, out.iter_mut().filter_map(Step::affect_mut));
            }
        }
        category::SPELL => {
            if let Some(sid) = item_sid(t)
                && let Some(s) = item_skill_request(t, scene, SkillCall::item(cp, tp, sid, 1), running, rng)
            {
                out.push(Step::Skill(s));
            }
        }
        category::BOOK => {
            let told = by_player && env.player == Some(tp);
            if told {
                out.push(Step::Se(92));
                if early {
                    out.push(Step::CloseMenuDisp);
                }
                out.push(Step::Frames(8));
            }
            let (stat, amount) = book(scene, tp, id, t.volume);
            if told {
                out.push(Step::OpenInfo(Info::StatusUp { stat, amount }));
                out.push(Step::PanelStatus(3));
                out.push(Step::BgStatus(1));
                if early {
                    out.push(Step::SleepAllThread);
                    out.push(Step::StillOn);
                }
                out.push(Step::WaitMessage);
                out.push(Step::CloseMessage);
            }
        }
        category::TOOL => match id {
            0 => {
                out.push(Step::ClearCmndTarget);
                out.push(Step::Se(228));
                out.push(Step::RemoveTrap(pos));
                out.push(Step::CloseMenuDisp);
                let boxent = scene.chars[tp].ent_root;
                out.push(Step::BoxEnt { on: ctp, value: u32::MAX });
                out.push(Step::Frames(20));
                out.push(Step::OpenInfo(Info::TrapDischarge));
                out.push(Step::PanelStatus(3));
                out.push(Step::BgStatus(1));
                out.push(Step::SleepAllThread);
                out.push(Step::StillOn);
                out.push(Step::WaitMessage);
                out.push(Step::CloseMessage);
                out.push(Step::BoxEnt { on: ctp, value: boxent });
                out.push(Step::Affect(Event::affect(ctp, ccp, 12, 0, 0, 0)));
            }
            1 => {
                out.push(Step::Se(96));
                env.dne_flag = 1;
                if !early {
                    out.push(Step::DisableThEvent);
                }
                if by_player && env.control_mode == 0 {
                    out.push(Step::ManualModeAI(1));
                    out.push(Step::SysMsg { kind: 6, id: env.sys_msg_id, param: 1 });
                    out.push(Step::SysMsg { kind: 7, id: env.sys_msg_id, param: 50 });
                }
                if !first {
                    for &m in env.party.members.iter().flatten() {
                        scene.chars[m].no_death = true;
                    }
                }
                if t.volume.after_japan() {
                    out.push(Step::WarpFlagOff);
                }
                out.push(Step::ChangeMenu(86));
            }
            2 => {
                out.push(Step::Se(97));
                out.push(Step::Frames(7));
                out.push(Step::OpenInfo(Info::ShowMap));
                out.push(Step::Frames(7));
                out.push(Step::WaitMap);
                out.push(Step::CloseMessage);
            }
            _ => {}
        },
        category::TRADE => {}
        category::IMPORTANT => match id {
            // (notes later volumes have)
            68 | 287..=290 if first => {}
            49 if early => {
                let roll = rng.rand();
                grunty_early(env, roll, &mut out);
            }
            49 => {
                if t.volume.after_inf() {
                    out.push(Step::VoicesOff);
                }
                grunty(scene, env, pn, &mut out)
            }
            47 => {
                out.push(Step::OpenInfo(Info::EpitaphUnknown));
                out.push(Step::Frames(8));
                out.push(Step::WaitMessage);
                out.push(Step::CloseMessage);
            }
            60 | 61 | 69 => {
                out.push(Step::OpenInfo(Info::InstallWarn));
                out.push(Step::Frames(8));
                out.push(if first { Step::Se(62) } else { Step::SeNote(196, 52) });
                out.push(Step::Frames(8));
                out.push(Step::WaitMessage);
                out.push(Step::CloseMessage);
            }
            273..=280 => {
                out.push(Step::BookStart(id - 273));
                out.push(Step::CloseChat);
                out.push(Step::BgStatus(3));
                out.push(Step::Frames(1));
                out.push(Step::WaitBook);
            }
            _ => {
                if epitaph(id) {
                    out.push(Step::Epitaph { item: id, parody: env.parody });
                    out.push(Step::CloseMessage);
                }
            }
        },
        _ => {}
    }
    if by_player {
        env.player_pause = false;
        out.push(Step::Pause { on: Who::Char(cp), value: false });
    }
    out
}

/// The flute (important item 49): the player cannot die while the Grunty
/// comes (the party may be down: the game waits until it is not), the
/// enemies' conditions are cleared, the Grunty of kind `pn` rides in.
fn grunty(scene: &mut Scene, env: &mut ItemEnv, pn: i32, out: &mut Vec<Step>) {
    let pl = env.player;
    let ndf = pl.is_some_and(|p| scene.chars[p].no_death);
    if let Some(p) = pl {
        scene.chars[p].no_death = true;
        out.push(Step::NoDeath { on: Who::Char(p), value: true });
    }
    out.push(Step::CloseMenuDisp);
    out.push(Step::PanelStatus(3));
    out.push(Step::WakeAllThread);
    out.push(Step::Frames(1));
    out.push(Step::StillOff);
    out.push(Step::Frames(8));
    out.push(Step::CloseMessageInstant);
    out.push(Step::WaitParty);
    out.push(Step::Se(81));
    out.push(Step::ClearConditionAllEnemy);
    out.push(Step::Pucciguso(if (0..9).contains(&pn) { pn } else { 0 }));
    env.plw_pause = false;
    out.push(Step::PlwPause(false));
    out.push(Step::WaitRide);
    if let Some(p) = pl {
        scene.chars[p].no_death = ndf;
        out.push(Step::NoDeath { on: Who::Char(p), value: ndf });
    }
}

/// The flute on Japan's Vols. 1 and 2: it picks the Grunty itself, or says
/// none is grown; Kite can die and the enemies keep their conditions while it
/// comes.
fn grunty_early(env: &mut ItemEnv, roll: i32, out: &mut Vec<Step>) {
    let Some(kind) = grunty_called(&env.grunties, roll) else {
        out.extend([Step::OpenInfo(Info::NoGrunty), Step::Frames(8), Step::WaitMessage, Step::CloseMessage]);
        return;
    };
    env.plw_pause = false;
    out.extend([
        Step::CloseMenuDisp,
        Step::PanelStatus(3),
        Step::WakeAllThread,
        Step::Frames(1),
        Step::StillOff,
        Step::Frames(8),
        Step::CloseMessageInstant,
        Step::Se(81),
        Step::WaitParty,
        Step::Pucciguso(if kind < 9 { kind } else { 0 }),
        Step::PlwPause(false),
        Step::WaitRide,
    ]);
}

/// The skill request among an item use's steps, if any.
pub fn skill_of(steps: &[Step]) -> Option<&ItemSkill> {
    steps.iter().find_map(|s| match s {
        Step::Skill(k) => Some(k),
        _ => None,
    })
}

/// `ccMenuCtrl::AddSpcItem(ch, 12, id, num, ...)` (gcmn 0x00527950), a
/// party member given books: the member uses all `num` at once on itself
/// (`ccUseItemRequest(ch, ch, 12 << 16 | id, 0)` each), none of them kept.
pub fn give_stat_items(cx: &mut ItemCx, ch: usize, id: i32, num: i32) -> Vec<Step> {
    let code = (category::BOOK << 16) | (id & 0xffff);
    let mut out = Vec::new();
    for _ in 0..num.max(0) {
        out.extend(use_item_request(cx, ch, ch, code, 0));
    }
    out
}

/// The player uses an item from the item menu: one is taken from Kite's
/// list (`DelItem(0, category, id, 1)`), then `ccUseItemRequest(player,
/// target, code, 0)`. `ccMenuCtrl::ItemMenu` (gcmn 0x0052db30) does this
/// for the items used at once (`target` the player) and keeps important
/// items (category 15); `ccMenuCtrl::TargetMenu` (gcmn 0x00531af0) does it
/// for the items used on a chosen target, taking one whatever its category
/// (`from_target_menu`). Returns the use's steps; nothing happens without
/// a player.
pub fn menu_use_item(
    cx: &mut ItemCx,
    save: &mut SaveData,
    target: usize,
    code: i32,
    from_target_menu: bool,
) -> Vec<Step> {
    let Some(pl) = cx.env.player else { return Vec::new() };
    let (cat, id) = (code >> 16, i32::from(code as i16));
    if from_target_menu || cat != category::IMPORTANT {
        del_item(save, 0, cat, id, 1);
    }
    use_item_request(cx, pl, target, code, 0)
}

/// A party member the AI drives uses an item: `ccUseItemRequest(ch, target,
/// code, 0)`, then one is taken from the member's list
/// ([`consume_item_list`]). Returns the steps and what is left. This is
/// `ccAI::UseItem` (gcmn 0x00589410) once the party AI's checks pass, and the
/// ocarina command of `ChatCommandExecute` (the call at 0x0058d558: code 13:1
/// on itself). After America's Infection the member then remarks on it
/// ([`Step::UseItemRemark`]).
pub fn ai_use_item(cx: &mut ItemCx, save: &mut SaveData, ch: usize, target: usize, code: i32) -> (Vec<Step>, i32) {
    let mut steps = use_item_request(cx, ch, target, code, 0);
    let char_id = i32::from(cx.scene.chars[ch].id());
    let (cat, id) = (code >> 16, code & 0xffff);
    let n = stack_num(save, char_id, cat, id);
    let left = consume_item_list(save, char_id, code);
    if cx.t.volume.after_inf() {
        steps.push(Step::UseItemRemark { last: n == 1, code });
    }
    (steps, left)
}

#[cfg(test)]
mod tests {
    use piney_data::save::Stock;
    use piney_data::volume::Volume;

    use super::*;

    /// A book read outside a fight raises the record: book 0 physical
    /// attack by 10, capped at 999; the rest of the record as it was.
    #[test]
    fn a_book_on_the_record() {
        let mut p = crate::param::SpcParam::default();
        p.elm[elm::P_ATK] = 50;
        p.max_hp = 100;
        let before = p;
        assert_eq!(book_on_record(&mut p, 0, Volume::Inf), (2, 1));
        assert_eq!(p.elm[elm::P_ATK], 60);
        assert_eq!((p.max_hp, p.elm[elm::P_DEF]), (before.max_hp, before.elm[elm::P_DEF]));
        p.elm[elm::P_ATK] = 995;
        book_on_record(&mut p, 0, Volume::Inf);
        assert_eq!(p.elm[elm::P_ATK], 999);
    }
    use crate::chara::Char;
    use crate::param::{Base, SpcParam};
    use crate::rand::Rand;

    fn pc(id: i16) -> Char {
        let p = SpcParam {
            base: Base { ty: 1, id, level: 1, ..Base::default() },
            max_hp: 100,
            max_sp: 50,
            ..Default::default()
        };
        Char::pc(p)
    }

    #[test]
    fn useful_by_category() {
        assert_eq!(item_useful(Volume::Inf, 10, 5), 1);
        assert_eq!(item_useful(Volume::Inf, 12, 40), 2);
        assert_eq!(item_useful(Volume::Inf, 13, 0), 1);
        assert_eq!(item_useful(Volume::Inf, 13, 2), 2);
        assert_eq!(item_useful(Volume::Inf, 14, 0), 0);
        assert_eq!(item_useful(Volume::Inf, 15, 49), 2);
        assert_eq!(item_useful(Volume::Inf, 15, 50), 0);
        assert_eq!(item_useful(Volume::Inf, 15, 280), 2);
        assert_eq!([Volume::Inf, Volume::InfJp].map(|v| item_useful(v, 15, 68)), [2, 0]);
        assert_eq!(item_useful(Volume::Inf, 3, 1), 0);
    }

    #[test]
    fn books_raise_stats() {
        let t = Tables::default();
        let mut scene = Scene::default();
        let mut c = pc(0);
        c.spc_mut().unwrap().elm[elm::P_ATK] = 995;
        c.hp = 9990;
        scene.add(c, 0);
        let mut env = ItemEnv { player: Some(0), ..ItemEnv::default() };
        let mut rng = Rand::default();
        let steps =
            use_item_request(&mut ItemCx { t: &t, scene: &mut scene, env: &mut env, rng: &mut rng }, 0, 0, 12 << 16, 0);
        assert_eq!(scene.chars[0].spc().unwrap().elm[elm::P_ATK], 999);
        assert!(steps.contains(&Step::OpenInfo(Info::StatusUp { stat: 2, amount: 1 })));
        use_item_request(
            &mut ItemCx { t: &t, scene: &mut scene, env: &mut env, rng: &mut rng },
            0,
            0,
            12 << 16 | 30,
            0,
        );
        assert_eq!(scene.chars[0].hp, 9999);
        assert_eq!(scene.chars[0].spc().unwrap().max_hp, 130);
        assert!(!env.player_pause);
    }

    /// Issue #8: a Speed Charm (skill 177) Kite casts on himself (stype 2)
    /// aims his cast at himself, as `_ccSkillRequest` does; with no
    /// target his act never casts and the skill never ends. On the target
    /// alone (stype 1) the caster's aim is left as it was.
    #[test]
    fn an_item_cast_through_the_user_aims_it() {
        let t = Tables::default();
        let mut scene = Scene::default();
        scene.add(pc(0), 0);
        scene.add(pc(1), 0);
        let mut rng = Rand::default();
        let s = item_skill_request(&t, &mut scene, SkillCall::item(0, 0, 177, 1), false, &mut rng).unwrap();
        assert!(s.request.is_some());
        let k = &scene.chars[0];
        assert_eq!((k.skill_id, k.skill_status, k.target_char), (177, 9, Some(0)));
        item_skill_request(&t, &mut scene, SkillCall::item(1, 0, 177, 0), false, &mut rng);
        assert_eq!(scene.chars[1].target_char, None);
    }

    #[test]
    fn soul_and_wine_affects() {
        let t = Tables::default();
        let mut scene = Scene::default();
        scene.add(pc(0), 0);
        scene.add(pc(1), 0);
        let mut env = ItemEnv::default();
        let mut rng = Rand::default();
        let steps = use_item_request(
            &mut ItemCx { t: &t, scene: &mut scene, env: &mut env, rng: &mut rng },
            0,
            1,
            10 << 16 | 21,
            0,
        );
        let affects: Vec<_> = steps.iter().filter(|s| matches!(s, Step::Affect(_))).collect();
        assert_eq!(affects.len(), 2);
        assert_eq!(steps[0], Step::EffHeal(Who::Char(1)));
        // Off the command lists: nothing.
        scene.pc_list.clear();
        assert!(
            use_item_request(
                &mut ItemCx { t: &t, scene: &mut scene, env: &mut env, rng: &mut rng },
                0,
                1,
                10 << 16 | 18,
                0
            )
            .is_empty()
        );
    }

    #[test]
    fn ocarina_protects_the_party() {
        let t = Tables::default();
        let mut scene = Scene::default();
        scene.add(pc(0), 0);
        scene.add(pc(1), 0);
        let mut env = ItemEnv { player: Some(0), ..ItemEnv::default() };
        env.party.members = [Some(0), Some(1), None];
        let mut rng = Rand::default();
        let steps = use_item_request(
            &mut ItemCx { t: &t, scene: &mut scene, env: &mut env, rng: &mut rng },
            0,
            0,
            13 << 16 | 1,
            0,
        );
        assert!(scene.chars.iter().all(|c| c.no_death));
        assert_eq!(env.dne_flag, 1);
        assert!(steps.contains(&Step::ChangeMenu(86)));
        assert!(steps.contains(&Step::ManualModeAI(1)));
    }

    /// A save where character `ch` carries `count` of one item, and
    /// nothing else.
    fn bag_of(ch: usize, category: u8, id: i16, count: u8) -> SaveData {
        let mut save = SaveData::new();
        let (at, slots) = Stock::Bag(ch).place();
        for at in (0..slots).map(|k| at + 4 * k) {
            save.set_i32(at, 0x00ff_ffff);
        }
        save.set_i16(at, id);
        save.set_u8(at + 2, category);
        save.set_u8(at + 3, count);
        save
    }

    #[test]
    fn menu_use_takes_one_first() {
        let t = Tables::default();
        let mut scene = Scene::default();
        scene.add(pc(0), 0);
        let mut save = bag_of(0, 10, 18, 2);
        save.set_key_item(42, 1);
        let mut env = ItemEnv { player: Some(0), ..ItemEnv::default() };
        let mut rng = Rand::default();
        let steps = menu_use_item(
            &mut ItemCx { t: &t, scene: &mut scene, env: &mut env, rng: &mut rng },
            &mut save,
            0,
            10 << 16 | 18,
            false,
        );
        assert_eq!(get_item_num(&save, 0, 10, 18), 1);
        assert!(matches!(steps[1], Step::Affect(Event::Affect { kind: 8, p: [100, 0, 0], .. })));
        // Important items are kept.
        menu_use_item(
            &mut ItemCx { t: &t, scene: &mut scene, env: &mut env, rng: &mut rng },
            &mut save,
            0,
            15 << 16 | 42,
            false,
        );
        assert_eq!(get_item_num(&save, 0, 15, 42), 1);
    }

    #[test]
    fn ai_use_consumes_after() {
        let t = Tables::default();
        let mut scene = Scene::default();
        scene.add(pc(3), 0);
        let mut save = bag_of(3, 13, 1, 1);
        let mut env = ItemEnv::default();
        let mut rng = Rand::default();
        let (steps, left) = ai_use_item(
            &mut ItemCx { t: &t, scene: &mut scene, env: &mut env, rng: &mut rng },
            &mut save,
            0,
            0,
            13 << 16 | 1,
        );
        assert_eq!(left, 0);
        assert_eq!(get_item_slot(&save, 3), 0);
        assert!(steps.contains(&Step::ChangeMenu(86)));
    }

    #[test]
    fn books_on_a_foe_land_in_its_blocks() {
        let t = Tables::default();
        let mut scene = Scene::default();
        let mut row = crate::param::FoeRow::default();
        row.base.ty = 0x20;
        scene.add(Char::foe(row), 1);
        let mut env = ItemEnv::default();
        let mut rng = Rand::default();
        // Power Book: elm[0] at +0x28, temp[4] of a ccEnemyParam.
        use_item_request(&mut ItemCx { t: &t, scene: &mut scene, env: &mut env, rng: &mut rng }, 0, 0, 12 << 16, 0);
        // An energy sutra: maxHP at +0x24, temp[2].
        use_item_request(
            &mut ItemCx { t: &t, scene: &mut scene, env: &mut env, rng: &mut rng },
            0,
            0,
            12 << 16 | 32,
            0,
        );
        let p = scene.param(0).unwrap();
        assert_eq!(p.temp[4], 10);
        assert_eq!(p.temp[2], 10);
        assert_eq!(scene.chars[0].hp, 10);
    }
}
