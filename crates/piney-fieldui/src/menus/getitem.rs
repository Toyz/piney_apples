//! An item got (`GetItemMenu`, gcmn 0x00544020, menu 29), the full bag's
//! exchange (`ReplaceItemMenu`, 0x00544e50, menu 30), the box's draw
//! (`AreaItem`, 0x00544c00) and the treasure box of the item tutorial
//! (`ItemBoxMenuT`, 0x0056a300, menus 84 and 85). Both 29 and 30 end back
//! in the Data Drain (67) when 29 came from it, else shut. The steps are in
//! docs/engine/field-ui.md (an item got, the tutorials).

use piney_battle::rules::exp::{AreaInfo, AreaList, area_entry, first_area_entry, list_entry};
use piney_data::save::bag;
use piney_data::volume::Revision;
use piney_rules::hook::{Carried, ItemShown};
use piney_rules::{Action, Hook, HookKind};

use crate::Request;
use crate::ctrl::{After, Cont, Ctx, Flow, MenuCtrl, SE_BACK, SE_OK, SE_OPEN};
use crate::items::{self, Item};
use crate::menus::system::extract_menu;
use crate::menus::under;
use crate::room;

/// `saveData.itemBoxCount` (+0x7440).
pub const ITEM_BOX_COUNT: usize = 0x7440;
/// `ccSeOn(74)`: an item got.
pub const SE_GET: i32 = 74;

/// The item into Kite's bag, told to whoever listens with where it came
/// from ([`source`]).
fn add_item(m: &MenuCtrl, x: &mut Ctx, code: i32, n: i16) {
    let order = x.texts.pers.category_order;
    bag::add_item(&mut x.save.save, &order, 0, code >> 16, code & 0xffff, i32::from(n));
    crate::items::got(code >> 16, code & 0xffff, i32::from(n), source(m));
}

/// Where GetItemMenu's item came from: the menu that changed to it (its
/// list's `prev`), and for the Data Drain's page (67) the one that
/// changed to that (a statue, the spring, or the drain, 66). Opened by the
/// events (`ItemAddMenu`), it is theirs.
fn source(m: &MenuCtrl) -> piney_events::Source {
    use piney_events::Source;
    let from = |menu: i16| m.lists[m.list_at(menu)].prev;
    match from(29) {
        32 | 84 | 85 => Source::Chest,
        33 => Source::TrappedChest,
        34 | 35 | 37 | 43 => Source::Drop,
        // Japan's Vol. 1 has a statue's one item straight from it.
        38 => Source::Idol,
        67 => match from(67) {
            38 => Source::Idol,
            39 => Source::TimeStatue,
            40..=42 => Source::Spring,
            _ => Source::Drain,
        },
        _ => Source::Event,
    }
}

fn name_of(x: &Ctx, code: i32) -> Vec<u8> {
    x.texts.items.item_name(code >> 16, code & 0xffff)
}

/// `getItemMenuStr` line `k` about the item, `tail` its mark.
fn line(x: &Ctx, k: usize, code: i32, tail: &[u8]) -> Vec<u8> {
    let text = x.texts.get_item_str.get(k).map_or(&[][..], Vec::as_slice);
    crate::menus::about(x, text, &name_of(x, code), tail)
}

/// "You already have 99" of the item, or as many as a rule lets Kite have.
fn enough(x: &Ctx, code: i32) -> Vec<u8> {
    let most = room::room_for(x, 0, code >> 16, code & 0xffff).most;
    let text = x.texts.get_item_str.get(1).map_or_else(Vec::new, |s| room::refusal(s, most));
    crate::menus::about(x, &text, &name_of(x, code), &x.texts.gi_dot)
}

fn info(m: &mut MenuCtrl, x: &Ctx, a: &[u8], b: Option<&[u8]>, open: bool) {
    if open {
        m.open_info(x, [Some(a), b, None, None]);
    } else {
        m.change_info(x, [Some(a), b, None, None]);
    }
}

