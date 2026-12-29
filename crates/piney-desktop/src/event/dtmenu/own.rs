//! Not the game's: what the rules have of the START button's menu
//! (docs/port/menus.md): rows of their own below the game's, and a menu of
//! their own in its place. `ccDtMenu` keeps the list's cursor and holds the
//! stage still under both. The rows are drawn, and the menu is run, by the
//! field's menu code (`piney_fieldui::desk`), which the runtime has beside it.

use piney_rules::HookKind;
use piney_rules::hook::MenuAnswered;
use piney_rules::menu::{Added, Asked, List};

use super::{DtMenu, MENU_SYSTEM, MenuCtx, MenuList, OPERATE_START};
use crate::Request;
use crate::app::audio::SE_REFUSED;
use crate::draw::kanji::{Fonts, Names};
use crate::draw::rows::{SHOWN, cells};

/// A rule's menu, past the game's numbers.
pub const MENU_OWN: i16 = 14;
/// The widest the list may get before it leaves the screen, in cells, and the
/// most rows in it.
const WIDEST: i32 = 21;
const MOST: usize = 256;
/// Where the list's first row begins, as `Disp` has it.
const LIST_AT: [i32; 2] = [193, 152];

/// The rules' part of the menu.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Own {
    /// Whether the stage has room for them: not while it begins, and never on
    /// the title.
    may: bool,
    /// Their rows in the list, how wide it is with them once measured, and the
    /// first row in its window.
    rows: Vec<Added>,
    cells: Option<i32>,
    top: i16,
    /// Their menu that has come up, until the runtime takes it; whether it is
    /// from the list; and once it has closed, whether the player went back.
    asked: Option<Asked>,
    from_list: bool,
    left: Option<bool>,
}

/// The rules' rows in the list that is up, and where they stand.
#[derive(Clone, Copy, Debug)]
pub struct Listed<'a> {
    pub rows: &'a [Added],
    /// How many of the game's are above them.
    pub above: i32,
    /// The first row in the window, how many it shows and how many there are.
    pub top: i32,
    pub shown: i32,
    pub all: i32,
    /// Where the window's first row begins, and how many cells it is wide.
    pub at: [i32; 2],
    pub cells: i32,
    pub alpha: i16,
    /// The one of theirs under the cursor.
    pub on: Option<usize>,
}

impl Own {
    /// What the window of list `l` shows, the first row and how many, and how
    /// wide it is.
    fn shown(&self, l: &MenuList) -> (i16, i16, i16) {
        if self.rows.is_empty() {
            return (0, l.count.max(0), l.width);
        }
        (self.top, l.count.min(SHOWN as i16), l.width.max(self.cells.unwrap_or(0) as i16))
    }

    /// The same, the window moved to where the cursor is.
    pub(super) fn window(&mut self, l: &MenuList) -> (i16, i16, i16) {
        let shown = l.count.min(SHOWN as i16);
        self.top = self.top.clamp((l.select + 1 - shown).max(0), l.select.clamp(0, l.count - shown));
        self.shown(l)
    }

    /// How wide the rows are, the first time they are drawn.
    pub(super) fn measure(&mut self, volume: piney_data::volume::Volume, fonts: &Fonts, names: &Names) {
        if self.cells.is_none() && !self.rows.is_empty() {
            self.cells = Some(cells(volume, fonts, names, self.rows.iter().map(|a| &a.row)).min(WIDEST));
        }
    }
}

impl DtMenu {
    /// Whether the rules may have rows and menus here now.
    pub fn let_rules(&mut self, may: bool) {
        self.own.may = may;
    }

    /// The list comes up: the rules' rows go below the game's.
    pub(super) fn own_rows(&mut self, x: &mut MenuCtx) {
        let mut rows = Vec::new();
        if self.own.may && x.save.rules.listening(HookKind::MenuOpened) {
            rows = x.save.rules.rows(self.volume, List::System, None, &mut x.save.save);
            rows.truncate(MOST);
        }
        let l = &mut self.lists[MENU_SYSTEM as usize];
        l.count = (l.items.len() + rows.len()) as i16;
        (self.own.rows, self.own.cells) = (rows, None);
    }

