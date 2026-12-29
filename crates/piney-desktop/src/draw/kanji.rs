//! `ccKanji`: text rasterised into a sprite's own 4-bit texture and drawn as
//! one SPRITE per run (`docs/engine/font.md`). A port of `tools/font.py`
//! (`expand`, `extract`, `make_packet_str`, `Kanji.disp`), which `font.py
//! check` holds to the game's own functions run in eemu.
//!
//! The American discs draw proportional ASCII ([`Latin`]), with letters of
//! the port's own for a mod's texts ([`letters`]); the Japanese ones kanji in
//! cells of one size ([`japan`]). A run is drawn alike.

use piney_data::keyed::Keyed;
use piney_render::letters::{Letter, Line, Text};
use piney_render::{Blend, Colours, DrawState, Prim, PrimKind, Rgba, TexRef, TexState, Upload, UploadFormat, Vertex};

use crate::draw::signs::Signs;
use crate::draw::view::{LayerView, XYOFFSET_X, XYOFFSET_Y};
use piney_data::keyed::{self, Disc, OwnKey, Source};
use piney_data::tables::kanji;
use piney_data::volume::{Region, Volume};

pub mod japan;
pub mod letters;
mod sheets;
pub mod slots;
pub mod written;

/// Bytes a row of a ccKanji texture: 128 texels at 4 bits.
pub const TEX_W: usize = 64;
/// Texels across a ccKanji texture.
pub const TEX_TEXELS: u16 = 128;
/// Glyphs in each bitmap font.
pub const GLYPHS: usize = 112;
/// The drop shadow's colour (ctrl 0x10 in MakePacketStr).
pub const SHADOW: [u8; 3] = [16, 16, 16];
/// `ccKanji::Init`'s ctrl: textured (1) with the drop shadow (0x10).
pub const CTRL_KANJI: u32 = 0x11;

/// One of the two bitmap fonts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Face {
    cw: usize,
    ch: usize,
    per_row: usize,
    /// Bytes a bitmap row.
    stride: usize,
    small: bool,
}

const SMALL: Face = Face { cw: 8, ch: 16, per_row: 16, stride: 64, small: true };
const LARGE: Face = Face { cw: 12, ch: 20, per_row: 10, stride: 96, small: false };

/// ccKanji.kt: which font, and whether glyphs pack proportionally. Japanese
/// Vol. 1's is only the size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Kt {
    /// ef8x16, proportional: chat, WORLD, the mailer, the board, menus.
    SmallProportional = 0,
    /// ef8x16, fixed cells.
    SmallFixed = 1,
    /// ef12x20, proportional: dialogue, loading screens.
    LargeProportional = 2,
    /// ef12x20, fixed: name entry, the staff roll.
    LargeFixed = 3,
}

impl Kt {
    fn face(self) -> Face {
        match self {
            Kt::SmallProportional | Kt::SmallFixed => SMALL,
            _ => LARGE,
        }
    }

    fn proportional(self) -> bool {
        matches!(self, Kt::SmallProportional | Kt::LargeProportional)
    }

    fn small(self) -> bool {
        matches!(self, Kt::SmallProportional | Kt::SmallFixed)
    }
}

/// The bitmap fonts out of the executable, and `CLT_xasc00`: disc data, so
/// a state writes its [`FontKey`] and a load builds it again.
#[derive(Clone)]
pub struct Fonts {
    key: FontKey,
    lettering: Lettering,
    /// `CLT_xasc00`: 0 clear, 1-3 white, 4-15 a black-to-white ramp.
    pub palette: Option<Keyed<Colours>>,
}

/// What the region's discs write with.
#[derive(Clone)]
enum Lettering {
    Latin(Latin),
    Japanese(japan::Sheets),
}

/// What `Disp` meets in an expanded string: a colour escape, or a glyph
/// and how far it moves the text on.
enum Step {
    Colour(u8),
    Glyph(i32),
}

/// The American discs' two fonts of ASCII.
#[derive(Clone)]
struct Latin {
    small: Vec<u8>,
    large: Vec<u8>,
    /// `englishFontOfsS` and `englishFontOfsL` with the three halfwords
    /// past each that %X-%Z read (the volume's next global).
    trims_s: Vec<i16>,
    trims_l: Vec<i16>,
    /// The letters past the game's; none while they are made.
    own: Option<&'static letters::Glyphs>,
}

/// Which fonts: the volume's, with `xasc00`'s palette or with none.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum FontKey {
    Bare(Volume),
    Palette(Volume),
}

impl Disc for Fonts {
    type Key = FontKey;

    fn build(key: &FontKey, from: &Source<'_>) -> piney_data::Result<Self> {
        match *key {
            FontKey::Bare(volume) => Ok(Fonts::bare(volume)),
            FontKey::Palette(volume) => crate::assets::read_fonts(volume, from.archive),
        }
    }
}

