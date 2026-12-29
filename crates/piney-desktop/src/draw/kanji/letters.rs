//! Letters of the port's own beside the American discs' ASCII, for the texts
//! of mods (docs/port/text.md): accents put over and under the disc's own
//! letters, and what they do not make drawn in the same look
//! (`letters/small.txt`, `letters/large.txt`). A text holds one as a code of
//! two bytes (`piney_data::letters`), which no text of the game's has; its
//! glyph stands past the game's in both bitmaps, laid out alike.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};

use piney_data::letters::{all, code};
use unicode_normalization::UnicodeNormalization;

use super::{BITMAP_GLYPH_ROWS, Face, LARGE, Latin, SMALL};

/// The number of the first one's glyph: the row after the game's.
pub(super) const FIRST_GLYPH: usize = BITMAP_GLYPH_ROWS * 16;
/// The palette's black, and the most a pixel of the white has.
const BLACK: u8 = 4;
const FULL: u8 = 15;
const HALF: u8 = 9;

/// A caron beside its letter, and the marks that stand under one.
const TICK: char = '\u{315}';
const COMMA: char = '\u{326}';
const CEDILLA: char = '\u{327}';
const OGONEK: char = '\u{328}';

/// One of the two sizes: how its letters stand and look.
struct Style {
    face: Face,
    art: LazyLock<Art>,
    /// Columns left to the black before a letter.
    left: usize,
    /// The first row of a small letter, and the row under the line.
    small_top: usize,
    foot: usize,
    /// Where a black pixel has the white it belongs to.
    white_at: &'static [(isize, isize)],
}

static STYLES: [Style; 2] = [
    Style {
        face: SMALL,
        art: LazyLock::new(|| Art::read(include_str!("letters/small.txt"))),
        left: 0,
        small_top: 4,
        foot: 12,
        white_at: &[(-1, -1)],
    },
    Style {
        face: LARGE,
        art: LazyLock::new(|| Art::read(include_str!("letters/large.txt"))),
        left: 1,
        small_top: 6,
        foot: 16,
        white_at: &[(-1, 0), (1, 0), (0, -1), (0, 1)],
    },
];

/// The codes of the letters that have a shape, in the order of their glyphs.
static CODES: LazyLock<Vec<u16>> = LazyLock::new(|| all().filter(|&c| has(c)).filter_map(code).collect());

/// Whether a letter has a shape in both sizes.
pub fn has(c: char) -> bool {
    code(c).is_some() && STYLES.iter().all(|s| s.art.has(c))
}

/// The glyph a two-byte code draws, if it is one of these letters'.
pub(in crate::draw) fn glyph(code: u16) -> Option<usize> {
    CODES.binary_search(&code).ok().map(|n| FIRST_GLYPH + n)
}

/// Their glyphs, drawn from the disc's letters: a bitmap and the trims for
/// each size, which begin at [`FIRST_GLYPH`].
pub(super) struct Glyphs {
    small: Sheet,
    large: Sheet,
}

#[derive(Default)]
pub(super) struct Sheet {
    pub bytes: Vec<u8>,
    pub trims: Vec<i16>,
}

impl Glyphs {
    /// Those over `latin`'s ASCII, which every American disc has alike.
    pub(super) fn of(latin: &Latin) -> &'static Glyphs {
        static GLYPHS: OnceLock<Glyphs> = OnceLock::new();
        GLYPHS.get_or_init(|| {
            let [small, large] = STYLES.each_ref().map(|s| s.sheet(latin));
            Glyphs { small, large }
        })
    }

    pub(super) fn sheet(&self, small: bool) -> &Sheet {
        if small { &self.small } else { &self.large }
    }
}

/// How a letter is another's: as it is, or turned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Same,
    Mirrored,
    Flipped,
}

/// Which letters a mark's shape is for: any, one an odd count of pixels
/// across, or a capital, which leaves less room.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Fit {
    Any,
    Odd,
    Capital,
}

/// The white of a letter or a mark, by rows from one of the cell's.
#[derive(Clone, Debug, Default)]
struct Drawn {
    top: usize,
    rows: Vec<Vec<u8>>,
}

/// The shapes a size's file has.
#[derive(Default)]
struct Art {
    letters: HashMap<char, Drawn>,
    likes: HashMap<char, (char, Turn)>,
    marks: HashMap<(char, Fit), Drawn>,
}

