//! `ccEvent::Execute` (`INF 0x001a8d20`): one instruction at a level.
//!
//! Level 0 does nothing. Bookkeeping runs at 1 and 2; what the player sees
//! runs only at 2 and may take several frames: the instruction keeps its
//! progress in an [`OpRun`] and returns [`Step::Yield`] at each frame
//! boundary (`ccBreathThread`), to be called again next frame.

use super::{OpRun, Operations, Step, Vm};
use crate::host::{
    Announce, CameraCommand, GimmickCommand, Host, MessageCall, MessageKind, NpcCommand, Overlay, PcCommand, Place,
    Wait,
};
use crate::ir::Op;
use crate::state::{CHARACTERS, CLOSED, DONE, ScriptSave, bit32};
use piney_data::cc::PI;
use piney_data::save::bag;
use piney_data::save::by_id;
use piney_data::save::offset as off;
use piney_data::volume::Revision;

/// The mark `call_lock` leaves in `partyMemberCall`: calls opened and
/// closed from here on wait in its store.
const CALLS_LOCKED: u32 = 0x8000_0000;

/// The field menu a story talk runs under, which a message may join.
const TALK_MENU: i32 = 62;

/// Counts `n` frames: yields until `run.n` reaches `frames`.
fn frames(run: &mut OpRun, frames: i32) -> bool {
    if run.n < frames {
        run.n += 1;
        return true;
    }
    false
}

/// `desktop_item`'s grant: `list + 4 * (k >> 5) |= 1 << (k & 31)` for
/// k = id - 1 with no bound (0x001b006c): an id past the list's words sets
/// a bit in what follows it (kept within the save here).
fn desktop_item<H: Host + ?Sized>(host: &mut H, ty: i16, id: i16) {
    let k = (i32::from(id) - 1).max(0);
    let s = host.save();
    let rest = |base: usize| (piney_data::save::SIZE - base) / 4;
    match ty {
        0 => s.set_list_bit(off::DT_WALLPAPER_LIST, rest(off::DT_WALLPAPER_LIST), k),
        1 => s.set_list_bit(off::DT_BGM_LIST, rest(off::DT_BGM_LIST), k),
        2 => s.set_list_bit(off::DT_STR_LIST, rest(off::DT_STR_LIST), k),
        _ => {}
    }
}

/// The first step of `staff_roll`'s wallpapers; each takes five.
const WALLPAPER_STEP: u8 = 10;

/// Case 147 (`staff_roll`) as each volume's executable has it (INF
/// 0x001b1ca4, MUT 0x001c7070, OUT 0x001bd430, QUA 0x001c4a88).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct RollCase {
    /// `ccThStaffRoll` started and waited for, then 30 frames.
    roll: bool,
    /// The wallpapers granted, each with its box, outside Parody Mode.
    wallpapers: Option<std::ops::RangeInclusive<i16>>,
    /// `ccSndBgmCtrl` before the tasks wake.
    bgm_ctrl: bool,
}

impl RollCase {
    fn of(volume: piney_data::volume::Volume) -> RollCase {
        use piney_data::volume::Game;
        match volume.game() {
            Game::Infection | Game::Mutation => RollCase { roll: true, wallpapers: None, bgm_ctrl: true },
            Game::Outbreak => RollCase { roll: true, wallpapers: Some(57..=66), bgm_ctrl: true },
            // Quarantine's desktop has no roll: its ending's is the field's
            // (`ending_kanji`), and no ccSndBgmCtrl follows the save. Japan's
            // grants nothing either (QUAJ main 0x001e8138).
            Game::Quarantine => {
                RollCase { roll: false, wallpapers: (!volume.japan()).then_some(77..=86), bgm_ctrl: false }
            }
        }
    }
}

/// Where an instruction runs: block `b` of event `n`, at level `lv`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct At {
    pub n: i32,
    pub b: usize,
    pub lv: i32,
}

impl Vm {
    fn place<H: Host + ?Sized>(&self, host: &mut H) -> Place {
        if self.mng.enable_phase < 4 {
            Place::Setup
        } else if matches!(host.game().status, 2 | 3) {
            Place::Desktop
        } else {
            Place::Field
        }
    }

    /// The operations `add_operate -1` and `del_operate -1` name.
    fn commands(&self) -> Operations {
        if self.lib.volume.revision() < Revision::Inf { Operations::Whole } else { Operations::Commands }
    }

    /// Whether a window can open: none of the place's menus is up but the
    /// one that carries messages (7 on the desktop, `talk` in the field).
    /// Japan's Vol. 1 never asks (INFJ main 0x001aa310, 0x001a1c10).
    fn can_open<H: Host + ?Sized>(&self, host: &mut H, place: Place, talk: i32) -> bool {
        self.lib.volume.revision() == Revision::InfJp
            || match place {
                Place::Desktop => matches!(host.desktop_menu().menu_type, -1 | 7),
                Place::Field => host.field_menu() == -1 || host.field_menu() == talk,
                Place::Setup => true,
            }
    }

    /// `member_add`'s flags: in the party's list and gaining experience; in
    /// Japan's Vol. 1 (INFJ main 0x001a7694) also open to a call.
    fn member_add<H: Host + ?Sized>(&self, host: &mut H, pc: i16) {
        let s = host.save();
        let called = (self.lib.volume.revision() == Revision::InfJp).then_some(off::PARTY_MEMBER_CALL);
        for word in [off::PARTY_MEMBER_FLAG, off::PARTY_MEMBER_EXP].into_iter().chain(called) {
            s.set_member_word(word, s.member_word(word) | bit32(pc as i32));
        }
    }

    fn message_mode(&self, n: i32, msg: i16, parody: bool) -> Option<i32> {
        self.lib.message(n, msg as i32, parody).map(|m| m.mode)
    }

    /// `ccSaveData::AddItem` in the disc's own order.
    fn add_item<H: Host + ?Sized>(&self, host: &mut H, pc: i16, category: i16, id: i16, num: i16) {
        let (pc, category, id, num) = (pc.into(), category.into(), id.into(), num.into());
        if pc == 0 && category == bag::IMPORTANT {
            bag::add_important(host.save(), id, num);
        } else {
            bag::add_item(host.save(), &bag::category_order(self.lib.volume), pc, category, id, num);
        }
    }

