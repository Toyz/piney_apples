//! CHAT's per-member menus: `ChatMenu1` (gcmn 0x0052a950, menu 71) the
//! member's own orders, `ChatMenu2` (0x0052ba80, 72) the skill it is to
//! use (drawn by `SkillMenuDisp`), `ChatMenu3` (0x0052c0b0, 73) whom on.
//! CHAT's Members page opens 71 on the `chatMember`th member; the order
//! goes out as `RequestChatCmd(member, chatAction, target, chatSkill)` with
//! the player's line in the balloon. The rows, warnings and candidates are
//! in docs/engine/field-ui.md (a member's orders). Japan's Vol. 1
//! has four rows in a battle and one outside, its Vol. 2 five and two; the
//! lines of both put the name first and an area skill's other targets are
//! not marked.

use crate::Request;
use crate::ctrl::{Ctx, Flow, MenuCtrl, SE_BACK, SE_OK};
use crate::items::{self, flat_dist};
use crate::menus::chat::shut;
use crate::menus::order;
use crate::menus::skill::set_skill_list_fit;
use crate::menus::system::{extract_menu, push_msg_requests};
use crate::world::CharInfo;
use piney_data::volume::{Region, Revision};
use piney_desktop::draw::kanji::slots::push_slot;
use piney_rules::hook::{Command, PartyOrder, Row};

/// The `chatMember`th filled slot of 1 and 2 and its index (0 or 1); not
/// found, the loop leaves slot 2 (filled or not) and index -1.
fn member_of(m: &MenuCtrl, x: &Ctx) -> (Option<CharInfo>, i32) {
    let mut n = 0;
    for (slot, c) in x.world.party.iter().enumerate().take(3).skip(1) {
        let Some(c) = c else { continue };
        if n == m.chat_member() {
            return (Some(c.clone()), slot as i32 - 1);
        }
        n += 1;
    }
    (x.world.party[2].clone(), -1)
}

/// A piece of a text list, empty past its end.
pub(super) fn piece(v: &[Vec<u8>], k: usize) -> Vec<u8> {
    v.get(k).cloned().unwrap_or_default()
}

/// 71's warning once the menu's window has gone (proccess 10):
/// `deadInfo` alone, or both pieces of `chatMenuWarn[waitCount]` (the
/// second whatever `ccKanjiStrSeparate` finds past the first).
fn warn(m: &mut MenuCtrl, x: &mut Ctx) {
    if m.menu_status != 0 {
        return;
    }
    let w = m.wait_count;
    if w == 0 || x.texts.volume.first() {
        let d = x.texts.dead_info.clone();
        m.open_info(x, [Some(&d), None, None, None]);
    } else {
        let l = x.texts.chat_warn.get(w.max(0) as usize).cloned().unwrap_or_default();
        m.open_info(x, [Some(&l[0]), Some(&l[1]), None, None]);
    }
    m.proccess += 1;
}

/// The message's Check: whether it closed.
fn checked(m: &mut MenuCtrl, x: &mut Ctx) -> bool {
    let ok = x.save.ok();
    let mut req = Vec::new();
    let r = m.msg.check(x.pad.push.bits(), x.pad.repeat.bits(), ok, &mut req);
    push_msg_requests(x, req);
    if r != 0 {
        m.msg.close();
    }
    r != 0
}

/// The cancel and OK of the menu's keys (their sounds), in the game's
/// order: cancel first.
fn keys(x: &mut Ctx) -> (bool, bool) {
    if x.pushed_cancel() {
        x.se(SE_BACK);
        (true, false)
    } else if x.pushed_ok() {
        x.se(SE_OK);
        (false, true)
    } else {
        (false, false)
    }
}

/// `menuList[menu]`'s cursor to the top (select and `dy`), then
/// `ChangeMenu(menu)`.
fn open_list(m: &mut MenuCtrl, menu: i16) {
    let l = &mut m.lists[menu as usize];
    l.select = 0;
    l.dy = 0;
    m.change_menu_to(menu);
}

/// A row of 71: its `chatMenuStr` piece, its `chatAction`, its
/// `chatMenuHelp`, and whether a member without HP is refused it.
pub(super) struct Order {
    pub label: usize,
    pub action: i16,
    help: i32,
    pub living: bool,
}