/// What a band of the file shows in a column: a letter, or a mark by the
/// code of its character and the letters it fits.
enum Shown {
    Letter(char),
    Mark(char, Fit),
}

fn shown(name: &str) -> Option<Shown> {
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return Some(Shown::Letter(c));
    }
    let (hex, fit) = match name.as_bytes().get(4) {
        None => (name, Fit::Any),
        Some(b'o') => (&name[..4], Fit::Odd),
        Some(_) => (&name[..4], Fit::Capital),
    };
    u32::from_str_radix(hex, 16).ok().and_then(char::from_u32).map(|c| Shown::Mark(c, fit))
}

impl Art {
    /// A file as its own first lines tell it.
    fn read(text: &str) -> Art {
        let mut art = Art::default();
        for band in text.split("\n\n") {
            let mut lines = band.lines().skip_while(|l| !l.starts_with(['@', '=']));
            let mut head = Vec::new();
            for line in lines.by_ref() {
                let words: Vec<&str> = line.split_whitespace().collect();
                match words[..] {
                    ["=", a, b, ref turn @ ..] => art.like(a, b, turn),
                    [at, ref names @ ..] if at.starts_with('@') => {
                        let top = at[1..].parse().unwrap_or(0);
                        head = names.iter().filter_map(|n| shown(n)).map(|s| (s, top)).collect();
                    }
                    _ => {
                        for ((what, top), row) in head.iter().zip(&words) {
                            art.row(what, *top, row);
                        }
                    }
                }
            }
        }
        art
    }

    fn like(&mut self, a: &str, b: &str, turn: &[&str]) {
        let turn = match turn {
            ["mirrored"] => Turn::Mirrored,
            ["flipped"] => Turn::Flipped,
            _ => Turn::Same,
        };
        if let (Some(a), Some(b)) = (a.chars().next(), b.chars().next()) {
            self.likes.insert(a, (b, turn));
        }
    }

    fn row(&mut self, what: &Shown, top: usize, row: &str) {
        let drawn = match *what {
            Shown::Letter(c) => self.letters.entry(c).or_default(),
            Shown::Mark(c, fit) => self.marks.entry((c, fit)).or_default(),
        };
        let level = |b| match b {
            b'#' => FULL,
            b'+' => HALF,
            _ => 0,
        };
        drawn.top = top;
        drawn.rows.push(row.bytes().map(level).collect());
    }

    /// Whether the file and ASCII make a letter: drawn, like another, or
    /// one with marks, no two of them over it.
    fn has(&self, c: char) -> bool {
        let own = |c| self.letters.contains_key(&c) || self.likes.contains_key(&c);
        let (base, marks) = parts(c);
        let over = marks.iter().filter(|&&m| !stands_under(m)).count();
        own(c)
            || !marks.is_empty()
                && over <= 1
                && (own(base) || base.is_ascii_alphabetic())
                && marks.iter().all(|&m| self.marks.contains_key(&(m, Fit::Any)))
    }

    /// The letter whose shape, turned, is `c`'s.
    fn shape_of(&self, c: char) -> (char, Turn) {
        self.likes.get(&c).copied().unwrap_or((c, Turn::Same))
    }
}

/// A letter's marks parted from it, as they are written: the caron of `d` and
/// its like is a tick beside it, and a cedilla is one under `c`, `s` and `e`
/// alone, a comma under others, which `g` has over it.
fn parts(c: char) -> (char, Vec<char>) {
    let mut all = std::iter::once(c).nfd();
    let base = all.next().unwrap_or(c);
    let marks = all.map(|m| match (base, m) {
        ('d' | 't' | 'l' | 'L', '\u{30c}') => TICK,
        ('g', CEDILLA) => '\u{301}',
        ('C' | 'c' | 'S' | 's' | 'E' | 'e', CEDILLA) => CEDILLA,
        (_, CEDILLA) => COMMA,
        _ => m,
    });
    (base, marks.collect())
}

fn stands_under(mark: char) -> bool {
    matches!(mark, '\u{323}' | COMMA | CEDILLA | OGONEK)
}

/// A letter's white: every row of its cell, all as wide as it is.
#[derive(Clone, Debug)]
struct White {
    rows: Vec<Vec<u8>>,
    /// How far it moves the text on, where the game's letter says.
    advance: Option<usize>,
}