impl OwnKey for Fonts {
    fn own_key(&self) -> &FontKey {
        &self.key
    }
}

impl serde::Serialize for Fonts {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        keyed::by_key::serialize(self, s)
    }
}

impl<'de> serde::Deserialize<'de> for Fonts {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        keyed::by_key::deserialize(d)
    }
}

/// Glyph rows read from each bitmap: 9 rows of 16, enough for glyph 130
/// (%Z), which the game reads past the 112 drawn glyphs.
const BITMAP_GLYPH_ROWS: usize = 9;

impl Fonts {
    pub fn volume(&self) -> Volume {
        match self.key {
            FontKey::Bare(v) | FontKey::Palette(v) => v,
        }
    }

    /// The volume's (`piney_data::tables::fonts`): `ef8x16` with the rows
    /// past its end the game reads, and `ef12x20`, [`BITMAP_GLYPH_ROWS`]
    /// glyph rows each.
    pub fn bare(volume: Volume) -> Self {
        Fonts::of(FontKey::Bare(volume), None)
    }

    /// The volume's fonts with `xasc00`'s palette, as `read_fonts` reads it.
    pub(crate) fn with_palette(volume: Volume, palette: Keyed<Colours>) -> Self {
        Fonts::of(FontKey::Palette(volume), Some(palette))
    }

    fn of(key: FontKey, palette: Option<Keyed<Colours>>) -> Self {
        let (FontKey::Bare(volume) | FontKey::Palette(volume)) = key;
        let lettering = match volume.region() {
            Region::America => Lettering::Latin(Latin::of(volume)),
            Region::Japan => Lettering::Japanese(japan::Sheets::of(volume)),
        };
        Fonts { key, lettering, palette }
    }

    /// The string as `ccKanji::Disp`'s first pass leaves it.
    pub fn expand(&self, raw: &[u8], names: &Names) -> Vec<u8> {
        let raw = &names.signs.told(raw, self.region());
        match self.lettering {
            Lettering::Latin(_) => expand(raw, names),
            Lettering::Japanese(_) => japan::expand(raw, names),
        }
    }

    /// Texels across a glyph's cell, texel rows down it, and glyphs in a row
    /// of the text's texture.
    fn cell(&self, kt: Kt) -> (usize, usize, usize) {
        match self.lettering {
            Lettering::Latin(_) => {
                let f = kt.face();
                (f.cw, f.ch, f.per_row)
            }
            Lettering::Japanese(_) => {
                let (w, h) = japan::Sheets::cell(kt.small());
                (w, h, usize::from(TEX_TEXELS) / w)
            }
        }
    }

    /// The region of the disc whose lettering this is.
    pub fn region(&self) -> Region {
        match self.lettering {
            Lettering::Latin(_) => Region::America,
            Lettering::Japanese(_) => Region::Japan,
        }
    }

    fn steps(&self, kt: Kt, strn: &[u8]) -> Vec<Step> {
        match &self.lettering {
            Lettering::Latin(latin) => latin.steps(kt, strn),
            Lettering::Japanese(sheets) => sheets.steps(strn, kt.small()),
        }
    }

    /// Whether glyphs pack to their own widths.
    fn proportional(&self, kt: Kt) -> bool {
        matches!(self.lettering, Lettering::Latin(_)) && kt.proportional()
    }
}

impl Latin {
    fn of(volume: Volume) -> Latin {
        use piney_data::tables::{fonts, kanji};
        let small = [fonts::shared().ef8x16, fonts::of(volume).ef8x16_past].concat();
        let large = fonts::shared().ef12x20.to_vec();
        let trims_s = [kanji::shared().english_font_ofs_s, kanji::of(volume).english_font_ofs_s_past].concat();
        let trims_l = [kanji::shared().english_font_ofs_l, kanji::shared().english_font_ofs_l_past].concat();
        debug_assert_eq!(small.len(), BITMAP_GLYPH_ROWS * SMALL.ch * SMALL.stride);
        debug_assert_eq!(large.len(), BITMAP_GLYPH_ROWS * LARGE.ch * LARGE.stride);
        let mut latin = Latin { small, large, trims_s, trims_l, own: None };
        latin.own = Some(letters::Glyphs::of(&latin));
        latin
    }

    fn bitmap(&self, f: Face) -> &[u8] {
        if f.small { &self.small } else { &self.large }
    }

    /// Byte offset of glyph g's top row in its bitmap.
    fn glyph_src(f: Face, g: usize) -> usize {
        (g >> 4) * f.stride * f.ch + (g & 15) * (f.cw / 2)
    }

    fn byte(&self, f: Face, at: usize) -> u8 {
        let game = self.bitmap(f);
        let own = || self.own?.sheet(f.small).bytes.get(at - game.len());
        game.get(at).or_else(own).copied().unwrap_or(0)
    }

