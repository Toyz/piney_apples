//! The staff roll: `ccThStaffRoll` (desktop.prg 0x004125c0), the task the
//! event instruction `staff_roll` runs on the desktop at the story's end, and
//! its `ccThStaffRollCtrl` (5092 bytes) of 19 `ccThStaffRollLine`s (260 bytes
//! each), on layer 200 with BGM.BIN track 1. Each page of `g_srDataGrp`
//! (0x0042c500) runs `_Random`, `_Fix`, `_End` or `_BGOnly` by `status`
//! (+0x1390). The pages, scene file and timings are the volume's
//! (`piney_data::tables::staffroll`), the letters of a line its region's
//! ([`Letters`]). [`StaffRoll`] records each frame's draws ([`Draw`]);
//! [`StaffRoll::render`] turns them into primitives.

use piney_data::rand::{Genrand, Rand, Rng};
use piney_data::tables::kanji;
use piney_data::tables::sjis::encode;
use piney_data::volume::Region;

use crate::eef::{add, div, from_int, le, lt, mul, sub};

/// The volume's staff roll: `g_srDataGrp`, `SR_CCS_NAME` and the
/// `SR_*_TIME`s (`piney_data::tables::staffroll::of`).
pub type Tables = piney_data::tables::staffroll::StaffRoll;
/// `ccSpriteColorTable`'s entries for the text and the back shadow.
const TEXT_COLOUR: usize = 7;
const SHADOW_COLOUR: usize = 15;
/// The layer the controller makes (`ccLayer::Init(200, 0)`).
pub const LAYER: i16 = 200;
/// Lines on a page.
pub const LINES: usize = 19;

/// How a disc's roll sets a line. Offsets and addresses in this file are
/// America's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Letters {
    /// America: 44 letters of a byte, 12 dots each.
    Latin,
    /// Japan: 26 letters of two bytes, 20 dots each (INFJ desktop.prg
    /// 0x003f2d60).
    Kanji,
}

impl Letters {
    pub fn of(region: Region) -> Letters {
        match region {
            Region::America => Letters::Latin,
            Region::Japan => Letters::Kanji,
        }
    }

    /// Letters on a line.
    pub fn count(self) -> usize {
        match self {
            Letters::Latin => 44,
            Letters::Kanji => 26,
        }
    }

    /// Bytes to a letter.
    fn size(self) -> usize {
        match self {
            Letters::Latin => 1,
            Letters::Kanji => 2,
        }
    }

    /// Bytes on a line, without the 0 that ends it.
    fn bytes(self) -> usize {
        self.count() * self.size()
    }

    /// Dots to a letter.
    fn pitch(self) -> i32 {
        match self {
            Letters::Latin => 12,
            Letters::Kanji => 20,
        }
    }

    /// The columns credits are placed in: all but a line's last two.
    fn columns(self) -> i32 {
        self.count() as i32 - 2
    }

    /// Where a line begins, from the picture's middle.
    fn left(self) -> i32 {
        match self {
            Letters::Latin => -262,
            Letters::Kanji => -256,
        }
    }

    fn space(self) -> &'static [u8] {
        match self {
            Letters::Latin => b" ",
            Letters::Kanji => &[0x81, 0x40],
        }
    }

    /// Whether `Draw` takes a random letter over the credit's own `c`: where
    /// the credits leave a space. Japan's reads its bytes signed, so its test
    /// for the space's first (0x81) never holds, and every letter whose
    /// second is 0x40 loses its place, not the space alone.
    fn is_open(self, c: &[u8]) -> bool {
        match self {
            Letters::Latin => matches!(c[0], 0 | b' '),
            Letters::Kanji => c[0] == 0 || matches!(c[1], 0 | 0x40),
        }
    }

    /// A line of random letters: `_Random`'s own from `ccRand` in America,
    /// `ccGetRandomSJIS` (INFJ desktop.prg 0x003f2910) from `rand` in Japan.
    fn random(self, rand: &mut Rand, cc: &mut Genrand) -> Vec<u8> {
        match self {
            Letters::Latin => {
                let letter = |_| match (cc.rand().wrapping_abs() % 94 + 33) as u8 {
                    b'#' => b'$',
                    b'%' => b'&',
                    c => c,
                };
                (0..self.count()).map(letter).collect()
            }
            Letters::Kanji => (0..self.count()).flat_map(|_| random_sjis(rand)).collect(),
        }
    }
}

