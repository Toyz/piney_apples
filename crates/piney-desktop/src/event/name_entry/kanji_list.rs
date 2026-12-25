//! Japan's name entry past the plain grids: the kanji by reading (a grid of
//! kana, and the list one of them opens) and its own way of reading the pad,
//! where L1 and R1 turn to another grid.

use super::{
    KANJI_MODE, Line, Logic, MODES, NameEntry, SE_BACK, SE_DIALOG_CANCEL, SE_DIALOG_MOVE, SE_DIALOG_OK, SE_MODE,
    SE_MOVE, SE_OK, pos,
};
use crate::draw::anm::Ctx;
use crate::draw::kanji::{Kt, Names};
use crate::keys::Keys;
use crate::{Request, Se};
use piney_data::tables::sjis::encode;
use piney_input::Buttons;

/// Rows of the list on the screen, and bytes and cells of one.
const SHOWN: i32 = 6;
const ROW_BYTES: usize = 38;
const LAST_CELL: i32 = 16;

/// `KanjiCodeBlock` as `SearchPoint` (INFJ desktop.prg 0x003fb220) reads it.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Texts {
    /// The rows up to `NULL` (`m_MaxLine`): up to eighteen kanji each, or a
    /// label's place.
    rows: Vec<Vec<u8>>,
    /// The label on a row (`m_ListNum`, `KanjiList`).
    labels: Vec<Option<Vec<u8>>>,
    /// The label's row of each reading (`m_KanjiCordNum`).
    readings: Vec<i32>,
}

impl Texts {
    pub fn new(block: &[&str], labels: &[&str]) -> Texts {
        let mut t = Texts::default();
        let mut rows = block.iter().take_while(|r| **r != "NULL").peekable();
        while let Some(row) = rows.next() {
            if row.starts_with("@Act") {
                t.readings.push(t.rows.len() as i32);
                t.labels.push(labels.get(t.readings.len() - 1).map(|s| encode(s)));
                // Two readings on one label: the row after it is its own.
                if row.starts_with("@ActSp") {
                    t.readings.push(t.rows.len() as i32);
                    t.push(row);
                    if let Some(row) = rows.next() {
                        t.labels.push(None);
                        t.push(row);
                    }
                    continue;
                }
            } else {
                t.labels.push(None);
            }
            t.push(row);
        }
        t
    }

    fn push(&mut self, row: &str) {
        let mut row = encode(row);
        row.resize(ROW_BYTES, 0);
        self.rows.push(row);
    }

    pub fn lines(&self) -> i32 {
        self.rows.len() as i32
    }

    pub fn row(&self, no: i32) -> Vec<u8> {
        usize::try_from(no).ok().and_then(|i| self.rows.get(i)).cloned().unwrap_or_else(|| vec![0; ROW_BYTES])
    }

    /// `CheckSpace` (INFJ desktop.prg 0x003f5900): whether the cell has no
    /// kanji: past its row's end, or in a label's row.
    fn no_kanji(&self, x: i32, y: i32) -> bool {
        let row = self.row(y);
        let cell = usize::try_from(2 * x).ok().and_then(|at| row.get(at..at + 2)).unwrap_or(&[0, 0]);
        cell[0] == 0 || matches!(cell, b"@A" | b"ct" | b"Sp")
    }
}

/// The list's state.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct KanjiList {
    /// +0x1f4 `m_KanjiFlg`: the list is open.
    pub open: bool,
    /// +0x154 `m_tempCur`: the reading it opened from.
    back: (i32, i32),
    /// +0x23c `m_BreakNum`: its first row shown.
    pub top: i32,
    /// `m_dat`'s third word: a blank cell of the grid is not decided.
    pub skip_blank: bool,
}

/// Where `NormalMoveCur` moved the cursor (`m_XY`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Up,
    Down,
    Left,
    Right,
}

impl Logic {
    /// `PlayKanji` (INFJ desktop.prg 0x003fc330): a reading opens its list,
    /// a kanji or cancel closes it.
    pub(super) fn play_kanji(&mut self, t: &Texts) {
        if self.kanji.open {
            if self.sw != 0 {
                self.close_list();
            }
        } else if self.sw == 1 && self.name_num < self.str_max && self.cur_act == 0 {
            self.open_list(t);
        }
        // R1 with the decide button.
        if self.now_mode != KANJI_MODE && self.kanji.open {
            self.close_list();
        }
        self.play_grid(KANJI_MODE);
    }