const SKILL: Order = Order { label: 13, action: 5, help: 13, living: true };
const EQUIPMENT: Order = Order { label: 18, action: 20, help: 17, living: false };
const FIRST_AID: Order = Order { label: 1, action: 16, help: 18, living: true };
const TARGET: Order = Order { label: 12, action: 11, help: 12, living: true };
const ASSEMBLE: Order = Order { label: 14, action: 3, help: 10, living: false };
const STANDBY: Order = Order { label: 15, action: 4, help: 11, living: false };

/// 71's rows in a town, in the field and in a fight.
fn orders(x: &Ctx) -> &'static [Order] {
    let g = &x.world.game;
    let fight = g.in_battle != 0;
    match x.texts.volume.revision() {
        Revision::InfJp if fight => &[ASSEMBLE, STANDBY, TARGET, SKILL],
        Revision::InfJp => &[SKILL],
        _ if g.area == 0 => &[EQUIPMENT],
        Revision::MutJp if fight => &[SKILL, EQUIPMENT, TARGET, ASSEMBLE, STANDBY],
        Revision::MutJp => &[SKILL, EQUIPMENT],
        _ if fight => &[SKILL, EQUIPMENT, FIRST_AID, TARGET, ASSEMBLE, STANDBY],
        _ => &[SKILL, EQUIPMENT, FIRST_AID],
    }
}

/// Those a rule may give in the member's place, but for the skill, which has
/// a page of its own.
const GIVEN: [(&Order, Command); 4] = [
    (&FIRST_AID, Command::FirstAid),
    (&TARGET, Command::Target),
    (&ASSEMBLE, Command::Assemble),
    (&STANDBY, Command::Standby),
];

/// The row of a member's own orders one is.
pub(super) fn own(order: Command) -> Option<&'static Order> {
    match order {
        Command::Skill(_) => Some(&SKILL),
        _ => GIVEN.iter().find(|(_, c)| *c == order).map(|(o, _)| *o),
    }
}

/// One of them under the cursor, for a rule.
fn pointed(member: Option<&CharInfo>, order: Command) -> Option<Row> {
    member.map(|c| Row::Order(PartyOrder { to: Some(c.id.into()), order }))
}

/// The row under the cursor.
fn order_at(x: &Ctx, sel: i16) -> Option<&'static Order> {
    orders(x).get(usize::try_from(sel).ok()?)
}

/// `ChatMenu1` (menu 71).
pub fn chat_menu1(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let i = m.cur();
    let (member, slot) = member_of(m, x);
    match m.proccess {
        0 => {
            let Some(c) = member else {
                m.back_to_list();
                return Flow::Done;
            };
            m.lists[i].disp = 7;
            m.menu_status = 1;
            let mut buf = Vec::new();
            let dead = c.condition[0] != 0;
            for (k, o) in orders(x).iter().enumerate() {
                push_slot(x.texts.volume, &mut buf, &piece(&x.texts.chat_str, o.label));
                let changing = o.action == EQUIPMENT.action && c.check_change_equip() != 0;
                if o.living && dead || changing {
                    m.reverse_head |= 1 << k;
                }
            }
            m.lists[i].y = orders(x).len() as i16;
            extract_menu(m, buf);
            let l = &mut m.lists[i];
            if l.select >= l.y {
                l.select = l.y - 1;
            }
            if l.select < 0 {
                l.select = 0;
            }
            m.proccess += 1;
            Flow::Done
        }
        1 => {
            // Select(0, 0, 1): a3 is still the 1 the dispatch compared.
            m.select(0, 0, true, x);
            m.pointed = order_at(x, m.lists[i].select)
                .and_then(|o| GIVEN.iter().find(|(g, _)| g.action == o.action))
                .and_then(|&(_, order)| pointed(member.as_ref(), order));
            let (cancel, ok) = keys(x);
            if cancel {
                m.back_to_list();
            } else if ok {
                let flow = order(m, x, member.as_ref(), slot);
                if let Some(f) = flow {
                    return f;
                }
            }
            help1(m, x);
            Flow::Done
        }
        10 => {
            warn(m, x);
            Flow::Done
        }
        11 => {
            if checked(m, x) {
                m.wait_count = 0;
                m.proccess += 1;
            }
            Flow::Done
        }
        12 => {
            let w = m.wait_count;
            m.wait_count += 1;
            if w >= 7 {
                m.proccess = 0;
            }
            Flow::Done
        }
        _ => Flow::Done,
    }
}