/// One of `ccGetRandomSJIS`'s letters: a kanji, a katakana, a hiragana, or a
/// wide small letter, capital or digit, each kind as often.
fn random_sjis(rand: &mut Rand) -> [u8; 2] {
    let mut up_to = |n: i32| (rand.rand() % n).unsigned_abs() as u8;
    match up_to(6) {
        1 => [0x83, 0x40 + up_to(87)],
        2 => [0x82, 0x9f + up_to(82)],
        3 => [0x82, 0x81 + up_to(26)],
        4 => [0x82, 0x60 + up_to(26)],
        5 => [0x82, 0x4f + up_to(10)],
        _ => match 0x88 + up_to(11) {
            0x88 => [0x88, 0x9f + up_to(96)],
            first => [first, 0x40 + up_to(191)],
        },
    }
}

/// A credit as a line builds it: its column (+0x00, -1 centred, -2 against
/// the right) and its text (+0x08, with `#0` / `#1` for the save's names).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Credit {
    col: i32,
    code: Vec<u8>,
}

/// `ccTransCode2Name(dst, src, n)` (0x00412410): `src` into at most `n & !1`
/// bytes; `#0` is the save's name (+0), `#1` its second (+24), another `#x`
/// a 0 byte and only the `#` passed over.
pub fn code_to_name(src: &[u8], n: usize, name0: &[u8], name1: &[u8]) -> Vec<u8> {
    let m = n & !1;
    let at = |i: usize| src.get(i).copied().unwrap_or(0);
    let mut out = Vec::new();
    let mut i = 0;
    while i < m || out.len() < m {
        let c = at(i);
        if c == 0 {
            break;
        }
        if c == b'#' {
            match at(i + 1) {
                b'0' | b'1' => {
                    let name = if at(i + 1) == b'0' { name0 } else { name1 };
                    for &b in name {
                        if out.len() >= m || b == 0 {
                            break;
                        }
                        out.push(b);
                    }
                    i += 2;
                }
                _ => {
                    out.push(0);
                    i += 1;
                }
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// A credit on a line: `SetLink`'s node (528 bytes).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Node {
    /// +0x1d8: the column in dots.
    pub x: i32,
    /// +0x1dc: the line's y.
    pub y: i32,
    /// +0x1e0: the name as placed (a line's bytes and one, 0-padded).
    pub text: Vec<u8>,
    /// The credit's `code`, for `Except`'s `strlen`.
    pub code_len: usize,
}

/// `ccThStaffRollLine`. Its texts are a line's bytes and one, 0-padded.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Line {
    pub letters: Letters,
    /// +0x0c: what `Draw` shows.
    pub buf: Vec<u8>,
    /// +0x39: the credits composed into the line's columns.
    pub text: Vec<u8>,
    /// +0x66: the letters settled (from `text`, or a random one frozen).
    pub fixed: Vec<u8>,
    /// +0x93: which letters have settled; one more is the next member's
    /// first byte, which `StopChar` writes when all had settled already.
    pub stopped: Vec<u8>,
    /// +0xec.
    pub index: i32,
    /// +0xf0, +0xf4: the text's and the picture's alpha as last set.
    pub alpha: u32,
    pub bg: u32,
    /// +0xf8, +0xfc.
    pub x: i32,
    pub y: i32,
    /// +0x100: the credits linked, in order.
    pub nodes: Vec<Node>,
}

/// `s` up to its first 0.
fn until_nul(s: &[u8]) -> &[u8] {
    s.split(|&b| b == 0).next().unwrap_or_default()
}

impl Line {
    fn new(letters: Letters, index: i32) -> Line {
        let mut l = Line {
            letters,
            buf: Vec::new(),
            text: Vec::new(),
            fixed: Vec::new(),
            stopped: Vec::new(),
            index,
            alpha: 0,
            bg: 0,
            x: letters.left(),
            y: index * 20 - 192,
            nodes: Vec::new(),
        };
        l.init();
        l
    }

    /// `Init` (0x00413b10).
    fn init(&mut self) {
        let blank = vec![0; self.letters.bytes() + 1];
        self.alpha = 1.0f32.to_bits();
        self.nodes.clear();
        self.buf = blank.clone();
        self.text = blank.clone();
        self.fixed = blank;
        self.stopped = vec![0; self.letters.count() + 1];
    }

    fn all_stopped(&self) -> bool {
        self.stopped[..self.letters.count()].iter().all(|&b| b != 0)
    }

    /// `StopChar(n)` (0x00413d50).
    fn stop_char(&mut self, n: i32, rand: &mut Rand) {
        let count = self.letters.count();
        for _ in 0..n.max(0) {
            let drawn = (0..count)
                .map(|_| (rand.rand() % count as i32).unsigned_abs() as usize)
                .find(|&k| self.stopped[k] != 1);
            let k = drawn.or_else(|| self.stopped[..count].iter().position(|&b| b == 0)).unwrap_or(count);
            self.stopped[k] = 1;
        }
    }

    /// `Build` (0x00413e50).
    fn build(&mut self, credits: &[Credit], names: (&[u8], &[u8])) {
        self.text.fill(0);
        if self.nodes.is_empty() {
            return;
        }
        let (size, columns) = (self.letters.size(), self.letters.columns());
        for (node, c) in self.nodes.iter_mut().zip(credits) {
            let name = code_to_name(&c.code, self.letters.bytes(), names.0, names.1);
            let len = (until_nul(&name).len() / size) as i32;
            node.text = vec![0; self.letters.bytes() + 1];
            let col = match c.col {
                -1 => (columns - 1 - len) / 2,
                -2 => columns - len,
                v if v <= 0 => 1,
                v => v,
            };
            if col < columns {
                let n = if col + len > columns { columns - col } else { len };
                // A centred name longer than the columns starts before the
                // line (the game writes before the buffer); those bytes are
                // dropped.
                for i in 0..n.max(0) * size as i32 {
                    let b = name.get(i as usize).copied().unwrap_or(0);
                    let at = usize::try_from(col * size as i32 + i).ok();
                    if let Some(t) = at.and_then(|k| self.text.get_mut(k)) {
                        *t = b;
                    }
                    if let Some(t) = node.text.get_mut(i as usize) {
                        *t = b;
                    }
                }
            }
            node.x = col * self.letters.pitch();
            node.y = self.y;
        }
        self.text[self.letters.bytes()] = 0;
        self.fixed.clone_from(&self.text);
    }

    /// `Except` (0x00414100): spaces over the credits' letters. It compares
    /// a credit's dots with the line's columns, so it acts on the first few
    /// columns' credits only.
    fn except(&mut self) {
        let (size, space) = (self.letters.size(), self.letters.space());
        for node in &self.nodes {
            if node.x <= 0 || node.x >= self.letters.columns() {
                continue;
            }
            let from = (node.x / self.letters.pitch()) as usize * size;
            let to = (from + node.code_len).min(self.letters.bytes());
            for i in (from..to).step_by(size) {
                if self.text[i..i + size] != *space {
                    self.buf[i..i + size].copy_from_slice(space);
                }
            }
        }
    }

    /// `Draw(src)`'s first half: the random letters of `src`, the settled
    /// ones kept.
    fn settle(&mut self, src: &[u8]) {
        self.buf[..src.len()].copy_from_slice(src);
        let size = self.letters.size();
        let letters =
            self.buf.chunks_exact_mut(size).zip(self.fixed.chunks_exact_mut(size)).zip(src.chunks_exact(size));
        for (((shown, fixed), drawn), _) in letters.zip(&self.stopped).filter(|(_, s)| **s != 0) {
            if self.letters.is_open(fixed) {
                fixed.copy_from_slice(drawn);
            }
            shown.copy_from_slice(fixed);
        }
    }
}

/// A draw the controller made this frame, as the game's calls take it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Draw {
    /// `ccView::SetFrame(0, 0, 512, 384, 256, 192, sx, sy)` on the layer's
    /// view (float bits).
    Frame { sx: u32, sy: u32 },
    /// `SetLayerCenter(256, 192)`.
    Centre,
    /// `mask.SetTex(SR_CCS_NAME, tex, 1)`: the page's picture.
    Tex(String),
    /// `ccKanji::Disp(text, -1, 1, 1)` of a line's sprite (`line`, `node`
    /// None) or a credit's (`node`), at (x, y) with `transp` alpha, in
    /// colour 7 (the text) or 15 (the back shadow).
    Text { line: usize, node: Option<(usize, bool)>, x: u32, y: u32, alpha: u32, text: Vec<u8>, shadow: bool },
    /// The page's picture: the mask's `MakePacket(0, flag)` then
    /// `SendPacket`, with its fields. The flag is 1 in every phase: `_Fix`
    /// and `_End` leave the 1 they stored in `wi` (+0x60) in `$a2`.
    Picture { alpha: u32, dx: u32, dy: u32, sx: u32, sy: u32, su: i32, sv: i32, flag: i32 },
}

/// `ccThStaffRollCtrl`.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct StaffRoll {
    #[serde(with = "piney_data::keyed::fixed")]
    pub tables: &'static Tables,
    pub letters: Letters,
    pub lines: Vec<Line>,
    /// +0x1390, +0x1394, +0x1398, +0x139c.
    pub status: i32,
    pub count: i32,
    pub last: i32,
    pub sub: i32,
    /// +0x13a0, +0x13a4, +0x13a8.
    pub page: i32,
    pub pages: i32,
    pub done: bool,
    /// +0x13cc, +0x13d0: the view's scale (float bits).
    pub sx: u32,
    pub sy: u32,
    /// +0x13d4, +0x13d8: the text's and the picture's alpha.
    pub alpha: u32,
    pub bg: u32,
    /// +0x13dc, +0x13e0.
    pub stop_every: i32,
    pub stop_n: i32,
    /// The page's picture (`mask.SetTex(SR_CCS_NAME, tex, 1)`).
    pub tex: String,
    /// The save's two names for `#0` and `#1`.
    pub names: (Vec<u8>, Vec<u8>),
    /// This frame's draws.
    pub draws: Vec<Draw>,
}