    /// Executes `op` at `at`.
    pub(crate) fn op<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        at: At,
        op: Op,
        run: &mut OpRun,
        set_bit: &mut bool,
    ) -> Step {
        let At { n, b, lv } = at;
        if lv <= 0 {
            return Step::Done;
        }
        let play = lv >= 2;
        let (volume, later) = (self.volume(), self.lib.volume.later());
        let revision = self.lib.volume.revision();
        let first = revision == Revision::InfJp;
        match op {
            // --- Flags ----------------------------------------------------------------------
            Op::EndEvent { grp } => {
                let g = if grp < 0 { n } else { grp as i32 };
                let over = host.save().flags(g) & (CLOSED | DONE) != 0;
                host.save().update_flags(g, |f| f | CLOSED | if grp == -2 { DONE } else { 0 });
                if let (true, false, Ok(event)) = (play, over, u16::try_from(g)) {
                    piney_events::raise(piney_events::Event::StoryEnded { event });
                }
            }
            Op::SetBlock { num } => {
                if num >= 30 {
                    self.fault(n, b, "set_block with a bit of 30 or more stores to address 0");
                } else if num >= 0 {
                    host.save().update_flags(n, |f| f | 1u64 << num);
                } else {
                    host.save().update_flags(n, |f| (0..b).fold(f, |f, i| f | 1u64 << (i & 63)));
                }
            }
            Op::ClearBlock { num } => host.save().update_flags(n, |f| f & !(1u64 << (num & 63))),
            Op::Repeatable {} => *set_bit = false,

            // --- Party membership and calls -------------------------------------------------
            Op::MemberAdd { pc } => self.member_add(host, pc),
            Op::MemberAddMsg { pc } => {
                if play && self.announce(host, run, Announce::Member { pc }) == Step::Yield {
                    return Step::Yield;
                }
                self.member_add(host, pc);
            }
            Op::CallOn { pc } => {
                let s = host.save();
                let call = s.member_word(off::PARTY_MEMBER_CALL) | bit32(pc as i32);
                s.set_member_word(off::PARTY_MEMBER_CALL, call);
                if call & CALLS_LOCKED != 0 && !first {
                    let st = s.member_word(off::PARTY_MEMBER_CALL_STORE);
                    s.set_member_word(off::PARTY_MEMBER_CALL_STORE, st | bit32(pc as i32));
                }
            }
            Op::CallOnLater { pc } => {
                let s = host.save();
                let call = s.member_word(off::PARTY_MEMBER_CALL);
                if call & CALLS_LOCKED == 0 {
                    s.set_member_word(off::PARTY_MEMBER_CALL, call | bit32(pc as i32));
                } else {
                    let st = s.member_word(off::PARTY_MEMBER_CALL_STORE);
                    s.set_member_word(off::PARTY_MEMBER_CALL_STORE, st | bit32(pc as i32));
                }
            }
            Op::CallOff { pc } => {
                let s = host.save();
                let call = s.member_word(off::PARTY_MEMBER_CALL) & !bit32(pc as i32);
                s.set_member_word(off::PARTY_MEMBER_CALL, call);
                if call & CALLS_LOCKED != 0 && !first {
                    let st = s.member_word(off::PARTY_MEMBER_CALL_STORE);
                    s.set_member_word(off::PARTY_MEMBER_CALL_STORE, st & !bit32(pc as i32));
                }
            }
            // Japan's Vols. 1 and 2 lock and unlock only in play; Vol. 1
            // without the mark that sends later calls to the store (INFJ
            // main 0x001a7848, 0x001a78a8).
            Op::CallLock {} | Op::CallUnlock {} if !play && revision < Revision::Inf => {}
            Op::CallLock {} => {
                // Characters 0-17 on Infection; from Mutation on 0-20 (INF
                // SLUS_202.67:0x001af6d8 `slti 18`, MUT 0x001c4990 `slti 21`).
                let members = if later { 21 } else { 18 };
                let s = host.save();
                let call = s.member_word(off::PARTY_MEMBER_CALL);
                s.set_member_word(off::PARTY_MEMBER_CALL_STORE, call);
                let mark = if first { 0 } else { CALLS_LOCKED };
                s.set_member_word(off::PARTY_MEMBER_CALL, (call | mark) & !((1u32 << members) - 1));
            }
            Op::CallUnlock {} => {
                let s = host.save();
                let st = s.member_word(off::PARTY_MEMBER_CALL_STORE);
                s.set_member_word(off::PARTY_MEMBER_CALL, st);
                if !first {
                    s.set_member_word(off::PARTY_MEMBER_CALL_STORE, 0);
                }
            }
            Op::ExpOn { pc } => {
                let s = host.save();
                let v = s.member_word(off::PARTY_MEMBER_EXP) | bit32(pc as i32);
                s.set_member_word(off::PARTY_MEMBER_EXP, v);
            }
            Op::ExpOff { pc } => {
                let s = host.save();
                let v = s.member_word(off::PARTY_MEMBER_EXP) & !bit32(pc as i32);
                s.set_member_word(off::PARTY_MEMBER_EXP, v);
            }
            // Japan's Vol. 1 also when an event is only marked (INFJ main 0x001a7930).
            Op::SaveParty {} if play || first => {
                let party = host.party();
                let s = host.save();
                let mut v = 0u32;
                for id in party.ids {
                    if id >= 0 {
                        v |= bit32(id);
                    }
                }
                s.set_member_word(off::PARTY_MEMBER_SAVE, v);
            }

            // --- The Chaos Gate -------------------------------------------------------------
            Op::GateAdd { area } => gate_add(host, area),
            Op::GateAddMsg { area } => {
                if play && self.announce(host, run, Announce::GateAddress { area }) == Step::Yield {
                    return Step::Yield;
                }
                gate_add(host, area);
            }
            Op::GateMark { area } | Op::GateUnmark { area } => {
                let server = host.story_area(area).unwrap_or_default().server;
                let base = off::GATE_LIST_MARK + 20 * server.clamp(0, 4) as usize;
                if (0..5).contains(&server) {
                    let s = host.save();
                    if matches!(op, Op::GateMark { .. }) {
                        s.set_list_bit(base, 5, area as i32);
                    } else {
                        s.clear_list_bit(base, 5, area as i32);
                    }
                }
            }

            // --- Items, gold, skills --------------------------------------------------------
            Op::ItemAdd { pc, category, id, num } => {
                let menu = play && pc != 0 && (0..10).contains(&category) && host.add_spc_item(pc, category, id, num);
                if !menu {
                    self.add_item(host, pc, category, id, num);
                    got_item(pc, category, id, num);
                }
            }
            Op::ItemAddMenu { pc, category, id, num } => {
                if !play {
                    self.add_item(host, pc, category, id, num);
                    got_item(pc, category, id, num);
                } else {
                    // Menu 29 gives the item; wait a frame, then until it closes.
                    if run.step == 0 {
                        host.item_get_menu(pc, category, id, num);
                        run.step = 1;
                        return Step::Yield;
                    }
                    if host.field_menu() != -1 {
                        return Step::Yield;
                    }
                    host.item_get_menu_end();
                }
            }
            Op::ItemDel { pc, category, id, num } => {
                bag::del_item(host.save(), pc.into(), category.into(), id.into(), num.into());
            }
            Op::GoldAdd { pc, num } => {
                let s = host.save();
                let g = s.gold(pc as i32).wrapping_add(num as i32);
                s.set_gold(pc as i32, g.clamp(0, 9_999_999));
            }
            Op::DataDrain {} => {
                let s = host.save();
                s.set_u8(off::PLCOL, 1);
                s.add_skill(0, 2);
            }
            Op::Friendship { pc, num } => host.save().add_friendship(pc as i32, num as i32, volume),
            Op::TalkNum { pc, num } => {
                let s = host.save();
                let v = if pc == 1 && s.parody_on() && !first { 0 } else { num };
                if let Some(c) = usize::try_from(pc).ok().filter(|&c| c < CHARACTERS) {
                    s.set_u8(by_id::talk_num(c), v as u8);
                }
            }

            // --- Desktop lists --------------------------------------------------------------
            Op::WallpaperAdd { num } => host.save().set_list_bit(off::DT_WALLPAPER_LIST, 3, num as i32),
            Op::BgmAdd { num } => host.save().set_list_bit(off::DT_BGM_LIST, 3, num as i32),
            Op::DesktopItem { ty, id } => {
                // From Mutation on, a movie is not given in Parody Mode
                // (MUT SLUS_205.62:0x001c51e4).
                if later && ty == 2 && host.save().parody_on() {
                    return Step::Done;
                }
                if play && self.announce(host, run, Announce::DesktopItem { ty, id }) == Step::Yield {
                    return Step::Yield;
                }
                desktop_item(host, ty, id);
            }
            Op::BbsPost { thread, post } | Op::BbsPost7 { thread, post } => {
                let s = host.save();
                let (t, p) = (thread as i32, post as i32);
                if play {
                    if s.bbs_state(t, p) == 0 {
                        s.set_bbs_state(t, p, if matches!(op, Op::BbsPost { .. }) { 1 } else { 7 });
                    }
                } else {
                    s.set_bbs_state(t, p, 3);
                }
            }
            Op::BbsRemove { thread, post } => host.save().set_bbs_state(thread as i32, post as i32, 0),
            Op::Mail { mail } => deliver(host, play, mail, self.lib.volume),
            Op::MailVol { mail } => {
                // This event's volume index (event / 100) against the volumes cleared.
                let vol = n / 50 / 2;
                let s = host.save();
                let skip = (play && s.mail_state(mail as i32) != 0) || vol < s.clear_flag() as i32;
                if !skip {
                    deliver(host, play, mail, self.lib.volume);
                }
            }
            Op::MailMember { mail, pc } => {
                let s = host.save();
                let skip = (play && s.mail_state(mail as i32) != 0)
                    || s.member_word(off::PARTY_MEMBER_SAVE) & bit32(pc as i32) == 0;
                if !skip {
                    deliver(host, play, mail, self.lib.volume);
                }
            }
            Op::MailRemove { mail } => host.save().set_byte_at(off::MAIL_LIST, 512, mail as i32, 0),
            Op::NewsAdd { news } => {
                let s = host.save();
                if s.news_state(news as i32) == 0 {
                    s.set_byte_at(off::WEBNEWS_LIST, 128, news as i32, 1);
                }
            }
            Op::NewsRemove { news } => host.save().set_byte_at(off::WEBNEWS_LIST, 128, news as i32, 0),

            // --- World flags ----------------------------------------------------------------
            Op::Crisis { .. } if first && !play => {}
            Op::Crisis { num } => host.save().set_u8(off::CRISIS, (num != 0) as u8),
            Op::TownMove { town } => {
                let s = host.save();
                let v = s.i16(off::TOWN_MOVE_FLAG) as i32 | bit32(town as i32) as i32;
                s.set_i16(off::TOWN_MOVE_FLAG, v as i16);
            }
            Op::VirusCore { area } if lv == 1 => {
                let info = host.story_area(area).unwrap_or_default();
                host.generate_area(info.words);
                let s = host.save();
                s.set_list_bit(off::PROTECT_AREA, 5, area as i32);
                for (id, count) in info.protect_items {
                    if count != 0 {
                        bag::del_item(s, 0, bag::IMPORTANT, id, count);
                    }
                }
            }
            Op::AreaBan { field, dungeon, floor, block } => host.save().set_area_ban([field, dungeon, floor, block]),
            Op::AreaUnban { field, dungeon, floor, block } => {
                host.save().clear_area_ban([field, dungeon, floor, block])
            }
            Op::StatusSet { index, num } => host.save().set_byte_at(off::EVENT_STATUS, 80, index as i32, num as i8),
            Op::StatusAdd { index, num } | Op::StatusSub { index, num } => {
                let s = host.save();
                let v = s.status(index as i32) as i32;
                let v = if matches!(op, Op::StatusAdd { .. }) { v + num as i32 } else { v - num as i32 };
                s.set_byte_at(off::EVENT_STATUS, 80, index as i32, v as i8);
            }
            Op::Protect { area } => host.save().set_list_bit(off::PROTECT_AREA, 5, area as i32),
            Op::LastTown { town } => host.save().set_u8(off::LAST_TOWN, town as u8),
            Op::ClearCount {} if play => {
                let s = host.save();
                if !s.parody_on() {
                    s.set_clear_flag(s.clear_flag().wrapping_add(1));
                }
            }

            _ if !play => {}

            // --- Waits and windows (level 2 from here on) -----------------------------------
            Op::Wait { count } => {
                // `for (i = 0; i <= count; i++) Breath(1)`.
                if run.n <= count as i32 {
                    run.n += 1;
                    return Step::Yield;
                }
            }
            Op::Message { msg } => return self.message(host, run, n, msg),
            Op::ClearAnswer {} => {
                self.mng.msg_num = 0;
                self.mng.msg_select = 0;
            }
            Op::Info { msg } => return self.info(host, run, n, msg, MessageKind::Info),
            Op::InfoNow { msg } => return self.info(host, run, n, msg, MessageKind::InfoNow),
            Op::TeachCamera1 {} => return self.teach(host, run, n, 1),
            Op::TeachCamera2 {} => return self.teach(host, run, n, 2),
            Op::TeachCamera3 {} => return self.teach(host, run, n, 3),
            Op::Stream { num } => {
                if run.step == 0 {
                    host.stream(num);
                    run.step = 1;
                }
                if host.busy(Wait::Stream) {
                    return Step::Yield;
                }
                // In The World with the area unchanged, the area's file list
                // dropped before the stream and made again after it (INF main
                // 0x001aa0c8, 0x001aa170): ccRegisterEventMng(0) anew.
                let g = host.game();
                if g.status == 5 && g.area == g.area_prev && (0..=2).contains(&g.area) {
                    host.reload_file_list(&mut self.mng);
                }
            }
            Op::Overlay { num } => {
                let which = match num {
                    0 => Overlay::Demo,
                    1 => Overlay::Desktop,
                    2 => Overlay::Toppage,
                    3 => Overlay::Gcmn,
                    _ => return Step::Done,
                };
                if run.step == 0 {
                    host.load_overlay(which);
                    run.step = 1;
                }
                if host.busy(Wait::Overlay) {
                    return Step::Yield;
                }
            }
            Op::NameEntry {} => {
                // Make the control; then Breath, Main, until Main says done; Breath(2).
                match run.step {
                    0 => {
                        host.name_entry_start();
                        run.step = 1;
                        return Step::Yield;
                    }
                    1 => {
                        if !host.name_entry_step() {
                            return Step::Yield;
                        }
                        run.step = 2;
                    }
                    _ => {}
                }
                if frames(run, 2) {
                    return Step::Yield;
                }
                host.name_entry_end();
            }
            Op::Menu { num } => {
                if run.step == 0 {
                    host.open_menu(num);
                    run.step = 1;
                }
                if run.step == 1 {
                    if frames(run, 2) {
                        return Step::Yield;
                    }
                    run.step = 2;
                }
                if host.field_menu() != -1 {
                    return Step::Yield;
                }
            }
            Op::ShowMap {} => {
                if run.step == 0 {
                    host.sound_effect(97);
                    run.step = 1;
                }
                if !host.show_map() {
                    return Step::Yield;
                }
            }
            Op::RemoveTrap {} => {
                // ccSeOn(228), the effect, Breath(20), EntryAffect.
                if run.step == 0 {
                    host.sound_effect(228);
                    host.remove_trap();
                    run.step = 1;
                }
                if frames(run, 20) {
                    return Step::Yield;
                }
                host.remove_trap_done();
            }
            Op::PirosColour { code } => {
                // Step 0 sets the case up; 1-4 its line, when it tells one;
                // 8 on, the rest of the case.
                const REST: u8 = 8;
                if run.step == 0 {
                    run.step = if host.piros_colour(code) {
                        host.sound_effect(74);
                        1
                    } else {
                        REST
                    };
                }
                if run.step < REST {
                    // The first line (`ccKanjiStrSeparate(text, 0)`) of this
                    // event's message numbered by the save's +0x6510, from
                    // the Parody Mode table when it is on; `DispInfo` waits
                    // for its window to be answered.
                    let lib = self.lib.clone();
                    let show = move |h: &mut H| {
                        let save = h.save();
                        let parody = save.parody_on();
                        let msg = i32::from(save.u8(0x6510) as i8);
                        let line = lib.message(n, msg, parody).and_then(|m| m.lines.first()).map(|t| t.as_bytes());
                        h.info_lines(&[line.unwrap_or_default()]);
                    };
                    if self.announce_from(host, run, 1, show) == Step::Yield {
                        return Step::Yield;
                    }
                    run.step = REST;
                }
                if run.step == REST {
                    host.begin(Wait::PirosColour);
                    run.step = REST + 1;
                }
                if host.busy(Wait::PirosColour) {
                    return Step::Yield;
                }
                host.end(Wait::PirosColour);
            }
            Op::StaffRoll {} => return self.staff_roll(host, run),
            Op::GateHackAnim {} => return self.wait_on(host, run, Wait::GateHackAnim),
            Op::PlayerSkill {} => {
                // Until the command target acts: Breath, then a skill check.
                if run.step == 0 {
                    host.begin(Wait::PlayerSkill);
                    run.step = 1;
                } else {
                    host.player_skill_step();
                }
                if host.busy(Wait::PlayerSkill) {
                    return Step::Yield;
                }
                host.end(Wait::PlayerSkill);
            }

            // --- The event manager's registers ----------------------------------------------
            Op::Entry { ty, code, marker, param } | Op::EntryMc { ty, code, marker, param } => {
                let list =
                    if matches!(op, Op::Entry { .. }) { &mut self.mng.entries } else { &mut self.mng.entries_mc };
                match list.iter_mut().find(|e| e[0] == -1) {
                    Some(e) => *e = [ty, code, marker, param],
                    None => self.fault(n, b, "entry list full: the game stores to address 0"),
                }
            }
            Op::AddOperate { num, except } => self.mng.add_operate(num as i32, except as i32, self.commands()),
            Op::DelOperate { num, except } => self.mng.del_operate(num as i32, except as i32, self.commands()),
            Op::AddOperateSf { num, except } => self.mng.add_operate(num as i32, except as i32, Operations::Field),
            Op::DelOperateSf { num, except } => self.mng.del_operate(num as i32, except as i32, Operations::Field),
            Op::AddTarget { ty, code } => {
                let t = &mut self.mng.targets;
                if !t.contains(&(ty, code))
                    && let Some(slot) = t.iter_mut().find(|s| s.0 == -1)
                {
                    *slot = (ty, code);
                }
            }
            Op::DelTarget { ty, code } => {
                if let Some(slot) = self.mng.targets.iter_mut().find(|s| **s == (ty, code)) {
                    *slot = (-1, -1);
                }
            }
            Op::AddAreaCode { code, except } => {
                let a = &mut self.mng.area_codes;
                if !a.contains(&(code, except))
                    && let Some(slot) = a.iter_mut().find(|s| s.0 < 0)
                {
                    *slot = (code, except);
                }
            }
            Op::DelAreaCode { code, except } => {
                for slot in self.mng.area_codes.iter_mut().filter(|s| **s == (code, except)) {
                    *slot = (-1, -1);
                }
            }
            Op::SetPoint { floor, block, evnum } => {
                if let Some(p) = self.mng.points.iter_mut().find(|p| p.num < 0) {
                    *p = super::EvPoint { floor, block, num: evnum as i32 };
                }
            }
            Op::SetPos { floor, block, posnum, dirc, x, y, z } => {
                let pos = [x as i32 as f32 * 10.0, y as i32 as f32 * 10.0, z as i32 as f32 * 10.0, 1.0];
                self.set_pos(floor, block, posnum as i32, deg2rad(dirc), pos);
                host.event_positions(&self.mng.positions);
            }
            Op::MarkerPos { marker, posnum } => {
                let g = host.game();
                match host.marker(marker) {
                    Some(m) => {
                        self.set_pos(g.floor as i16, g.block as i16, posnum as i32, m.dirc, m.pos);
                        host.event_positions(&self.mng.positions);
                    }
                    None => self.fault(n, b, "marker_pos without a marker in the loaded area"),
                }
            }
            Op::ClearOperate {} => {
                self.mng.operate_set = -1;
                self.mng.operate_target = None;
            }
            Op::ClearAreaCode {} => self.mng.area_code_set = [-1; 3],
            Op::RegistNpc16 {} => self.mng.regist_npc_num = 16,
            Op::BattleReady {} => {
                host.battle_ready();
                self.mng.add_operate(14, 0, self.commands());
            }

            // --- Modes, overlays, sound, the screen -----------------------------------------
            Op::Mode { num } => {
                // Infection's `mode 5` also returns to the last town (INF
                // 0x001b023c); from Mutation on every mode is
                // `ChangeRequest(num, 7)` alone (MUT 0x001c552c).
                if num == 5 && !later {
                    host.change_request(5, 8);
                    let town = host.save().u8(off::LAST_TOWN) as i8 as i32;
                    host.change_area(0, town);
                } else {
                    host.change_request(num as i32, 7);
                }
                self.disable();
            }
            Op::FrameRate { rate } => host.set_frame_rate(rate),
            // ChangeScene's ChangeRequest(6, 7) disables the task and sleeps
            // every task but this one (its flags |= 3, INF 0x001b5a8c): the
            // rest of the pass runs in this frame, with the phase at -1.
            Op::Scene { area, town, field, dungeon, floor, block } => {
                host.change_scene(area, town, field, dungeon, floor, block);
                self.disable();
            }
            Op::Sound { cmd, p0, p1, p2 } => host.sound(cmd, p0, p1, p2),
            Op::Fade { count, alpha } => host.fade(count, alpha, false, later),
            Op::FadeMore { count, alpha } => host.fade(count, alpha, true, later),
            Op::Noise2 {} => host.noise(2),
            Op::Noise1 {} => host.noise(1),
            Op::Noise3 {} => host.noise(3),
            Op::Noise { level } => host.noise(if (1..=3).contains(&level) { level as i32 + 2 } else { 0 }),

            // --- The field ------------------------------------------------------------------
            Op::Remove { ty, code } => host.remove(ty, code),
            Op::MenuBan {} => host.menu_ban(true),
            Op::MenuClear {} => host.menu_ban(false),
            Op::CamLookPos { x, y, z } => host.camera(CameraCommand::LookPos { x, y, z, half: false }),
            Op::CamLookPosHalf { x, y, z } => host.camera(CameraCommand::LookPos { x, y, z, half: true }),
            Op::CamLookChar { ty, code, height } => {
                host.camera(CameraCommand::LookChar { ty, code, height, half: false })
            }
            Op::CamLookCharHalf { ty, code, height } => {
                host.camera(CameraCommand::LookChar { ty, code, height, half: true })
            }
            Op::CamFollowChar { ty, code, height } => host.camera(CameraCommand::FollowChar { ty, code, height }),
            Op::CamLookMarker { marker } => host.camera(CameraCommand::LookMarker { marker, half: false }),
            Op::CamLookMarkerHalf { marker } => host.camera(CameraCommand::LookMarker { marker, half: true }),
            Op::CamPanPos { x, y, z, rate } => host.camera(CameraCommand::PanPos { x, y, z, rate }),
            Op::CamPanChar { ty, code, height, rate } => {
                host.camera(CameraCommand::PanChar { ty, code, height, rate, follow: false })
            }
            Op::CamPanFollow { ty, code, height, rate } => {
                host.camera(CameraCommand::PanChar { ty, code, height, rate, follow: true })
            }
            Op::CamPanMarker { marker, rate } => host.camera(CameraCommand::PanMarker { marker, rate }),
            Op::CamOrbit { rotx, roty, dist } => host.camera(CameraCommand::Orbit { rotx, roty, dist }),
            Op::CamOrbitMove { rotx, roty, dist, rate } => {
                host.camera(CameraCommand::OrbitMove { rotx, roty, dist, rate, degrees: false })
            }
            Op::CamOrbitTurn { rotx, roty, dist, rate } => {
                host.camera(CameraCommand::OrbitMove { rotx, roty, dist, rate, degrees: true })
            }
            Op::CamMode4 {} => host.camera(CameraCommand::Mode4),
            Op::CamzSet { vx, vy, vz, cx, cy, cz } => {
                host.camera(CameraCommand::ZSet { v: [vx, vy, vz], c: [cx, cy, cz] })
            }
            Op::CamzMove { vx, vy, vz, cx, cy, cz, vprate, cprate } => {
                host.camera(CameraCommand::ZMove { v: [vx, vy, vz], c: [cx, cy, cz], vprate, cprate })
            }
            Op::CamzSpeed { vstype, cstype } => host.camera(CameraCommand::ZSpeed { vstype, cstype }),
            Op::CamzPoint { num, vx, vy, vz, cx, cy, cz } => {
                host.camera(CameraCommand::ZPoint { num, v: [vx, vy, vz], c: [cx, cy, cz] })
            }
            Op::CamzPath { num, vprate, cprate, alpha } => {
                host.camera(CameraCommand::ZPath { num, vprate, cprate, alpha })
            }
            Op::Camera { ty, code, height, rotx, roty, dist } => {
                host.camera(CameraCommand::Char { ty, code, height, rotx, roty, dist })
            }
            Op::CameraEnd {} => host.camera(CameraCommand::End),
            Op::CameraEndReset {} => host.camera(CameraCommand::EndReset),
            Op::Radiator { rtype, ty, code, x, y, z, roty, rotz } => {
                host.gimmick(GimmickCommand::Radiator { rtype, ty, code, x, y, z, roty, rotz })
            }
            Op::BossSmoke { floor, block, x, y, z } => {
                host.gimmick(GimmickCommand::BossSmoke { floor, block, x, y, z })
            }
            Op::DeleteGimmick19 {} => host.gimmick(GimmickCommand::DeleteAll19),
            Op::OpenDoor {} => host.gimmick(GimmickCommand::OpenDoor),
            Op::CloseDoor {} => host.gimmick(GimmickCommand::CloseDoor),
            Op::NpcAct { npc, param } => host.npc(NpcCommand::Act { npc, param }),
            Op::NpcWalkPos { npc, x, y, z } => host.npc(NpcCommand::WalkPos { npc, x, y, z }),
            Op::NpcWalkDir { npc, rot, dist } => host.npc(NpcCommand::WalkDir { npc, rot, dist }),
            Op::NpcWalkMarker { npc, marker } => host.npc(NpcCommand::WalkMarker { npc, marker }),
            Op::NpcWalkChar { npc, ty, code, rot, dist } => host.npc(NpcCommand::WalkChar { npc, ty, code, rot, dist }),
            Op::NpcPutMarker { npc, marker } => host.npc(NpcCommand::PutMarker { npc, marker }),
            Op::NpcPut { npc, x, y, z } => host.npc(NpcCommand::Put { npc, x, y, z }),
            Op::NpcTurn { npc, dirc, chg } => host.npc(NpcCommand::Turn { npc, dirc, chg }),
            Op::NpcFace { npc, ty, code, chg } => host.npc(NpcCommand::Face { npc, ty, code, chg }),
            Op::PcAct { pc, act } => host.pc(PcCommand::Act { pc, act }),
            Op::PcWalkPos { pc, x, y, z } => host.pc(PcCommand::WalkPos { pc, x, y, z, run: false }),
            Op::PcRunPos { pc, x, y, z } => host.pc(PcCommand::WalkPos { pc, x, y, z, run: true }),
            Op::PcWalkDir { pc, rot, dist } => host.pc(PcCommand::WalkDir { pc, rot, dist }),
            Op::PcWalkMarker { pc, marker } => host.pc(PcCommand::WalkMarker { pc, marker }),
            Op::PcWalkChar { pc, ty, code, rot, dist } => host.pc(PcCommand::WalkChar { pc, ty, code, rot, dist }),
            Op::PcMode { pc, param } => host.pc(PcCommand::Mode { pc, param }),
            Op::PcCommand { pc, on } => host.pc(PcCommand::Command { pc, on }),
            Op::PcPutMarker { pc, marker } => host.pc(PcCommand::PutMarker { pc, marker }),
            Op::PartyPutMarker { pc, marker } => host.pc(PcCommand::PartyPutMarker { pc, marker }),
            Op::PartyPut { pc, x, y, z } => host.pc(PcCommand::PartyPut { pc, x, y, z }),
            Op::PcPut { pc, x, y, z } => host.pc(PcCommand::Put { pc, x, y, z }),
            Op::PcTurn { pc, dirc, chg } => host.pc(PcCommand::Turn { pc, dirc, chg }),
            Op::PcFace { pc, ty, code, chg } => host.pc(PcCommand::Face { pc, ty, code, chg }),
            Op::PcUseSkill { pc, skill } => host.pc(PcCommand::UseSkill { pc, skill }),
            Op::PcTint { pc, r, g, b, rate } => host.pc(PcCommand::Tint { pc, r, g, b, rate }),
            Op::PcTintOff { pc } => host.pc(PcCommand::TintOff { pc }),
            Op::EnemyPut { enemy, posnum } => {
                let pos = self.mng.position(posnum as i32).map(|p| p.pos);
                host.enemy_put(enemy, pos);
            }
            Op::AffectOn { ty, code, bit } => host.affect(ty, code, bit, true),
            Op::AffectOff { ty, code, bit } => host.affect(ty, code, bit, false),
            Op::PartyAdd { pc } => host.party_add(pc),
            Op::PartyRemove { pc } => host.party_remove(pc),
            Op::Area { area } => host.area(area),
            Op::MapOn {} => host.map_on(),
            // WORLD_MAN::GoPrevRoom and RoomSelect end in ChangeScene, whose
            // ChangeRequest(6, 7) disables the task as `scene` does: the
            // rest of the pass runs with the phase at -1, so no block waiting
            // on the new room starts before its set-up.
            Op::PrevRoom {} if play => {
                host.prev_room();
                self.disable();
            }
            Op::Room { floor, block } if play => {
                host.room(floor, block);
                self.disable();
            }
            Op::RoomPoint { num } if play => {
                if let Some(p) = self.mng.point(num as i32) {
                    host.room(p.floor, p.block);
                    self.disable();
                }
            }
            Op::PrevRoom {} | Op::Room { .. } | Op::RoomPoint { .. } => {}
            Op::Hold { ty, code } => host.hold(Some((ty, code))),
            Op::HoldEnd {} => host.hold(None),
            Op::ClearConditions {} => host.clear_conditions(),
            Op::RestoreConditions {} => host.restore_conditions(),
            Op::ConditionFxOn {} => host.condition_effect(true),
            Op::ConditionFxOff {} => host.condition_effect(false),
            Op::TargetForbid { num } => host.target_forbid(num != 0),
            Op::TransOff { ty, code } => host.trans(ty, code, false),
            Op::TransOn { ty, code } => host.trans(ty, code, true),
            Op::GruntyMail {} => host.save().deliver_race_mail(),
            Op::EndingKanji {} => return self.ending_kanji(host, run),

            // Bookkeeping instructions that do nothing more when playing.
            Op::SaveParty {} | Op::ClearCount {} | Op::VirusCore { .. } => {}
        }
        Step::Done
    }

    /// `teach_camera1..3` (codes 37-39, `INF 0x001ab9b4`): open the prompt,
    /// count frames of camera input (parts 1 and 2: 150 of them; part 3:
    /// one press, then 45 frames), close it.
    fn teach<H: Host + ?Sized>(&mut self, host: &mut H, run: &mut OpRun, n: i32, part: u8) -> Step {
        let k = part as usize - 1;
        let msg = if host.camera_type() != 0 { [55, 56, 57][k] } else { [7, 9, 11][k] };
        if run.step == 0 {
            let parody = host.save().parody_on();
            let lib = self.lib.clone();
            let record = lib.message(n, msg, parody);
            let place = self.place(host);
            host.message_open(&MessageCall {
                event: n as u16,
                msg: msg as i16,
                record,
                kind: MessageKind::Teach(part),
                place,
            });
            run.step = 1;
        }
        if part < 3 {
            // Each frame: count it if there was input, Breath; stop at 150.
            loop {
                if run.step == 1 {
                    if host.teach_input(part) {
                        run.n += 1;
                    }
                    run.step = 2;
                    return Step::Yield;
                }
                if run.n < 150 {
                    run.step = 1;
                    continue;
                }
                break;
            }
        } else {
            if run.step == 1 {
                if !host.teach_input(part) {
                    return Step::Yield;
                }
                run.step = 2;
                run.n = 0;
            }
            if frames(run, 45) {
                return Step::Yield;
            }
        }
        host.message_close();
        Step::Done
    }

    /// `game.pauseFlag` written, which no Japanese volume's instructions do:
    /// they have no pause for an unplugged controller to hold off.
    fn pause_flag<H: Host + ?Sized>(&self, host: &mut H, on: bool) {
        if !self.lib.volume.japan() {
            host.set_pause_flag(on);
        }
    }

    /// Quarantine's `ending_kanji` (code 169, QUA main 0x001c52e8), playing
    /// only: `game.pauseFlag` 1 (0x001c52fc, never cleared), the player at the origin, `KFED.BIN` and
    /// `KFAED.BIN` read (and freed unread), `ending.ccs` loaded, then
    /// `STFROLL_VOL4` started (gcmn 0x004f0a30) and waited for. Japan's
    /// (QUAJ main 0x001e88a0) alike but for the flag.
    fn ending_kanji<H: Host + ?Sized>(&mut self, host: &mut H, run: &mut OpRun) -> Step {
        if run.step == 0 {
            self.pause_flag(host, true);
            host.begin(Wait::EndingKanji);
            run.step = 1;
        }
        if host.busy(Wait::EndingKanji) {
            return Step::Yield;
        }
        host.end(Wait::EndingKanji);
        host.ending_kanji();
        Step::Done
    }

    /// `staff_roll` (code 147) as the volume compiles it ([`RollCase`]):
    /// `pauseFlag` set and the tasks put to sleep, the desktop's staff roll
    /// and 30 frames (not on Quarantine), `pauseFlag` clear (INF
    /// 0x001b1cbc, 0x001b1d34; QUA 0x001c4a9c, 0x001c4ab4, the same frame),
    /// 30 frames a second, then unless in Parody Mode the
    /// wallpapers' boxes (Outbreak, Quarantine), 30 frames after them and
    /// menu 8 until it closes; `ccSndBgmCtrl` (not on Quarantine), a frame,
    /// the tasks woken.
    fn staff_roll<H: Host + ?Sized>(&mut self, host: &mut H, run: &mut OpRun) -> Step {
        let case = RollCase::of(self.lib.volume);
        loop {
            match run.step {
                0 => {
                    self.pause_flag(host, true);
                    host.staff_roll_sleep();
                    if case.roll {
                        host.begin(Wait::StaffRoll);
                        run.step = 1;
                    } else {
                        run.step = 3;
                    }
                }
                1 => {
                    if host.busy(Wait::StaffRoll) {
                        return Step::Yield;
                    }
                    host.end(Wait::StaffRoll);
                    run.step = 2;
                    run.n = 0;
                }
                2 => {
                    if frames(run, 30) {
                        return Step::Yield;
                    }
                    run.step = 3;
                }
                3 => {
                    self.pause_flag(host, false);
                    host.set_frame_rate(2);
                    (run.step, run.n, run.v) = match case.wallpapers {
                        _ if host.save().parody_on() => (8, 0, 0),
                        Some(_) => (WALLPAPER_STEP, 0, 0),
                        None => (5, 0, 0),
                    };
                }
                4 => {
                    if frames(run, 30) {
                        return Step::Yield;
                    }
                    run.step = 5;
                }
                5 => {
                    host.desktop_menu_open(8);
                    run.step = 6;
                    run.n = 0;
                }
                6 => {
                    if frames(run, 1) {
                        return Step::Yield;
                    }
                    run.step = 7;
                }
                7 => {
                    if host.desktop_menu().menu_type != -1 {
                        return Step::Yield;
                    }
                    run.step = 8;
                }
                8 => {
                    if case.bgm_ctrl {
                        host.bgm_control();
                    }
                    run.step = 9;
                    run.n = 0;
                }
                9 => {
                    if frames(run, 1) {
                        return Step::Yield;
                    }
                    host.staff_roll_done();
                    return Step::Done;
                }
                step => {
                    // Each wallpaper: sound 74, `DispInfo` of the
                    // `desktop_item` line, then its bit in the list.
                    let Some(ids) = case.wallpapers.clone() else { return Step::Done };
                    let k = (step - WALLPAPER_STEP) / 5;
                    let base = WALLPAPER_STEP + 5 * k;
                    let id = ids.start() + i16::from(k);
                    if step == base {
                        host.sound_effect(74);
                        run.step = base + 1;
                    }
                    let item = Announce::DesktopItem { ty: 0, id };
                    if self.announce_from(host, run, base + 1, |h: &mut H| h.announce(item)) == Step::Yield {
                        return Step::Yield;
                    }
                    desktop_item(host, 0, id);
                    (run.step, run.n, run.v) = if id < *ids.end() { (base + 5, 0, 0) } else { (4, 0, 0) };
                }
            }
        }
    }

    fn set_pos(&mut self, floor: i16, block: i16, num: i32, dirc: f32, pos: [f32; 4]) {
        if let Some(p) = self.mng.positions.iter_mut().find(|p| p.num < 0) {
            *p = super::EvPos { floor, block, num, dirc, pos: [pos[0], pos[1], pos[2], 1.0] };
        }
    }

    /// A blocking effect of no fixed shape: begin, poll each frame from the
    /// same frame, end.
    fn wait_on<H: Host + ?Sized>(&mut self, host: &mut H, run: &mut OpRun, w: Wait) -> Step {
        if run.step == 0 {
            host.begin(w);
            run.step = 1;
        }
        if host.busy(w) {
            return Step::Yield;
        }
        host.end(w);
        Step::Done
    }

    /// `message` (code 6): three shapes, by place.
    fn message<H: Host + ?Sized>(&mut self, host: &mut H, run: &mut OpRun, n: i32, msg: i16) -> Step {
        let parody = host.save().parody_on();
        let mode = self.message_mode(n, msg, parody).unwrap_or(0) & 0xff;
        // step 0: wait for the menus, open; 1: fixed frames; 2: poll; 3.. the tail.
        loop {
            match run.step {
                0 => {
                    let place = self.place(host);
                    run.v = place as i32;
                    let asked = place == Place::Desktop
                        && self.lib.volume.revision() >= Revision::Inf
                        && host.desktop_menu().request >= 0;
                    if asked || !self.can_open(host, place, TALK_MENU) {
                        return Step::Yield;
                    }
                    let lib = self.lib.clone();
                    let record = lib.message(n, msg as i32, parody);
                    host.message_open(&MessageCall { event: n as u16, msg, record, kind: MessageKind::Speech, place });
                    run.step = 1;
                    run.n = 0;
                }
                1 => {
                    let lead = if run.v == Place::Setup as i32 { 10 } else { 5 };
                    if frames(run, lead) {
                        return Step::Yield;
                    }
                    run.step = 2;
                }
                2 => {
                    let v = host.message_check();
                    if v == 0 {
                        return Step::Yield;
                    }
                    let place = place_of(run.v);
                    if place != Place::Desktop && mode == 3 {
                        self.mng.msg_num = msg as i32;
                        self.mng.msg_select = v;
                    }
                    if place == Place::Desktop && mode == 0 {
                        host.desktop_message_done();
                    }
                    // The tail: Desktop and Field wait 10 frames after a
                    // plain line (and Field after a question) and then 1;
                    // Setup waits 15 then 2.
                    let tail = match place {
                        Place::Desktop => {
                            if mode == 0 {
                                11
                            } else {
                                1
                            }
                        }
                        Place::Field => {
                            if mode == 0 || mode == 3 {
                                11
                            } else {
                                1
                            }
                        }
                        Place::Setup => 17,
                    };
                    run.step = 3;
                    run.n = 0;
                    run.v |= tail << 8;
                }
                _ => {
                    let tail = run.v >> 8;
                    if frames(run, tail) {
                        return Step::Yield;
                    }
                    if place_of(run.v & 0xff) == Place::Setup && self.lib.message(n, msg as i32, parody).is_some() {
                        host.message_close();
                    }
                    return Step::Done;
                }
            }
        }
    }

    /// `info` and `info_now` (codes 8, 9).
    fn info<H: Host + ?Sized>(&mut self, host: &mut H, run: &mut OpRun, n: i32, msg: i16, kind: MessageKind) -> Step {
        let parody = host.save().parody_on();
        let lib = self.lib.clone();
        let record = lib.message(n, msg as i32, parody);
        let mode = record.map_or(0, |m| m.mode) & 0xff;
        loop {
            match run.step {
                0 => {
                    let place = self.place(host);
                    run.v = place as i32;
                    if !self.can_open(host, place, -1) {
                        return Step::Yield;
                    }
                    host.message_open(&MessageCall { event: n as u16, msg, record, kind, place });
                    run.step = 1;
                    run.n = 0;
                }
                1 => {
                    // After the window opens: 10 frames on the setup screen;
                    // 5 elsewhere, or 10 for info_now (its window has no fade in).
                    let lead = if run.v == Place::Setup as i32 || kind == MessageKind::InfoNow { 10 } else { 5 };
                    if frames(run, lead) {
                        return Step::Yield;
                    }
                    run.step = 2;
                }
                2 => {
                    if host.message_check() == 0 {
                        return Step::Yield;
                    }
                    let place = place_of(run.v);
                    let tail = match place {
                        Place::Desktop => {
                            if mode == 0 {
                                host.message_close();
                                host.desktop_message_done();
                            }
                            10
                        }
                        Place::Field => {
                            host.message_close();
                            10
                        }
                        Place::Setup => {
                            if record.is_some() {
                                10
                            } else {
                                1
                            }
                        }
                    };
                    run.step = 3;
                    run.n = 0;
                    run.v |= tail << 8;
                }
                _ => {
                    if frames(run, run.v >> 8) {
                        return Step::Yield;
                    }
                    if place_of(run.v & 0xff) == Place::Setup && record.is_some() {
                        host.message_close();
                    }
                    return Step::Done;
                }
            }
        }
    }

    /// `ccEvent::DispInfo` for an announcement (sound effect 74 first).
    fn announce<H: Host + ?Sized>(&mut self, host: &mut H, run: &mut OpRun, a: Announce) -> Step {
        if run.step == 0 {
            host.sound_effect(74);
            run.step = 1;
        }
        self.announce_from(host, run, 1, |h: &mut H| h.announce(a))
    }

    /// `DispInfo`'s three shapes, with `run.step` counted from `base`;
    /// `show` opens the window.
    fn announce_from<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        run: &mut OpRun,
        base: u8,
        mut show: impl FnMut(&mut H),
    ) -> Step {
        loop {
            match run.step - base {
                0 => {
                    let place = self.place(host);
                    run.v = place as i32;
                    if !self.can_open(host, place, -1) {
                        return Step::Yield;
                    }
                    show(host);
                    run.step = base + 1;
                    run.n = 0;
                }
                1 => {
                    let lead = if run.v == Place::Setup as i32 { 10 } else { 5 };
                    if frames(run, lead) {
                        return Step::Yield;
                    }
                    run.step = base + 2;
                }
                2 => {
                    if host.message_check() == 0 {
                        return Step::Yield;
                    }
                    let place = place_of(run.v);
                    let tail = match place {
                        Place::Desktop => {
                            host.message_close();
                            host.desktop_message_done();
                            // From America's Mutation on a ccBreathThread(1)
                            // follows dtMenu +0x10 (MUT main 0x001c7d68).
                            if self.lib.volume.after_japan() { 11 } else { 10 }
                        }
                        Place::Field => {
                            host.message_close();
                            10
                        }
                        Place::Setup => 10,
                    };
                    run.step = base + 3;
                    run.n = 0;
                    run.v |= tail << 8;
                }
                _ => {
                    if frames(run, run.v >> 8) {
                        return Step::Yield;
                    }
                    if place_of(run.v & 0xff) == Place::Setup {
                        host.message_close();
                    }
                    return Step::Done;
                }
            }
        }
    }
}