/// OK on 71's row: a refusal (`Some(Done)`, no help), the menu shut
/// (`Some(Breathed)`), or `None` (the help after).
fn order(m: &mut MenuCtrl, x: &mut Ctx, member: Option<&CharInfo>, slot: i32) -> Option<Flow> {
    let i = m.cur();
    let sel = m.lists[i].select;
    let order = order_at(x, sel);
    let refuse = |m: &mut MenuCtrl, w: i16| {
        m.menu_status = 3;
        m.wait_count = w;
        m.proccess = 10;
        Some(Flow::Done)
    };
    if order.is_some_and(|o| o.living) && member.is_some_and(|c| c.condition[0] != 0) {
        // Japan's Vol. 1 leaves `waitCount`: its warning is the same one
        // whatever it is.
        let w = if x.texts.volume.first() { m.wait_count } else { 0 };
        return refuse(m, w);
    }
    if order.is_some_and(|o| o.action == EQUIPMENT.action) {
        // CheckChangeEquip, kept in chatEquipStatus[slot].
        let r = member.map_or(0, CharInfo::check_change_equip);
        if slot >= 0 {
            m.chat_mem[4 + slot as usize] = r;
        }
        match r {
            7 => return refuse(m, 1),
            0 => {}
            _ => return refuse(m, 2),
        }
    }
    if let Some(o) = order {
        m.chat_mem[1] = o.action;
    }
    m.chat_mem[2] = -1;
    match m.chat_mem[1] {
        20 => {
            if let Some(c) = member_by_count(m, x) {
                m.set_equip_spc_num(c.id);
                m.change_menu_to(63);
                m.first_time = 1;
            }
            None
        }
        5 => {
            open_list(m, 72);
            None
        }
        11 => {
            open_list(m, 73);
            None
        }
        cmd @ (16 | 3 | 4) => {
            let mut line = Vec::new();
            if let Some(c) = member_by_count(m, x) {
                x.req.push(Request::ChatOrder { member: c.handle, cmd: i32::from(cmd), target: 0, skill: 0 });
                line.extend_from_slice(&c.name);
            }
            line.extend_from_slice(&piece(&x.texts.chat_action, 0));
            let k = match cmd {
                16 => 9,
                3 => 7,
                _ => 8,
            };
            line.extend_from_slice(&piece(&x.texts.chat_action, k));
            crate::chat_msg::open_player(m, x, line);
            Some(shut(m, x))
        }
        _ => None,
    }
}

/// The `chatMember`th filled slot of 1 and 2 (the orders' own loop: none
/// when it is not there).
fn member_by_count(m: &MenuCtrl, x: &Ctx) -> Option<CharInfo> {
    for (c, n) in x.world.party.iter().take(3).skip(1).flatten().zip(0..) {
        if n == m.chat_member() {
            return Some(c.clone());
        }
    }
    None
}

/// 71's help: the row's `chatMenuHelp` (DispMsg).
pub fn help1(m: &mut MenuCtrl, x: &mut Ctx) {
    let k = order_at(x, m.list().select).map_or(EQUIPMENT.help, |o| o.help);
    disp_help(m, x, k);
}

/// `ccMsg->DispMsg` of `chatMenuHelp[k]`'s three lines.
fn disp_help(m: &mut MenuCtrl, x: &mut Ctx, k: i32) {
    let h = x.texts.chat_help.get(k.max(0) as usize).cloned().unwrap_or_default();
    let names = x.save.names();
    m.msg.disp_msg(0x100, None, [Some(&h[0]), Some(&h[1]), Some(&h[2])], &names);
}