    fn trims(&self, f: Face) -> &[i16] {
        if f.small { &self.trims_s } else { &self.trims_l }
    }

    /// Glyph `g`'s trim for `kt`.
    fn trim(&self, kt: Kt, g: usize) -> i32 {
        let f = kt.face();
        let own = || self.own?.sheet(f.small).trims.get(g.checked_sub(letters::FIRST_GLYPH)?);
        self.trims(f).get(g).or_else(own).copied().unwrap_or(0) as i32
    }

    /// `Disp`'s walk over an expanded string.
    fn steps(&self, kt: Kt, strn: &[u8]) -> Vec<Step> {
        let cw = kt.face().cw as i32;
        let glyph = |g: usize| Step::Glyph(if kt.proportional() { cw - self.trim(kt, g) } else { cw });
        let mut out = Vec::new();
        let s = pad(strn);
        let mut i = 0;
        while s[i] != 0 {
            i += match s[i] {
                0x23 => {
                    out.push(Step::Colour(s[i + 1]));
                    2
                }
                0x25 => {
                    out.extend(percent_glyph(s[i + 1]).map(glyph));
                    2
                }
                c if (0x20..0x80).contains(&c) => {
                    out.push(glyph(usize::from(c) - 0x20));
                    1
                }
                c => {
                    let own = letters::glyph(u16::from_be_bytes([c, s[i + 1]]));
                    out.push(glyph(own.unwrap_or(63)));
                    if own.is_some() { 2 } else { 1 }
                }
            };
        }
        out
    }
}

impl Fonts {
    /// An ASCII character (0x20-0x7f) of `ef8x16`, for the port's own text
    /// drawn outside the game's windows (the console): its 16 rows of 8
    /// palette indices (each byte two texels, the low nibble on the left)
    /// and its proportional width (`englishFontOfsS`); None for any other
    /// byte, and on the Japanese discs, which have no such font.
    pub fn small_ascii(&self, c: u8) -> Option<([[u8; 8]; 16], i32)> {
        let Lettering::Latin(latin) = &self.lettering else { return None };
        if !(0x20..0x80).contains(&c) {
            return None;
        }
        let g = usize::from(c - 0x20);
        let src = Latin::glyph_src(SMALL, g);
        let mut rows = [[0u8; 8]; 16];
        for (r, row) in rows.iter_mut().enumerate() {
            for j in 0..4 {
                let b = latin.byte(SMALL, src + r * SMALL.stride + j);
                row[2 * j] = b & 15;
                row[2 * j + 1] = b >> 4;
            }
        }
        Some((rows, latin.trim(Kt::SmallProportional, g)))
    }
}

/// C integer division, truncating towards zero.
fn c_div(a: i32, b: i32) -> i32 {
    a / b
}

/// `ccGetExtendedCode` (0x0015d390): ten Shift-JIS codes to `%x`, anything
/// else unchanged.
pub fn extended_code(code: u16) -> u16 {
    match code {
        0x83a2 => 0x2530,
        0x83a9 => 0x2531,
        0x83b0 => 0x2532,
        0x83b6 => 0x2533,
        0x83a6 => 0x2534,
        0x819b => 0x2535,
        0x81a2 => 0x2536,
        0x81a0 => 0x2537,
        0x817e => 0x2538,
        0x8165 => 0x2544,
        c => c,
    }
}

/// The glyph a `%x` pair draws, or None.
pub fn percent_glyph(d: u8) -> Option<usize> {
    match d {
        0x30..=0x39 => Some(d as usize + 47),
        0x41..=0x5a => Some(d as usize + 40),
        0x25 | 0x23 => Some(d as usize - 0x20),
        _ => None,
    }
}

/// The string with three NULs after it: the game reads a byte or two past a
/// trailing escape or lead byte.
fn pad(raw: &[u8]) -> Vec<u8> {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let mut s = raw[..end].to_vec();
    s.extend_from_slice(&[0, 0, 0]);
    s
}

/// The two names `#0` and `#1` expand to (`ccSaveData.plName`, `plRealName`),
/// and, not the game's, the words for its buttons' signs ([`Signs`]).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Names {
    pub name: Vec<u8>,
    pub real: Vec<u8>,
    #[serde(skip)]
    pub signs: Signs,
}

impl Default for Names {
    fn default() -> Self {
        Names { name: b"Kite".to_vec(), real: b"Player".to_vec(), signs: Signs::default() }
    }
}

