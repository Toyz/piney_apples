//! The damage and recovery numbers that stack over a character (gcmn
//! gamectrl.cpp): `ccDamUprStr` (a list from `root`, main .sbss 0x00378c80, a
//! node per character; `AddStr` 0x0051bb80, `CtrlAll` 0x0051b780, `DrawAll`
//! 0x0051bb20) with its `ccUprollStr` (sixteen lines rolling up; `AddStr`
//! 0x0051b140, `Ctrl` 0x0051b530, `Draw` 0x0051b320), and the
//! `ccEntryFlyFontNew*` functions the battle code calls (0x0051afc0 ..). The
//! rules are in docs/engine/effects.md ("The stacked numbers").

use piney_data::volume::Volume;
use piney_desktop::draw::view::LayerView;
use piney_world::camera::Sight;

use crate::ee::{self, F, ONE};
use crate::flyfont::{self, Font, Strings};
use crate::{CharRef, Host};

/// `ccUprollStrLine`'s lines.
pub const LINES: usize = 16;
/// A new line's rise, 18 px in 1/16 px.
const ADD_LY: i16 = 288;
/// `ccEntryFlyFontNew`'s scales: 1.6 from 1000, 1.3 from 100.
const SCALE_1000: F = 0x3fcc_cccd;
const SCALE_100: F = 0x3fa6_6666;
/// 0.9 of the height, where a non-member's numbers start.
const LIFT: F = 0x3f66_6666;
/// `ccCalcTagPosChar`'s offset: 160 over the feet.
const TAG_HEIGHT: F = 0x4320_0000;

/// A `ccUprollStrLine` (0x2c bytes).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Line {
    /// +0x00 str[16]: up to 15 bytes.
    pub text: Vec<u8>,
    /// +0x10 color (a `ccSpriteColorTable` row), +0x14 alphaCnt.
    pub color: i32,
    pub alpha_cnt: i32,
    /// +0x18 alpha, +0x1a lx, +0x1c ly, +0x1e addly, +0x20 ftype.
    pub alpha: i16,
    pub lx: i16,
    pub ly: i16,
    pub addly: i16,
    pub ftype: i16,
    /// +0x24 sx, +0x28 sy.
    pub sx: F,
    pub sy: F,
}

impl Default for Line {
    /// As `ccUprollStr`'s constructor (gcmn 0x0051b0b0) leaves it.
    fn default() -> Line {
        Line { text: Vec::new(), color: 2, alpha_cnt: 0, alpha: 0, lx: 0, ly: 0, addly: 0, ftype: 0, sx: ONE, sy: ONE }
    }
}

/// A `ccUprollStr` (0x2cc bytes).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Uproll {
    pub lines: [Line; LINES],
    /// +0x2c0 lineNum, +0x2c2 lineTop, +0x2c4 x, +0x2c6 y, +0x2c8 dispSw.
    pub line_num: i16,
    pub line_top: i16,
    pub x: i16,
    pub y: i16,
    pub disp_sw: bool,
}

impl Default for Uproll {
    fn default() -> Uproll {
        Uproll { lines: Default::default(), line_num: 0, line_top: 0, x: 0, y: 0, disp_sw: true }
    }
}

fn prev(i: usize) -> usize {
    if i == 0 { LINES - 1 } else { i - 1 }
}

/// How a rising line is written: its colour, font type and size.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub color: i32,
    pub ftype: i32,
    pub sx: F,
    pub sy: F,
}

impl Look {
    /// In the battle's big digits (font type 3), at size `k`.
    fn big(color: i32, k: F) -> Look {
        Look { color, ftype: 3, sx: k, sy: k }
    }
}

impl Uproll {
    /// `ccUprollStr::AddStr(str, col, ftype, sx, sy)` (gcmn 0x0051b140);
    /// `font` is the global `font` (its type changes).
    pub fn add_str(&mut self, s: &[u8], Look { color, ftype, sx, sy }: Look, font: &mut Font) {
        let old = self.line_top as usize % LINES;
        self.line_top = if self.line_top < 15 { self.line_top + 1 } else { 0 };
        self.line_num = if self.line_num < 16 { self.line_num + 1 } else { 16 };
        let top = self.line_top as usize % LINES;
        let text: Vec<u8> = s.iter().copied().take_while(|&c| c != 0).take(15).collect();
        let len = text.len() as i32;
        font.set_type(ftype & 15);
        let w = ee::to_int(ee::mul(sx, ee::from_int(font.su << 4)));
        let h = ee::to_int(ee::mul(sy, ee::from_int(font.sv << 4)));
        let l = &mut self.lines[top];
        l.text = text;
        l.alpha_cnt = 24;
        l.alpha = 128;
        l.color = color;
        l.ftype = ftype as i16;
        l.lx = ((-len.wrapping_mul(w)) / 2) as i16;
        l.ly = 0;
        l.sx = sx;
        l.sy = sy;
        let o = &mut self.lines[old];
        if i32::from(o.ly) < h + 16 {
            o.addly = (h + 16 - i32::from(o.ly)) as i16;
        }
        self.lines[top].addly = ADD_LY;
    }