fn check(m: &mut MenuCtrl, x: &mut Ctx) -> bool {
    crate::menus::tutorial::check(m, x)
}

fn wait(m: &mut MenuCtrl, n: i16) {
    let w = m.wait_count;
    m.wait_count += 1;
    if w >= n {
        m.proccess += 1;
    }
}

/// The menu's end: back into the Data Drain (67) after 7 frames, or
/// shut; after the close the panels go out when `panels` (the menu came
/// from the box tutorial, 84, only for the plain get) or when opened by
/// itself or while the menus are held.
fn leave(m: &mut MenuCtrl, x: &mut Ctx, from_box: bool) -> Flow {
    let i = m.cur();
    let prev = m.lists[i].prev;
    if prev == 67 {
        let w = m.wait_count;
        m.wait_count += 1;
        if w >= 7 {
            m.back_to_prev(prev);
        }
        return Flow::Done;
    }
    m.menu_next = -1;
    m.menu_status = 3;
    m.bg_status = 3;
    let panels = (from_box && prev == 84) || prev == -1 || m.forbid != 0;
    let woke = m.breathe_close(x);
    Flow::Breathed(Cont { woke, cursors: false, after: After::Panels(panels) })
}

/// Whether one more of an item goes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Room {
    Yes,
    /// There are 99 of it, or as many as a rule allows.
    Enough,
    /// The bag has no place left.
    Full,
}

/// What the story gives is under the game's own limit alone.
fn room(m: &MenuCtrl, x: &Ctx, code: i32) -> Room {
    let (cat, id) = (code >> 16, code & 0xffff);
    let key_item = cat == bag::IMPORTANT;
    let n = bag::get_item_num(&x.save.save, 0, cat, id);
    let story = source(m) == piney_events::Source::Event;
    let left = if story { room::GAMES - n } else { room::room_for(x, 0, cat, id).left };
    if left <= 0 {
        Room::Enough
    } else if key_item || n > 0 || bag::get_item_slot(&x.save.save, 0) >= 0 {
        Room::Yes
    } else {
        Room::Full
    }
}

/// Not the game's: whether a rule has the item go in without the window
/// (piney-rules' `ItemShown` hook, docs/port/rules.md), or another item than
/// `itemNum`, which is that one then. The stop the menu
/// before put off ([`stop`]) is made here when none does.
fn unshown(m: &mut MenuCtrl, x: &mut Ctx, code: i32) -> bool {
    if !x.save.rules.listening(HookKind::ItemShown) {
        return false;
    }
    let from = source(m);
    let item = Carried { cat: code >> 16, id: code & 0xffff, count: 1 };
    let mut fits = room(m, x, code) == Room::Yes;
    let shown = Hook::ItemShown(ItemShown { item, from, room: fits });
    let mut window = true;
    for a in x.save.rules.hook(x.texts.volume, &shown, &mut x.save.save) {
        match a {
            Action::NoWindow => window = false,
            Action::Instead([cat, id]) if x.texts.items.has(cat, id) => {
                m.item_num = cat << 16 | id;
                fits = room(m, x, m.item_num) == Room::Yes;
            }
            Action::Instead([cat, id]) => tracing::warn!("there is no item {cat}:{id}"),
            a => tracing::warn!("{a:?} is not taken at ItemShown"),
        }
    }
    if !window && !fits {
        tracing::info!("no room for item {:#x}: its window stays", m.item_num);
        window = true;
    }
    if window && m.still == 0 && from != piney_events::Source::Event {
        sleep_others(m, x);
    }
    !window
}

