//! Not the game's: a menu of a rule's own (piney-rules' `Action::Menu`,
//! docs/port/menus.md), someone speaking and then a list in the game's window
//! with the help below it, the game's Buy or Trade page with the rule's goods or
//! another of its counters' as it is (docs/port/counters.md), and the rows the
//! rules put under the game's in PERSONAL and OPTION.

use std::collections::VecDeque;

use piney_data::volume::Region;
use piney_desktop::draw::kanji::written::own_line;
use piney_desktop::draw::kanji::{Kt, str_width};
use piney_desktop::draw::rows::{self, CELL, GAP, ICON, ROW, SHOWN};
use piney_desktop::eef::from_int;
use piney_desktop::event::dtmenu::Listed;
use piney_rules::hook::MenuAnswered;
use piney_rules::menu::{Added, Asked, Counter, List, Menu, Page, Row};
use piney_rules::{HookKind, Json};

use crate::Request;
use crate::ctrl::{Ctx, Draw, Flow, MENU_OPTION, MenuCtrl, SE_BACK, SE_BUZZ, SE_MOVE, SE_OK};
use crate::disp::send;
use crate::menus::{record, shop, trade};
use crate::spr::Obj;
use crate::tables::MenuList;
use crate::window::{SelectBox, disp_scroll_bar, disp_square, disp_square_sb, set_type};
use crate::{icon, talk};

/// The numbers such a menu goes by, past any of the game's. One that follows
/// another takes the other number: the first closes, then it opens.
pub const MENUS: [i16; 2] = [100, 101];

/// The window's place, PERSONAL's, and its rows' first.
const AT: (i32, i32) = (39, 96);
const FIRST: (i32, i32) = (53, 112);
/// The window's cells: the fewest, and as many as the help's.
const NARROWEST: i32 = 8;
const WIDEST: i32 = 29;
/// The rows such a menu may have.
const MOST: usize = 256;
/// How wide a line of the help may be, and how many there are.
const HELP: i32 = WIDEST * CELL - GAP;
const LINES: usize = 3;
/// `proccess` once the menu is up: someone speaks, then the list.
const SPEAKS: i16 = 1;
const LISTS: i16 = 2;
/// A speech record's `emode`: the window stays for the next, or closes.
const MORE: i32 = 2;
const LAST: i32 = 0;
/// `ccSpriteColorTable`'s rows of a page's text, and of what cannot be used.
const COL_TEXT: usize = 7;
const COL_GREY: usize = 0;

/// The rules' menu that is up, the one that follows, and the rows they have
/// in the game's list that is up.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Own {
    up: Option<Up>,
    next: Option<Next>,
    added: Option<InList>,
    /// The one that was up closes for good: whether the player went back.
    left: Option<bool>,
}

/// A menu to come up, and the game's list it is opened from, -1 none.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Next {
    asked: Asked,
    from: i16,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Up {
    asked: Asked,
    from: i16,
    cursor: Cursor,
    /// The window's width in cells.
    cells: i32,
    /// What is still to be said, a window each.
    says: VecDeque<Vec<String>>,
}

/// Where the cursor is, and the first row in the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
struct Cursor {
    on: usize,
    top: usize,
}

impl Cursor {
    /// On row `on` of `rows`, as far down the window as it must be.
    fn at(on: usize, rows: usize) -> Cursor {
        let on = on.min(rows.saturating_sub(1));
        Cursor { on, top: (on + 1).saturating_sub(SHOWN) }
    }

    /// The buttons' way through `rows`: up and down round the ends, left and
    /// right by a window. Whether it moved.
    fn go(&mut self, repeat: u32, rows: usize) -> bool {
        let Some(last) = rows.checked_sub(1) else { return false };
        let on = if repeat & 0x1000 != 0 {
            self.on.checked_sub(1).unwrap_or(last)
        } else if repeat & 0x4000 != 0 {
            if self.on == last { 0 } else { self.on + 1 }
        } else if repeat & 0x8004 != 0 {
            self.on.saturating_sub(SHOWN)
        } else if repeat & 0x2008 != 0 {
            (self.on + SHOWN).min(last)
        } else {
            return false;
        };
        let moved = on != self.on;
        self.on = on;
        self.top = self.top.clamp((on + 1).saturating_sub(SHOWN), on);
        moved
    }
}

