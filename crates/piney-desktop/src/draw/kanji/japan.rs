//! `ccKanji` as Japanese Vol. 1 draws it (INFJ main 0x0015cce0 `Disp`,
//! 0x0015c520 `Extract`): every character fills one cell of 14x16 or 20x20
//! texels, out of sheets that hold the characters in JIS order. A `%x`
//! escape draws one to five cells of a second sheet: Greek letters, the
//! pieces of the face marks and kanji past the first sheet's.

use piney_data::tables::kanji::Extended;
use piney_data::tables::{fonts, kanji};
use piney_data::volume::Volume;

use piney_render::letters::Letter;

use super::{Names, Step, TEX_TEXELS, TEX_W, pad};

/// Texels across a cell of each size, and texel rows down it.
const SMALL: (usize, usize) = (14, 16);
const LARGE: (usize, usize) = (20, 20);

/// A half-width character's stand-in, `□`.
const NO_CHARACTER: u16 = 0x81a0;
/// The glyph `Extract` draws for one it still meets.
const HALF_WIDTH_GLYPH: usize = 96;
/// Where the numbers of the second sheet's cells begin among a font's.
const SECOND: u16 = 4096;
/// The sheets' background, two texels of the palette's clear colour (its
/// first is solid white, unlike America's).
pub(super) const CLEAR: u8 = 0x11;
/// `■` in JIS, for a code outside the sheet.
const OUTSIDE: i64 = 0x2223;

/// The characters `ccGetExtendedCode` (INFJ main 0x0015bc40, MUTJ
/// 0x0015d710) sends to the second sheet: `%0` to `%4`, and from `%Q` (0x51)
/// on. The last three, Subaru's 昴 among them, came with Vol. 2; Vol. 1's
/// `extendedFont` ends before them.
const GREEK: [u16; 5] = [0x83a2, 0x83a9, 0x83b0, 0x83b6, 0x83a6];
const MORE_KANJI: [u16; 92] = [
    0xe4a9, 0xe748, 0xe5e1, 0x994e, 0xe6d1, 0xe17a, 0x9db9, 0xe0f8, 0x9a67, 0x9fad, 0xea69, 0x9aba, 0xe8a6, 0xe183,
    0xe3c4, 0xe387, 0x99ef, 0x9a4c, 0xe1fb, 0xe08a, 0x99e1, 0xe080, 0x9c66, 0x9c72, 0xe5eb, 0xe359, 0xe477, 0xe590,
    0xe592, 0xe58e, 0xe59e, 0xe595, 0x9e86, 0xe9eb, 0x9e4f, 0x9aee, 0xe34a, 0xe581, 0x9a6a, 0x9980, 0xe7eb, 0xe666,
    0xe0a3, 0xea61, 0x998b, 0xe6f8, 0xe757, 0xe485, 0x99ea, 0xe944, 0x9d9e, 0x9d7c, 0x9a6b, 0xe587, 0xe3a9, 0xe0c9,
    0xe0d3, 0xe978, 0xe753, 0xe74f, 0x9b5a, 0x9fe9, 0xe6d2, 0x9968, 0x9d43, 0xe249, 0x9e77, 0x9c41, 0xe056, 0xe282,
    0xe8b9, 0x9ef2, 0x9c70, 0x9c6a, 0x98eb, 0xe1d5, 0x9bb3, 0x99f4, 0x9a4b, 0x9f4e, 0x9ff9, 0x9b9b, 0x9c63, 0xe774,
    0xe36b, 0xe3e8, 0x9faf, 0xe472, 0x9d66, 0x9de3, 0x9cd4, 0xe1c1,
];

/// `ccGetExtendedCode`: a character of the second sheet as its `%x`
/// escape, any other unchanged.
fn extended_code(extended: &[Extended], code: u16) -> u16 {
    let escapes = (0x2530..).zip(&GREEK).chain((0x2551..).zip(&MORE_KANJI));
    let has_row = |escape: u16| sheet_row(escape as u8).is_some_and(|row| row < extended.len());
    escapes.into_iter().find(|&(e, &c)| c == code && has_row(e)).map_or(code, |(e, _)| e)
}

/// Whether a byte is a character of its own, which the sheets have not:
/// ASCII, or a half-width kana.
fn half_width(c: u8) -> bool {
    matches!(c, 0..=0x7f | 0xa0..=0xdf)
}

/// The `extendedFont` row an escape names, as `Disp` and `ccKanjiStrlen`
/// read it.
fn escape_row(x: u8) -> Option<usize> {
    match x {
        b'0'..=b'9' => Some(usize::from(x - b'0')),
        b'A'..=b'Z' => Some(usize::from(x - b'A') + 10),
        b'a'..=b'z' => Some(usize::from(x - b'a') + 36),
        _ => None,
    }
}

