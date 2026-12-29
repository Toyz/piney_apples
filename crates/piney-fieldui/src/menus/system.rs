//! `SystemMenu` (gcmn 0x00528810): the PERSONAL lists (menus 0, 1, 2:
//! town, field, dungeon; the triangle button) and OPTION (12, START). Gate
//! Out is greyed in battle or while the events hold operation 14; Skills,
//! Items and Key Items while the player is down, where OK on them says
//! "Cannot be used while dead.". The steps are in docs/engine/field-ui.md.

use crate::Request;
use crate::ctrl::{After, Cont, Ctx, Flow, MenuCtrl, SE_BACK, SE_BUZZ, SE_OK};
use crate::menus::{check_operate, own};
use piney_desktop::draw::kanji::slots::push_slot;

/// The rows of a list: each item's name in a slot.
pub fn item_rows(m: &MenuCtrl, x: &Ctx) -> Vec<u8> {
    let l = m.list();
    let mut buf = Vec::new();
    for &it in l.items.iter().take(l.y.max(0) as usize) {
        let name = m.lists.get(it.max(0) as usize).map(|l| l.name.clone()).unwrap_or_default();
        push_slot(x.texts.volume, &mut buf, &name);
    }
    buf
}

/// `ccKanji::Extract(menuKanji, s)`.
pub fn extract_menu(m: &mut MenuCtrl, s: Vec<u8>) {
    m.note(|| format!("[\"extract\",\"kanji\",\"{}\"]", String::from_utf8_lossy(&s)));
    m.kanji_text = s;
}

/// From Mutation, on fields 8 and 13 a menu's row 6 (PERSONAL's Key Items)
/// is greyed and OK on it only buzzes (sound 20) (`SystemMenu`, MUT gcmn
/// 0x00546ec4, 0x00546f50; OUT and QUA alike); on Japan's Vol. 4 on field 8
/// alone (QUAJ 0x00564434). Not the OPTION list (12).
fn no_row_6(m: &MenuCtrl, x: &Ctx) -> bool {
    let v = x.texts.volume;
    m.menu != 12
        && match x.world.game.field {
            8 => v.later(),
            13 => v.after_japan(),
            _ => false,
        }
}

