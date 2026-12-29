//! `ImportantItemMenu` (gcmn 0x0052f980, menu 6, Key Items) with
//! `ImportantItemMenuDisp` (0x005305d0), and `ThrowItemMenu` (0x00530d60,
//! menu 7, Discard Item) with `ThrowItemMenuDisp` (0x00531820). Key Items
//! lists `saveData.impItemList[291]` (+0xcfc) by page
//! (`SetImportantItemList` 0x005274f0): Event Items, Grunty Food, Virus
//! Cores, the Book of 1000. Discard Item runs over the player's items as
//! the Items menu shows them. The steps are in docs/engine/field-ui.md
//! (PERSONAL's pages).

use piney_desktop::eef::from_int;

use piney_battle::rules::item::{grunty_called, item_useful};
use piney_data::save::bag;
use piney_data::volume::{Region, Revision, Volume};

use crate::Request;
use crate::ctrl::{Ctx, Flow, MenuCtrl, SE_MOVE, SE_OK};
use crate::flute::{self, Comes};
use crate::items::{self, ITEMS, Item};
use crate::menus::personal::{self, Tail, check, check_fade, delete_fade, key, open_info2, pers};
use crate::menus::system::extract_menu;
use crate::names::Names;
use crate::spr::{font_type, make_num, slot_rows};
use crate::window::{SelectBox, disp_button, disp_scroll_bar, disp_square_tag, set_type};
use piney_desktop::draw::kanji::slots::push_slot;

/// `saveData.impItemList` (+0xcfc): how many of each key item, 287 kinds on
/// Japan's Vol. 1.
pub fn key_items(volume: Volume) -> usize {
    if volume.first() { 287 } else { 291 }
}
/// The Grunty Flute and the Ryu Books.
pub const GRUNTY_FLUTE: i16 = 49;
pub const RYU_BOOKS: std::ops::Range<i16> = 273..281;

/// `SetImportantItemList(page, list, 0)` (0x005274f0): the key items held
/// on a page, `{id, 15, count}` each; the rest of the list empty.
pub fn important_list(volume: Volume, save: &piney_desktop::SaveState, page: i32) -> Vec<Item> {
    let kinds = key_items(volume);
    let mut out = vec![Item::NONE; kinds];
    let mut n = 0;
    for id in 0..kinds {
        let count = save.save.u8(items::IMP_ITEM_LIST + id) as i8;
        if count <= 0 {
            continue;
        }
        let take = match page {
            0 => (42..74).contains(&id) || id >= 281,
            1 => (26..42).contains(&id),
            2 => id < 26,
            3 => (273..281).contains(&id),
            _ => false,
        };
        if take {
            out[n] = Item { id: id as i16, cat: 15, num: count };
            n += 1;
        }
    }
    out
}

/// `SetImportantItemList(page, list, 1)`: the list and its count fitted.
fn important_list_fit(m: &mut MenuCtrl, x: &Ctx) -> Vec<Item> {
    let i = m.cur();
    let list = important_list(x.texts.volume, x.save, i32::from(m.lists[i].page));
    let n = list.iter().filter(|it| it.cat >= 0).count() as i16;
    items::fit_list(&mut m.lists[i], n);
    list
}

/// The item's name and comment as the help line (`DispMsg` emode 0x100),
/// or an empty one.
fn item_help(m: &mut MenuCtrl, x: &Ctx, it: Item) {
    let names = x.save.names();
    let p = x.texts.items.item(i32::from(it.cat), i32::from(it.id)).filter(|_| it.cat >= 0 && it.id >= 0);
    match p {
        Some(p) => {
            let p = p.clone();
            m.msg.disp_msg(
                0x100,
                Some(&p.name),
                [Some(&p.comment[0]), Some(&p.comment[1]), Some(&p.comment[2])],
                &names,
            );
        }
        None => m.msg.disp_msg(0x100, None, [None, None, None], &names),
    }
}

fn refuse(m: &mut MenuCtrl, help: i16) {
    m.wait_count = help;
    m.proccess = 10;
}