/// `GetItemMenu` (menu 29): `itemNum` got.
pub fn get_item_menu(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let i = m.cur();
    let code = m.item_num;
    // The frames a line stands before the button takes it away.
    let (got, told) = match x.texts.volume.revision() {
        Revision::InfJp => (16, 11),
        Revision::MutJp => (11, 11),
        _ => (6, 6),
    };
    match m.proccess {
        0 => {
            m.lists[i].disp = 4;
            m.menu_status = 0;
            let unshown = unshown(m, x, code);
            let code = m.item_num;
            if unshown {
                x.se(SE_GET);
                add_item(m, x, code, 1);
                // The Data Drain's page goes on with the next at once.
                m.wait_count = 7;
                m.proccess = 4;
                return leave(m, x, true);
            }
            let t = line(x, 0, code, &x.texts.gi_bang.clone());
            if code >> 16 == 15 {
                let k = x.texts.get_item_str.get(8).cloned().unwrap_or_default();
                info(m, x, &t, Some(&k), true);
            } else {
                info(m, x, &t, None, true);
            }
            x.se(SE_GET);
            m.wait_count = 0;
            m.proccess += 1;
        }
        1 => wait(m, got),
        11 | 13 | 23 => wait(m, told),
        2 => {
            if check(m, x) {
                m.wait_count = 0;
                m.proccess += 1;
            }
        }
        3 => match room(m, x, code) {
            Room::Yes => {
                add_item(m, x, code, 1);
                m.msg.close();
                m.wait_count = 0;
                m.proccess += 1;
            }
            Room::Enough => m.proccess = 10,
            Room::Full => m.proccess = 20,
        },
        4 => return leave(m, x, true),
        10 => {
            let t = enough(x, code);
            info(m, x, &t, None, false);
            m.wait_count = 0;
            m.cursor.init(false);
            m.cursor_pr.init(false);
            m.proccess += 1;
        }
        12 | 22 => {
            if m.proccess == 22 || check(m, x) {
                let t = line(x, 4, code, &x.texts.gi_dot.clone());
                info(m, x, &t, None, false);
                m.wait_count = 0;
                m.proccess += 1;
            }
        }
        14 | 24 => {
            if check(m, x) {
                m.msg.close();
                m.wait_count = 0;
                m.proccess += 1;
            }
        }
        15 | 25 => return leave(m, x, false),
        20 => {
            m.menu_status = 1;
            m.lists[i].disp = 11;
            m.lists[i].select = 0;
            let d = x.texts.dialog_default.clone();
            extract_menu(m, d);
            let s = &x.texts.get_item_str;
            let (a, b) = (s.get(2).cloned().unwrap_or_default(), s.get(3).cloned().unwrap_or_default());
            info(m, x, &a, Some(&b), false);
            m.cursor.init(false);
            m.cursor_pr.init(false);
            m.proccess += 1;
        }
        21 => {
            m.select(0, 0, false, x);
            if x.pushed_ok() {
                x.se(SE_OK);
                m.init_cursors();
                m.menu_status = 3;
                if m.lists[i].select == 1 {
                    m.proccess += 1;
                } else {
                    m.msg.close();
                    m.trap_num = m.item_num;
                    m.change_menu_to(30);
                }
            }
        }
        _ => {}
    }
    Flow::Done
}

/// What ReplaceItemMenu does after its close's breath.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ReplaceTail {
    /// The exchange: the panels out when `panels`, then the picked item
    /// out and the new one in.
    Swap { panels: bool },
    /// Given up: the panels out when `panels`, then `proccess` on.
    GaveUp { panels: bool },
}

/// The pick's cancel and OK: cancel (sound 19) wins over OK (18).
fn answer(x: &mut Ctx) -> u8 {
    if x.pushed_cancel() {
        x.se(SE_BACK);
        2
    } else if x.pushed_ok() {
        x.se(SE_OK);
        1
    } else {
        0
    }
}