/// `ccKanji::Disp`'s first pass: names in, Shift-JIS mapped, the port's own
/// letters kept, other bytes outside 0x20-0x7f to `_` one byte at a time.
pub fn expand(raw: &[u8], names: &Names) -> Vec<u8> {
    let s = pad(raw);
    let mut out = Vec::new();
    let mut i = 0;
    while s[i] != 0 {
        let c = s[i];
        if c == 0x23 && s[i + 1] == 0x30 {
            out.extend_from_slice(&names.name);
            i += 2;
        } else if c == 0x23 && s[i + 1] == 0x31 {
            out.extend_from_slice(&names.real);
            i += 2;
        } else if c == 0x23 || c == 0x25 {
            out.extend_from_slice(&s[i..i + 2]);
            i += 2;
        } else if (0x20..0x80).contains(&c) {
            out.push(c);
            i += 1;
        } else {
            let e = extended_code(u16::from(c) << 8 | u16::from(s[i + 1]));
            if e >> 8 == 0x25 || letters::glyph(e).is_some() {
                out.extend_from_slice(&e.to_be_bytes());
                i += 2;
            } else {
                out.push(0x5f);
                i += 1;
            }
        }
    }
    out
}

/// `dec2sjis(n, buf, width, mode)` (0x0015f8e0), as `v`'s disc writes it: in
/// ASCII, or in full width on a Japanese one (INFJ main 0x0015d8f0).
pub fn dec2sjis(v: Volume, n: i32, width: i32, mode: i32) -> Vec<u8> {
    let ascii = digits(n, width, mode);
    match v.region() {
        Region::America => ascii,
        Region::Japan => japan::wide_digits(&ascii),
    }
}

/// The colon of a time as `v`'s disc writes it: full width in Japanese.
pub fn colon(v: Volume) -> &'static [u8] {
    match v.region() {
        Region::America => b":",
        Region::Japan => &[0x81, 0x46],
    }
}

/// `text` with its digits, spaces and the signs `-+:/` in full width, as the
/// Japanese menus write numbers (`hankaku2zenkaku`, INFJ gcmn 0x003ec980).
pub fn full_width(text: &[u8]) -> Vec<u8> {
    japan::full_width(text, false)
}

/// [`full_width`] with `*#>%` too (`hankaku2zenkaku2`, 0x003ecdd0).
pub fn full_width_marks(text: &[u8]) -> Vec<u8> {
    japan::full_width(text, true)
}

/// A save's play time from its sixtieths of a second, "HHH:MM:SS" as the save
/// screens write it, the hours' leading zeros as spaces; in full width with a
/// full-width colon on a Japanese disc.
pub fn play_time(v: Volume, sixtieths: i32) -> Vec<u8> {
    let hour = sixtieths / 216_000;
    let rest = sixtieths.wrapping_sub(hour.wrapping_mul(216_000));
    let minute = rest / 3600;
    let second = rest.wrapping_sub(minute.wrapping_mul(3600)) / 60;
    let colon = colon(v);
    [&dec2sjis(v, hour, 3, 1), colon, &dec2sjis(v, minute, 2, 2), colon, &dec2sjis(v, second, 2, 2)].concat()
}

/// The low `width` digits of `n`, leading zeros dropped (mode 0), as spaces
/// (1) or kept (2); a lone 0 is written as "0".
fn digits(n: i32, width: i32, mode: i32) -> Vec<u8> {
    let mut digits = [0i32; 16];
    let mut v = n;
    for d in digits.iter_mut().rev() {
        if v != 0 {
            *d = v % 10;
            v /= 10;
        }
    }
    let mut out = Vec::new();
    if width <= 0 {
        return out;
    }
    let mut mode = mode;
    for (i, &d) in digits.iter().enumerate().skip((16 - width).max(0) as usize) {
        if d != 0 || mode == 2 {
            out.push((48 + d) as u8);
            mode = 2;
        } else if i == 15 {
            out.push(b'0');
        } else if mode == 1 {
            out.push(b' ');
        }
    }
    out
}

/// `ccKanjiStrSeparate(m, n)` (0x0015f860): the offset of line `n` in
/// NUL-separated lines; a byte outside 0x20-0x7f takes the next with it.
pub fn str_separate(buf: &[u8], n: usize) -> usize {
    let at = |i: usize| buf.get(i).copied().unwrap_or(0);
    let mut i = 0;
    for _ in 0..n {
        loop {
            let c = at(i);
            i += 1;
            if c == 0 {
                break;
            }
            if !(0x20..0x80).contains(&c) {
                i += 1;
            }
        }
    }
    i
}

/// `ccKanjiStrWidth(m, kt)` (0x0015f2a0) in pixels; on the Japanese discs,
/// which have no such function, `ccKanjiStrlen`'s cells of one width.
pub fn str_width(fonts: &Fonts, raw: &[u8], kt: Kt, names: &Names) -> i32 {
    let raw = &names.signs.told(raw, fonts.region());
    match &fonts.lettering {
        Lettering::Latin(latin) => latin.str_width(raw, kt, names),
        Lettering::Japanese(sheets) => (sheets.str_len(raw, names) * japan::Sheets::cell(kt.small()).0) as i32,
    }
}

