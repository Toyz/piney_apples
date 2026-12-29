//! `SkillMenu` (gcmn 0x0052cae0, menu 4) and `SkillMenuDisp` (0x0052d180,
//! menus 4, 72 and 81): the Skills list, a page each for attack, magic,
//! recovery, strengthen, weaken and (with the bracelet) Data Drain. OK on a
//! skill refuses in town, short of SP, or Data Drain while the events hold
//! operation 17 or `eventStatus[40]`; else TARGET (65). The steps are in
//! docs/engine/field-ui.md (Skills).

use piney_desktop::eef::from_int;

use crate::ctrl::{Ctx, Flow, MenuCtrl, SE_BACK, SE_OK};
use crate::items::{self, PLCOL, SKILL_SLOTS};
use crate::menus::check_operate;
use crate::menus::system::push_msg_requests;
use crate::skills;
use crate::spr::{font_type, make_num, slot_rows};
use crate::window::{SelectBox, disp_button, disp_scroll_bar, disp_square_tag, set_type};
use crate::world::CharInfo;
use piney_data::volume::{Game, Volume};
use piney_desktop::draw::kanji::slots::push_slot;
use piney_rules::hook::Row;

/// The help a blocked Data Drain says: Kite's promise (2), or from
/// `volumeNum` 4 on "Cannot use Data Drain." (3; the test is on every disc,
/// QUA gcmn 0x00439070, OUT 0x00546760).
fn drain_blocked_help(v: Volume) -> i16 {
    if v.game() == Game::Quarantine { 3 } else { 2 }
}

/// `SetSkillList(0, page, list, 1)`: the list's count into `my`.
pub fn set_skill_list_fit(m: &mut MenuCtrl, x: &mut Ctx, pc: usize) -> [i16; SKILL_SLOTS] {
    let i = m.cur();
    let list = skills::listed(x, pc, m.lists[i].page.into());
    items::fit_list(&mut m.lists[i], items::count(&list));
    list
}

/// Whose skills Skills lists: Kite's, or the member's who leads.
fn whose(x: &Ctx) -> usize {
    match x.world.lead {
        0 => 0,
        _ => x.world.played().map_or(0, |c| x.member(c.id.into())),
    }
}

/// Why Skills would not use a skill.
pub(crate) enum No {
    /// With this row of its help.
    Help(i16),
    /// The menu shut without a word: Data Drain on Japan's Vol. 1.
    Shut,
}

/// Why Skills would not use `sel` now; None when it would.
pub(crate) fn refused(x: &mut Ctx, sel: i16) -> Option<No> {
    let first = x.texts.volume.first();
    let cost = x.texts.items.skill(i32::from(sel)).map_or(0, |p| p.cost);
    let sp = x.world.played().map_or(0, |p| p.sp);
    if x.world.game.area == 0 {
        Some(No::Help(0))
    } else if i32::from(sp) < cost {
        Some(No::Help(1))
    } else if !(2..=5).contains(&sel) {
        None
    } else if first {
        // Japan's Vols. 1 and 2 know no promise; Vol. 1 shuts the menu
        // without a word.
        (!check_operate(x, 17, 0)).then_some(No::Shut)
    } else {
        // The promise counts from America's Infection on.
        let promised = !x.texts.volume.early() && x.save.save.u8(items::EVENT_STATUS + 40) != 0;
        let held = !check_operate(x, 17, 0) || promised;
        held.then(|| No::Help(drain_blocked_help(x.texts.volume)))
    }
}

fn drain_page_status(m: &mut MenuCtrl) {
    m.drain_status = if m.lists[m.cur()].page == 5 { 1 } else { 3 };
}