/// The OK / Cancel question over the list: the list's place kept.
fn question(m: &mut MenuCtrl, x: &mut Ctx, a: &[u8], b: Option<&[u8]>) {
    let i = m.cur();
    info(m, x, a, b, true);
    m.cursor.init(false);
    m.cursor_pr.init(false);
    m.exception_disp = 0;
    m.menu_status = 1;
    let l = &mut m.lists[i];
    l.disp = 11;
    l.sx = l.x;
    l.sy = l.y;
    m.wait_count = l.select;
    let l = &mut m.lists[i];
    l.select = 0;
    l.x = 6;
    l.y = 2;
    let d = x.texts.dialog_default.clone();
    extract_menu(m, d);
    m.proccess += 1;
}

/// The list back as it was before the question.
fn restore(m: &mut MenuCtrl) {
    let i = m.cur();
    let w = m.wait_count;
    let l = &mut m.lists[i];
    l.disp = 4;
    l.select = w;
    l.x = l.sx;
    l.y = l.sy;
}

fn item_at(m: &MenuCtrl, x: &Ctx) -> Item {
    let i = m.cur();
    let list = items::item_list(&x.texts.items, x.save, 0, i32::from(m.lists[i].page));
    list.get(m.lists[i].select.max(0) as usize).copied().unwrap_or(Item::NONE)
}

/// The end of the exchange or the give-up: into the Data Drain (67) when
/// 29 came from it, else shut.
fn replace_leave(m: &mut MenuCtrl, x: &mut Ctx, swap: bool) -> Flow {
    let i = m.cur();
    let prev = m.lists[m.list_at(m.lists[i].prev)].prev;
    if prev == 67 {
        m.change_menu_to(67);
        if swap {
            swap_items(m, x);
        } else if !x.texts.volume.early() {
            m.proccess += 1;
        }
        return Flow::Done;
    }
    m.menu_next = -1;
    m.menu_status = 3;
    m.bg_status = 3;
    let panels = prev == -1;
    let woke = m.breathe_close(x);
    let t = if swap { ReplaceTail::Swap { panels } } else { ReplaceTail::GaveUp { panels } };
    Flow::Breathed(Cont { woke, cursors: false, after: After::Replace(t) })
}

fn swap_items(m: &mut MenuCtrl, x: &mut Ctx) {
    let it = item_at(m, x);
    bag::del_item(&mut x.save.save, 0, i32::from(it.cat), i32::from(it.id), 99);
    let t = m.trap_num;
    add_item(m, x, t, 1);
}

/// ReplaceItemMenu after its close.
pub fn replace_after(m: &mut MenuCtrl, t: ReplaceTail, x: &mut Ctx) {
    match t {
        ReplaceTail::Swap { panels } => {
            if panels {
                m.panel_status = 3;
            }
            swap_items(m, x);
        }
        ReplaceTail::GaveUp { panels } => {
            if panels {
                m.panel_status = 3;
            }
            if !x.texts.volume.early() {
                m.proccess += 1;
            }
        }
    }
}