/// `ccKanjiStrlen` (0x0015f120): glyphs in a line; in America's text `#0` and `#1` counted as
/// the names they stand for, other `#` escapes as none, `%%` and `%#` as
/// one, other `%` pairs as none.
pub fn str_len(v: Volume, s: &[u8], names: &Names) -> i32 {
    let s = &names.signs.told(s, v.region());
    if v.region() == Region::Japan {
        return japan::str_len(kanji::of(v).extended_font, s, names) as i32;
    }
    let at = |i: usize| s.get(i).copied().unwrap_or(0);
    let mut n = 0;
    let mut i = 0;
    while at(i) != 0 {
        let c = at(i);
        if c == b'#' {
            match at(i + 1) {
                b'0' => n += str_len(v, &names.name, names),
                b'1' => n += str_len(v, &names.real, names),
                _ => {}
            }
            i += 2;
        } else if c == b'%' {
            if at(i + 1) == b'%' || at(i + 1) == b'#' {
                n += 1;
            }
            i += 2;
        } else if (0x20..0x80).contains(&c) {
            n += 1;
            i += 1;
        } else {
            let e = extended_code(u16::from(c) << 8 | u16::from(at(i + 1)));
            i += if e >> 8 == 0x25 || letters::glyph(e).is_some() { 2 } else { 1 };
            n += 1;
        }
    }
    n
}

impl Latin {
    fn str_width(&self, raw: &[u8], kt: Kt, names: &Names) -> i32 {
        let adv = |g: usize| -> i32 {
            match kt {
                Kt::SmallFixed => 8,
                Kt::SmallProportional => 8 - self.trim(Kt::SmallProportional, g),
                Kt::LargeFixed => 12,
                Kt::LargeProportional => 12 - self.trim(Kt::LargeProportional, g),
            }
        };
        let s = pad(raw);
        let mut w = 0;
        let mut i = 0;
        while s[i] != 0 {
            let c = s[i];
            if c == 0x23 {
                if s[i + 1] == 0x30 {
                    w += self.str_width(&names.name, kt, names);
                } else if s[i + 1] == 0x31 {
                    w += self.str_width(&names.real, kt, names);
                }
                i += 2;
            } else if c == 0x25 {
                match kt {
                    Kt::SmallFixed => w += 8,
                    Kt::LargeFixed => w += 12,
                    _ => {
                        if let Some(g) = percent_glyph(s[i + 1]) {
                            w += adv(g);
                        }
                    }
                }
                i += 2;
            } else if (0x20..0x80).contains(&c) {
                w += adv(c as usize - 0x20);
                i += 1;
            } else {
                let e = extended_code(u16::from(c) << 8 | u16::from(s[i + 1]));
                if e >> 8 == 0x25 {
                    let lo = e as u8;
                    match kt {
                        Kt::SmallFixed => w += 8,
                        Kt::LargeFixed => w += 12,
                        _ if (0x30..=0x39).contains(&lo) => w += adv(lo as usize + 47),
                        // The quirk: the pair's own trail byte is tested.
                        _ if (0x41..=0x5a).contains(&s[i + 1]) => w += adv(lo as usize + 40),
                        _ => {}
                    }
                    i += 2;
                } else if let Some(g) = letters::glyph(e) {
                    w += adv(g);
                    i += 2;
                } else {
                    w += adv(63);
                    i += 1;
                }
            }
        }
        w
    }
}

/// `ccKanji::Extract` (0x0015d490) over an expanded string: rasterise into
/// `tex` (128 x th texels, 4-bit, VRAM order). Returns the glyphs extracted
/// and where each is, one that is nowhere 0 wide.
fn extract(fonts: &Fonts, strn: &[u8], kt: Kt, th: usize, tex: &mut [u8]) -> Vec<Letter> {
    match &fonts.lettering {
        Lettering::Latin(latin) => extract_latin(latin, strn, kt, th, tex),
        Lettering::Japanese(sheets) => sheets.extract(strn, kt.small(), th, tex),
    }
}