/// `ChatMenu2` (menu 72).
pub fn chat_menu2(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let i = m.cur();
    let first = x.texts.volume.first();
    let (member, _) = member_of(m, x);
    match m.proccess {
        0 => {
            let Some(c) = member else {
                m.back_to_list();
                return Flow::Done;
            };
            m.menu_status = if first { 1 } else { m.menu_status };
            let pc = c.id.max(0) as usize;
            let known = (0..items::SKILL_SLOTS).filter(|&k| items::save_skill(x.save, pc, k) >= 0).count();
            if known == 0 {
                let w = x.texts.chat_warn[0].clone();
                m.open_info(x, [Some(&w[0]), None, None, None]);
                m.proccess = if first { 10 } else { 11 };
                return Flow::Done;
            }
            m.exception_disp = 1;
            m.lists[i].page_num = 5;
            m.menu_status = 1;
            m.bg_status = 1;
            let l = &mut m.lists[i];
            if l.page >= l.page_num {
                l.page = l.page_num - 1;
            }
            if l.page < 0 {
                l.page = 0;
            }
            set_skill_list_fit(m, x, pc);
            m.proccess += 1;
            Flow::Done
        }
        1 => {
            let theirs = member.is_some();
            let c = member.unwrap_or_default();
            let pc = c.id.max(0) as usize;
            let old_page = m.lists[i].page;
            let pn = i32::from(m.lists[i].page_num);
            m.select_scr(pn, 0, 0, x);
            if old_page != m.lists[i].page {
                m.kanji_alpha = 0;
            }
            let list = set_skill_list_fit(m, x, pc);
            let (cancel, ok) = keys(x);
            let sel = list.get(m.lists[i].select.max(0) as usize).copied().unwrap_or(-1);
            m.pointed = pointed((theirs && sel >= 0).then_some(&c), Command::Skill(sel.into()));
            if cancel {
                m.back_to_list();
                return Flow::Done;
            }
            if ok && sel >= 0 {
                let cost = x.texts.items.skill(i32::from(sel)).map_or(0, |p| p.cost);
                if i32::from(c.sp) < cost {
                    m.menu_status = 3;
                    m.wait_count = 1;
                    m.proccess = 10;
                } else {
                    m.chat_mem[2] = sel;
                    m.change_menu_to(73);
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
            Flow::Done
        }
        10 => {
            if m.menu_status == 0 {
                let h = x.texts.skill_help.get(m.wait_count.clamp(0, 2) as usize).cloned().unwrap_or_default();
                m.open_info(x, [Some(&h[0]), None, None, None]);
                m.proccess += 1;
            }
            Flow::Done
        }
        11 => {
            if checked(m, x) {
                m.wait_count = 0;
                m.proccess += 1;
            }
            Flow::Done
        }
        12 => {
            let w = m.wait_count;
            m.wait_count += 1;
            if w >= 7 {
                if first {
                    m.proccess = 0;
                } else {
                    m.back_to_list();
                }
            }
            Flow::Done
        }
        _ => Flow::Done,
    }
}

/// 73's candidates: the party for a skill that goes to allies, else the
/// enemies in reach and in view.
pub(super) fn candidates(x: &Ctx, skill: i16) -> Vec<CharInfo> {
    let w = &x.world;
    let skill = i32::from(skill);
    let mut out = Vec::new();
    let ally = skill >= 0 && x.texts.items.skill(skill).is_some_and(|p| p.target_type & 3 != 0);
    if ally {
        for c in w.party.iter().flatten() {
            let d = c.condition[0];
            let take = if x.texts.items.revives(skill) { d != 0 && d != 5 } else { d == 0 };
            if take {
                out.push(c.clone());
            }
        }
        return out;
    }
    // Japan's Vols. 1 and 2 look at the nearest 16 of anything, the later
    // programs at the nearest 16 enemies.
    let near = if x.texts.volume.early() { 16 } else { usize::MAX };
    for c in w.sorted.iter().take(near) {
        if piney_desktop::eef::le(c.cmnd_dist, 2200.0) && c.is(0xe0) && c.condition[0] == 0 && c.in_view {
            out.push(c.clone());
            if out.len() >= 16 {
                break;
            }
        }
    }
    out
}

/// An area skill's other targets around the target (`targetRange` plus
/// each one's width).
fn sub_targets(m: &mut MenuCtrl, x: &Ctx) {
    let Some(p) = x.texts.items.skill(i32::from(m.chat_mem[2])).cloned() else { return };
    if p.kind & 0x6000 == 0 {
        return;
    }
    let Some(t) = x.target.clone() else { return };
    let chain = if t.is(6) {
        &x.world.pc_chain
    } else if t.is(0xe0) {
        &x.world.ene_chain
    } else {
        &x.world.obj_chain
    };
    let mut n = 0;
    for c in chain {
        if c.handle == t.handle || c.condition[0] != 0 {
            continue;
        }
        let d = flat_dist(x.texts.volume, c.pos_p, t.pos_p);
        if piney_desktop::eef::le(d, piney_desktop::eef::add(p.target_range, c.width)) {
            m.sub_target[n] = c.handle;
            n += 1;
            if n >= 16 {
                break;
            }
        }
    }
}

/// The player's line for `chatAction` with `chatSkill` after the member's name
/// and its comma: `None` for an order that names nobody. Kite goes unnamed as
/// a skill's target, as does no one, and the member is "yourself"; Japanese
/// names the target first, English the verb.
pub(super) fn spoken(
    x: &Ctx,
    (action, skill): (i16, i16),
    member: Option<&CharInfo>,
    target: Option<&CharInfo>,
) -> Option<Vec<u8>> {
    let t = &x.texts;
    let act = |k: usize| piece(&t.chat_action, k);
    let japan = t.volume.region() == Region::Japan;
    let name = target.map(|c| c.name.clone()).unwrap_or_default();
    let is = |c: Option<&CharInfo>| target.zip(c).is_some_and(|(t, c)| t.handle == c.handle);
    let line = match action {
        11 if japan => [name, act(1)].concat(),
        11 => [act(1), name, act(10)].concat(),
        5 => {
            let skill = t.items.skill(i32::from(skill)).map(|p| p.name.clone()).unwrap_or_default();
            let on = if is(member) { act(2) } else { name };
            match (target.is_none() || is(x.world.party[0].as_ref()), japan) {
                (true, true) => [skill, act(4)].concat(),
                (false, true) => [on, act(3), skill, act(4)].concat(),
                (true, false) => [act(4), skill, act(10)].concat(),
                (false, false) => [act(4), skill, act(3), on, act(10)].concat(),
            }
        }
        _ => return None,
    };
    Some(line)
}

/// `ChatMenu3` (menu 73).
pub fn chat_menu3(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let i = m.cur();
    let (member, _) = member_of(m, x);
    let cands = candidates(x, m.chat_mem[2]);
    match m.proccess {
        0 => {
            let l = &mut m.lists[i];
            l.disp = 4;
            l.select = 0;
            l.dy = 0;
            l.my = cands.len() as i16;
            l.y = 0;
            if l.my <= 0 {
                let w = x.texts.target_warn.clone();
                m.open_info(x, [Some(&w), None, None, None]);
                m.proccess = 10;
                return Flow::Done;
            }
            l.y = l.my.min(8);
            l.disp = 6;
            m.menu_status = 1;
            m.bg_status = 3;
            m.proccess += 1;
        }
        1 => {}
        10 => {
            if checked(m, x) {
                if m.quick_done() {
                    return m.close_menu(x);
                }
                m.back_to_list();
            }
            return Flow::Done;
        }
        _ => return Flow::Done,
    }
    let l = m.lists[i].clone();
    let mut buf = Vec::new();
    for (k, c) in cands.iter().enumerate() {
        let k = k as i16;
        if k < l.dy {
            continue;
        }
        push_slot(x.texts.volume, &mut buf, &c.name);
        if k - l.dy >= l.y - 1 {
            break;
        }
    }
    extract_menu(m, buf);
    m.select_scr(0, 0, 0, x);
    let sel = m.lists[i].select.max(0) as usize;
    x.change_target(cands.get(sel));
    if !x.texts.volume.early() {
        sub_targets(m, x);
    }
    let (cancel, ok) = keys(x);
    if cancel {
        x.change_target(None);
        if m.quick_done() {
            return m.close_menu(x);
        }
        m.bg_status = 1;
        m.back_to_list();
        return Flow::Done;
    }
    if ok {
        let target = cands.get(sel).cloned();
        if let Some(o) = m.quick_order() {
            if let Ok(to) = order::whom(x, o) {
                order::give(m, x, o, &to, target.as_ref());
            }
            x.change_target(None);
            m.quick_done();
            return m.close_menu(x);
        }
        let t = &x.texts;
        let mut line = Vec::new();
        if let Some(c) = &member {
            x.req.push(Request::ChatOrder {
                member: c.handle,
                cmd: i32::from(m.chat_mem[1]),
                target: target.as_ref().map_or(0, |t| t.handle),
                skill: i32::from(m.chat_mem[2]),
            });
            line.extend_from_slice(&c.name);
        }
        line.extend_from_slice(&piece(&t.chat_action, 0));
        if let Some(rest) = spoken(x, (m.chat_mem[1], m.chat_mem[2]), member.as_ref(), target.as_ref()) {
            line.extend_from_slice(&rest);
            crate::chat_msg::open_player(m, x, line);
        }
        x.change_target(None);
        return shut(m, x);
    }
    help3(m, x);
    Flow::Done
}

/// 73's help while its `proccess` is 1: `chatMenuHelp` 12, or 13 with a
/// skill.
pub fn help3(m: &mut MenuCtrl, x: &mut Ctx) {
    if m.proccess != 1 {
        return;
    }
    let k = if m.chat_mem[2] >= 0 { 13 } else { 12 };
    disp_help(m, x, k);
}