impl Up {
    fn new(Next { asked, from }: Next, x: &Ctx) -> Up {
        let rows = &asked.menu.rows;
        let on = rows.iter().position(|r| !r.value.is_null() && r.value == asked.menu.select).unwrap_or(0);
        // The title has a cell at each end, and the frame two of its own.
        let title = title(&asked.menu.title).len() as i32 + 2;
        let cells = cells(x, rows).max(title).clamp(NARROWEST, WIDEST);
        let says = asked.menu.speech.says.iter().flat_map(|s| {
            let lines = wrapped(s, usize::MAX, |s| fits_help(x, s));
            lines.chunks(LINES).map(<[String]>::to_vec).collect::<Vec<_>>()
        });
        Up { cursor: Cursor::at(on, rows.len()), says: says.collect(), asked, from, cells }
    }

    fn row(&self) -> Option<&Row> {
        self.asked.menu.rows.get(self.cursor.on)
    }

    /// What the window at the foot of the screen says.
    fn help(&self) -> &str {
        self.row().map(|r| r.help.as_str()).filter(|h| !h.is_empty()).unwrap_or(&self.asked.menu.text)
    }
}

/// A line of a rule's as the disc's texts are written.
fn line(x: &Ctx, s: &str) -> Vec<u8> {
    own_line(x.texts.volume, s)
}

/// A title in the letters the window's frame has.
fn title(s: &str) -> Vec<u8> {
    let has = |c: &char| c.is_ascii_uppercase() || c.is_ascii_digit();
    s.chars().map(|c| Some(c).filter(has).map_or(b' ', |c| c as u8)).collect()
}

fn width(x: &Ctx, line: &[u8]) -> i32 {
    str_width(x.fonts, line, Kt::SmallProportional, &x.save.names())
}

/// The cells `rows` take across.
fn cells<'a>(x: &Ctx, rows: impl IntoIterator<Item = &'a Row>) -> i32 {
    rows::cells(x.texts.volume, x.fonts, &x.save.names(), rows)
}

/// A menu's handler, once a frame.
pub fn own_menu(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    if m.proccess == 0 {
        let Some(mut next) = m.own.next.take() else {
            // The player has left the game's page.
            let paged = m.own.up.as_ref().is_some_and(|up| up.asked.menu.page != Page::Rows);
            return if paged { answered(m, x, false) } else { m.close_menu(x) };
        };
        if next.asked.menu.page == Page::Rows {
            let more = x.save.rules.rows_of(x.texts.volume, &next.asked, x.world.place, &mut x.save.save);
            next.asked.menu.rows.extend(more);
        }
        next.asked.menu.rows.truncate(MOST);
        m.own.up = Some(Up::new(next, x));
        x.req.push(Request::TargetFix(true));
        if speaks(m, x, true) {
            return Flow::Done;
        }
        lists(m, x);
    } else if m.proccess == SPEAKS {
        if m.msg_check(x) && !speaks(m, x, false) {
            let menu = m.own.up.as_ref().map(|up| &up.asked.menu);
            if menu.is_some_and(|m| m.page == Page::Rows && m.rows.is_empty() && m.text.is_empty()) {
                return answered(m, x, true);
            }
            lists(m, x);
        }
        return Flow::Done;
    } else if let Some(up) = &mut m.own.up {
        if up.cursor.go(x.pad.repeat.bits(), up.asked.menu.rows.len()) {
            x.se(SE_MOVE);
            help_again(m);
        }
        if x.pushed_cancel() {
            x.se(SE_BACK);
            return answered(m, x, false);
        }
        if x.pushed_ok() {
            let grey = m.own.up.as_ref().and_then(Up::row).is_some_and(|r| r.grey);
            x.se(if grey { SE_BUZZ } else { SE_OK });
            if !grey {
                return answered(m, x, true);
            }
        }
    }
    let text = m.own.up.as_ref().map(|up| up.help().to_string()).unwrap_or_default();
    say(m, x, &text);
    Flow::Done
}

/// The next window of what is said; false where all of it has been.
fn speaks(m: &mut MenuCtrl, x: &Ctx, first: bool) -> bool {
    let Some(up) = &mut m.own.up else { return false };
    let Some(says) = up.says.pop_front() else { return false };
    let emode = if up.says.is_empty() { LAST } else { MORE };
    let name = line(x, &up.asked.menu.speech.speaker);
    let name = Some(&name[..]).filter(|n| !n.is_empty());
    let says: Vec<Vec<u8>> = says.iter().map(|s| line(x, s)).collect();
    let lines = std::array::from_fn(|k| says.get(k).map(Vec::as_slice));
    let names = x.save.names();
    if first {
        m.msg.open(emode, name, lines, &names);
        m.talk.chain = None;
    } else {
        m.msg.change(emode, name, lines, &names);
    }
    m.proccess = SPEAKS;
    true
}