/// `ImportantItemMenu` (menu 6).
pub fn important_item_menu(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let i = m.cur();
    match m.proccess {
        0 => {
            x.req.push(Request::TargetFix(true));
            x.change_target(None);
            m.exception_disp = 1;
            m.bg_status = 1;
            let l = &mut m.lists[i];
            l.page_num = if x.save.save.u8(items::PLCOL) == 0 {
                2
            } else if x.save.parody() {
                3
            } else {
                4
            };
            if l.page >= l.page_num {
                l.page = l.page_num - 1;
            }
            if l.page < 0 {
                l.page = 0;
            }
            important_list_fit(m, x);
            m.proccess += 1;
        }
        1 => {
            let old_page = m.lists[i].page;
            let pn = i32::from(m.lists[i].page_num);
            m.select_scr(pn, 0, 0, x);
            if old_page != m.lists[i].page {
                m.kanji_alpha = -24;
            }
            let list = important_list_fit(m, x);
            let it = list.get(m.lists[i].select.max(0) as usize).copied().unwrap_or(Item::NONE);
            match key(x) {
                Some(false) => {
                    let prev = m.lists[i].prev;
                    m.back_to_prev(prev);
                    return Flow::Done;
                }
                Some(true) if it.cat >= 0 => {
                    let (cat, id) = (i32::from(it.cat), i32::from(it.id));
                    let useful = item_useful(x.texts.volume, cat, id);
                    let g = x.world.game;
                    if useful == 0 {
                        m.menu_status = 3;
                        refuse(m, 0);
                        return Flow::Done;
                    }
                    if g.area == 0 && cat != 12 && cat != 15 {
                        // Refused; the help line still goes up this frame.
                        m.menu_status = 3;
                        refuse(m, 1);
                    } else if useful == 2 {
                        m.menu_status = 3;
                        let early = x.texts.volume.early();
                        if cat == 15 && it.id == GRUNTY_FLUTE {
                            if g.area == 1 && flute_refused(x.texts.volume, g.field) {
                                refuse(m, 4);
                            } else if g.in_battle != 0 {
                                refuse(m, 5);
                            } else if g.area == 1 && early {
                                // ccUseItemRequest picks the Grunty.
                                m.proccess += 1;
                            } else if g.area == 1 {
                                m.proccess = 20;
                            } else if g.area == 2 && (g.dungeon_type == 8 || g.dungeon_type == 9) {
                                refuse(m, 4);
                            } else {
                                refuse(m, 2);
                            }
                        } else if cat == 15 && RYU_BOOKS.contains(&it.id) && g.area != 0 {
                            refuse(m, 8);
                        } else {
                            m.proccess += 1;
                        }
                        return Flow::Done;
                    } else if useful == 1 {
                        m.change_menu_to(65);
                        return Flow::Done;
                    }
                }
                _ => {}
            }
            item_help(m, x, it);
        }
        2 => {
            if m.menu_status != 0 {
                return Flow::Done;
            }
            let list = important_list_fit(m, x);
            let it = list.get(m.lists[i].select.max(0) as usize).copied().unwrap_or(Item::NONE);
            let me = x.world.player().map_or(0, |p| p.handle);
            if x.texts.volume.early() {
                if (it.cat, it.id) == (15, GRUNTY_FLUTE)
                    && let Some(comes) = flute::blown(x)
                {
                    return ruled_flute(m, x, i, comes);
                }
                // Any key item used shuts the menu.
                crate::menus::useitem::call(m, x, me, it.code(), crate::menus::useitem::Resume::Shut);
                return Flow::Done;
            }
            if it.cat == 15 && it.id == GRUNTY_FLUTE {
                x.req.push(Request::UseItem { target: me, code: it.code() });
                return personal::close(m, x);
            }
            if it.cat == 15 && RYU_BOOKS.contains(&it.id) {
                // ccUseItemRequest runs the book to its close, then
                // [`book_closed`].
                crate::menus::useitem::call(m, x, me, it.code(), crate::menus::useitem::Resume::Book);
                return Flow::Done;
            }
            // ccUseItemRequest (the epitaphs' pages and the rest), then
            // proccess 12.
            crate::menus::useitem::call(m, x, me, it.code(), crate::menus::useitem::Resume::KeyItem);
        }
        30 => return grunty_select(m, x),
        31 if m.menu_status == 0 => {
            // Cancel: the key items' list back as it was.
            m.menu_status = 1;
            restore_list(m, i);
            m.lists[i].select = m.temp[0] as i16;
            m.init_cursors();
            m.proccess = 0;
        }
        35 if m.menu_status == 0 => return grunty_call(m, x, i),
        20 => {
            if m.menu_status != 0 {
                return Flow::Done;
            }
            if let Some(comes) = flute::blown(x) {
                return ruled_flute(m, x, i, comes);
            }
            if x.texts.pers.grunty_select.is_some() {
                return grunty_list(m, x, i);
            }
            let roll = m.rng.rand(&mut x.save.main.gens.rand);
            let Some(found) = grunty_called(&x.world.pg_adult, roll) else {
                let w = x.texts.pers.grunty_warn.clone();
                open_info2(m, x, &w);
                m.wait_count = 0;
                m.proccess += 1;
                return Flow::Done;
            };
            return ride(m, x, found);
        }
        21 | 11 => {
            if check(m, x) {
                m.msg.close();
                m.wait_count = 0;
                m.proccess += 1;
            }
        }
        22 => {
            let w = m.wait_count;
            m.wait_count += 1;
            if w >= 7 {
                m.menu_status = 1;
                m.proccess = 0;
            }
        }
        10 => {
            if m.menu_status == 0 {
                let h = x.texts.item_help.get(m.wait_count.clamp(0, 9) as usize).cloned().unwrap_or_default();
                open_info2(m, x, &h);
                m.proccess += 1;
            }
        }
        12 => {
            let w = m.wait_count;
            m.wait_count += 1;
            if w >= 7 {
                m.menu_status = 1;
                m.exception_disp = 1;
                m.proccess = 1;
            }
        }
        _ => {}
    }
    Flow::Done
}