    /// `ccUprollStr::Ctrl()` (gcmn 0x0051b530).
    pub fn ctrl(&mut self) {
        if self.line_num == 0 {
            return;
        }
        let mut i = self.line_top as usize % LINES;
        let mut sum: i32 = 0;
        let mut seen: i16 = 0;
        for k in 0..self.line_num {
            let l = &mut self.lines[i];
            if l.addly != 0 {
                let mut step = l.addly >> 2;
                if step == 0 {
                    step = 1;
                }
                l.ly = l.ly.wrapping_add(step);
                l.addly = l.addly.wrapping_sub(step);
            }
            sum = sum.wrapping_add(i32::from(l.ly));
            l.alpha_cnt = l.alpha_cnt.wrapping_sub(1);
            let mut a = if l.alpha_cnt < -8 {
                0
            } else if l.alpha_cnt < 0 {
                seen = k + 1;
                ((l.alpha_cnt + 8) << 7) / 8
            } else {
                seen = k + 1;
                128
            };
            if sum >= 2561 {
                break;
            }
            if sum >= 1281 {
                a -= ((sum - 1280) << 3) / 80;
                if a < 0 {
                    a = 0;
                } else {
                    seen = k + 1;
                }
            }
            l.alpha = a as i16;
            i = prev(i);
        }
        self.line_num = seen;
    }

    /// `ccUprollStr::Draw()` (gcmn 0x0051b320) into `font`'s queue.
    pub fn draw(&self, font: &mut Font, view: &LayerView) {
        if !self.disp_sw || self.line_num == 0 {
            return;
        }
        let mut i = self.line_top as usize % LINES;
        let x16 = i32::from(self.x) << 4;
        let mut y16 = i32::from(self.y) << 4;
        for _ in 0..self.line_num {
            let l = &self.lines[i];
            font.set_type(i32::from(l.ftype) & 15);
            font.scale(l.sx, l.sy);
            font.ctrl |= 0x10;
            font.set_colour(l.color);
            y16 = y16.wrapping_sub(i32::from(l.ly));
            let y = (y16 >> 4).wrapping_sub(ee::to_int(font.sy));
            let x = x16.wrapping_add(i32::from(l.lx)) >> 4;
            font.dx = ee::from_int(x);
            font.dy = ee::from_int(y);
            font.set_alpha(i32::from(l.alpha));
            font.make_packet_str(&l.text, view);
            i = prev(i);
        }
    }
}

/// A `ccDamUprStr` node (0x2d8 bytes): +0x08 ch, +0x0c its lines.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Node {
    pub ch: Option<CharRef>,
    pub uproll: Uproll,
}

/// `ccDamUprStr::root`'s list, the head (the newest node) first.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DamUprStr {
    pub nodes: Vec<Node>,
}

impl DamUprStr {
    /// `ccDamUprStr::ResetAll()` (gcmn 0x0051b710, from `ccMenuCtrl`'s
    /// destructor): every node deleted.
    pub fn reset_all(&mut self) {
        self.nodes.clear();
    }

    /// `ccDamUprStr::AddStr(str, col, ftype, ch, sx, sy)` (gcmn 0x0051bb80):
    /// the node's index.
    pub fn add_str(&mut self, s: &[u8], look: Look, ch: Option<CharRef>, font: &mut Font) -> usize {
        let i = match self.nodes.iter().position(|n| n.ch == ch) {
            Some(i) => i,
            None => {
                self.nodes.insert(0, Node { ch, uproll: Uproll::default() });
                0
            }
        };
        let n = &mut self.nodes[i];
        n.uproll.add_str(s, look, font);
        n.uproll.disp_sw = false;
        i
    }

    /// `ccDamUprStr::CtrlAll()` (gcmn 0x0051b780); `sight` is
    /// sysLayer's view's. In the eye view a party member's words are over
    /// their panel, but on Japan's Vol. 2 (0x004f0b00) over them as ever.
    pub fn ctrl_all(&mut self, host: &dyn Host, sight: Sight, volume: Volume) {
        let panels =
            !volume.early() && host.camera_id() == piney_battle::camera::CamId::Field && host.camera_type() == 1;
        let mut i = 0;
        while i < self.nodes.len() {
            let n = &mut self.nodes[i];
            let Some(ch) = n.ch else {
                i += 1;
                continue;
            };
            if !host.check_target(ch) {
                if n.uproll.line_num == 0 {
                    self.nodes.remove(i);
                    continue;
                }
                n.uproll.ctrl();
                i += 1;
                continue;
            }
            place(&mut n.uproll, host, ch, sight, panels);
            n.uproll.ctrl();
            i += 1;
        }
    }

    /// `ccDamUprStr::DrawAll()` (gcmn 0x0051bb20) into `font`'s queue.
    pub fn draw_all(&self, font: &mut Font, view: &LayerView) {
        for n in &self.nodes {
            n.uproll.draw(font, view);
        }
    }
}