/// The list comes up, what is behind it dimmed, or the game's page.
fn lists(m: &mut MenuCtrl, x: &mut Ctx) {
    x.change_target(None);
    let page = match m.own.up.as_ref().map(|up| &up.asked.menu.page) {
        Some(Page::Shop(_)) => Some(shop::BUY),
        Some(Page::Trade(_)) => Some(trade::TRADE),
        Some(Page::Counter(Counter::Sell)) => Some(shop::SELL),
        Some(Page::Counter(Counter::Deposit)) => Some(shop::DEPOSIT),
        Some(Page::Counter(Counter::Withdraw)) => Some(shop::WITHDRAW),
        Some(Page::Counter(Counter::Save)) => Some(record::SAVE),
        Some(Page::Rows) | None => None,
    };
    if let Some(page) = page {
        if m.still == 0 {
            talk::sleep_all(m, x);
        }
        m.change_menu_to(page);
        return;
    }
    // Elsewhere the START button's menu has the dim.
    if x.in_the_world() {
        m.bg_status = 1;
    }
    m.exception_disp = 1;
    m.proccess = LISTS;
}

/// The help fades in again, as `Select` has it: never on Japan's discs.
fn help_again(m: &mut MenuCtrl) {
    if m.volume.region() == Region::America {
        m.msg.set_kanji_alpha(-32);
    }
}

/// OK or back: the rule is told, and what it has asked for comes up; else
/// back to the list the menu came from, or out.
fn answered(m: &mut MenuCtrl, x: &mut Ctx, ok: bool) -> Flow {
    let Some(up) = &m.own.up else { return m.close_menu(x) };
    let value = up.row().filter(|_| ok).map(|r| r.value.clone()).unwrap_or_default();
    let (by, name, from) = (up.asked.by.clone(), up.asked.menu.name.clone(), up.from);
    tell(x, &by, &name, &value);
    if follow(m, x, from) {
        return Flow::Done;
    }
    if !ok && from >= 0 {
        // The game's pages wake the world as they go.
        if m.mode == 0 && m.still == 0 {
            talk::sleep_all(m, x);
        }
        m.back_to_prev(from);
        return Flow::Done;
    }
    m.own.left = Some(!ok);
    m.close_menu(x)
}

/// The answer told to the rule whose the menu or the row is.
fn tell(x: &mut Ctx, by: &str, menu: &str, value: &Json) {
    let answer = MenuAnswered { menu: menu.to_string(), value: value.get(), at: x.world.place };
    x.save.rules.answer(x.texts.volume, by, answer, &mut x.save.save);
}

/// Something has changed hands on the game's page that is up; a rule whose
/// page it is is told.
pub(crate) fn passed(m: &MenuCtrl, x: &mut Ctx, what: &impl serde::Serialize) {
    if m.own_page(m.menu).is_some() {
        let mut value = Json::default();
        value.set(what);
        dealt(m, x, &value);
    }
}

/// The same with the answer as it is told.
pub(crate) fn dealt(m: &MenuCtrl, x: &mut Ctx, value: &Json) {
    if let Some(up) = &m.own.up {
        tell(x, &up.asked.by, &up.asked.menu.name, value);
    }
}

/// The rules' next menu, if one waits, in this one's place.
fn follow(m: &mut MenuCtrl, x: &mut Ctx, from: i16) -> bool {
    let next = if x.in_the_world() { x.save.rules.take_menu() } else { x.save.rules.take_list() };
    let Some(asked) = next else { return false };
    m.own.next = Some(Next { asked, from });
    m.menu_next = if m.menu == MENUS[0] { MENUS[1] } else { MENUS[0] };
    m.menu_status = 3;
    m.first_time = 0;
    m.proccess = 0;
    m.wait_count = 0;
    m.init_cursors();
    true
}

impl MenuCtrl {
    /// The rule's menu that is up, and the row the cursor is on.
    pub fn own_up(&self) -> Option<(&Menu, usize)> {
        let up = self.own.up.as_ref().filter(|_| MENUS.contains(&self.menu))?;
        Some((&up.asked.menu, up.cursor.on))
    }