pub fn skill_menu(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let i = m.cur();
    match m.proccess {
        0 => {
            x.req.push(crate::Request::TargetFix(true));
            x.change_target(None);
            m.exception_disp = 1;
            // Data Drain is Kite's alone.
            if x.save.save.u8(PLCOL) == 0 || x.world.lead != 0 {
                m.lists[i].page_num = 5;
            } else {
                m.lists[i].page_num = 6;
                drain_page_status(m);
            }
            m.bg_status = 1;
            let l = &mut m.lists[i];
            if l.page >= l.page_num {
                l.page = l.page_num - 1;
            }
            if l.page < 0 {
                l.page = 0;
            }
            let pc = whose(x);
            set_skill_list_fit(m, x, pc);
            m.proccess += 1;
        }
        1 => {
            let old_page = m.lists[i].page;
            let pn = i32::from(m.lists[i].page_num);
            m.select_scr(pn, 0, 0, x);
            if old_page != m.lists[i].page {
                m.kanji_alpha = -24;
                drain_page_status(m);
            }
            let pc = whose(x);
            let list = set_skill_list_fit(m, x, pc);
            let cancel = x.pushed_cancel();
            let ok = !cancel && x.pushed_ok();
            if cancel {
                x.se(SE_BACK);
            } else if ok {
                x.se(SE_OK);
            }
            let sel = list.get(m.lists[i].select.max(0) as usize).copied().unwrap_or(-1);
            m.pointed = (sel >= 0).then(|| Row::Skill(sel.into()));
            if cancel {
                m.drain_status = 3;
                let prev = m.lists[i].prev;
                m.back_to_prev(prev);
                return Flow::Done;
            }
            if ok && sel >= 0 {
                let why = match refused(x, sel) {
                    None => {
                        m.change_menu_to(65);
                        return Flow::Done;
                    }
                    Some(No::Shut) => {
                        m.drain_status = 3;
                        return m.close_menu(x);
                    }
                    Some(No::Help(why)) => why,
                };
                m.menu_status = 3;
                m.drain_status = 3;
                m.wait_count = why;
                m.proccess += 1;
                // Japan's Vol. 1 still writes the skill's line this frame.
                if !x.texts.volume.first() {
                    return Flow::Done;
                }
            }
            let names = x.save.names();
            match x.texts.items.skill(i32::from(sel)).filter(|_| sel >= 0) {
                Some(p) => {
                    let p = p.clone();
                    m.msg.disp_msg(
                        0x100,
                        Some(&p.name),
                        [Some(&p.help[0]), Some(&p.help[1]), Some(&p.help[2])],
                        &names,
                    );
                }
                None => m.msg.disp_msg(0x100, None, [None, None, None], &names),
            }
        }
        2 => {
            if m.menu_status == 0 {
                let wc = m.wait_count.max(0) as usize;
                let h = x.texts.skill_help[wc].clone();
                let second = if m.wait_count == 2 { Some(&h[1][..]) } else { None };
                m.open_info(x, [Some(&h[0]), second, None, None]);
                m.proccess += 1;
            }
        }
        3 => {
            let ok = x.save.ok();
            let mut req = Vec::new();
            let r = m.msg.check(x.pad.push.bits(), x.pad.repeat.bits(), ok, &mut req);
            push_msg_requests(x, req);
            if r != 0 {
                m.msg.close();
                m.wait_count = 0;
                m.proccess += 1;
            }
        }
        4 => {
            let w = m.wait_count;
            m.wait_count += 1;
            if w >= 7 {
                drain_page_status(m);
                m.menu_status = 1;
                m.exception_disp = 1;
                m.proccess = 1;
            }
        }
        _ => {}
    }
    Flow::Done
}

/// The member a chat menu (72) is about: the `chatMember`th of party
/// slots 1 and 2 that are filled.
pub fn chat_member(m: &MenuCtrl, x: &Ctx) -> Option<CharInfo> {
    for (c, n) in x.world.party.iter().take(3).skip(1).flatten().zip(0..) {
        if n == m.chat_member() {
            return Some(c.clone());
        }
    }
    // The loop leaves the last filled slot's character.
    x.world.party[1..].iter().rev().flatten().next().cloned()
}

/// Colour 7 while the page is live (`exceptionDisp` 1), else 0.
fn page_colour(m: &MenuCtrl) -> usize {
    if m.exception_disp == 1 { 7 } else { 0 }
}