impl White {
    fn width(&self) -> usize {
        self.rows.first().map_or(0, Vec::len)
    }

    /// The rows from the first with a pixel to the last.
    fn extent(&self) -> std::ops::Range<usize> {
        let used = |r: &Vec<u8>| r.iter().any(|&v| v > 0);
        let first = self.rows.iter().position(used).unwrap_or(0);
        first..self.rows.iter().rposition(used).map_or(first, |last| last + 1)
    }

    /// The empty columns at both sides cut off.
    fn narrowed(mut self) -> White {
        let used = |x: &usize| self.rows.iter().any(|r| r[*x] > 0);
        let first = (0..self.width()).find(used).unwrap_or(0);
        let end = (0..self.width()).rfind(used).map_or(first, |x| x + 1);
        for r in &mut self.rows {
            *r = r[first..end].to_vec();
        }
        self
    }

    fn turned(mut self, turn: Turn) -> White {
        let extent = self.extent();
        match turn {
            Turn::Same => {}
            Turn::Mirrored => self.rows.iter_mut().for_each(|r| r.reverse()),
            Turn::Flipped => self.rows[extent].reverse(),
        }
        self
    }

    /// `n` rows less above `foot`, the rest moved down: each time one most
    /// like its neighbour, out of the longest stretch of such.
    fn lowered(&mut self, foot: usize, n: usize) {
        let (top, width) = (self.extent().start, self.width());
        let mut body: Vec<Vec<u8>> = self.rows.drain(top..foot).collect();
        for _ in 0..n {
            let apart = |w: &[Vec<u8>]| w[0].iter().zip(&w[1]).map(|(a, &b)| u32::from(a.abs_diff(b))).sum();
            let apart: Vec<u32> = body.windows(2).map(apart).collect();
            let stretch = |i: usize| apart[i..].iter().take_while(|&&d| d == 0).count();
            let spare = (1..apart.len()).min_by_key(|&i| (apart[i - 1].min(apart[i]), Reverse(stretch(i))));
            if let Some(spare) = spare {
                body.remove(spare);
            }
        }
        let free = foot - top - body.len();
        self.rows.splice(top..top, std::iter::repeat_n(vec![0; width], free).chain(body));
    }

    /// `shape` put on from column `x`, which may be before the first; the
    /// letter grows to hold it.
    fn put(&mut self, shape: &[Vec<u8>], top: usize, x: isize) {
        let width = shape.first().map_or(0, Vec::len);
        let before = x.min(0).unsigned_abs();
        let at = x.max(0) as usize;
        let whole = (before + self.width()).max(at + width);
        for r in &mut self.rows {
            r.splice(..0, std::iter::repeat_n(0, before));
            r.resize(whole, 0);
        }
        for (r, row) in self.rows.iter_mut().skip(top).zip(shape) {
            for (to, &v) in r[at..].iter_mut().zip(row) {
                *to = v.max(*to);
            }
        }
    }
}

impl Style {
    /// The white of a letter of the disc's.
    fn ascii(&self, latin: &Latin, c: char) -> White {
        let g = usize::from(c as u8 - 0x20);
        let src = Latin::glyph_src(self.face, g);
        let row = |r: usize| {
            let bytes = (0..self.face.cw / 2).map(|j| latin.byte(self.face, src + r * self.face.stride + j));
            bytes.flat_map(|b| [b & 15, b >> 4]).map(|v| if v > BLACK { v } else { 0 }).collect()
        };
        let advance = self.face.cw as i32 - i32::from(latin.trims(self.face)[g]);
        White { rows: (0..self.face.ch).map(row).collect(), advance: usize::try_from(advance).ok() }.narrowed()
    }

    /// The white of any letter [`has`] knows.
    fn white(&self, latin: &Latin, c: char) -> White {
        if let Some(d) = self.art.letters.get(&c) {
            let empty = || vec![0; d.rows.first().map_or(0, Vec::len)];
            let mut rows: Vec<Vec<u8>> = std::iter::repeat_with(empty).take(d.top).collect();
            rows.extend(d.rows.iter().cloned());
            rows.resize_with(self.face.ch, empty);
            return White { rows, advance: None };
        }
        let (like, turn) = self.art.shape_of(c);
        if like != c {
            return self.white(latin, like).turned(turn);
        }
        if c.is_ascii_graphic() {
            return self.ascii(latin, c);
        }
        let (base, marks) = parts(c);
        let base = self.art.shape_of(base);
        let plain = self.white(latin, base.0).turned(base.1);
        marks.iter().fold(plain, |w, &m| self.marked(w, base.0, m))
    }