fn place_of(v: i32) -> Place {
    match v & 0xff {
        0 => Place::Setup,
        1 => Place::Desktop,
        _ => Place::Field,
    }
}

/// `DEG2RAD(short)`: `3.1415927 * deg / 32768.0`, the game's single-precision
/// arithmetic (`INF 0x001dabb0`): the argument is a 16-bit angle, not degrees.
///
/// In the EE's arithmetic (`piney_data::field::ee`): the host's IEEE
/// multiply and divide round the last bit differently for half the inputs.
/// This form equals the game's `DEG2RAD` for all 65536 of them (run in
/// `tools/eemu.py`).
pub fn deg2rad(v: i16) -> f32 {
    use piney_data::field::ee::{div, from_int, mul};
    const HALF_TURN: u32 = 0x4700_0000;
    f32::from_bits(div(mul(PI, from_int(i32::from(v))), HALF_TURN))
}

/// An item the events put in Kite's bag (`pc` 0) told to whoever
/// listens; a member's is not Kite's.
fn got_item(pc: i16, category: i16, id: i16, num: i16) {
    let Some(item) = piney_events::Item::new(category.into(), id.into()).filter(|_| pc == 0) else { return };
    let n = u16::try_from(num).unwrap_or(0);
    piney_events::raise(piney_events::Event::GotItem { item, n, from: piney_events::Source::Event });
}

