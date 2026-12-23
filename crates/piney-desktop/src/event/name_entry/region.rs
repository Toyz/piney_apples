//! What the two regions' name entries do not share: the letters a name is
//! made of, the grids, and where the screen puts things.

use crate::draw::kanji::Kt;
use piney_data::volume::{Region, Volume};

/// What a name is written in.
#[derive(Debug)]
pub struct Letters {
    /// Bytes a character.
    pub width: usize,
    /// A place not filled yet, and what the next one blinks to.
    pub blank: &'static [u8],
    pub blink: &'static [u8],
    /// `StrMaxNum` of each name: the family name (not asked in America),
    /// the given or user name, the character name.
    pub max: [i16; 3],
    /// The default character name's length: where Default puts `NameNum`.
    pub default_len: i16,
}

/// The letters of an American character's name.
pub const GAME_MAX: i16 = 14;

/// Bytes of a name's buffer.
pub const NAME_BYTES: usize = 20;
/// A name being entered.
pub type Name = [u8; NAME_BYTES];

impl Letters {
    pub fn of(volume: Volume) -> &'static Letters {
        const AMERICA: Letters = Letters { width: 1, blank: b"_", blink: b" ", max: [7, 18, GAME_MAX], default_len: 4 };
        // The wide `_`, and a black square.
        const JAPAN: Letters =
            Letters { width: 2, blank: b"\x81\x51", blink: b"\x81\xa1", max: [4, 4, 8], default_len: 3 };
        volume.region().pick(&AMERICA, &JAPAN)
    }

    /// `max - strlen(strstr(name, "_"))`: the characters before the first
    /// blank of a name padded to `max` (and `max` when it has none).
    pub fn entered(&self, name: &[u8], max: i16) -> i16 {
        let s = super::cstr(name);
        let left = s.windows(self.width).position(|c| c == self.blank).map_or(0, |i| s.len() - i);
        max - (left / self.width) as i16
    }

    /// The part of a name padded to `max` that is filled in.
    pub fn filled<'a>(&self, name: &'a [u8], max: i16) -> &'a [u8] {
        &name[..(self.entered(name, max).max(0) as usize * self.width).min(name.len())]
    }

    /// `head`, then blanks up to `n` characters, then NUL.
    pub fn padded(&self, head: &[u8], n: i16) -> Name {
        let mut b: Name = [0; NAME_BYTES];
        let head = super::cstr(head);
        b[..head.len()].copy_from_slice(head);
        for c in b[..n as usize * self.width].chunks_mut(self.width).skip(head.len() / self.width) {
            c.copy_from_slice(self.blank);
        }
        b
    }

    /// Character `n` of a name set to `to`; nothing past the buffer.
    pub fn put(&self, name: &mut Name, n: i16, to: &[u8]) {
        let at = usize::try_from(n).ok().map(|n| n * self.width);
        if let Some(cell) = at.and_then(|at| name.get_mut(at..at + self.width)) {
            for (i, b) in cell.iter_mut().enumerate() {
                *b = to.get(i).copied().unwrap_or(0);
            }
        }
    }
}

/// The order a grid's rows are in on the screen.
#[derive(Clone, Copy, Debug)]
pub enum Order {
    /// Down, so many to a column.
    Down(i32),
    /// Across, so many to a line.
    Across(i32),
}

/// A grid of letters (`HiraBlock` and its like): rows of five cells, how
/// the screen lays them out and how the cursor moves over them.
#[derive(Debug)]
pub struct Block {
    pub rows: usize,
    pub order: Order,
    /// `m_Max`: the last cell across and down.
    pub max: (i32, i32),
    /// The first row, from the list's place, and the next column's step.
    pub at: (i32, i32),
    pub step: i32,
    /// The cursor on a row's first cell, from the list's place, and the
    /// next cell's step.
    pub cursor: (i32, i32),
    pub cell: i32,
}

impl Block {
    /// The row under the cursor (`m_NO`).
    pub fn row(&self, x: i32, y: i32) -> i32 {
        match self.order {
            Order::Down(n) => y + n * (x / 5),
            Order::Across(n) => x / 5 + n * y,
        }
    }

    /// Row `i`'s column and line on the screen.
    pub fn place(&self, i: i32) -> (i32, i32) {
        match self.order {
            Order::Down(n) => (i / n, i % n),
            Order::Across(n) => (i % n, i / n),
        }
    }
}

const KANA: Block =
    Block { rows: 18, order: Order::Down(6), max: (14, 5), at: (20, 0), step: 120, cursor: (0, -10), cell: 20 };
/// America's letters, wider apart and a little higher.
const LETTERS: Block =
    Block { rows: 18, order: Order::Across(3), max: (14, 5), at: (18, -4), step: 120, cursor: (-6, -14), cell: 24 };
/// Japan's letters and symbols: the third column has three cells.
const LETTERS_JAPAN: Block =
    Block { rows: 15, order: Order::Across(3), max: (12, 4), at: (50, 0), step: 100, cursor: (30, -10), cell: 20 };