/// `ReplaceItemMenu` (menu 30): the bag is full; `trapNum` is the new
/// item. Japan's Vols. 1 and 2 ask nothing: OK on an item swaps it, cancel
/// leaves the new one ([`swap_unasked`]).
pub fn replace_item_menu(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let i = m.cur();
    let new = m.trap_num;
    match m.proccess {
        2.. if x.texts.volume.early() => return swap_unasked(m, x),
        0 => {
            m.exception_disp = 1;
            let l = &mut m.lists[i];
            l.page_num = 5;
            if l.page >= l.page_num {
                l.page = l.page_num - 1;
            }
            if l.page < 0 {
                l.page = 0;
            }
            crate::menus::item::set_item_list_fit(m, x, 0);
            m.proccess += 1;
        }
        1 => {
            let old = m.lists[i].page;
            let pn = i32::from(m.lists[i].page_num);
            m.select_scr(pn, 0, 0, x);
            if old != m.lists[i].page {
                m.kanji_alpha = -24;
            }
            let list = crate::menus::item::set_item_list_fit(m, x, 0);
            let it = list.get(m.lists[i].select.max(0) as usize).copied().unwrap_or(Item::NONE);
            if x.pad.push.bits() & 0x10 != 0 && (0..10).contains(&it.cat) {
                x.se(SE_OK);
                m.item_num = (i32::from(it.cat) << 16) | i32::from(it.id);
                m.change_menu_to(64);
                return Flow::Done;
            }
            match answer(x) {
                2 => {
                    m.init_cursors();
                    m.menu_status = 3;
                    m.proccess = 10;
                    return Flow::Done;
                }
                1 => {
                    m.init_cursors();
                    if it.cat >= 0 {
                        m.menu_status = 3;
                        m.proccess += 1;
                        return Flow::Done;
                    }
                }
                _ => {}
            }
            under::item(m, x, it);
        }
        2 | 4 => {
            if m.menu_status == 0 {
                if m.proccess == 4 {
                    restore(m);
                }
                let it = item_at(m, x);
                let region = x.texts.volume.region();
                let ((k1, k2), tail) = if m.proccess == 2 {
                    (region.pick((11, 12), (5, 10)), &x.texts.gi_question)
                } else {
                    (region.pick((5, 9), (5, 0)), &x.texts.gi_bang)
                };
                let tail = tail.clone();
                let a = line(x, k1, it.code(), b"");
                let b = line(x, k2, new, &tail);
                if m.proccess == 2 {
                    question(m, x, &a, Some(&b));
                } else {
                    info(m, x, &a, Some(&b), true);
                    m.wait_count = 0;
                    m.proccess += 1;
                }
            }
        }
        3 | 11 => {
            m.select(0, 0, false, x);
            let a = answer(x);
            let sel = m.lists[i].select;
            if a == 1 && sel == 0 {
                m.init_cursors();
                m.menu_status = 3;
                m.msg.close();
                m.proccess += 1;
            } else if (a == 1 && sel == 1) || a == 2 {
                m.init_cursors();
                m.menu_status = 3;
                m.msg.close();
                m.proccess = 100;
            }
        }
        5 | 13 => wait(m, 9),
        6 | 14 => {
            if check(m, x) {
                m.msg.close();
                m.wait_count = 0;
                m.proccess += 1;
            }
        }
        7 | 15 => {
            let w = m.wait_count;
            m.wait_count += 1;
            if w >= 9 {
                return replace_leave(m, x, m.proccess == 7);
            }
        }
        10 => {
            if m.menu_status == 0 {
                let ask = x.texts.volume.region().pick(10, 9);
                let t = line(x, ask, new, &x.texts.gi_question.clone());
                question(m, x, &t, None);
            }
        }
        12 => {
            if m.menu_status == 0 {
                restore(m);
                let t = line(x, 4, new, &x.texts.gi_dot.clone());
                info(m, x, &t, None, false);
                m.wait_count = 0;
                m.proccess += 1;
            }
        }
        100 if m.menu_status == 0 => {
            m.menu_status = 1;
            restore(m);
            m.init_cursors();
            m.proccess = 0;
        }
        _ => {}
    }
    Flow::Done
}

/// `ReplaceItemMenu` of Japan's Vols. 1 and 2 once the button was pressed:
/// from 2 the swap, told in two lines as the list closes, from 10 the new item
/// given up.
fn swap_unasked(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let new = m.trap_num;
    match m.proccess {
        2 => {
            if m.menu_status == 0 {
                m.proccess += 1;
            }
        }
        3 => {
            let old = item_at(m, x).code();
            let (a, b) = (line(x, 5, old, b""), line(x, 0, new, b""));
            info(m, x, &a, Some(&b), true);
            m.wait_count = 0;
            m.proccess += 1;
        }
        10 => {
            let t = line(x, 4, new, b"");
            info(m, x, &t, None, false);
            m.wait_count = 0;
            m.proccess += 1;
        }
        4 | 11 => wait(m, 11),
        5 | 12 => {
            let picked = m.proccess == 5;
            if !check(m, x) {
                return Flow::Done;
            }
            m.msg.close();
            return replace_leave(m, x, picked);
        }
        _ => {}
    }
    Flow::Done
}