/// `mail` when playing: `NewMail` if the mail never came; when replaying, `ReadNewMail`.
fn deliver<H: Host + ?Sized>(host: &mut H, play: bool, mail: i16, volume: piney_data::volume::Volume) {
    let s = host.save();
    let Ok(m) = usize::try_from(mail) else { return };
    if play {
        if s.mail_state(mail as i32) == 0 {
            s.new_mail(m);
        }
    } else {
        s.read_new_mail(m);
    }
    // Not the game's: the rules hear what the scripts sent.
    if let Some((rules, save)) = host.rules() {
        let sent = piney_rules::hook::MailSent { mail, play };
        rules.tell(volume, &piney_rules::Hook::MailSent(sent), save);
    }
}

/// `gate_add`: the story area into its server's gate list and order, its
/// three words into the word list.
fn gate_add<H: Host + ?Sized>(host: &mut H, area: i16) {
    let info = host.story_area(area).unwrap_or_default();
    let s = host.save();
    s.set_gate_list(info.server, area);
    info.words.into_iter().filter_map(|w| usize::try_from(w.unwrap_or(0)).ok()).for_each(|w| s.set_word(w, true));
}

#[cfg(test)]
mod tests {
    use super::deg2rad;
    use super::{At, OpRun, Vm};
    use crate::host::{Game, Host};
    use crate::ir::Op;
    use piney_data::save::SaveData;