    /// The rules' row the list's cursor is on.
    fn own_row(&self) -> Option<usize> {
        let l = &self.lists[MENU_SYSTEM as usize];
        let on = usize::try_from(l.select).ok()?.checked_sub(l.items.len())?;
        (self.menu == MENU_SYSTEM && on < self.own.rows.len()).then_some(on)
    }

    /// The buttons on one of the rules' rows: OK is told, and then what the
    /// rule has asked for comes, or the list closes. A grey one only buzzes.
    /// False where the button is the list's.
    pub(super) fn own_row_pushed(&mut self, x: &mut MenuCtx) -> bool {
        let push = x.pad.push.bits();
        if push & x.save.cancel() != 0 || push & x.save.ok() == 0 {
            return false;
        }
        let Some(Added { by, row }) = self.own_row().map(|on| self.own.rows[on].clone()) else { return false };
        x.req.push(Request::Se(if row.grey { SE_REFUSED } else { super::SE_OK }));
        if row.grey {
            return true;
        }
        self.cursor.init(true);
        let answer = MenuAnswered { menu: List::System.name().into(), value: row.value.get(), at: None };
        x.save.rules.answer(self.volume, &by, answer, &mut x.save.save);
        if x.save.rules.has_list() {
            self.own.from_list = true;
            self.menu_next = MENU_OWN;
            self.menu_status = 3;
            (self.proccess, self.wait_count) = (0, 0);
        } else {
            self.leave_list();
        }
        true
    }

    /// A menu a rule has asked for comes up as soon as START could open the
    /// game's; true where one does.
    pub(super) fn own_waits(&mut self, x: &mut MenuCtx) -> bool {
        let free = self.own.may && x.enable_reset && !self.forbid && self.menu_status == 0;
        // Asked without being noted: the player has pushed nothing.
        if !free || !x.save.rules.has_list() || !OPERATE_START.iter().all(|&n| x.save.may_operate(self.volume, n)) {
            return false;
        }
        self.own.from_list = false;
        self.open_menu(MENU_OWN, x.req);
        true
    }

    /// Menu [`MENU_OWN`]: the dim behind a rule's menu, until the runtime says
    /// that it has closed.
    pub(super) fn own_menu(&mut self, x: &mut MenuCtx) {
        match self.proccess {
            0 => {
                self.own.left = None;
                self.own.asked = x.save.rules.take_list();
                // Its window is the field's.
                self.menu_status = 0;
                self.entry_dim();
                self.proccess = 1;
                if self.own.asked.is_none() {
                    self.own.left = Some(false);
                }
            }
            1 => match self.own.left.take() {
                Some(true) if self.own.from_list => {
                    self.menu_next = MENU_SYSTEM;
                    (self.proccess, self.wait_count) = (0, 0);
                }
                Some(_) => {
                    self.undim();
                    self.proccess = 2;
                }
                None => {}
            },
            2 if self.fade_done() => self.close_all(),
            _ => {}
        }
    }

    /// The rule's menu that has come up, and whether it is from the list.
    pub fn take_own(&mut self) -> Option<(Asked, bool)> {
        Some((self.own.asked.take()?, self.own.from_list))
    }

    /// The rule's menu has closed: `back`, by the player going back.
    pub fn own_left(&mut self, back: bool) {
        self.own.left = Some(back);
    }

    /// The rules' rows in the list, while it is up.
    pub fn listed(&self) -> Option<Listed<'_>> {
        if self.menu != MENU_SYSTEM || self.alpha == 0 || self.own.rows.is_empty() {
            return None;
        }
        let l = &self.lists[MENU_SYSTEM as usize];
        let (top, shown, cells) = self.own.shown(l);
        Some(Listed {
            rows: &self.own.rows,
            above: l.items.len() as i32,
            top: top.into(),
            shown: shown.into(),
            all: l.count.into(),
            at: LIST_AT,
            cells: cells.into(),
            alpha: self.alpha,
            on: self.own_row(),
        })
    }
}