/// CtrlAll's placing of a node over its character, or with `panels` over the
/// panel of a party member.
fn place(u: &mut Uproll, host: &dyn Host, ch: CharRef, sight: Sight, panels: bool) {
    let margin = i32::from(sight.margin);
    let mut lift = 0;
    let mut p = host.char_pos(ch);
    if host.char_type(ch) & 2 != 0 {
        if panels {
            let n = host.party_slot(ch);
            let k = host.condition_icon_num(ch).wrapping_add(4);
            u.x = n.wrapping_mul(170).wrapping_add(60).wrapping_sub(margin) as i16;
            u.y = 360i32.wrapping_sub((k / 5).wrapping_mul(32)) as i16;
            u.disp_sw = true;
            return;
        }
    } else {
        p[2] = ee::add(p[2], ee::mul(LIFT, host.char_height(ch)));
        lift = 16;
    }
    let tag = piney_world::chara::char::calc_tag_pos(sight, host.char_pos(ch), [0, 0, TAG_HEIGHT, ONE], 1);
    if !matches!(tag, Some((_, _, 1))) {
        u.disp_sw = false;
        return;
    }
    p = ee::vadd(p, [0; 4]);
    p[3] = ONE;
    let v = ee::rot_trans_pers(sight.world_screen, p);
    let (x, y) = if v[2] > 0 && v[2] < 0x0fff_ffff { flyfont::screen(v) } else { (v[0], v[1]) };
    u.x = x.clamp(26 - margin, 486 + margin) as i16;
    u.y = y.clamp(90, 436).wrapping_add(lift) as i16;
    u.disp_sw = true;
}

/// The `ccEntryFlyFontNew*` functions: what the battle code calls.
impl DamUprStr {
    /// `ccEntryFlyFontNew(kind, value, pos, ch, sx, sy)` (gcmn 0x0051afc0):
    /// the number (in the big digits, scaled by its size) or MISS for -1.
    pub fn entry_new(&mut self, s: &Strings, kind: i32, value: i32, ch: Option<CharRef>, font: &mut Font) -> usize {
        if value == -1 {
            return self.add_str(&s.ff_miss, Look::big(0, ONE), ch, font);
        }
        let text = flyfont::int2str_ff(&s.pow10, value, 5);
        let k = if value >= 1000 {
            SCALE_1000
        } else if value >= 100 {
            SCALE_100
        } else {
            ONE
        };
        self.add_str(&text, Look::big(kind, k), ch, font)
    }

    /// `ccEntryFlyFontNewExp(kind, value, pos, ch)` (gcmn 0x0051aea0):
    /// the number and EXP.
    pub fn entry_exp(&mut self, s: &Strings, kind: i32, value: i32, ch: Option<CharRef>, font: &mut Font) -> usize {
        let mut text = flyfont::int2str_ff(&s.pow10, value, 5);
        text.extend_from_slice(&s.ff_exp);
        self.add_str(&text, Look::big(kind, ONE), ch, font)
    }

    /// `ccEntryFlyFontNewLevelDown(kind, pos, ch)` (gcmn 0x0051af20).
    pub fn entry_level_down(&mut self, s: &Strings, kind: i32, ch: Option<CharRef>, font: &mut Font) -> usize {
        self.add_str(&s.ff_level_down, Look::big(kind, ONE), ch, font)
    }

    /// `ccEntryFlyFontNewMiss(pos, ch)` (gcmn 0x0051af70).
    pub fn entry_miss(&mut self, s: &Strings, ch: Option<CharRef>, font: &mut Font) -> usize {
        self.add_str(&s.ff_miss, Look::big(0, ONE), ch, font)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_roll_up_and_fade() {
        let s = Strings {
            miss: b"MISS".to_vec(),
            ff_miss: b"+,--".to_vec(),
            ff_exp: b"./0".to_vec(),
            ff_level_down: b"1.2.1 3456".to_vec(),
            pow10: [0, 1, 10, 100, 1000, 10000, 100000, 1000000, 10000000],
        };
        let mut d = DamUprStr::default();
        let mut font = Font::fly(piney_data::volume::Volume::Inf);
        d.entry_new(&s, 2, 57, Some(7), &mut font);
        d.entry_new(&s, 2, 1234, Some(7), &mut font);
        d.entry_miss(&s, Some(8), &mut font);
        assert_eq!(d.nodes.len(), 2);
        assert_eq!(d.nodes[0].ch, Some(8));
        let u = &mut d.nodes[1].uproll;
        assert_eq!((u.line_num, u.line_top), (2, 2));
        // 1234 at 1.6: four cells of 14 x 1.6 px, centred.
        assert_eq!(u.lines[2].lx, -(4 * ee::to_int(ee::mul(SCALE_1000, ee::from_int(224)))) as i16 / 2);
        for _ in 0..40 {
            u.ctrl();
        }
        assert_eq!(u.line_num, 0);
        assert_eq!(u.lines[2].ly, 288);
    }
}