/// The kana a kanji's reading begins with.
const READINGS: Block =
    Block { rows: 10, order: Order::Down(5), max: (9, 4), at: (80, 0), step: 120, cursor: (60, -10), cell: 20 };

/// Where a name shows: its number, and its label's place and its own from
/// [`Layout::names`].
#[derive(Debug)]
pub struct Shown {
    pub name: usize,
    pub label: (i32, i32),
    pub at: (i32, i32),
}

/// Where a region's screen puts what the other has elsewhere
/// (`SetALLPos` 0x0041a350, `KanjiDraw`, `DrawWindow`).
#[derive(Debug)]
pub struct Layout {
    /// The grids by `m_NowMode`: hiragana, katakana, letters, symbols,
    /// kanji readings. America enters letters only, on its way there
    /// through the first (empty) one.
    pub blocks: [&'static Block; 5],
    /// The type of the messages and the question, and of the heads over the
    /// names it asks about.
    pub text: Kt,
    pub heads: Kt,
    /// Each information page's lines, from [`super::pos::INFO`].
    pub pages: [&'static [(i32, i32)]; 5],
    /// The menu row, and the cursor on each of its items from there.
    pub menu: (i32, i32),
    pub menu_cursor: [(i32, i32); 3],
    pub names: (i32, i32),
    pub shown: &'static [Shown],
    /// The names' window: its place from there and its width in cells.
    pub names_window: ((i32, i32), i32),
    /// The frame round the name being entered: its place and width.
    pub frame: [(i32, i32, f32); 3],
}

impl Layout {
    pub fn of(volume: Volume) -> &'static Layout {
        const AMERICA: Layout = Layout {
            blocks: [&KANA, &KANA, &LETTERS, &LETTERS, &READINGS],
            text: Kt::LargeProportional,
            heads: Kt::LargeProportional,
            pages: [&[(18, 0), (26, 20)], &[(4, 0), (56, 20)], &[(-10, 10)], &[(12, 0), (-18, 20)], &[(10, 10)]],
            menu: (124, 270),
            menu_cursor: [(-26, -16), (82, -16), (200, -16)],
            names: (234, 24),
            shown: &[Shown { name: 1, label: (0, 0), at: (0, 20) }, Shown { name: 2, label: (0, 45), at: (0, 60) }],
            names_window: ((-10, -14), 15),
            frame: [(240, 10, 70.0), (228, 20, 200.0), (228, 65, 160.0)],
        };
        const JAPAN: Layout = Layout {
            blocks: [&KANA, &KANA, &LETTERS_JAPAN, &LETTERS_JAPAN, &READINGS],
            text: Kt::LargeFixed,
            heads: Kt::SmallProportional,
            pages: [
                &[(0, 0), (80, 20)],
                &[(-8, 0), (32, 20)],
                &[(-8, 10)],
                &[(-40, 0), (-20, 20)],
                &[(0, 0), (32, 20)],
            ],
            menu: (108, 270),
            menu_cursor: [(-20, -8), (92, -8), (231, -8)],
            names: (250, 14),
            shown: &[
                Shown { name: 0, label: (0, 0), at: (0, 20) },
                Shown { name: 1, label: (100, 0), at: (100, 20) },
                Shown { name: 2, label: (0, 45), at: (0, 60) },
            ],
            names_window: ((-14, -14), 13),
            frame: [(240, 10, 70.0), (340, 10, 70.0), (240, 55, 150.0)],
        };
        volume.region().pick(&AMERICA, &JAPAN)
    }
}

/// Whether the disc is one of Japan's.
pub fn japan(volume: Volume) -> bool {
    volume.region() == Region::Japan
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_counted_in_their_own_letters() {
        let a = Letters::of(Volume::Inf);
        assert_eq!(a.entered(&a.padded(b"", 18), 18), 0);
        assert_eq!(a.entered(&a.padded(b"Kite", 14), 14), 4);
        assert_eq!(a.entered(b"Helba\0", 14), 14);
        let j = Letters::of(Volume::InfJp);
        // The default name as the disc has it, blanks and all.
        let kite = b"\x83\x4a\x83\x43\x83\x67\x81\x51\x81\x51\x81\x51\x81\x51\x81\x51";
        assert_eq!(j.entered(kite, 8), 3);
        assert_eq!(j.padded(&kite[..6], 8)[..16], kite[..]);
        assert_eq!(j.filled(kite, 8), &kite[..6]);
        let mut name = j.padded(b"", 4);
        j.put(&mut name, 1, b"\x83\x4a");
        assert_eq!(super::super::cstr(&name), b"\x81\x51\x83\x4a\x81\x51\x81\x51");
    }

    #[test]
    fn a_grid_puts_the_cursor_on_the_row_it_draws_there() {
        for v in [Volume::Inf, Volume::InfJp] {
            for b in Layout::of(v).blocks {
                for y in 0..=b.max.1 {
                    for x in 0..=b.max.0 {
                        let row = b.row(x, y);
                        assert!((row as usize) < b.rows);
                        assert_eq!(b.place(row), (x / 5, y));
                    }
                }
            }
        }
    }
}