/// `AreaItem(n, kind)`: `n` when it is an item, else a draw from the
/// area's list of `kind` (0 the boxes, 1 the dangerous boxes, 2 the
/// Grunty's, 4 the idols, 5 their second list, else the area's items):
/// by the story area's item level in a story field, else by the words'
/// area level and item offset, plus the floor and `rand() % 5`.
pub fn area_item(m: &mut MenuCtrl, x: &mut Ctx, n: i32, kind: i32) -> i32 {
    if n >= 0 {
        return n;
    }
    if x.texts.volume.first() {
        return first_area_item(x, kind == 4);
    }
    let area = area_info(x);
    let roll = m.rng.rand(&mut x.save.main.gens.rand) % 5;
    let (list, row, k) = area_entry(x.texts.volume, kind, &area, roll);
    let t = &x.texts.area_items;
    let rows = match list {
        AreaList::Box => &t.box_list,
        AreaList::DangerBox => &t.danger,
        AreaList::SukaBox => &t.suka,
        AreaList::Area => &t.area,
        AreaList::Idol => &t.idol,
        AreaList::IdolSub => &t.idol_sub,
    };
    list_entry(rows, row, k)
}

/// Where a draw is made: the story area's item level in a story field, else
/// the words' area level and item offset.
fn area_info(x: &Ctx) -> AreaInfo {
    let w = &x.world;
    let base = if w.game.field != 0 {
        x.texts.words.event(w.event_area).map_or(0, |e| e.item)
    } else {
        (w.area_word.0 - 1) * 25 + 10 + w.area_word.1
    };
    AreaInfo { server: w.game.server.clamp(0, 4), field_attr: w.field_attr.clamp(0, 5), floor: w.game.floor, base }
}

/// Japan's Vol. 1 draws in each menu ([`first_area_entry`]), by the frame
/// counter: whatever is opened from the one `areaItemList`, an `idol` from
/// its own.
fn first_area_item(x: &Ctx, idol: bool) -> i32 {
    let story = x.world.game.field != 0;
    let (row, n) = first_area_entry(idol, story, &area_info(x), x.count as i32 % 5);
    let lists = if idol { &x.texts.area_items.idol } else { &x.texts.area_items.area };
    list_entry(lists, row, n)
}

/// `ItemBoxMenuT` (menus 84 and 85): the tutorial's treasure box.
pub fn item_box_menu_t(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    match m.proccess {
        0 => {
            let n = if m.menu == 84 { 16 } else { 20 };
            crate::menus::tutorial::open(m, x, 4, n);
            m.wait_count = 0;
            m.proccess += 1;
        }
        1 => {
            let w = m.wait_count;
            m.wait_count += 1;
            if w >= 9 && x.pad.push.bits() & x.assign(0) != 0 {
                x.se(SE_OPEN);
                x.req.push(Request::VoiceStop);
                m.msg.close();
                x.req.push(Request::TargetFix(true));
                m.item_num = -1;
                m.trap_num = -1;
                if let Some(t) = x.target.clone() {
                    x.req.push(Request::Affect { target: t.handle, kind: 11 });
                    m.item_num = t.item;
                }
                x.change_target(None);
                m.wait_count = 0;
                m.proccess += 1;
            }
        }
        2 => {
            let w = m.wait_count;
            m.wait_count += 1;
            if w >= 21 {
                if m.still == 0 {
                    m.bg_status = 1;
                    m.mode = 0;
                    x.req.push(Request::SleepAll);
                    m.still = 1;
                    x.req.push(Request::Still(true));
                    x.req.push(Request::KeepLayers);
                }
                m.proccess += 1;
            }
        }
        3 => {
            let n = m.item_num;
            m.item_num = area_item(m, x, n, 0);
            let c = (i32::from(x.save.save.i16(ITEM_BOX_COUNT)) + 1).min(10000);
            x.save.save.set_i16(ITEM_BOX_COUNT, c as i16);
            m.change_menu_to(29);
        }
        _ => {}
    }
    Flow::Done
}