pub fn system_menu(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    match m.proccess {
        0 => {
            own::list_as_was(m);
            let rows = item_rows(m, x);
            extract_menu(m, rows);
            own::list_opens(m, x);
            x.req.push(Request::TargetFix(true));
            x.change_target(None);
            m.bg_status = 1;
            let g = x.world.game;
            // Gate Out follows Area Information, which Japan's Vol. 1 lacks.
            let gate_out = if x.texts.volume.first() { 0x40 } else { 0x80 };
            match m.menu {
                1 => {
                    if g.in_battle != 0 || !check_operate(x, 14, 1) {
                        m.reverse_head |= gate_out;
                    }
                }
                2 if (g.dungeon_type == 8 || g.dungeon_type == 9) && (g.in_battle != 0 || !check_operate(x, 14, 1)) => {
                    m.reverse_head |= gate_out;
                }
                _ => {}
            }
            if m.menu != 12 && x.world.player_dead {
                m.reverse_head |= 7;
            }
            if no_row_6(m, x) {
                m.reverse_head |= 0x40;
            }
            let l = m.list_mut();
            let rows = l.y.max(l.my);
            if l.select >= rows {
                l.select = rows - 1;
            }
            if l.select < 0 {
                l.select = 0;
            }
            m.proccess += 1;
        }
        1 => {
            if !own::list_moves(m, x) {
                m.select(0, 0, true, x);
            }
            if x.pushed_ok()
                && !x.pushed_cancel()
                && let Some(flow) = own::list_ok(m, x)
            {
                return flow;
            }
            if no_row_6(m, x) && m.list().select == 6 && x.pushed_ok() {
                x.se(SE_BUZZ);
                return Flow::Done;
            }
            let key = if x.pushed_cancel() {
                x.se(SE_BACK);
                Some(false)
            } else if x.pushed_ok() {
                x.se(SE_OK);
                Some(true)
            } else {
                None
            };
            match key {
                Some(false) => {
                    let prev = m.list().prev;
                    if prev == -1 {
                        m.menu_next = -1;
                        m.menu_status = 3;
                        m.bg_status = 3;
                        let woke = m.breathe_close(x);
                        return Flow::Breathed(Cont { woke, cursors: false, after: After::SystemHelp });
                    }
                    m.back_to_prev(prev);
                }
                Some(true) => {
                    let sel = m.list().select;
                    if m.menu != 12 && (0..=2).contains(&sel) && x.world.player_dead {
                        m.menu_status = 3;
                        m.proccess += 1;
                    } else {
                        let menu = m.menu;
                        let flow = m.change_menu(x);
                        if let Flow::Breathed(c) = flow {
                            let after = if menu == 12 { After::SystemHelp } else { After::SystemChanged };
                            return Flow::Breathed(Cont { after, ..c });
                        }
                        if menu != 12 {
                            after_change(m);
                        }
                    }
                }
                None => {}
            }
        }
        2 => {
            if m.menu_status == 0 {
                let info = x.texts.dead_info.clone();
                m.open_info(x, [Some(&info), None, None, None]);
                m.note(|| "[\"open_info\"]".into());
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
            if w >= 11 {
                m.menu_status = 1;
                m.proccess = 1;
            }
        }
        _ => {}
    }
    help(m, x);
    Flow::Done
}

/// The desktop message's requests as the field's.
pub fn push_msg_requests(x: &mut Ctx, req: Vec<piney_desktop::Request>) {
    for r in req {
        match r {
            piney_desktop::Request::Se(s) => x.se(s.0),
            piney_desktop::Request::VoiceStop => x.req.push(Request::VoiceStop),
            _ => {}
        }
    }
}

/// After `ChangeMenu` from PERSONAL: Equipment starts at the first member.
pub fn after_change(m: &mut MenuCtrl) {
    if m.list().select == 5 {
        m.first_time = 1;
        m.set_equip_spc_num(0);
    }
}

/// The list's help line: `DispMsg({0x100, lines}, 0)` while `proccess` is
/// below 2 (0x00528d68).
pub fn help(m: &mut MenuCtrl, x: &mut Ctx) {
    if m.proccess >= 2 || own::list_help(m, x) {
        return;
    }
    let mut a1 = i32::from(m.list().select);
    let lines = match m.menu {
        12 => {
            // Six rows in Japanese, eight in English.
            a1 = a1.clamp(0, x.texts.option_help.len() as i32 - 1);
            x.texts.option_help.get(a1 as usize)
        }
        // The lists without Area Information: row 6 is Gate Out.
        1 if x.texts.volume.first() => {
            let line = if a1 >= 6 { 7 } else { a1 };
            x.texts.personal_help.get(line as usize)
        }
        2 if x.texts.volume.first() => x.texts.personal_help.get(a1 as usize),
        0 => {
            if a1 >= 7 {
                a1 = 8;
            }
            x.texts.personal_help.get(a1 as usize)
        }
        1 => {
            if a1 == 6 {
                a1 = 9;
            } else if a1 >= 7 {
                a1 = 7;
            }
            x.texts.personal_help.get(a1 as usize)
        }
        2 => {
            if a1 >= 6 {
                a1 = 9;
            }
            x.texts.personal_help.get(a1 as usize)
        }
        _ => None,
    };
    let Some(lines) = lines.cloned() else { return };
    if lines[0].is_empty() && lines[1].is_empty() {
        return;
    }
    let names = x.save.names();
    m.msg.disp_msg(0x100, None, [Some(&lines[0]), Some(&lines[1]), Some(&lines[2])], &names);
}