    /// A letter with a mark on it.
    fn marked(&self, mut w: White, base: char, mark: char) -> White {
        let mut capital = false;
        if !stands_under(mark) && mark != TICK {
            if matches!(base, 'i' | 'j') {
                // The dot gives way.
                w.rows[..self.small_top].iter_mut().for_each(|r| r.fill(0));
                w = w.narrowed();
            }
            capital = w.extent().start < self.small_top;
            if capital {
                w.lowered(self.foot, 3);
            }
        }
        let fits = [(Fit::Capital, capital), (Fit::Odd, w.width() % 2 == 1), (Fit::Any, true)];
        let mut fits = fits.iter().filter(|f| f.1).filter_map(|f| self.art.marks.get(&(mark, f.0)));
        let Some(shape) = fits.next() else { return w };
        let (wide, across) = (w.width() as isize, shape.rows.first().map_or(0, Vec::len) as isize);
        let x = match (mark, base) {
            (TICK, 'L') | (OGONEK, _) => wide - across,
            (TICK, _) => wide + 1,
            _ => (wide - across).div_euclid(2),
        };
        w.put(&shape.rows, shape.top, x);
        if w.width() as isize != wide {
            w.advance = None;
        }
        w
    }

    /// A letter's cell, the black put round its white.
    fn cell(&self, w: &White) -> Vec<Vec<u8>> {
        let (cw, ch) = (self.face.cw, self.face.ch);
        let mut cell = vec![vec![0u8; cw]; ch];
        for (to, from) in cell.iter_mut().zip(&w.rows) {
            to.iter_mut().skip(self.left).zip(from).for_each(|(to, &v)| *to = v);
        }
        let white = cell.clone();
        let at = |x: usize, y: usize, (a, b): (isize, isize)| {
            white.get(y.checked_add_signed(b)?)?.get(x.checked_add_signed(a)?).copied()
        };
        for (y, row) in cell.iter_mut().enumerate() {
            for (x, v) in row.iter_mut().enumerate().filter(|(_, v)| **v == 0) {
                if self.white_at.iter().any(|&d| at(x, y, d).is_some_and(|v| v > BLACK)) {
                    *v = BLACK;
                }
            }
        }
        cell
    }

    /// How much of the cell a letter leaves over, as `englishFontOfsS` has it.
    fn trim(&self, w: &White) -> i16 {
        let wide = w.width();
        let own = if self.face.small { wide + 2 } else { (wide + 3).min(11.max(wide + 2)) };
        let advance = w.advance.unwrap_or(own);
        self.face.cw.saturating_sub(advance) as i16
    }

    fn sheet(&self, latin: &Latin) -> Sheet {
        let whites: Vec<White> = all().filter(|&c| has(c)).map(|c| self.white(latin, c)).collect();
        let f = self.face;
        let mut bytes = vec![0; whites.len().div_ceil(16) * f.ch * f.stride];
        for (g, w) in whites.iter().enumerate() {
            let src = Latin::glyph_src(f, g);
            for (r, row) in self.cell(w).iter().enumerate() {
                for (j, two) in row.as_chunks::<2>().0.iter().enumerate() {
                    bytes[src + r * f.stride + j] = two[0] | two[1] << 4;
                }
            }
        }
        Sheet { bytes, trims: whites.iter().map(|w| self.trim(w)).collect() }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Fonts, Kt, Names, TEX_W, expand, extract, str_len, str_width};
    use super::*;
    use piney_data::volume::Volume;

    /// A text's bytes as the tables' words come out.
    fn bytes(text: &str) -> Vec<u8> {
        text.chars()
            .flat_map(|c| match code(c) {
                Some(n) => n.to_be_bytes().to_vec(),
                None => vec![c as u8],
            })
            .collect()
    }