    /// A host that keeps the entries each file list reload was handed.
    #[derive(Clone)]
    struct Reloads {
        save: SaveData,
        game: Game,
        got: Vec<[[i16; 4]; 16]>,
    }

    impl Host for Reloads {
        fn save(&mut self) -> &mut SaveData {
            &mut self.save
        }
        fn game(&self) -> Game {
            self.game
        }
        fn stream(&mut self, _num: i16) {}
        fn busy(&mut self, _w: crate::host::Wait) -> bool {
            false
        }
        fn reload_file_list(&mut self, mng: &mut crate::vm::EventMng) {
            self.got.push(mng.entries);
        }
    }

    /// The stream instruction (case 10, INF main 0x001aa0ac) makes the
    /// area's file list again after its stream only in The World
    /// (`game.status` 5) with the area unchanged (`area == areaPrev`) and in
    /// a town, field or dungeon, with the entries as they are then.
    #[test]
    fn a_stream_in_play_reloads_the_area_s_file_list() {
        let lib = std::sync::Arc::new(crate::vm::Library::new(piney_data::volume::Volume::Inf, []));
        for (status, area, area_prev, reloads) in
            [(5, 0, 0, true), (5, 1, 1, true), (5, 2, 2, true), (5, 1, 0, false), (5, 3, 3, false), (2, 1, 1, false)]
        {
            let mut vm = Vm::new(lib.clone());
            vm.mng.entries[0] = [5, 140, 0, 0];
            let game = Game { status, area, area_prev, ..Game::default() };
            let mut h = Reloads { save: SaveData::new(), game, got: Vec::new() };
            let (mut run, mut set_bit) = (OpRun::default(), false);
            vm.op(&mut h, At { n: 1, b: 0, lv: 2 }, Op::Stream { num: 3 }, &mut run, &mut set_bit);
            let want: Vec<[[i16; 4]; 16]> = if reloads { vec![vm.mng.entries] } else { Vec::new() };
            assert_eq!(h.got, want, "status {status}, area {area}, areaPrev {area_prev}");
        }
    }