    /// The rule's menu that the game's `page` is up for.
    pub(crate) fn own_page(&self, page: i16) -> Option<&Menu> {
        let from = self.lists[self.list_at(page)].prev;
        let menu = &self.own.up.as_ref().filter(|_| MENUS.contains(&from))?.asked.menu;
        (menu.page != Page::Rows).then_some(menu)
    }

    /// Whom the game's page that closes was opened on is the target again;
    /// one of a rule's was opened on nobody.
    pub(crate) fn target_again(&self, x: &mut Ctx) {
        if self.own_page(self.menu).is_none() {
            let prev = x.target_prev.clone();
            x.change_target(prev.as_ref());
        }
    }

    /// A rule's menu asked for, the game having none up.
    pub(crate) fn ask_own(&mut self, asked: Asked) {
        self.own.next = Some(Next { asked, from: -1 });
        self.own.left = None;
        self.open_req = MENUS[0];
        self.mode = 0;
        self.first_time = 1;
    }

    /// Whether the player went back, once the last of the rules' menus closes.
    pub(crate) fn own_left(&self) -> Option<bool> {
        self.own.left
    }
}

/// `text` in the window at the foot of the screen, as the lists' help.
fn say(m: &mut MenuCtrl, x: &mut Ctx, text: &str) {
    if text.is_empty() {
        return;
    }
    let lines = wrapped(text, LINES, |s| fits_help(x, s));
    let [a, b, c] = std::array::from_fn(|k| lines.get(k).map(|l| line(x, l)).unwrap_or_default());
    let names = x.save.names();
    m.msg.disp_msg(0x100, None, [Some(&a), Some(&b), Some(&c)], &names);
}

/// Whether `s` is no longer than a line of the window at the foot of the
/// screen.
fn fits_help(x: &Ctx, s: &str) -> bool {
    str_width(x.fonts, &line(x, s), Kt::LargeProportional, &x.save.names()) <= HELP
}

/// How many bytes of `s` fit from its start: all, where not one letter does.
fn fitting(s: &str, fits: impl Fn(&str) -> bool) -> usize {
    let ends = s.char_indices().map(|(i, c)| i + c.len_utf8());
    ends.take_while(|&i| fits(&s[..i])).last().unwrap_or(s.len())
}

/// `text` as lines that fit, broken between words, or within one that does
/// not fit by itself; what is past the `most` lines is left out.
fn wrapped(text: &str, most: usize, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    for part in text.lines() {
        let mut rest = part.trim_end();
        loop {
            let end = fitting(rest, &fits);
            let whole = end == rest.len() || rest[end..].starts_with(' ');
            let broken = if whole { end } else { rest[..end].rfind(' ').unwrap_or(end) };
            out.push(rest[..broken].to_string());
            rest = rest[broken..].trim_start();
            if rest.is_empty() || out.len() == most {
                break;
            }
        }
        if out.len() == most {
            break;
        }
    }
    out
}

/// The list's window and what is in it. What is sent first is on top.
pub fn own_menu_disp(m: &mut MenuCtrl, x: &mut Ctx) {
    let listed = m.proccess == LISTS || m.menu_status == 3;
    let Some(up) = m.own.up.clone().filter(|up| listed && !up.asked.menu.rows.is_empty()) else { return };
    let rows = &up.asked.menu.rows;
    let shown = rows.len().min(SHOWN);
    let title = title(&up.asked.menu.title);
    let title = Some(&title[..]).filter(|t| !t.is_empty());
    (m.win.dx, m.win.dy) = (from_int(AT.0), from_int(AT.1));
    if shown < rows.len() {
        disp_square_sb(&mut m.win, up.cells, shown as i32, up.cursor.top as i32, rows.len() as i32, title);
    } else {
        disp_square(&mut m.win, up.cells, shown as i32, title);
    }
    let below = (up.cursor.on - up.cursor.top) as i32;
    let on = SelectBox {
        x: from_int(FIRST.0 - CELL),
        y: from_int(FIRST.1 + ROW * below),
        w: up.cells,
        sn: up.cursor.on as i32,
        alpha: m.alpha,
        df: 3,
    };
    m.cursor.disp(&mut m.win, on, x.frame_rate);
    for (y, row) in (FIRST.1..).step_by(ROW as usize).zip(rows.iter().skip(up.cursor.top).take(shown)) {
        draw(m, x, row, y, [FIRST.0, FIRST.0 + up.cells * CELL]);
    }
}