/// The flute as a rule has it ([`flute::blown`]): the later volumes' list, or
/// this Grunty.
fn ruled_flute(m: &mut MenuCtrl, x: &mut Ctx, i: usize, comes: Comes) -> Flow {
    match comes {
        Comes::Asked => grunty_list(m, x, i),
        Comes::Kind(kind) => ride(m, x, kind),
    }
}

/// `ccUseItemRequest(plw, plw, 0xf0031, kind)`: the ride, then the menu
/// shuts.
fn ride(m: &mut MenuCtrl, x: &mut Ctx, kind: i32) -> Flow {
    let me = x.world.player().map_or(0, |p| p.handle);
    crate::menus::useitem::call_arg(m, x, me, 0xf_0031, kind, crate::menus::useitem::Resume::Shut);
    Flow::Done
}

/// From Mutation the Grunty Flute lists the Grunties callable here
/// (proccess 20, MUT gcmn 0x0054e7ac): their names (`ccGetNpcParam(145 +
/// n)`) in the key items' window (disp 7), its select and rows kept in
/// `temp[0]` and `temp[1]`; with none, Infection's warning.
fn grunty_list(m: &mut MenuCtrl, x: &mut Ctx, i: usize) -> Flow {
    let mut buf = Vec::new();
    let mut n = 0;
    for g in x.world.pg_adult.iter().flatten() {
        let name = x.texts.npc_names.get((145 + g) as usize).cloned().unwrap_or_default();
        push_slot(x.texts.volume, &mut buf, &name);
        n += 1;
    }
    if n == 0 {
        let w = x.texts.pers.grunty_warn.clone();
        open_info2(m, x, &w);
        m.wait_count = 0;
        m.proccess += 1;
        return Flow::Done;
    }
    m.exception_disp = 0;
    m.menu_status = 1;
    let l = &mut m.lists[i];
    l.disp = 7;
    (l.sx, l.sy) = (l.x, l.y);
    m.temp[0] = i32::from(l.select);
    m.temp[1] = i32::from(l.my);
    l.select = 0;
    l.x = 9;
    l.y = n;
    l.my = n;
    extract_menu(m, buf);
    m.init_cursors();
    m.proccess = 30;
    Flow::Done
}