fn f(v: u32) -> f32 {
    f32::from_bits(v)
}

impl StaffRoll {
    /// `ccThStaffRollCtrl()` (0x004126d0): `srand(seed)` of the game's one
    /// `rand()`, `seed` `ccSys+0x358`.
    pub fn new(
        tables: &'static Tables,
        letters: Letters,
        seed: u32,
        rand: &mut Rand,
        names: (Vec<u8>, Vec<u8>),
    ) -> StaffRoll {
        *rand = Rand::new(u64::from(seed));
        let pages = tables.pages.len() as i32;
        let t = tables.rnd_fadein;
        let mut s = StaffRoll {
            tables,
            letters,
            lines: (0..LINES as i32).map(|i| Line::new(letters, i)).collect(),
            status: 0,
            count: 0,
            last: 0,
            sub: 0,
            page: 0,
            pages,
            done: false,
            sx: 1.0f32.to_bits(),
            sy: 1.0f32.to_bits(),
            alpha: 0,
            bg: 0,
            stop_every: 0,
            stop_n: 0,
            tex: String::new(),
            names,
            draws: vec![Draw::Frame { sx: 1.0f32.to_bits(), sy: 1.0f32.to_bits() }],
        };
        s.change_status(3);
        s.change_page(0);
        s.done = false;
        let count = letters.count() as i32;
        s.stop_n = if t != 0 { (count / t).max(1) } else { 1 };
        s.stop_every = t / count;
        s
    }