/// A row's text, its picture and what stands at its right, from `left` to
/// `right`.
fn draw(m: &mut MenuCtrl, x: &Ctx, row: &Row, y: i32, [left, right]: [i32; 2]) {
    let alpha = m.kanji_alpha.clamp(0, 128);
    let [r, g, b, _] =
        piney_data::tables::kanji::shared().sprite_color_table[if row.grey { COL_GREY } else { COL_TEXT }];
    let mut text = |text: Vec<u8>, at: i32| {
        m.draws.push(Draw::Text {
            obj: Obj::ChatKanji(0),
            text,
            dx: at as f32,
            dy: y as f32,
            rgba: [r, g, b, alpha as u8],
            count: -1,
            kt: Kt::SmallProportional,
        });
    };
    let mut end = right;
    if !row.right.is_empty() {
        let at_right = line(x, &row.right);
        let at = right - width(x, &at_right);
        text(at_right, at);
        end = at - GAP;
    }
    let from = left + if row.icon.is_some() { ICON } else { 0 };
    let fits = fitting(&row.text, |s| from + width(x, &line(x, s)) <= end);
    text(line(x, &row.text[..fits]), from);
    if let Some(icon) = &row.icon {
        m.draws.push(icon::beside((x.texts.volume, &x.texts.items), icon, [left, y], [r, g, b], alpha));
    }
}

/// The rules' rows in one of the game's lists: the list as the game has it,
/// put back when it next comes up, and the rows.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct InList {
    menu: i16,
    game: MenuList,
    rows: Vec<Added>,
}

/// The rows a list may have with the rules' ones: `reverseHead` has a bit for
/// each.
const LONGEST: usize = 32;

/// The list the rules' rows were in is the game's again.
pub(crate) fn list_as_was(m: &mut MenuCtrl) {
    if let Some(had) = m.own.added.take() {
        let n = m.list_at(had.menu);
        let l = &mut m.lists[n];
        (l.x, l.y, l.dy, l.my) = (had.game.x, had.game.y, had.game.dy, had.game.my);
    }
}

/// PERSONAL or OPTION comes up, the game's rows in their letters already: the
/// rules' go below.
pub(crate) fn list_opens(m: &mut MenuCtrl, x: &mut Ctx) {
    if !x.save.rules.listening(HookKind::MenuOpened) {
        return;
    }
    let list = if m.menu == MENU_OPTION { List::Options } else { List::Personal };
    let mut rows = x.save.rules.rows(x.texts.volume, list, x.world.place, &mut x.save.save);
    let game = m.list().clone();
    let own = game.y.max(0) as usize;
    rows.truncate(LONGEST - own);
    if rows.is_empty() {
        return;
    }
    let cells = cells(x, rows.iter().map(|r| &r.row)).min(WIDEST);
    let all = own + rows.len();
    let l = m.list_mut();
    l.x = l.x.max(cells as i16);
    (l.y, l.my) = (all.min(SHOWN) as i16, all as i16);
    l.select = l.select.clamp(0, l.my - 1);
    l.dy = (l.select + 1 - l.y).max(0);
    m.own.added = Some(InList { menu: m.menu, game, rows });
}

impl Own {
    /// The rules' rows in list `menu`.
    fn in_list(&self, menu: i16) -> Option<&InList> {
        self.added.as_ref().filter(|a| a.menu == menu)
    }
}

impl MenuCtrl {
    /// The first row in the window of the list that is up, where the rules
    /// have some in it.
    pub(crate) fn scrolled(&self) -> i32 {
        self.own.in_list(self.menu).map_or(0, |_| self.list().dy.max(0).into())
    }

    /// The rules' row under the cursor of the list that is up.
    fn added_row(&self) -> Option<&Added> {
        let list = self.own.in_list(self.menu)?;
        list.rows.get(usize::try_from(self.list().select - list.game.y).ok()?)
    }
}

/// Row `row` of the list that is up drawn at `y`, if it is one of the rules'.
/// The game's letters for a list (`menuKanji`) have room for its own rows.
pub(crate) fn list_row(m: &mut MenuCtrl, x: &Ctx, row: i32, y: i32, across: [i32; 2]) -> bool {
    let added = m.own.in_list(m.menu).and_then(|l| l.rows.get(usize::try_from(row - i32::from(l.game.y)).ok()?));
    let Some(Added { row, .. }) = added.cloned() else { return false };
    draw(m, x, &row, y, across);
    true
}