    /// A host that keeps `game.pauseFlag`'s writes with their frame; the
    /// staff roll's task ends on its third check.
    #[derive(Clone)]
    struct PauseWrites {
        save: SaveData,
        frame: u32,
        checks: u32,
        writes: Vec<(u32, bool)>,
    }

    impl Host for PauseWrites {
        fn save(&mut self) -> &mut SaveData {
            &mut self.save
        }
        fn game(&self) -> Game {
            Game { status: 2, ..Game::default() }
        }
        fn set_pause_flag(&mut self, on: bool) {
            self.writes.push((self.frame, on));
        }
        fn busy(&mut self, w: crate::host::Wait) -> bool {
            self.checks += u32::from(w == crate::host::Wait::StaffRoll);
            w == crate::host::Wait::StaffRoll && self.checks < 3
        }
        fn staff_roll_sleep(&mut self) {}
        fn begin(&mut self, _w: crate::host::Wait) {}
        fn end(&mut self, _w: crate::host::Wait) {}
        fn set_frame_rate(&mut self, _rate: i16) {}
    }

    /// `staff_roll` (case 147) sets `pauseFlag` at its start and clears it
    /// after the roll and `ccBreathThread(30)` (INF 0x001b1cbc, 0x001b1d34;
    /// MUT 0x001c7084, 0x001c70fc; OUT 0x001bd444, 0x001bd4c0); Quarantine,
    /// with no roll, clears it in the same frame (0x001c4a9c, 0x001c4ab4).
    #[test]
    fn the_staff_roll_holds_the_pause_off() {
        use piney_data::volume::Volume;
        for (volume, cleared) in [(Volume::Inf, 32), (Volume::Mut, 32), (Volume::Out, 32), (Volume::Qua, 0)] {
            let lib = std::sync::Arc::new(crate::vm::Library::new(volume, []));
            let mut vm = Vm::new(lib);
            let mut h = PauseWrites { save: SaveData::new(), frame: 0, checks: 0, writes: Vec::new() };
            let (mut run, mut set_bit) = (OpRun::default(), false);
            while h.writes.len() < 2 && h.frame < 100 {
                vm.op(&mut h, At { n: 1, b: 0, lv: 2 }, Op::StaffRoll {}, &mut run, &mut set_bit);
                h.frame += 1;
            }
            assert_eq!(h.writes, [(0, true), (cleared, false)], "{volume:?}");
        }
    }