    /// Every band of both files has as many columns in each row as names over
    /// them, every letter its rows in one width inside the cell, and what one
    /// file shows the other does.
    #[test]
    fn the_files_are_whole() {
        for text in [include_str!("letters/small.txt"), include_str!("letters/large.txt")] {
            let mut columns = 0;
            for line in text.lines() {
                let words = line.split_whitespace().count();
                match line.as_bytes().first() {
                    Some(b'@') => columns = words - 1,
                    Some(b' ') => assert_eq!(words, columns, "{line}"),
                    _ => {}
                }
            }
        }
        let [small, large] = STYLES.each_ref().map(|s| {
            let letters = s.art.letters.iter().map(|(c, d)| (*c, d));
            for (c, d) in letters.chain(s.art.marks.iter().map(|((c, _), d)| (*c, d))) {
                let wide = d.rows[0].len();
                assert!(d.rows.iter().all(|r| r.len() == wide), "{c:?}");
                assert!(d.top + d.rows.len() <= s.face.ch && s.left + wide < s.face.cw + 1, "{c:?}");
            }
            let mut shown: Vec<char> = s.art.letters.keys().chain(s.art.likes.keys()).copied().collect();
            shown.sort_unstable();
            shown
        });
        assert_eq!(small, large);
        assert!(small.iter().all(|&c| has(c)), "each has a code");
    }

    #[test]
    fn whose_alphabets_there_are() {
        for text in [
            "ÀÂÆÇÉÈÊËÎÏÔŒÙÛÜŸàâæçéèêëîïôœùûüÿ«»",
            "ÁÉÍÑÓÚÜáéíñóúü¿¡ÃÕãõªº",
            "ÄÖÜäöüß„“ÅØåøÐÞðþ",
            "ĄĆĘŁŃÓŚŹŻąćęłńóśźżČĎĚŇŘŠŤŮÝŽčďěňřšťůýžĽľŐŰőű",
            "ĞİŞğışĂÂÎȘȚăâîșțĀĒĢĪĶĻŅŪāēģīķļņūĐđ",
            "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдеёжзийклмнопрстуфхцчшщъыьэюя",
            "ЄІЇҐЎєіїґў°–—…€£§",
        ] {
            assert_eq!(text.chars().filter(|&c| !has(c)).collect::<String>(), "");
        }
        // Two marks over one letter have no room; the rest is not drawn.
        assert!("ấΑ日a\u{a0}".chars().all(|c| !has(c)));
        assert!(CODES.is_sorted() && glyph(0x82a0).is_none() && glyph(0xf07f).is_none());
    }

    #[test]
    fn a_letter_is_one_of_the_texts() {
        let (v, names) = (Volume::Inf, Names::default());
        let raw = bytes("#Rcafé#W Ж");
        assert_eq!(expand(&raw, &names), raw);
        assert_eq!(str_len(v, &raw, &names), 6);
        // The font is in the parts' tables: none without them (CI).
        if !piney_data::store::has_tables(v) {
            return;
        }
        let fonts = Fonts::bare(v);
        let wide = |text: &str, kt| str_width(&fonts, &bytes(text), kt, &names);
        for (kt, zhe) in [(Kt::SmallProportional, 8), (Kt::LargeProportional, 12), (Kt::LargeFixed, 12)] {
            assert_eq!(wide("éàçñ", kt), wide("eacn", kt), "an accent takes no room");
            assert_eq!((wide("Жа", kt), wide("рус", kt)), (zhe + wide("a", kt), wide("pyc", kt)));
            let mut tex = vec![0; TEX_W * 128];
            assert_eq!(extract(&fonts, &raw, kt, 128, &mut tex).len(), 6);
        }
        assert!(wide("ï", Kt::SmallProportional) > wide("i", Kt::SmallProportional));
    }

    /// Under its accent a small letter is the disc's own, and a capital has
    /// given up three rows; both stand on the line.
    #[test]
    fn accents_leave_the_letter() {
        if !piney_data::store::has_tables(Volume::Inf) {
            return;
        }
        let latin = Latin::of(Volume::Inf);
        for s in &STYLES {
            let white = |c| s.white(&latin, c);
            assert_eq!(white('é').rows[s.small_top..], white('e').rows[s.small_top..]);
            assert!(white('é').extent().start < s.small_top);
            assert_eq!(white('É').extent().end, white('E').extent().end);
            assert_eq!(white('Ç').rows[..s.foot], white('C').rows[..s.foot]);
            for c in all().filter(|&c| has(c)) {
                let w = white(c);
                assert!(w.rows.len() == s.face.ch && s.left + w.width() <= s.face.cw, "{c} {}", w.width());
                assert!(w.advance.is_none_or(|a| a <= s.face.cw), "{c}");
            }
        }
    }
}