fn extract_latin(fonts: &Latin, strn: &[u8], kt: Kt, th: usize, tex: &mut [u8]) -> Vec<Letter> {
    let f = kt.face();
    let rows = f.ch as i32;
    let lines = th as i32 / rows;
    let cwb = (f.cw / 2) as i32;
    let per_row = 128 / f.cw;
    let base = if f.small { 0 } else { 8 * TEX_W as i32 };
    let tw = TEX_W as i32;
    let len = tex.len() as i32;
    let s = pad(strn);
    let (mut i, mut c, mut l, mut aflp) = (0usize, 0i32, 0i32, 0i32);
    let mut letters = Vec::new();
    let mut last_face: Option<Face> = None;

    let row0 = |l: i32| base + (lines - l) * rows * tw - tw;
    let tail = |tex: &mut [u8], c: i32, l: i32, aflp: i32, face: Face| {
        // The rest of the texture row, filled with byte 0 of each row of
        // glyph 0.
        let dst = row0(l) + c * cwb - c_div(aflp, 2);
        let n = c_div(aflp, 2) + 64 - c * cwb;
        if dst - (rows - 1) * tw < 0 || dst + n > len {
            return;
        }
        for r in 0..rows {
            let fill = fonts.byte(face, r as usize * face.stride);
            let d = dst - r * tw;
            for j in 0..n {
                tex[(d + j) as usize] = fill;
            }
        }
    };

    while s[i] != 0 {
        let code = extended_code(u16::from(s[i]) << 8 | u16::from(s[i + 1]));
        let (hi, lo) = ((code >> 8) as u8, code as u8);
        let g;
        if hi == 0x23 {
            i += 2;
            continue;
        } else if hi == 0x25 {
            i += 2;
            match percent_glyph(lo) {
                Some(x) => g = x,
                None => continue,
            }
        } else if (0x20..0x80).contains(&hi) {
            g = hi as usize - 0x20;
            i += 1;
        } else if let Some(own) = letters::glyph(code) {
            g = own;
            i += 2;
        } else {
            g = 63;
            i += 1;
        }
        last_face = Some(f);
        let afi = fonts.trim(kt, g);
        let src = Latin::glyph_src(f, g);
        // Its lowest row, and its left as far as it is shown.
        let y = base / tw + (lines - l - 1) * rows;
        let mut letter = Letter { sign: g as u16, x: 0, y: y as u16, wide: 0 };
        let mut at = |x: i32, wide: i32| {
            if y >= 0 && x >= 0 && x + wide <= 2 * tw {
                (letter.x, letter.wide) = (x as u16, wide.clamp(0, f.cw as i32) as u16);
            }
        };
        if kt.proportional() {
            let dst = row0(l) + c * cwb - c_div(aflp, 2);
            let afo = c_div(f.cw as i32 + 1 - afi, 2);
            // Only %X-%Z, whose trims come from past the table, can put dst
            // outside the texture; the game writes there, this does not.
            // The first glyph of the last line starts at byte 0 (texture row
            // 0 is the bottom line's bottom row).
            let wild = dst - (rows - 1) * tw < 0 || dst + afo > len;
            if !wild {
                at(c * f.cw as i32 - aflp, f.cw as i32 - afi);
                for r in 0..rows {
                    let d = dst - r * tw;
                    let sr = |j: i32| fonts.byte(f, src + r as usize * f.stride + j as usize);
                    if aflp & 1 != 0 {
                        for j in 0..afo.max(0) {
                            let b = sr(j);
                            // Half a byte to the left: at byte 0 of the
                            // texture the game writes the byte before it.
                            if d + j >= 1 {
                                let k = (d + j - 1) as usize;
                                tex[k] = (tex[k] & 0x0f) | ((b << 4) & 0xf0);
                            }
                            tex[(d + j) as usize] = b >> 4;
                        }
                    } else {
                        for j in 0..afo.max(0) {
                            tex[(d + j) as usize] = sr(j);
                        }
                    }
                }
            }
            aflp += afi;
        } else {
            let dst = row0(l) + c * cwb;
            let afo = c_div(afi, 4);
            at(c * f.cw as i32 + 2 * afo.max(0), f.cw as i32 - 2 * afo.max(0));
            for r in 0..rows {
                let sr = src + r as usize * f.stride;
                let d = dst - r * tw;
                for j in 0..afo.max(0) {
                    if d + j < len {
                        tex[(d + j) as usize] = 0;
                    }
                }
                for j in afo.max(0)..cwb {
                    tex[(d + j) as usize] = fonts.byte(f, (sr as i32 + j - afo) as usize);
                }
            }
        }
        letters.push(letter);
        c += 1;
        if c >= per_row as i32 {
            if kt.proportional() {
                tail(tex, c, l, aflp, f);
            }
            aflp = 0;
            c = 0;
            l += 1;
            if l >= lines {
                return letters;
            }
        }
    }
    if c != 0
        && kt.proportional()
        && let Some(face) = last_face
    {
        tail(tex, c, l, aflp, face);
    }
    letters
}

/// One SPRITE MakePacketStr emits, in GS 12.4 units (x, y include the
/// primitive offset; u, v are texels x 16).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Quad {
    pub rgba: [u8; 4],
    pub uv0: (i32, i32),
    pub xy0: (i32, i32),
    pub uv1: (i32, i32),
    pub xy1: (i32, i32),
    pub shadow: bool,
}