    fn change_status(&mut self, st: i32) {
        self.status = st;
        self.count = 0;
        self.last = 0;
        self.sub = 0;
    }

    /// `ChangePage(p)` (0x00412b70).
    fn change_page(&mut self, p: i32) {
        let s = if p == 0 || p == self.pages - 1 { 1.0f32 } else { 5.0 };
        self.sx = s.to_bits();
        self.sy = s.to_bits();
        self.draws.push(Draw::Frame { sx: self.sx, sy: self.sy });
        self.draws.push(Draw::Centre);
        self.alpha = 0;
        if p >= self.pages {
            self.done = true;
            return;
        }
        let page = &self.tables.pages[p as usize];
        self.tex = page.bg_name.unwrap_or_default().to_string();
        self.draws.push(Draw::Tex(self.tex.clone()));
        self.bg = 0;
        self.page = p;
        match page.data {
            Some(_) => {
                self.change_status(0);
                self.build_page(p);
            }
            None => self.change_status(3),
        }
    }

    /// `BuildPage(p)` (0x00412d10).
    fn build_page(&mut self, p: i32) {
        for l in &mut self.lines {
            l.init();
        }
        let credits = self.tables.pages[p as usize].data.unwrap_or_default();
        let mut per_line: Vec<Vec<Credit>> = (0..LINES).map(|_| Vec::new()).collect();
        for c in credits {
            // +0x04: the line, -1 the ninth, -2 the eighteenth.
            let i = match c.y {
                -1 => 9,
                -2 => 18,
                v => v,
            };
            let Some(line) = usize::try_from(i).ok().filter(|&i| i < LINES) else { continue };
            let code = encode(c.str.unwrap_or_default());
            self.lines[line].nodes.push(Node { x: 0, y: 0, text: Vec::new(), code_len: code.len() });
            per_line[line].push(Credit { col: c.x, code });
        }
        let names = (self.names.0.clone(), self.names.1.clone());
        for (l, cs) in self.lines.iter_mut().zip(&per_line) {
            l.build(cs, (&names.0, &names.1));
        }
    }