    /// `SubSetKanji(0)` (INFJ desktop.prg 0x003fc470): the list from the
    /// reading's label on, the cursor on the row after it.
    fn open_list(&mut self, t: &Texts) {
        let (x, y) = (self.x, self.y);
        let label = t.readings.get((x % 5 + 5 * y + 25 * (x / 5)) as usize).copied().unwrap_or(0);
        self.kanji = KanjiList {
            open: true,
            back: (x, y),
            top: label.min(t.lines() - SHOWN).max(0),
            skip_blank: self.kanji.skip_blank,
        };
        self.max = (LAST_CELL, t.lines() - 1);
        self.min = (0, 1);
        (self.x, self.y) = (0, label + 1);
    }

    /// `SubSetKanji(1)`: back on the readings.
    fn close_list(&mut self) {
        self.kanji.open = false;
        (self.x, self.y) = self.kanji.back;
        self.max = self.block(KANJI_MODE).max;
        self.min = (0, 0);
    }

    /// `MoveCur` (INFJ desktop.prg 0x003f4c70) past its locks. Vol. 1 looks
    /// at every button in a frame and moves while a page turns; from Vol. 2
    /// on (MUTJ 0x00410f40) one button acts, and none before the page is in.
    pub(super) fn move_cur_japan(&mut self, t: &Texts, k: &Keys, req: &mut Vec<Request>) {
        let every = self.volume.first();
        if self.tlans != 0 && !every {
            return;
        }
        let mut way = None;
        match self.cur_act {
            0 => way = self.grid_move(k, req),
            1..=3 => self.item_move(k, req),
            // DiaMoveCur (0x003f57a0).
            4 => {
                let to = if self.rep.step(k, Buttons::UP.bits()) {
                    Some(1)
                } else {
                    self.rep.step(k, Buttons::DOWN.bits()).then_some(0)
                };
                if let Some(to) = to {
                    self.dialog = to;
                    req.push(Request::Se(SE_DIALOG_MOVE));
                }
                if every || to.is_none() {
                    self.decide(k, req, SE_DIALOG_OK, SE_DIALOG_CANCEL, Self::answered);
                }
            }
            // InfoMoveCur (0x003f58a0).
            5 => {
                if self.answered(k, k.ok) {
                    self.sw = 1;
                    req.push(Request::Se(SE_DIALOG_OK));
                }
            }
            _ => {}
        }
        if self.kanji.open {
            self.list_move(t, way);
        }
    }

    /// A button's own repeat.
    fn repeats(&mut self, k: &Keys, button: u32) -> bool {
        self.rep.step(k, button)
    }

    /// An answer to a dialog: held buttons repeat on Vols. 1 and 2, and from
    /// Vol. 3 on (OUTJ desktop.prg 0x0042fc30) only a push counts.
    fn answered(&mut self, k: &Keys, button: u32) -> bool {
        if self.volume.early() { self.repeats(k, button) } else { k.push & button != 0 }
    }

    /// The decide and cancel buttons, as `hit` reads them. True when one was
    /// pressed.
    fn decide(
        &mut self,
        k: &Keys,
        req: &mut Vec<Request>,
        ok: Se,
        cancel: Se,
        hit: fn(&mut Self, &Keys, u32) -> bool,
    ) -> bool {
        if hit(self, k, k.ok) {
            self.sw = 1;
            req.push(Request::Se(ok));
        } else if hit(self, k, k.cancel) {
            self.sw = -1;
            req.push(Request::Se(cancel));
        } else {
            return false;
        }
        true
    }

    /// L1 and R1: another grid, all round. True when one was pressed.
    fn turn_mode(&mut self, k: &Keys, req: &mut Vec<Request>) -> bool {
        let by = if self.rep.step(k, Buttons::L1.bits()) {
            -1
        } else if self.rep.step(k, Buttons::R1.bits()) {
            1
        } else {
            return false;
        };
        self.now_mode = (self.now_mode + by).rem_euclid(MODES);
        req.push(Request::Se(SE_MODE));
        true
    }

    /// `NormalMoveCur` (INFJ desktop.prg 0x003f4d50): a grid, or the list.
    fn grid_move(&mut self, k: &Keys, req: &mut Vec<Request>) -> Option<Way> {
        const WAYS: [(Buttons, Way, (i32, i32)); 4] = [
            (Buttons::UP, Way::Up, (0, -1)),
            (Buttons::DOWN, Way::Down, (0, 1)),
            (Buttons::LEFT, Way::Left, (-1, 0)),
            (Buttons::RIGHT, Way::Right, (1, 0)),
        ];
        let every = self.volume.first();
        let moved = WAYS.iter().find(|(b, ..)| self.rep.step(k, b.bits()));
        let decided = !every && moved.is_none() && self.decide(k, req, SE_OK, SE_BACK, Self::repeats);
        if let Some((.., (dx, dy))) = moved {
            self.x += dx;
            self.y += dy;
            req.push(Request::Se(SE_MOVE));
        } else if !decided && !self.kanji.open && !self.turn_mode(k, req) && self.rep.step(k, Buttons::START.bits()) {
            self.y = self.max.1;
            self.cur_act = 3;
            req.push(Request::Se(SE_MOVE));
        }
        if every {
            self.decide(k, req, SE_OK, SE_BACK, Self::repeats);
        }
        if !self.kanji.open && (self.y > self.max.1 || self.y < self.min.1) {
            self.onto_menu();
        }
        self.wrap_x();
        moved.map(|&(_, way, _)| way)
    }