/// The list's page as it was before the Grunties: disp 4, its size and
/// rows back (MUT gcmn 0x0054eb20, 0x0054eb80).
fn restore_list(m: &mut MenuCtrl, i: usize) {
    let l = &mut m.lists[i];
    l.disp = 4;
    l.x = l.sx;
    l.y = l.sy;
    l.my = m.temp[1] as i16;
}

/// Proccess 30 (MUT gcmn 0x0054e97c): a Grunty chosen (35) or the choice
/// cancelled (31); else the help line.
fn grunty_select(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    m.select(0, 0, false, x);
    match key(x) {
        Some(ok) => {
            m.menu_status = 3;
            m.init_cursors();
            m.proccess = if ok { 35 } else { 31 };
        }
        None => {
            let h = flute::help(x);
            let names = x.save.names();
            m.msg.disp_msg(0x100, None, [Some(&h[0]), Some(&h[1]), None], &names);
        }
    }
    Flow::Done
}

/// Proccess 35 (MUT gcmn 0x0054eb70): the list back, then the chosen
/// Grunty called and the menu shut as Infection's random call does.
fn grunty_call(m: &mut MenuCtrl, x: &mut Ctx, i: usize) -> Flow {
    restore_list(m, i);
    let at = m.lists[i].select.max(0) as usize;
    let found = x.world.pg_adult.iter().flatten().nth(at).copied().unwrap_or(-1);
    m.lists[i].select = m.temp[0] as i16;
    ride(m, x, found)
}

/// A Ryu Book's fade back in (0x00530208): a frame drawn and breathed
/// After a Ryu Book's use returns (gcmn 0x005300cc): `EntryFade(1, black,
/// black, 0, 0, 512, 448)` covers the screen for a frame, the message is
/// shut at once, the tasks woken, and the menu fades back in.
pub fn book_closed(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let id = m.menu_fade.entry(1, 0x8000_0000, 0x8000_0000);
    m.msg.close_instant();
    x.req.push(Request::WakeAll);
    crate::disp::disp(m, x);
    Flow::Breathed(pers(Tail::BookWoken(id)))
}

/// while `CheckFade`; then the fade deleted, the dim back, 3 frames.
pub fn book_fade(m: &mut MenuCtrl, id: i32, x: &mut Ctx) -> Option<crate::ctrl::Cont> {
    if check_fade(m, id) {
        crate::disp::disp(m, x);
        return Some(pers(Tail::BookFade(id)));
    }
    delete_fade(m, id);
    m.bg_status = 1;
    m.wait_count = 5;
    m.proccess = 12;
    None
}

/// Whether the Grunty flute calls nobody in story field `field`: 13 and 67,
/// but on Japan's Vol. 1; 66 and 91 too after America's Infection (MUT gcmn
/// 0x0054de90).
fn flute_refused(volume: Volume, field: i32) -> bool {
    match field {
        13 | 67 => !volume.first(),
        66 | 91 => volume.after_inf(),
        _ => false,
    }
}

/// Whether the flute is grey there: 66 and 91 from America's Outbreak on
/// alone (OUT gcmn's ImportantItemMenuDisp).
fn flute_greyed(volume: Volume, field: i32) -> bool {
    match field {
        66 | 91 => volume.revision() >= Revision::Out,
        _ => flute_refused(volume, field),
    }
}