    /// `Main` (0x00412a80): one frame, drawing from the game's `rand()` and
    /// `ccRand` where they live (main's memory).
    pub fn main(&mut self, rand: &mut Rand, cc: &mut Genrand) {
        self.draws.clear();
        if self.page >= self.pages {
            return;
        }
        match self.status {
            0 => self.random(rand, cc),
            1 => self.fix(),
            2 => self.end(),
            3 => self.bg_only(),
            _ => self.change_status(0),
        }
    }

    fn draw_line(&mut self, i: usize) {
        let l = &self.lines[i];
        let text = until_nul(&l.buf).to_vec();
        self.draws.push(Draw::Text {
            line: i,
            node: None,
            x: from_int(l.x).to_bits(),
            y: from_int(l.y).to_bits(),
            alpha: l.alpha,
            text,
            shadow: false,
        });
    }

    fn draw_fix(&mut self, i: usize) {
        let l = &self.lines[i];
        for (k, n) in l.nodes.iter().enumerate() {
            let text = until_nul(&n.text).to_vec();
            self.draws.push(Draw::Text {
                line: i,
                node: Some((k, false)),
                x: from_int(n.x + l.x).to_bits(),
                y: from_int(n.y).to_bits(),
                alpha: l.alpha,
                text,
                shadow: false,
            });
        }
    }

    fn draw_back_shadow(&mut self, i: usize) {
        let l = &self.lines[i];
        let a = mul(0.5, f(l.bg)).to_bits();
        for (k, n) in l.nodes.iter().enumerate() {
            let text = until_nul(&n.text).to_vec();
            self.draws.push(Draw::Text {
                line: i,
                node: Some((k, true)),
                x: from_int(n.x + l.x + 1).to_bits(),
                y: from_int(n.y + 1).to_bits(),
                alpha: a,
                text,
                shadow: true,
            });
        }
    }

    fn picture(&mut self, alpha: u32, last_page_strip: bool, flag: i32) {
        let (dx, dy, sx, sy, su, sv) = if last_page_strip {
            (-256.0f32, -7.0f32, 512.0f32, 20.0f32, 512, 20)
        } else {
            (-256.0, -192.0, 512.0, 384.0, 512, 512)
        };
        self.draws.push(Draw::Picture {
            alpha,
            dx: dx.to_bits(),
            dy: dy.to_bits(),
            sx: sx.to_bits(),
            sy: sy.to_bits(),
            su,
            sv,
            flag,
        });
    }