/// A `ccKanji`: its texture and the ccSprite fields Disp and MakePacketStr
/// use.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Kanji {
    pub kt: Kt,
    /// Texture rows.
    pub th: usize,
    pub colour: [u8; 4],
    /// ccSprite.transp: multiplies the alpha.
    pub transp: f32,
    pub dx: f32,
    pub dy: f32,
    pub cx: f32,
    pub cy: f32,
    pub packet_max: usize,
    pub alpha_blend: usize,
    /// ctrl 0x10: the drop shadow (on after `Init`).
    pub shadow: bool,
    /// The rasterised text, 64 bytes a row.
    pub tex: Vec<u8>,
    /// The glyphs in it, `clm` of them, and the size of their cells.
    pub letters: Vec<Letter>,
    cell: (u16, u16),
    // Per-run sprite fields.
    sx: f32,
    sy: f32,
    su: i32,
    sv: i32,
    wu: i32,
    wv: i32,
    packet_num: usize,
}

impl Kanji {
    /// `ccKanji::Init(l, m)` (0x0015d0f0): a `16 << l` row texture (l at
    /// most 3) and `m` packets.
    pub fn init(l: u32, m: usize) -> Self {
        Kanji::new(Kt::SmallProportional, 16 << l.min(3), m)
    }

    pub fn new(kt: Kt, th: usize, packet_max: usize) -> Self {
        Kanji {
            kt,
            th,
            colour: [128, 128, 128, 128],
            transp: 1.0,
            dx: 0.0,
            dy: 0.0,
            cx: 0.0,
            cy: 0.0,
            packet_max,
            alpha_blend: 0,
            shadow: CTRL_KANJI & 0x10 != 0,
            tex: vec![0; TEX_W * th],
            letters: Vec::new(),
            cell: (0, 0),
            sx: 0.0,
            sy: 0.0,
            su: 0,
            sv: 0,
            wu: 0,
            wv: 0,
            packet_num: 0,
        }
    }

    /// ccSprite::MakePacketStr(str, t) in raw mode for the one cell a run
    /// draws (code 0): the shadow then the text, each culled against the
    /// screen; moves dx on by sx.
    fn run_packet(&mut self, screen: &LayerView, out: &mut Vec<Quad>) {
        let (mut x, mut y) = screen.apply(self.dx + self.cx, self.dy + self.cy);
        let w = crate::eef::to_int(crate::eef::mul(self.sx, screen.sx));
        let h = crate::eef::to_int(crate::eef::mul(self.sy, screen.sy));
        let [r, g, b, a] = self.colour;
        let a = crate::eef::to_int(crate::eef::mul(crate::eef::from_int(i32::from(a)), self.transp)) as u8;
        let main = [r, g, b, a];
        let shade = [SHADOW[0], SHADOW[1], SHADOW[2], a];
        let (su16, sv16, th16) = (self.su * 16, self.sv * 16, self.th as i32 * 16);
        for pass in 0..2 {
            if self.packet_num >= self.packet_max {
                return;
            }
            let col = if pass == 0 {
                if !self.shadow {
                    continue;
                }
                x = crate::eef::to_int(crate::eef::add(crate::eef::from_int(x), screen.sx));
                y = crate::eef::to_int(crate::eef::add(crate::eef::from_int(y), screen.sy));
                shade
            } else {
                x = crate::eef::to_int(crate::eef::sub(crate::eef::from_int(x), screen.sx));
                y = crate::eef::to_int(crate::eef::sub(crate::eef::from_int(y), screen.sy));
                main
            };
            if screen.culls((x, y), (w, h)) {
                continue;
            }
            let u0 = self.wu;
            let v0 = th16 - self.wv - 1;
            let (u1, v1) = (u0 + su16, v0 - (sv16 - 1));
            out.push(Quad {
                rgba: col,
                uv0: (u0, v0),
                xy0: (x, y),
                uv1: (u1, v1),
                xy1: (x + w, y + h),
                shadow: pass == 0,
            });
            self.packet_num += 1;
        }
        self.dx += self.sx;
    }

    /// `Extract` of an expanded string as `kt` has it.
    pub fn write(&mut self, fonts: &Fonts, strn: &[u8], kt: Kt) {
        let (w, h, _) = fonts.cell(kt);
        self.cell = (w as u16, h as u16);
        self.letters = extract(fonts, strn, kt, self.th, &mut self.tex);
    }