/// The row as `Extract` reads it, after [`extended_code`].
fn sheet_row(x: u8) -> Option<usize> {
    match x {
        b'0'..=b'9' => Some(usize::from(x - b'0')),
        b'A'.. => Some(usize::from(x - b'A') + 10),
        _ => None,
    }
}

/// Whether volume `v`'s sheets have a character, by its Shift-JIS code: signs,
/// letters and digits in full width, kana, the everyday kanji and
/// [`MORE_KANJI`].
pub fn has(v: Volume, code: u16) -> bool {
    let [hi, lo] = code.to_be_bytes();
    let jis = jis(hi, lo);
    let more = if v == Volume::InfJp { &MORE_KANJI[..MORE_KANJI.len() - 3] } else { &MORE_KANJI[..] };
    let sheet = (0x2121..0x2621).contains(&jis) || (0x3021..0x4f54).contains(&jis);
    !half_width(hi) && sheet || GREEK.contains(&code) || more.contains(&code)
}

/// A Shift-JIS character's place in JIS, as `Extract` reckons it.
fn jis(hi: u8, lo: u8) -> i64 {
    let lead = if (0x81..0xa0).contains(&hi) { hi - 0x81 } else { hi };
    let mut row = 2 * i64::from(lead);
    let cell = match lo {
        0x40..=0x7e => i64::from(lo) - 0x40,
        0x80..=0x9e => i64::from(lo) - 0x41,
        0x9f..=0xfc => {
            row += 1;
            i64::from(lo) - 0x9f
        }
        _ => i64::from(lo),
    };
    ((row + 1) << 8) + cell + 0x2021
}

/// The glyph of a Shift-JIS character in the first sheet: JIS rows 0x21 to
/// 0x25, then the kanji's from 0x30.
fn glyph(hi: u8, lo: u8) -> i64 {
    let jis = jis(hi, lo);
    let jis = if (0x2121..0x4f54).contains(&jis) { jis } else { OUTSIDE };
    let (row, cell) = (jis >> 8, (jis & 0xff) - 0x21);
    // The rows between 0x26 and 0x2f are not in the sheet.
    if row < 0x26 { (row - 0x21) * 94 + cell } else { (row - 10 - 0x21) * 94 + cell - 6 }
}

/// The volume's sheets (`piney_data::tables::fonts`) and its escapes.
#[derive(Clone)]
pub(super) struct Sheets {
    kf14x16: &'static [u8],
    kf20x20: &'static [u8],
    kfa14x16: &'static [u8],
    kfa20x20: &'static [u8],
    extended: &'static [Extended],
}

/// How many cells the escape `%x` draws.
fn cells(extended: &[Extended], x: u8) -> Option<usize> {
    escape_row(x).and_then(|row| extended.get(row)).map(|e| e.cells as usize)
}

/// `ccKanjiStrlen` (INFJ main 0x0015d6e0): the cells a string takes.
pub(super) fn str_len(extended: &[Extended], raw: &[u8], names: &Names) -> usize {
    let s = pad(raw);
    let (mut i, mut n) = (0, 0);
    while s[i] != 0 {
        i += match (s[i], s[i + 1]) {
            (b'#', b'0') => {
                n += str_len(extended, &names.name, names);
                2
            }
            (b'#', b'1') => {
                n += str_len(extended, &names.real, names);
                2
            }
            (b'#', _) => 2,
            (b'%', x) => {
                n += cells(extended, x).unwrap_or(0);
                2
            }
            (c, _) if half_width(c) => 1,
            _ => {
                n += 1;
                2
            }
        };
    }
    n
}

impl Sheets {
    pub(super) fn of(volume: Volume) -> Sheets {
        let f = fonts::of(volume);
        Sheets {
            kf14x16: f.kf14x16,
            kf20x20: f.kf20x20,
            kfa14x16: f.kfa14x16,
            kfa20x20: f.kfa20x20,
            extended: kanji::of(volume).extended_font,
        }
    }

    /// Both sheets of a size, and the first page of 256 cells of each.
    pub(super) fn cells(&self, small: bool) -> Vec<(u16, Vec<u8>)> {
        let (first, second) = if small { (self.kf14x16, self.kfa14x16) } else { (self.kf20x20, self.kfa20x20) };
        vec![(0, first.to_vec()), (SECOND / 256, second.to_vec())]
    }

    /// Texels across and down a cell.
    pub(super) fn cell(small: bool) -> (usize, usize) {
        if small { SMALL } else { LARGE }
    }