    /// `_Random` (0x00412e50).
    fn random(&mut self, rand: &mut Rand, cc: &mut Genrand) {
        let t = from_int(self.tables.rnd_fadein);
        let mut a = f(self.alpha);
        let mut sx = sub(f(self.sx), div(5.0, t));
        let mut sy = sub(f(self.sy), div(5.0, t));
        if lt(sx, 1.0) {
            sx = 1.0;
        }
        if lt(sy, 1.0) {
            sy = 1.0;
        }
        self.sx = sx.to_bits();
        self.sy = sy.to_bits();
        a = add(a, div(1.0, t));
        if !le(a, 1.0) {
            a = 1.0;
        }
        self.alpha = a.to_bits();
        self.draws.push(Draw::Frame { sx: self.sx, sy: self.sy });
        for i in 0..LINES {
            let src = self.letters.random(rand, cc);
            self.lines[i].alpha = self.alpha;
            self.lines[i].settle(&src);
            self.draw_line(i);
        }
        let mut all = true;
        if self.stop_every == self.count - self.last {
            self.last = self.count;
            for l in &mut self.lines {
                if !l.all_stopped() {
                    all = false;
                    l.stop_char(self.stop_n, rand);
                }
            }
        } else if self.tables.rnd_fadein < self.count + self.stop_every {
            for l in &mut self.lines {
                if !l.all_stopped() {
                    l.stop_char(l.letters.count() as i32, rand);
                }
            }
            all = true;
        }
        self.count += 1;
        if all && f(self.alpha) == 1.0 {
            self.change_status(1);
            for l in &mut self.lines {
                l.except();
            }
        }
    }

    /// `_Fix` (0x00413210).
    fn fix(&mut self) {
        let a = f(self.alpha);
        let b = f(self.bg);
        for i in 0..LINES {
            self.lines[i].alpha = 1.0f32.to_bits();
            self.draw_fix(i);
            self.lines[i].alpha = a.to_bits();
            self.draw_line(i);
        }
        for i in 0..LINES {
            self.lines[i].bg = b.to_bits();
            self.draw_back_shadow(i);
        }
        self.picture(b.to_bits(), false, 1);
        if a == 0.0 && b == 1.0 {
            self.change_status(2);
            self.alpha = 1.0f32.to_bits();
            return;
        }
        let mut a = sub(a, div(1.0, from_int(self.tables.rnd_fadeout)));
        if lt(a, 0.0) {
            a = 0.0;
        }
        self.alpha = a.to_bits();
        let mut b = add(b, div(1.0, from_int(self.tables.bg_fadein)));
        if !le(b, 1.0) {
            b = 1.0;
        }
        self.bg = b.to_bits();
    }

    /// `_End` (0x00413410).
    fn end(&mut self) {
        let mut a = f(self.alpha);
        if self.sub == 0 {
            self.draws.push(Draw::Frame { sx: self.sx, sy: self.sy });
            let c = self.count;
            self.count = c + 1;
            if c >= self.tables.bg_fix {
                let step = div(1.0, from_int(self.tables.bg_fadeout));
                let mut sx = sub(f(self.sx), step);
                let mut sy = sub(f(self.sy), step);
                self.sx = sx.to_bits();
                self.sy = sy.to_bits();
                if lt(sx, 0.0) {
                    sx = 0.0;
                    self.sx = sx.to_bits();
                }
                if lt(sy, 0.0) {
                    sy = 0.0;
                    self.sy = sy.to_bits();
                }
                a = sub(a, step);
                if lt(a, 0.0) {
                    self.change_page(self.page + 1);
                    return;
                }
                self.alpha = a.to_bits();
                let mut b = sub(f(self.bg), step);
                if lt(b, 0.0) {
                    b = 0.0;
                }
                self.bg = b.to_bits();
            }
        }
        for i in 0..LINES {
            self.lines[i].alpha = a.to_bits();
            self.draw_fix(i);
        }
        let b = self.bg;
        for i in 0..LINES {
            self.lines[i].bg = b;
            self.draw_back_shadow(i);
        }
        self.picture(b, false, 1);
    }