    /// Quarantine's `ending_kanji` sets `pauseFlag` and leaves it (QUA main
    /// 0x001c52fc): only `ccGame::Init` clears it. Japan's has no such flag.
    #[test]
    fn the_ending_kanji_sets_the_pause_flag() {
        use piney_data::volume::Volume;
        for (volume, writes) in [(Volume::Qua, vec![(0, true)]), (Volume::QuaJp, vec![])] {
            let lib = std::sync::Arc::new(crate::vm::Library::new(volume, []));
            let mut vm = Vm::new(lib);
            let mut h = PauseWrites { save: SaveData::new(), frame: 0, checks: 0, writes: Vec::new() };
            let (mut run, mut set_bit) = (OpRun::default(), false);
            vm.op(&mut h, At { n: 1, b: 0, lv: 2 }, Op::EndingKanji {}, &mut run, &mut set_bit);
            assert_eq!(h.writes, writes, "{volume:?}");
        }
    }

    /// Values of the game's `DEG2RAD` (run in `tools/eemu.py`) where the
    /// host's IEEE arithmetic comes out one bit higher.
    #[test]
    fn deg2rad_is_the_games() {
        assert_eq!(deg2rad(-32767).to_bits(), 0xc049_0e48);
        assert_eq!(deg2rad(-32766).to_bits(), 0xc049_0cb6);
        assert_eq!(deg2rad(-32765).to_bits(), 0xc049_0b24);
        assert_eq!(deg2rad(32767).to_bits(), 0x4049_0e48);
        assert_eq!(deg2rad(0).to_bits(), 0);
    }
}