    /// `Disp`'s walk over an expanded string.
    pub(super) fn steps(&self, strn: &[u8], small: bool) -> Vec<Step> {
        let width = Sheets::cell(small).0 as i32;
        let mut out = Vec::new();
        let s = pad(strn);
        for pair in s.as_chunks::<2>().0.iter().take_while(|p| p[0] != 0) {
            match pair[0] {
                b'#' => out.push(Step::Colour(pair[1])),
                b'%' => out.extend((0..cells(self.extended, pair[1]).unwrap_or(0)).map(|_| Step::Glyph(width))),
                _ => out.push(Step::Glyph(width)),
            }
        }
        out
    }

    /// [`str_len`] with the volume's escapes.
    pub(super) fn str_len(&self, raw: &[u8], names: &Names) -> usize {
        str_len(self.extended, raw, names)
    }

    /// `Extract`: each character's cell copied into the texture, `th` rows
    /// of 128 texels at 4 bits, from its top line down (the rows are
    /// stored bottom-up). Returns where each is, those of the second sheet
    /// numbered from [`SECOND`]. The game leaves what no cell covers, two
    /// texels of a menu's row, as the memory came; here it is clear.
    pub(super) fn extract(&self, strn: &[u8], small: bool, th: usize, tex: &mut [u8]) -> Vec<Letter> {
        let (w, h) = Sheets::cell(small);
        let (per_row, lines, wide) = (usize::from(TEX_TEXELS) / w, th / h, w / 2);
        let (first, more) = if small { (self.kf14x16, self.kfa14x16) } else { (self.kf20x20, self.kfa20x20) };
        // Whether each is of the second sheet, and which.
        let mut glyphs: Vec<(bool, i64)> = Vec::new();
        let s = pad(strn);
        let mut i = 0;
        while s[i] != 0 {
            let [hi, lo] = extended_code(self.extended, u16::from_be_bytes([s[i], s[i + 1]])).to_be_bytes();
            i += 2;
            match hi {
                b'#' => {}
                b'%' => {
                    if let Some(e) = sheet_row(lo).and_then(|row| self.extended.get(row)) {
                        glyphs.extend(e.glyphs.iter().take(e.cells as usize).map(|&g| (true, i64::from(g))));
                    }
                }
                hi if half_width(hi) => {
                    i -= 1;
                    glyphs.push((false, HALF_WIDTH_GLYPH as i64));
                }
                hi => glyphs.push((false, glyph(hi, lo))),
            }
        }
        glyphs.truncate(per_row * lines.max(1));
        tex.fill(CLEAR);
        let mut letters = Vec::with_capacity(glyphs.len());
        for (n, &(second, g)) in glyphs.iter().enumerate() {
            let sheet = if second { more } else { first };
            let (line, column) = (n / per_row, n % per_row);
            // The large cells leave the texture's last eight rows alone.
            let bottom = if small { 0 } else { 8 };
            let top = bottom + lines.saturating_sub(line) * h;
            let sign = g as u16 + if second { SECOND } else { 0 };
            let shown = if top >= h { w as u16 } else { 0 };
            letters.push(Letter { sign, x: (column * w) as u16, y: top.saturating_sub(h) as u16, wide: shown });
            for r in 0..h {
                let from = (g >> 4) * (h * wide * 16) as i64 + (g & 15) * wide as i64 + (r * wide * 16) as i64;
                let row = usize::try_from(from).ok().and_then(|at| sheet.get(at..at + wide));
                let to = (top as i64 - 1 - r as i64) * TEX_W as i64 + (column * wide) as i64;
                let place = usize::try_from(to).ok().and_then(|at| tex.get_mut(at..at + wide));
                if let (Some(row), Some(place)) = (row, place) {
                    place.copy_from_slice(row);
                }
            }
        }
        letters
    }
}

/// `Disp`'s first pass: the names in, and a half-width character as `□`.
pub(super) fn expand(raw: &[u8], names: &Names) -> Vec<u8> {
    // The game copies a name two bytes at a time.
    let name = |out: &mut Vec<u8>, name: &[u8]| {
        out.extend(pad(name).as_chunks::<2>().0.iter().take_while(|p| p[0] != 0).flatten());
    };
    let s = pad(raw);
    let mut out = Vec::new();
    let mut i = 0;
    while s[i] != 0 {
        match (s[i], s[i + 1]) {
            (b'#', b'0') => name(&mut out, &names.name),
            (b'#', b'1') => name(&mut out, &names.real),
            (c, _) if half_width(c) && c != b'#' && c != b'%' => {
                out.extend(NO_CHARACTER.to_be_bytes());
                i += 1;
                continue;
            }
            (a, b) => out.extend([a, b]),
        }
        i += 2;
    }
    out
}

/// `ccKanjiStrcat`'s copy of one character; the rest after it.
pub(super) fn push_character<'a>(buf: &mut Vec<u8>, s: &'a [u8]) -> &'a [u8] {
    if half_width(s[0]) {
        buf.extend(NO_CHARACTER.to_be_bytes());
        return &s[1..];
    }
    buf.extend([s[0], s.get(1).copied().unwrap_or(0)]);
    s.get(2..).unwrap_or(&[])
}