    /// `_BGOnly` (0x00413690).
    fn bg_only(&mut self) {
        let mut b = f(self.bg);
        match self.sub {
            0 => {
                b = add(b, div(1.0, from_int(self.tables.onlybg_fadein)));
                if !le(b, 1.0) {
                    b = 1.0;
                    self.sub += 1;
                }
            }
            1 => {
                let c = self.count;
                self.count = c + 1;
                if c == self.tables.onlybg_fix {
                    self.sub += 1;
                }
            }
            2 => {
                b = sub(b, div(1.0, from_int(self.tables.onlybg_fadeout)));
                if lt(b, 0.0) {
                    self.change_page(self.page + 1);
                    return;
                }
            }
            _ => {}
        }
        let last = self.page == self.pages - 1;
        self.picture(self.bg, last, 1);
        self.bg = b.to_bits();
    }
}

/// The page's picture as `mask.SetTex(SR_CCS_NAME, tex, 1)` finds it: the
/// texture and its height.
pub fn picture_tex(
    archive: &piney_data::archive::Archive,
    ccs: &str,
    tex: &str,
) -> Option<(piney_render::TexRef, i32)> {
    let file = ccs.to_ascii_lowercase();
    let c = piney_data::ccs::Ccs::parse(archive.inflate_named(&file).ok()?).ok()?;
    let texture = c.find_object(tex)?;
    let (textures, _) = piney_data::texture::read(&c).ok()?;
    let t = textures.iter().find(|t| t.object == texture)?;
    Some((piney_render::TexRef::Ccs { file, texture, clut: t.clut }, 1 << t.th))
}

impl StaffRoll {
    /// The layer's view as the controller left it: `SetFrame(0, 0, 512,
    /// 384, 256, 192, sx, sy)` with the centre `ChangePage` set.
    pub fn view(&self) -> crate::draw::view::LayerView {
        crate::draw::view::LayerView::frame_centred([0.0, 0.0, 512.0, 384.0], (f(self.sx), f(self.sy)), (256.0, 192.0))
    }

    /// This frame's [`Draw`]s as primitives on [`LAYER`], in the game's
    /// order (each send prepended to the layer): the lines' text through
    /// `ccKanji` (the staff roll's font, `LargeFixed`), the page's picture
    /// through its mask.
    pub fn render(
        &self,
        ctx: &mut crate::draw::anm::Ctx,
        fonts: &crate::draw::kanji::Fonts,
        names: &crate::draw::kanji::Names,
        picture: Option<&(piney_render::TexRef, i32)>,
    ) {
        let view = self.view();
        for d in &self.draws {
            match d {
                Draw::Text { x, y, alpha, text, shadow, .. } => {
                    let mut k = crate::draw::kanji::Kanji::init(3, 16);
                    k.kt = crate::draw::kanji::Kt::LargeFixed;
                    // ccSprite takes an entry's low three bytes.
                    let c = kanji::shared().sprite_color_table[if *shadow { SHADOW_COLOUR } else { TEXT_COLOUR }];
                    k.colour = [c[0], c[1], c[2], 0x80];
                    k.transp = f(*alpha);
                    k.dx = f(*x);
                    k.dy = f(*y);
                    ctx.disp(fonts, &mut k, LAYER, &view, text, names);
                }
                Draw::Picture { alpha, dx, dy, sx, sy, su, sv, .. } => {
                    let Some((tex, tex_h)) = picture else { continue };
                    let mut m = crate::draw::sprite::Sprite::mask(LAYER, tex.clone(), *tex_h, 1);
                    m.transp = f(*alpha);
                    m.dx = f(*dx);
                    m.dy = f(*dy);
                    m.sx = f(*sx);
                    m.sy = f(*sy);
                    m.su = *su;
                    m.sv = *sv;
                    m.make_packet(0, &view);
                    m.send(&mut ctx.layers);
                }
                Draw::Frame { .. } | Draw::Centre | Draw::Tex(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_replace_their_codes() {
        let got = code_to_name(b"Player  #0 (#1)", 44, b"Kite", b"Tanaka");
        assert_eq!(got, b"Player  Kite (Tanaka)".to_vec());
        // Another `#x` writes a 0 and passes over the `#` only.
        assert_eq!(code_to_name(b"a#xb", 44, b"", b""), vec![b'a', 0, b'x', b'b']);
        // At most n & !1 bytes out.
        assert_eq!(code_to_name(b"abcdefg", 5, b"", b"").len(), 4);
    }
}