/// `saveData.idolCount` (+0x746e): the idols opened.
pub const IDOL_COUNT: usize = 0x746e;

/// The box menus' first frame: `cmndTargetFix`, the target opened
/// (`EntryAffect(cmndTarget, plw, 11)`: the box's act 2, its trap on the
/// opener), its item (+0x14c) kept, the target dropped.
fn open_target(m: &mut MenuCtrl, x: &mut Ctx) -> Option<crate::world::CharInfo> {
    x.req.push(Request::TargetFix(true));
    m.item_num = -1;
    let t = x.target.clone();
    if let Some(t) = &t {
        x.req.push(Request::Affect { target: t.handle, kind: 11 });
        m.item_num = t.item;
    }
    x.change_target(None);
    m.wait_count = 0;
    m.proccess += 1;
    t
}

/// The 21 frames the lid takes.
fn lid_up(m: &mut MenuCtrl) -> bool {
    let w = m.wait_count;
    m.wait_count += 1;
    w >= 21
}

/// [`sleep_others`] before an item is told of. Where a rule may have it told
/// without a stop, that waits for what the rule says ([`unshown`]).
pub(crate) fn stop(m: &mut MenuCtrl, x: &mut Ctx) {
    if m.still == 0 && !x.save.rules.listening(HookKind::ItemShown) {
        sleep_others(m, x);
    }
}

/// The object menus' sleep (with `still` 0): `bgStatus` 1, `mode` 0,
/// `ccSleepAllThread`, `still` 1 with the flips off, the three layers
/// held.
pub(crate) fn sleep_others(m: &mut MenuCtrl, x: &mut Ctx) {
    m.bg_status = 1;
    m.mode = 0;
    x.req.push(Request::SleepAll);
    m.still = 1;
    x.req.push(Request::Still(true));
    x.req.push(Request::KeepLayers);
}

/// `itemBoxCount` up (at most 10000).
fn count_box(x: &mut Ctx, at: usize) {
    let c = (i32::from(x.save.save.i16(at)) + 1).min(10000);
    x.save.save.set_i16(at, c as i16);
}

/// `ItemBoxMenu` (gcmn 0x00546450, menu 32): a treasure box opened. Its
/// item, or a draw: from the danger list when it was trapped (`param[2]`
/// 0 on) or one time in eight, else the box list; `itemBoxCount` up, the
/// party's line, into 29.
pub fn item_box_menu(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    match m.proccess {
        0 => {
            m.trap_num = -1;
            // Japan's Vol. 1 does not ask whether it was trapped.
            if let Some(t) = open_target(m, x)
                && !x.texts.volume.first()
            {
                m.trap_num = t.trap;
            }
        }
        1 => {
            if lid_up(m) {
                stop(m, x);
                m.proccess += 1;
            }
        }
        2 => {
            let n = m.item_num;
            // Japan's Vol. 1 has one list, and the party says nothing. Its
            // Vol. 2 throws a box's own item away in field 31.
            let first = x.texts.volume.first();
            let n = if x.texts.volume.revision() == Revision::MutJp && x.world.game.field == 31 { -1 } else { n };
            let danger = !first && (m.trap_num >= 0 || m.rng.rand(&mut x.save.main.gens.rand) & 7 == 0);
            m.item_num = area_item(m, x, n, i32::from(danger));
            count_box(x, ITEM_BOX_COUNT);
            if !first {
                x.req.push(Request::SpcMessageOpenTreasureBox);
            }
            m.change_menu_to(29);
        }
        _ => {}
    }
    Flow::Done
}