/// Digits and spaces in full width.
pub(super) fn wide_digits(ascii: &[u8]) -> Vec<u8> {
    ascii.iter().flat_map(|&d| if d == b' ' { [0x81, 0x40] } else { [0x82, d - b'0' + 0x4f] }).collect()
}

/// Digits, spaces and `-+:/` in full width, `*#>%` with `marks`; any other
/// byte as it is (no second byte of a character is one of these).
pub(super) fn full_width(text: &[u8], marks: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(2 * text.len());
    for &c in text {
        let sign = match c {
            b'0'..=b'9' | b' ' => {
                out.extend(wide_digits(&[c]));
                continue;
            }
            b'-' => 0x7c,
            b'+' => 0x7b,
            b':' => 0x46,
            b'/' => 0x5e,
            b'*' if marks => 0x96,
            b'#' if marks => 0x94,
            b'>' if marks => 0x84,
            b'%' if marks => 0x93,
            _ => {
                out.push(c);
                continue;
            }
        };
        out.extend([0x81, sign]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_go_full_width_and_text_stays() {
        assert_eq!(full_width(b"1 2:\x89\xf1#", false), b"\x82\x50\x81\x40\x82\x51\x81\x46\x89\xf1#");
        assert_eq!(full_width(b"*#>%", true), b"\x81\x96\x81\x94\x81\x84\x81\x93");
    }

    fn sheets() -> Option<Sheets> {
        piney_data::store::has_tables(Volume::InfJp).then(|| Sheets::of(Volume::InfJp))
    }

    #[test]
    fn a_character_by_its_jis_place() {
        // The first of the sheet, the last kana, and the first kanji.
        assert_eq!(glyph(0x81, 0x40), 0);
        assert_eq!(glyph(0x83, 0x96), 4 * 94 + 85);
        assert_eq!(glyph(0x88, 0x9f), 5 * 94 - 6);
        // Past the sheet: a black square.
        assert_eq!(glyph(0xe0, 0x40), glyph(0x81, 0xa1));
    }

    #[test]
    fn which_characters_the_sheets_have() {
        // Full-width A, the last kana, the first kanji and the last, Greek.
        for code in [0x8260, 0x8396, 0x889f, 0x9872, 0x83a2] {
            assert!(has(Volume::InfJp, code), "{code:#x}");
        }
        // Greek the game has no use for, Cyrillic, a kanji past them, ASCII.
        for code in [0x839f, 0x8440, 0xe040, 0x0041] {
            assert!(!has(Volume::MutJp, code), "{code:#x}");
        }
        let last = MORE_KANJI[MORE_KANJI.len() - 1];
        assert_eq!([Volume::InfJp, Volume::MutJp].map(|v| has(v, last)), [false, true]);
    }

    #[test]
    fn names_come_in_and_half_width_goes_out() {
        let n = Names { name: b"\x83J\x83C\x83g".to_vec(), real: b"\x82\xa0".to_vec(), ..Names::default() };
        assert_eq!(expand(b"#0#1", &n), b"\x83J\x83C\x83g\x82\xa0");
        assert_eq!(expand(b"A#R\x82\xa0%A", &n), b"\x81\xa0#R\x82\xa0%A");
    }

    #[test]
    fn a_later_disc_has_more_kanji() {
        let row = Extended { cells: 1, glyphs: [0; 5] };
        let (first, second) = ([row; 115], [row; 118]);
        for (code, on_first, on_second) in
            [(0x83a2, 0x2530, 0x2530), (0x9d66, 0x25a9, 0x25a9), (0x9de3, 0x9de3, 0x25aa), (0xe1c1, 0xe1c1, 0x25ac)]
        {
            assert_eq!((extended_code(&first, code), extended_code(&second, code)), (on_first, on_second));
        }
    }

    #[test]
    fn a_face_mark_takes_its_cells() {
        let Some(s) = sheets() else { return };
        let n = Names::default();
        assert_eq!(s.str_len(b"\x82\xa0%A#R%0", &n), 1 + 5 + 1);
        assert_eq!(s.steps(b"\x82\xa0%A#R%0", true).len(), 1 + 5 + 1 + 1);
        let mut tex = vec![0; TEX_W * 32];
        assert_eq!(s.extract(b"\x82\xa0%A#R%0", true, 32, &mut tex).len(), 7);
        // The seven cells are on the upper line, stored in the last rows.
        assert!(tex[TEX_W * 16..].iter().any(|&b| b != CLEAR) && tex[..TEX_W * 16].iter().all(|&b| b == CLEAR));
    }
}
