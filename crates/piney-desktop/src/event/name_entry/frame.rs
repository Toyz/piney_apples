//! The `ccMenuWindow` pieces only Japan's name entry draws: a frame with
//! tabs over it, a scroll bar and the shoulder buttons' pictures.

use piney_rules::hook::Button;

use super::{Spr, grid};
use crate::FRAME_RATE;
use crate::draw::view::LayerView;
use crate::eef::{add, div, from_int, lt, mul, sub, to_int};

/// `DispButton`'s L1 and R1 (4 and 6): each picture's first cell.
#[derive(Clone, Copy)]
pub enum Shoulder {
    L1 = 32,
    R1 = 36,
}

impl Shoulder {
    pub fn of_the_pad(self) -> Button {
        match self {
            Shoulder::L1 => Button::L1,
            Shoulder::R1 => Button::R1,
        }
    }
}

/// How large `DispButton` draws at `ccSys.count`: between its own size and
/// three eighths more.
pub fn pulse(count: u32) -> f32 {
    let period = if FRAME_RATE == 2 { 24 } else { 48 };
    let (full, half) = (from_int(period), from_int(period / 2));
    let t = from_int((count % period as u32) as i32);
    let t = if lt(t, half) { t } else { sub(full, t) };
    let level = to_int(add(16.0, div(mul(112.0, t), half)));
    add(div(sub(128.0, from_int(level)), 300.0), 1.0)
}

/// Cells side by side of one grid: the code and how many cells wide.
type Run<'a> = &'a [(grid::Grid, u8, i32)];

impl Spr {
    /// A row of cells from (x, y), each `h` high or its grid's own height.
    fn row(&mut self, (x, y): (f32, f32), h: Option<f32>, cells: Run, view: &LayerView) {
        self.at(x, y);
        for &(g, code, n) in cells {
            self.grid(g);
            self.size(from_int(g.2 * n), h.unwrap_or(from_int(g.3)));
            self.pkt(code, view);
        }
    }

    /// `DispSquareTag2(w, h, n, m, sn)` (INFJ main 0x001b09e0): a frame
    /// `w` cells wide and `h` rows high, a row of `m` tabs over it, each
    /// `sn` cells and its two edges, tab `n` open onto the frame.
    pub fn tab_square(&mut self, w: i32, h: i32, n: i32, m: i32, sn: i32, view: &LayerView) {
        const EDGE: grid::Grid = grid::TYPE_1;
        let (x, top) = (self.s.dx, sub(self.s.dy, 20.0));
        let mut tabs = Vec::new();
        let mut feet = vec![(EDGE, 2, 1)];
        for i in 0..m {
            tabs.extend([(grid::TABS, 0, 1), (grid::TABS, 2, sn - 1), (grid::TABS, 4, 1)]);
            feet.extend(if i == n {
                [(grid::TAB_FEET, 1, 1), (grid::TAB_FEET, 2, sn - 1), (grid::TAB_FEET, 3, 1)]
            } else {
                [(EDGE, 6, 1), (EDGE, 6, sn - 1), (EDGE, 6, 1)]
            });
        }
        feet.extend([(EDGE, 6, w - m * (sn + 1)), (EDGE, 3, 1)]);
        self.row((add(x, 14.0), top), None, &tabs, view);
        let y = add(top, 20.0);
        self.row((x, y), None, &feet, view);
        let y = add(y, 16.0);
        let middle = from_int(16 + 20 * (h - 1));
        self.row((x, y), Some(middle), &[(EDGE, 8, 1), (EDGE, 1, w), (EDGE, 9, 1)], view);
        self.row((x, add(y, middle)), None, &[(EDGE, 4, 1), (EDGE, 7, w), (EDGE, 5, 1)], view);
    }

    /// `DispScrollBar(w, h, n, m)` (INFJ main 0x001b1050): the trough and
    /// the thumb at the frame's right, `h` of `m` rows shown from row `n`.
    /// From Vol. 3 on the thumb's middle is `over`, half a unit, longer
    /// than its place (OUTJ main 0x001da750).
    pub fn scroll_bar(&mut self, w: i32, [h, n, m]: [i32; 3], over: f32, view: &LayerView) {
        let (x, y) = (add(self.s.dx, from_int((w + 1) * self.s.su)), self.s.dy);
        self.grid(grid::SCROLL);
        let len = from_int((20 * (h - 1)).max(0));
        // Two caps and what is between them.
        let mut bar = |first: u8, y: f32, len: f32, over: f32| {
            let mut y = add(8.0, y);
            for (code, h, over) in [(first, 12.0, 0.0), (first + 1, len, over), (first + 2, 12.0, 0.0)] {
                self.at(x, y);
                self.size(8.0, add(over, h));
                self.pkt(code, view);
                y = add(y, h);
            }
        };
        bar(3, y, len, 0.0);
        if h < m {
            let part = |n| div(mul(from_int(n), len), from_int(m));
            bar(0, add(y, part(n)), part(h), over);
        } else {
            bar(0, y, len, over);
        }
    }

    /// `DispButton(4)` and `DispButton(6)` (INFJ main 0x001b1800): L1 or R1
    /// in two cells about (dx, dy), as large as [`pulse`] has it.
    pub fn shoulder_button(&mut self, button: Shoulder, count: u32, view: &LayerView) {
        let scale = pulse(count);
        let (x, y) = (self.s.dx, self.s.dy);
        self.grid(grid::TYPE_2);
        for (code, cx) in (button as u8..).zip([-16.0, 0.0]) {
            self.at(x, y);
            self.size(mul(16.0, scale), mul(16.0, scale));
            (self.s.cx, self.s.cy) = (mul(cx, scale), mul(-8.0, scale));
            self.pkt(code, view);
        }
        (self.s.cx, self.s.cy) = (0.0, 0.0);
    }
}