/// Whether ImportantItemMenuDisp greys a key item.
fn key_item_greyed(x: &Ctx, it: Item) -> bool {
    let (cat, id) = (i32::from(it.cat), i32::from(it.id));
    let useful = item_useful(x.texts.volume, cat, id);
    let g = x.world.game;
    if useful == 0 {
        return true;
    }
    if g.area == 0 && cat != 12 && cat != 15 {
        return true;
    }
    if useful != 2 {
        return false;
    }
    let mut grey = false;
    if cat == 15 && it.id == GRUNTY_FLUTE {
        grey = g.in_battle != 0 || g.area != 1 || flute_greyed(x.texts.volume, g.field);
    }
    if cat == 15 && RYU_BOOKS.contains(&it.id) && g.area != 0 {
        grey = true;
    }
    grey
}

/// `ImportantItemMenuDisp`.
pub fn important_item_menu_disp(m: &mut MenuCtrl, x: &mut Ctx) {
    let i = m.cur();
    let l = m.lists[i].clone();
    m.win.set_alpha(m.alpha);
    set_type(&mut m.win, 1);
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
    m.win.set_colour(7);
    m.win.set_alpha(m.alpha);
    m.win.cx = 0.0;
    m.win.cy = 0.0;
    if m.kanji_alpha > 0 {
        slot_rows(&mut m.kanji);
        m.kanji.set_colour(7);
        m.kanji.set_alpha(m.kanji_alpha);
        m.kanji.dx = from_int((i32::from(l.page) + 2) * 14 + 39);
        m.kanji.dy = 84.0;
        m.kanji.make_packet(0);
        let tag = x.texts.pers.imp_tags.get(l.page.max(0) as usize).cloned().unwrap_or_default();
        extract_menu(m, tag);
    }
    let w = if l.y < l.my { i32::from(l.x) - 1 } else { i32::from(l.x) };
    let (a, fr) = (m.alpha, x.frame_rate);
    m.cursor.disp(
        &mut m.win,
        SelectBox {
            x: 39.0,
            y: from_int((i32::from(l.select) - i32::from(l.dy)) * 20 + 112),
            w,
            sn: i32::from(l.select) + (i32::from(l.page) << 8),
            alpha: a,
            df: 3,
        },
        fr,
    );
    let list = important_list(x.texts.volume, x.save, i32::from(l.page));
    if m.kanji_alpha <= 0 {
        return;
    }
    slot_rows(&mut m.setting[0]);
    slot_rows(&mut m.setting[1]);
    font_type(&mut m.font, 1);
    let dy = i32::from(l.dy);
    let names = Names::listed(x, m.menu);
    let mut buf = Vec::new();
    let (mut row, mut kanji) = (0i32, 0usize);
    for (k, &it) in list.iter().enumerate() {
        if it.cat < 0 || (k as i32) < dy {
            continue;
        }
        let name = x.texts.items.item_name(i32::from(it.cat), i32::from(it.id));
        push_slot(x.texts.volume, &mut buf, &name);
        let grey = key_item_greyed(x, it);
        if x.texts.volume.early() {
            // A bit a place in the list, as on ITEM.
            let bit = 1u32.wrapping_shl(k as u32);
            m.reverse_head = if grey { m.reverse_head | bit } else { m.reverse_head & !bit };
        }
        let c = if grey { 0 } else { 7 };
        let rgb = names.shown(x, (i32::from(it.cat), i32::from(it.id)), c).rgb;
        (m.setting[kanji].rgb, m.font.rgb) = (rgb, rgb);
        m.setting[kanji].set_alpha(m.kanji_alpha);
        m.font.set_alpha(m.kanji_alpha);
        let y = (row + (kanji as i32) * 8) * 20 + 112;
        m.setting[kanji].dx = 67.0;
        m.setting[kanji].dy = from_int(y);
        m.setting[kanji].make_packet(row);
        m.font.dx = 235.0;
        m.font.dy = from_int(y);
        make_num(&mut m.font, 2, i32::from(it.num));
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

// --- Discard Item ---------------------------------------------------------

/// `SetItemList(0, page, list, flag)`: the player's items on a page.
fn throw_list(m: &mut MenuCtrl, x: &Ctx, fit: bool) -> [Item; ITEMS] {
    let i = m.cur();
    let list = items::item_list(&x.texts.items, x.save, 0, i32::from(m.lists[i].page));
    if fit {
        let n = list.iter().filter(|it| it.cat >= 0).count() as i16;
        items::fit_list(&mut m.lists[i], n);
    }
    list
}

/// `ThrowItemMenu` (menu 7).
pub fn throw_item_menu(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let i = m.cur();
    match m.proccess {
        0 => {
            x.req.push(Request::TargetFix(true));
            x.change_target(None);
            m.exception_disp = 1;
            m.bg_status = 1;
            let l = &mut m.lists[i];
            l.page_num = 5;
            if l.page >= l.page_num {
                l.page = l.page_num - 1;
            }
            if l.page < 0 {
                l.page = 0;
            }
            throw_list(m, x, true);
            m.proccess += 1;
        }
        1 => {
            let old_page = m.lists[i].page;
            let pn = i32::from(m.lists[i].page_num);
            m.select_scr(pn, 0, 0, x);
            if old_page != m.lists[i].page {
                m.kanji_alpha = -24;
            }
            let list = throw_list(m, x, true);
            let it = list.get(m.lists[i].select.max(0) as usize).copied().unwrap_or(Item::NONE);
            if x.pad.push.bits() & 0x10 != 0 && (0..10).contains(&it.cat) {
                x.se(SE_OK);
                m.item_num = (i32::from(it.cat) << 16) | i32::from(it.id);
                m.change_menu_to(64);
                return Flow::Done;
            }
            match key(x) {
                Some(false) => {
                    m.init_cursors();
                    let prev = m.lists[i].prev;
                    m.back_to_prev(prev);
                    return Flow::Done;
                }
                Some(true) => {
                    m.init_cursors();
                    if it.cat >= 0 {
                        m.exception_disp = 2;
                        m.wait_count = 1;
                        m.proccess += 1;
                    }
                }
                None => {}
            }
            item_help(m, x, it);
        }
        2 => {
            let list = throw_list(m, x, false);
            let it = list.get(m.lists[i].select.max(0) as usize).copied().unwrap_or(Item::NONE);
            let num = i16::from(it.num);
            let repeat = x.pad.repeat.bits();
            if repeat & 0x1000 != 0 {
                m.wait_count += 1;
                if num < m.wait_count {
                    m.wait_count = num;
                } else {
                    x.se(SE_MOVE);
                }
            } else if repeat & 0x4000 != 0 {
                m.wait_count -= 1;
                if m.wait_count <= 0 {
                    m.wait_count = 1;
                } else {
                    x.se(SE_MOVE);
                }
            } else if repeat & 0x8000 != 0 {
                if m.wait_count < num {
                    m.wait_count += 10;
                    x.se(SE_MOVE);
                    if num < m.wait_count {
                        m.wait_count = num;
                    }
                } else {
                    m.wait_count = num;
                }
            } else if repeat & 0x2000 != 0 {
                if m.wait_count >= 2 {
                    m.wait_count -= 10;
                    x.se(SE_MOVE);
                    if m.wait_count <= 0 {
                        m.wait_count = 1;
                    }
                } else {
                    m.wait_count = 1;
                }
            }
            match key(x) {
                Some(false) => {
                    m.exception_disp = 1;
                    m.init_cursors();
                    m.proccess = 1;
                }
                Some(true) => {
                    m.menu_status = 3;
                    m.init_cursors();
                    m.proccess += 1;
                }
                None => {}
            }
            let h = x.texts.item_help.get(6).cloned().unwrap_or_default();
            let names = x.save.names();
            m.msg.disp_msg(0x100, None, [Some(&h[0]), Some(&h[1]), Some(b"")], &names);
        }
        3 => {
            if m.menu_status != 0 {
                return Flow::Done;
            }
            let list = throw_list(m, x, false);
            let it = list.get(m.lists[i].select.max(0) as usize).copied().unwrap_or(Item::NONE);
            let h = x.texts.item_help.get(7).cloned().unwrap_or_default();
            let count = piney_desktop::draw::kanji::dec2sjis(x.texts.volume, i32::from(m.wait_count), 16, 0);
            let name = x.texts.items.item_name(i32::from(it.cat), i32::from(it.id));
            let text = match x.texts.volume.region() {
                Region::America => [&h[0], &count[..], b" #G", &name, b"#W."].concat(),
                Region::Japan => [b"#G", &name[..], &h[0], &count, &h[1]].concat(),
            };
            m.open_info(x, [Some(&text), None, None, None]);
            m.exception_disp = 0;
            m.menu_status = 1;
            let l = &mut m.lists[i];
            l.disp = 11;
            l.sx = l.x;
            l.sy = l.y;
            l.x = 6;
            l.y = 2;
            l.index = l.select;
            l.select = 0;
            let d = x.texts.dialog_default.clone();
            extract_menu(m, d);
            m.init_cursors();
            m.proccess += 1;
        }
        4 => {
            m.select(0, 0, false, x);
            match key(x) {
                Some(false) => {
                    m.menu_status = 3;
                    m.msg.close();
                    m.init_cursors();
                    m.proccess += 1;
                }
                Some(true) => {
                    m.msg.close();
                    m.init_cursors();
                    if m.lists[i].select == 1 {
                        m.menu_status = 3;
                        m.proccess += 1;
                    } else {
                        let list = throw_list(m, x, false);
                        let at = m.lists[i].index.max(0) as usize;
                        let it = list.get(at).copied().unwrap_or(Item::NONE);
                        bag::del_item(
                            &mut x.save.save,
                            0,
                            i32::from(it.cat),
                            i32::from(it.id),
                            i32::from(m.wait_count),
                        );
                        m.menu_status = 3;
                        m.proccess += 1;
                    }
                }
                None => {}
            }
        }
        5 => {
            if m.menu_status != 0 {
                return Flow::Done;
            }
            let l = &mut m.lists[i];
            l.select = l.index;
            l.x = l.sx;
            l.y = l.sy;
            l.disp = 4;
            m.exception_disp = 1;
            m.menu_status = 1;
            m.init_cursors();
            // From America's Mutation the list is fitted again at once (MUT gcmn
            // 0x00550054), so the frame draws it without what was thrown.
            if x.texts.volume.after_japan() {
                throw_list(m, x, true);
            }
            m.proccess = 1;
        }
        _ => {}
    }
    Flow::Done
}

/// `ThrowItemMenuDisp`: the Items page, and while the count is asked
/// (`exceptionDisp` 2) its window by the row: "Discard" and the count.
pub fn throw_item_menu_disp(m: &mut MenuCtrl, x: &mut Ctx) {
    crate::menus::item::item_menu_disp(m, x);
    if m.exception_disp != 2 {
        return;
    }
    let l = m.lists[m.cur()].clone();
    let wx = i32::from(l.x) * 14 + 87;
    let wy = (i32::from(l.select) - i32::from(l.dy)) * 20 + 112;
    let a = m.alpha;
    m.win_pr.set_colour(7);
    m.win_pr.set_alpha(a);
    m.win_pr.dx = from_int(wx);
    m.win_pr.dy = from_int(wy - 16);
    crate::window::disp_square_w2(&mut m.win_pr, 5, 2, 1, None);
    let fr = x.frame_rate;
    m.cursor_pr.disp(&mut m.win_pr, SelectBox { x: from_int(wx), y: from_int(wy), w: 8, sn: 0, alpha: a, df: 6 }, fr);
    m.kanji_pr_text = x.texts.pers.shop_str.clone();
    slot_rows(&mut m.kanji_pr);
    m.kanji_pr.set_colour(7);
    m.kanji_pr.set_alpha(a);
    m.kanji_pr.dx = from_int(wx + 14);
    m.kanji_pr.dy = from_int(wy);
    m.kanji_pr.make_packet(6);
    m.font.set_colour(22);
    m.font.set_alpha(a);
    m.font.dx = from_int(wx + 106);
    m.font.dy = from_int(wy);
    make_num(&mut m.font, 2, i32::from(m.wait_count));
}