/// `TrapBoxMenu` (gcmn 0x005466d0, menu 33): a trapped box opened as it
/// is. Its trap goes off on the opener (the box's own frame); "Set off
/// trap!" and the trap's line (skill 1 the explosion, 156 the poison gas,
/// 162 the cursed gas) until the button; then a draw from the dud list
/// (`SukaItemBoxList`) unless the box holds an item, `itemBoxCount` up,
/// into 29.
pub fn trap_box_menu(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let first = x.texts.volume.first();
    // Without a trap it has a line for: the draw; the button first, though
    // nothing asks for it, on Japan's Vol. 1.
    let unarmed = if first { 4 } else { 6 };
    match m.proccess {
        0 => {
            m.trap_num = -1;
            if let Some(t) = open_target(m, x) {
                m.trap_num = i32::from(t.skill);
            }
        }
        1 => {
            if lid_up(m) {
                if m.still == 0 {
                    sleep_others(m, x);
                }
                m.proccess = if m.trap_num == -1 { unarmed } else { m.proccess + 1 };
            }
        }
        2 => {
            let line = match m.trap_num {
                162 => 3,
                156 => 2,
                1 => 1,
                _ => {
                    m.proccess = unarmed;
                    return Flow::Done;
                }
            };
            let t = &x.texts.trap_menu;
            let l = |k: usize| t.get(k).map(Vec::as_slice);
            m.open_info(x, [l(0), l(line), None, None]);
            m.wait_count = 0;
            m.proccess += 1;
        }
        3 => wait(m, if first { 11 } else { 9 }),
        // Japan's Vol. 1: the bare button, and into the draw at once.
        4 if first => {
            if x.pushed_ok() {
                x.se(SE_OK);
                m.msg.close();
                m.proccess += 1;
            }
        }
        4 => {
            if check(m, x) {
                m.msg.close();
                m.wait_count = 0;
                m.proccess += 1;
            }
        }
        5 if !first => wait(m, 7),
        5 | 6 => {
            let n = m.item_num;
            m.item_num = area_item(m, x, n, 2);
            count_box(x, ITEM_BOX_COUNT);
            m.change_menu_to(29);
        }
        _ => {}
    }
    Flow::Done
}

/// `ItemIdolMenu` (gcmn 0x005477e0, menu 38): an idol (a Gott statue)
/// opened. `idolCount` up, the party's line, and three items through the
/// Data Drain's page (67): the idol's own or a draw from the idol list,
/// then two from the server's sub list.
pub fn item_idol_menu(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    match m.proccess {
        0 => {
            open_target(m, x);
        }
        1 => {
            if lid_up(m) {
                stop(m, x);
                m.proccess += 1;
            }
        }
        2 => {
            count_box(x, IDOL_COUNT);
            if x.texts.volume.first() {
                // Japan's Vol. 1: one item, straight into 29.
                let n = m.item_num;
                m.item_num = area_item(m, x, n, 4);
                m.change_menu_to(29);
                return Flow::Done;
            }
            x.req.push(Request::SpcMessageOpenTreasureBox);
            m.drain_num = 3;
            let n = m.item_num;
            m.talk.drain_item[2] = area_item(m, x, n, 4);
            m.talk.drain_item[1] = area_item(m, x, -1, 5);
            m.talk.drain_item[0] = area_item(m, x, -1, 5);
            m.change_menu_to(67);
        }
        _ => {}
    }
    Flow::Done
}

/// `DataDrainSubMenu` (gcmn 0x00535210, menu 67): the drained (or the
/// idol's) items one at a time through 29, the last first, which comes
/// back here; then the menu shuts.
pub fn data_drain_sub_menu(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    if m.drain_num != 0 {
        m.drain_num -= 1;
        m.item_num = m.talk.drain_item[m.drain_num.clamp(0, 16) as usize];
        m.change_menu_to(29);
        return Flow::Done;
    }
    m.close_menu(x)
}