    /// `ccKanji::Disp(str, c)` (0x0015e380): draw at most `c` glyphs (all
    /// when negative). Rasterises into [`Kanji::tex`] and returns the quads.
    pub fn disp(&mut self, fonts: &Fonts, raw: &[u8], c: i32, screen: &LayerView, names: &Names) -> Vec<Quad> {
        if c == 0 {
            return Vec::new();
        }
        let strn = fonts.expand(raw, names);
        self.write(fonts, &strn, self.kt);
        let clm = self.letters.len();
        let c = if c < 0 || c as usize > clm { clm } else { c as usize };
        let kt = self.kt;
        let (_, ch, per_row) = fonts.cell(kt);
        let ch = ch as i32;
        let start = self.colour;
        let mut quads = Vec::new();
        let mut steps = fonts.steps(kt, &strn).into_iter();
        let (mut glyphs, mut run, mut row_used, mut run_u, mut run_w) = (0usize, 0usize, 0usize, 0i32, 0i32);
        let mut pending = 0u8;
        loop {
            let step = if glyphs < c { steps.next() } else { None };
            let flush = match step {
                Some(Step::Colour(colour)) => {
                    pending = colour;
                    run != 0
                }
                Some(Step::Glyph(width)) => {
                    run_w += width;
                    glyphs += 1;
                    run += 1;
                    row_used + run >= per_row
                }
                None => run != 0,
            };
            if flush {
                let packed = fonts.proportional(kt);
                match kt {
                    Kt::LargeProportional if packed => {
                        self.sx = run_w as f32;
                        self.su = run_w - 1;
                    }
                    Kt::SmallProportional if packed => {
                        self.sx = (run_w - 1) as f32;
                        self.su = run_w;
                    }
                    _ => {
                        self.sx = run_w as f32;
                        self.su = run_w;
                    }
                }
                self.sy = ch as f32;
                self.sv = ch;
                self.wu = run_u * 16;
                self.wv = c_div(glyphs as i32 - 1, per_row as i32) * ch * 16;
                run_u += run_w;
                run_w = 0;
                self.run_packet(screen, &mut quads);
                if packed && kt == Kt::SmallProportional {
                    self.dx += 1.0;
                }
                row_used += run;
                if row_used >= per_row {
                    row_used = 0;
                    run_u = 0;
                }
                run = 0;
            }
            if step.is_none() {
                break;
            }
            if pending != 0 {
                let alpha = self.colour[3];
                let colour = match pending {
                    b'W' => Some(start),
                    b'R' => Some(kanji::shared().sprite_color_table[18]),
                    b'G' => Some(kanji::shared().sprite_color_table[20]),
                    b'B' => Some(kanji::shared().sprite_color_table[17]),
                    b'Y' => Some(kanji::shared().sprite_color_table[6]),
                    _ => None,
                };
                if let Some(col) = colour {
                    self.colour = col;
                }
                self.colour[3] = alpha;
                pending = 0;
            }
        }
        self.colour = start;
        self.packet_num = 0;
        quads
    }

    /// The texture as an upload with id `id`.
    pub fn upload(&self, id: u32, fonts: &Fonts) -> Upload {
        Upload {
            id,
            width: TEX_TEXELS,
            height: self.th as u16,
            format: UploadFormat::Psmt4,
            pixels: self.tex.clone(),
            clut: fonts.palette.clone(),
            text: Text(Some(Line { cell: self.cell, letters: self.letters.clone() })),
        }
    }
}

/// A MakePacketStr quad as a GS SPRITE: the text texture sampled MODULATE
/// with its alpha, blended by `blend`.
pub fn quad_prim(q: &Quad, screen: &LayerView, tex: u32, blend: Blend) -> Prim {
    let px = |x: i32| (x - XYOFFSET_X) as f32 / 16.0;
    let py = |y: i32| (y - XYOFFSET_Y) as f32 / 16.0;
    let rgba = Rgba(q.rgba);
    let v = |x: i32, y: i32, u: i32, vv: i32| Vertex {
        x: px(x),
        y: py(y),
        z: 0,
        u: u as f32 / 16.0,
        v: vv as f32 / 16.0,
        rgba,
    };
    let mut state = DrawState::sprite(blend, Some(TexState::modulate(TexRef::Upload(tex))));
    state.scissor = screen.scissor;
    Prim {
        kind: PrimKind::Sprite,
        gouraud: false,
        state,
        verts: vec![v(q.xy0.0, q.xy0.1, q.uv0.0, q.uv0.1), v(q.xy1.0, q.xy1.1, q.uv1.0, q.uv1.1)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separate_skips_lines() {
        let buf = b"ab\0c\x83\xa2\0d\0";
        assert_eq!(str_separate(buf, 0), 0);
        assert_eq!(str_separate(buf, 1), 3);
        assert_eq!(str_separate(buf, 2), 7);
    }

    #[test]
    fn expand_maps_names_and_sjis() {
        let n = Names::default();
        assert_eq!(expand(b"#0 \x83\xa2x\x88\x9f", &n), b"Kite %0x__".to_vec());
    }

    #[test]
    fn width_of_space_and_i() {
        // The fonts are in the parts' tables: none without them (CI).
        if ![Volume::Inf].into_iter().all(piney_data::store::has_tables) {
            return;
        }
        let n = Names::default();
        let f = Fonts::bare(Volume::Inf);
        assert_eq!(str_width(&f, b" ", Kt::SmallProportional, &n), 7);
        assert_eq!(str_width(&f, b"i", Kt::SmallProportional, &n), 3);
        assert_eq!(str_width(&f, b"i", Kt::LargeProportional, &n), 5);
    }
}