    /// `MenuMoveCUr` (INFJ desktop.prg 0x003f5170): the menu row.
    fn item_move(&mut self, k: &Keys, req: &mut Vec<Request>) {
        let mut pressed = true;
        if self.rep.step(k, Buttons::UP.bits()) {
            self.back_x();
            (self.cur_act, self.y) = (0, self.max.1);
        } else if self.rep.step(k, Buttons::DOWN.bits()) {
            self.back_x();
            (self.cur_act, self.y) = (0, self.min.1);
        } else if self.rep.step(k, Buttons::LEFT.bits()) {
            self.cur_act = if self.cur_act <= 1 { 3 } else { self.cur_act - 1 };
        } else if self.rep.step(k, Buttons::RIGHT.bits()) {
            self.cur_act = if self.cur_act >= 3 { 1 } else { self.cur_act + 1 };
        } else if self.rep.step(k, Buttons::START.bits()) {
            self.cur_act = 3;
        } else {
            pressed = false;
        }
        if pressed {
            req.push(Request::Se(SE_MOVE));
        }
        let every = self.volume.first();
        if (every || !pressed) && self.turn_mode(k, req) || pressed {
            pressed = true;
            self.err = 0;
        }
        if every || !pressed {
            self.decide(k, req, SE_OK, SE_BACK, Self::repeats);
        }
    }

    /// `EXMoveCur` (INFJ desktop.prg 0x003f55a0): the list's cursor on past
    /// the cells without a kanji, round at its ends, and the rows shown
    /// after it.
    fn list_move(&mut self, t: &Texts, way: Option<Way>) {
        loop {
            let again = way.filter(|_| t.no_kanji(self.x, self.y));
            match again {
                Some(Way::Right) => self.x += 1,
                Some(Way::Left) => self.x -= 1,
                Some(Way::Down) => self.y += 1,
                Some(Way::Up) => self.y -= 1,
                None => {}
            }
            self.wrap_x();
            let top = &mut self.kanji.top;
            if self.y > self.max.1 {
                self.y = self.min.1;
                *top = 0;
            }
            if self.y < self.min.1 {
                if *top > 0 {
                    (*top, self.y) = (0, 1);
                } else {
                    self.y = self.max.1;
                    *top = self.y - SHOWN;
                }
            }
            if self.y - *top >= SHOWN && way.is_some() && t.lines() - *top > 0 {
                *top += 1;
            }
            if self.y < *top {
                *top -= 1;
            }
            if again.is_none() {
                break;
            }
        }
    }
}

impl NameEntry {
    /// `KanjiDraw`'s list: six rows, each a line of kanji (the one under
    /// the cursor in green) or a label.
    pub(super) fn draw_kanji_list(&mut self, ctx: &mut Ctx, names: &Names) {
        let l = &self.logic;
        let t = &self.texts.kanji;
        let (x, y) = pos::LIST;
        let mut cursor = None;
        for (i, no) in (l.kanji.top..t.lines()).take(SHOWN as usize).enumerate() {
            let y = y + pos::HI * i as i32;
            let label = t.labels[no as usize].clone();
            let text = label.unwrap_or_else(|| {
                if no == l.no {
                    cursor = Some((x + 20 * l.x, y - 10));
                    l.blockbuf.clone()
                } else {
                    t.row(no)
                }
            });
            self.kanji(ctx, names, Line::new("KanjiList", Some(i), Kt::LargeFixed, 128), (x, y), &text);
        }
        self.logic.disp_cur = cursor.unwrap_or(self.logic.disp_cur);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_and_readings() {
        let block = ["@Act", "亜唖", "@ActSp", "遠縁", "堰", "@Act", "加", "NULL", "past"];
        let t = Texts::new(&block, &["a", "o", "wo", "ka"]);
        assert_eq!(t.lines(), 7);
        assert_eq!(t.readings, [0, 2, 2, 5]);
        let labels: Vec<_> = t.labels.iter().map(|l| l.as_deref()).collect();
        assert_eq!(labels, [Some(&b"a"[..]), None, Some(b"o"), None, None, Some(b"ka"), None]);
        assert!(t.no_kanji(0, 0) && t.no_kanji(1, 0) && t.no_kanji(2, 1) && t.no_kanji(2, 2));
        assert!(!t.no_kanji(1, 1));
    }
}