/// The cursor's way through a list the rules have made longer; false where the
/// list is the game's.
pub(crate) fn list_moves(m: &mut MenuCtrl, x: &mut Ctx) -> bool {
    if m.own.in_list(m.menu).is_none() {
        return false;
    }
    m.select_scr(0, 0, 0, x);
    true
}

/// OK on a row of the rules': told, and then what the rule asked for or out.
/// None where the cursor is on one of the game's.
pub(crate) fn list_ok(m: &mut MenuCtrl, x: &mut Ctx) -> Option<Flow> {
    let Added { by, row } = m.added_row()?.clone();
    if row.grey {
        x.se(SE_BUZZ);
        return Some(Flow::Done);
    }
    x.se(SE_OK);
    let list = if m.menu == MENU_OPTION { List::Options } else { List::Personal };
    tell(x, &by, list.name(), &row.value);
    let from = m.menu;
    Some(if follow(m, x, from) { Flow::Done } else { m.close_menu(x) })
}

/// The help of the rules' row under the cursor; false on one of the game's.
pub(crate) fn list_help(m: &mut MenuCtrl, x: &mut Ctx) -> bool {
    let Some(help) = m.added_row().map(|r| r.row.help.clone()) else { return false };
    say(m, x, &help);
    true
}

/// The rules' rows in the START button's list, over the window the stage has
/// for it, and the bar at its side where it does not show them all.
pub(crate) fn listed(m: &mut MenuCtrl, x: &mut Ctx, l: &Listed) {
    let [left, first] = l.at;
    let kept = std::mem::replace(&mut m.kanji_alpha, l.alpha.into());
    for (n, added) in (l.above..).zip(l.rows).filter(|(n, _)| (l.top..l.top + l.shown).contains(n)) {
        draw(m, x, &added.row, first + ROW * (n - l.top), [left, left + l.cells * CELL]);
    }
    m.kanji_alpha = kept;
    if l.shown < l.all {
        (m.win.dx, m.win.dy) = (from_int(left - CELL), from_int(first - 16));
        // As the last bar leaves it, its cells are a bar's.
        set_type(&mut m.win, 1);
        m.win.set_colour(COL_TEXT);
        m.win.set_alpha(l.alpha.into());
        // Its frame is a cell wider than its rows.
        disp_scroll_bar(&mut m.win, l.cells + 1, l.shown, l.top, l.all);
        send(m, Obj::MenuWindow);
    }
}

/// The help of the one under the cursor, which may have `moved` there.
pub(crate) fn listed_help(m: &mut MenuCtrl, x: &mut Ctx, l: &Listed, moved: bool) {
    let Some(on) = l.on else { return };
    if moved {
        help_again(m);
    }
    say(m, x, &l.rows[on].row.help);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_break_between_words() {
        let ten = |s: &str| s.chars().count() <= 10;
        assert_eq!(wrapped("One two three four", LINES, ten), ["One two", "three four"]);
        assert_eq!(wrapped("abcdefghijklmn op", LINES, ten), ["abcdefghij", "klmn op"]);
        assert_eq!([fitting("abcdefghijkl", ten), fitting("ab", ten), fitting("ab", |_| false)], [10, 2, 2]);
        assert_eq!(wrapped("a\n\nb\nc", LINES, ten), ["a", "", "b"]);
        assert_eq!(
            wrapped("One two th four five six seven eight", LINES, ten),
            ["One two th", "four five", "six seven"]
        );
        assert_eq!(wrapped("a\nb\nc\nd", usize::MAX, ten).len(), 4);
    }

    #[test]
    fn the_cursor_goes_round_and_the_window_with_it() {
        let [up, down, page] = [0x1000, 0x4000, 0x2008];
        let mut c = Cursor::at(0, 25);
        assert!(c.go(up, 25));
        assert_eq!(c, Cursor { on: 24, top: 15 });
        assert!(c.go(down, 25));
        assert_eq!(c, Cursor { on: 0, top: 0 });
        assert!(c.go(page, 25) && c.go(page, 25) && c.go(page, 25) && !c.go(page, 25));
        assert_eq!(c, Cursor { on: 24, top: 15 });
        assert_eq!(Cursor::at(12, 25), Cursor { on: 12, top: 3 });
        assert!(!Cursor::at(0, 0).go(down, 0) && !Cursor::at(0, 1).go(down, 1));
    }
}