/// The tabs, the scroll bar, the L1 / R1 buttons and the cursor the item
/// and skill pages share.
pub fn tab_frame(m: &mut MenuCtrl, x: &Ctx, tag: &[u8], item_page: bool) {
    let i = m.cur();
    let l = m.lists[i].clone();
    m.win.dx = 39.0;
    m.win.dy = 96.0;
    disp_square_tag(&mut m.win, i32::from(l.x), i32::from(l.y), i32::from(l.page), i32::from(l.page_num), 8);
    if l.y < l.my {
        m.win.dx = 39.0;
        m.win.dy = 96.0;
        disp_scroll_bar(&mut m.win, i32::from(l.x), i32::from(l.y), i32::from(l.dy), i32::from(l.my));
    }
    m.win.dx = 55.0;
    m.win.dy = 64.0;
    disp_button(&mut m.win, 4, x.count, x.frame_rate);
    m.win.dx = from_int((i32::from(l.x) + 2) * 14 + 23);
    m.win.dy = 64.0;
    disp_button(&mut m.win, 6, x.count, x.frame_rate);
    m.win.cx = 0.0;
    m.win.cy = 0.0;
    if m.kanji_alpha > 0 {
        slot_rows(&mut m.kanji);
        m.kanji.dx = from_int((i32::from(l.page) + 2) * 14 + 39);
        m.kanji.dy = 84.0;
        m.kanji.make_packet(0);
        crate::menus::system::extract_menu(m, tag.to_vec());
    }
    let w = if l.y < l.my { i32::from(l.x) - 1 } else { i32::from(l.x) };
    let df = if m.exception_disp == 2 { 2 } else { 3 };
    let sn = if item_page {
        i32::from(l.select) + (i32::from(l.page) << 8)
    } else {
        i32::from(l.select) + i32::from(l.page) * 20
    };
    let (a, fr) = (m.alpha, x.frame_rate);
    m.cursor.disp(
        &mut m.win,
        SelectBox { x: 39.0, y: from_int((i32::from(l.select) - i32::from(l.dy)) * 20 + 112), w, sn, alpha: a, df },
        fr,
    );
}

/// `SkillMenuDisp`.
pub fn skill_menu_disp(m: &mut MenuCtrl, x: &mut Ctx) {
    let i = m.cur();
    let who = if m.menu == 72 { chat_member(m, x) } else { x.world.played().cloned() };
    set_type(&mut m.win, 1);
    let c = page_colour(m);
    m.win.set_colour(c);
    m.kanji.set_colour(c);
    m.setting[0].set_colour(c);
    m.font.set_colour(c);
    m.win.set_alpha(m.alpha);
    m.kanji.set_alpha(m.kanji_alpha);
    m.setting[0].set_alpha(m.kanji_alpha);
    m.font.set_alpha(m.kanji_alpha);
    let page = m.lists[i].page;
    let tag = x.texts.skill_tags.get(page.max(0) as usize).cloned().unwrap_or_default();
    tab_frame(m, x, &tag, false);
    let pc = who.as_ref().map_or(0, |c| x.member(c.id.into()));
    let list = skills::listed(x, pc, page.into());
    if m.kanji_alpha <= 0 {
        return;
    }
    slot_rows(&mut m.setting[0]);
    slot_rows(&mut m.setting[1]);
    font_type(&mut m.font, 1);
    let dy = i32::from(m.lists[i].dy);
    let sp = who.as_ref().map_or(0, |c| c.sp);
    let mut buf = Vec::new();
    let (mut row, mut kanji) = (0i32, 0usize);
    for (s2, &skill) in list.iter().enumerate() {
        if skill < 0 || (s2 as i32) < dy {
            continue;
        }
        let Some(p) = x.texts.items.skill(i32::from(skill)).cloned() else { continue };
        push_slot(x.texts.volume, &mut buf, &p.name);
        let bit = 1u32 << s2;
        if x.world.game.area == 0 || i32::from(sp) < p.cost {
            m.reverse_head |= bit;
        } else if items::check_skill_useful(
            &x.texts.items,
            &x.world,
            i32::from(skill),
            items::drain_off(x.texts.volume, &x.save.save),
        ) {
            m.reverse_head &= !bit;
        } else {
            m.reverse_head |= bit;
            if m.menu == 72 && p.like != 180 {
                let pg = m.lists[i].page;
                if x.world.game.in_battle != 0 || !(pg == 0 || pg == 1 || pg == 4) {
                    m.reverse_head &= !bit;
                }
            }
        }
        let c = if m.reverse_head & bit != 0 { 0 } else { 7 };
        m.setting[kanji].set_colour(c);
        m.font.set_colour(c);
        m.setting[kanji].set_alpha(m.kanji_alpha);
        m.font.set_alpha(m.kanji_alpha);
        let y = from_int((row + (kanji as i32) * 8) * 20 + 112);
        m.setting[kanji].dx = 53.0;
        m.setting[kanji].dy = y;
        m.setting[kanji].make_packet(row);
        m.font.dx = 221.0;
        m.font.dy = y;
        make_num(&mut m.font, 3, p.cost);
        row += 1;
        if row >= 8 {
            m.setting_text[kanji] = std::mem::take(&mut buf);
            row = 0;
            kanji += 1;
        }
        if kanji > 0 {
            break;
        }
    }
    if row != 0 {
        m.setting_text[kanji] = buf;
    }
}
