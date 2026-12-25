//! `ccScFade` (fade.cpp): the screen fader the World icon uses (`EntryFade`
//! 0x00160400, `SendPacket` 0x0015fb80, `CheckFade` 0x001604d0). A fading
//! element is one flat TRISTRIP over its rectangle on the font layer (240),
//! blended `(Cs - Cd) As + Cd`, its colour `c0 + trunc((c1 - c0) * cnt /
//! tcnt)` per channel, `cnt` counting the frames drawn and holding at `tcnt`.

use piney_render::{Blend, Cmd, DrawState, Prim, PrimKind, Rgba, Vertex};

use crate::draw::anm::Ctx;
use crate::draw::layers::FONT_LAYER;
use crate::draw::view::{LOGICAL_H, LOGICAL_W, LayerView, XYOFFSET_X, XYOFFSET_Y};

/// `ChooseMode`'s `EntryFade(20, 0, 0x80000000, 0, 0, 512, 384)`: to
/// black. Colours are RGBA with R in the low byte.
pub const WORLD_FROM: u32 = 0x0000_0000;
pub const WORLD_TO: u32 = 0x8000_0000;

/// The colour at frame `cnt` of `tcnt`.
pub fn colour(c0: u32, c1: u32, cnt: u32, tcnt: u32) -> [u8; 4] {
    let mut out = [0u8; 4];
    for (i, o) in out.iter_mut().enumerate() {
        let a = i64::from((c0 >> (8 * i)) & 0xff);
        let b = i64::from((c1 >> (8 * i)) & 0xff);
        *o = ((a + (b - a) * i64::from(cnt.min(tcnt)) / i64::from(tcnt.max(1))) & 0xff) as u8;
    }
    out
}

/// The World's fade at frame `cnt`, on the font layer.
pub fn draw(ctx: &mut Ctx, cnt: u32, tcnt: u32) {
    draw_colours(ctx, WORLD_FROM, WORLD_TO, cnt, tcnt);
}

/// A fading element from `c0` to `c1` at frame `cnt` of `tcnt`.
pub fn draw_colours(ctx: &mut Ctx, c0: u32, c1: u32, cnt: u32, tcnt: u32) {
    draw_on(ctx, FONT_LAYER, c0, c1, cnt, tcnt);
}

/// As [`draw_colours`] on layer `layer` (the menu's fader is on 242).
pub fn draw_on(ctx: &mut Ctx, layer: i16, c0: u32, c1: u32, cnt: u32, tcnt: u32) {
    draw_rect(ctx, layer, FULL, c0, c1, cnt, tcnt);
}

/// `EntryFade`'s rectangle over the whole frame, in logical units.
pub const FULL: [f32; 4] = [0.0, 0.0, LOGICAL_W, LOGICAL_H];

/// The element's corners in 12.4 for the rectangle `rect` (x, y, w, h in
/// logical units) on a layer with the default view: the corner through
/// `ApplyLayerScreenMatrix`, the size `w ls00`, `h ls11` truncated.
pub fn corners(rect: [f32; 4]) -> [(i32, i32); 4] {
    use crate::eef::{mul, to_int};
    let view = LayerView::default_layer();
    let (x0, y0) = view.apply(rect[0], rect[1]);
    let (w, h) = (to_int(mul(rect[2], view.sx)), to_int(mul(rect[3], view.sy)));
    [(x0, y0), (x0, y0 + h), (x0 + w, y0), (x0 + w, y0 + h)]
}

/// As [`draw_on`] on the older layer of priority `layer`
/// ([`crate::draw::layers::Layers::older`]): `ccGame.layer` (254, the mother
/// task's, made at boot) beside a boss's own 254.
pub fn draw_older(ctx: &mut Ctx, layer: i16, c0: u32, c1: u32, cnt: u32, tcnt: u32) {
    ctx.layers.older(layer, vec![element(FULL, c0, c1, cnt, tcnt)]);
}

/// As [`draw_on`] over `rect` (x, y, w, h in logical units).
pub fn draw_rect(ctx: &mut Ctx, layer: i16, rect: [f32; 4], c0: u32, c1: u32, cnt: u32, tcnt: u32) {
    ctx.layers.prepend(layer, vec![element(rect, c0, c1, cnt, tcnt)]);
}

/// The fading element over `rect` (x, y, w, h in logical units).
fn element(rect: [f32; 4], c0: u32, c1: u32, cnt: u32, tcnt: u32) -> Cmd {
    let rgba = Rgba(colour(c0, c1, cnt, tcnt));
    let v = |(x, y): (i32, i32)| Vertex {
        x: (x - XYOFFSET_X) as f32 / 16.0,
        y: (y - XYOFFSET_Y) as f32 / 16.0,
        z: 0,
        u: 0.0,
        v: 0.0,
        rgba,
    };
    let prim = Prim {
        kind: PrimKind::Strip,
        gouraud: false,
        state: DrawState::sprite(Blend::MIX, None),
        verts: corners(rect).map(v).to_vec(),
    };
    Cmd::Prim(prim)
}

/// `ccScFade` (fade.cpp): four fading elements (`status`, `cnt`, `tcnt`, two
/// more counts, the rectangle, `col0`, `col1`) and a layer. The game keeps
/// `scFadeDef` for the whole screen, one in `ccMenu` (the events' too), the
/// title's and a boss's; `EntryFade` (0x00160400) takes the first free
/// element, `SendPacket` (0x0015fb80) draws and counts each
/// (docs/engine/event-vm.md, docs/engine/title.md "The fader").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ScFade {
    /// +0x00: nothing is sent while it is set.
    pub off: i32,
    pub elems: [FadeElem; 4],
}

/// One `ccScFadeElement` (0x24 bytes). Its `status` bits: 1 draws it, 2 ends
/// it after its ramp, 4 and 8 chain further ramps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FadeElem {
    pub status: i16,
    pub cnt: i16,
    pub tcnt: i16,
    /// +0x06, +0x08: the chained fades' counts.
    pub tcnt_back: i16,
    pub tcnt_hold: i16,
    pub col0: u32,
    pub col1: u32,
}

impl ScFade {
    /// `EntryFade`: the element's number, -1 when all four are busy.
    pub fn entry(&mut self, n: i16, col0: u32, col1: u32) -> i32 {
        match self.elems.iter().position(|e| e.status == 0) {
            Some(i) => {
                let e = &mut self.elems[i];
                e.status = 1;
                e.tcnt = n;
                e.cnt = 0;
                e.col0 = col0;
                e.col1 = col1;
                i as i32
            }
            None => -1,
        }
    }

    /// `EntryFlash(n, col, ...)` (0x00160240): status 3, from `col` to
    /// `col` with alpha 0 over `n`; the element's number, -1 when all four
    /// are busy.
    pub fn flash(&mut self, n: i16, col: u32) -> i32 {
        let i = self.entry(n, col, col & 0x00ff_ffff);
        if let Some(e) = usize::try_from(i).ok().and_then(|i| self.elems.get_mut(i)) {
            e.status = 3;
        }
        i
    }

    /// `EntryFlash2(t0, t1, col, ...)` (0x001602d0; MUT 0x001603d0): status
    /// 5, in from `col` with alpha 0 over `t0`, then out over `t1`.
    pub fn flash2(&mut self, t0: i16, t1: i16, col: u32) -> i32 {
        self.chained(5, t0, t1, None, col)
    }

    /// `EntryFlash3(t0, t1, t2, col, ...)` (0x00160360; MUT 0x00160460):
    /// status 9, in over `t0`, held for `t2`, out over `t1`.
    pub fn flash3(&mut self, t0: i16, t1: i16, t2: i16, col: u32) -> i32 {
        self.chained(9, t0, t1, Some(t2), col)
    }

    /// The flashes' element: from `col` with alpha 0 to `col` over `t0`,
    /// the chained counts kept for [`ScFade::count`] (`EntryFlash2` leaves
    /// the hold's as it was).
    fn chained(&mut self, status: i16, t0: i16, back: i16, hold: Option<i16>, col: u32) -> i32 {
        let i = self.entry(t0, col & 0x00ff_ffff, col);
        if let Some(e) = usize::try_from(i).ok().and_then(|i| self.elems.get_mut(i)) {
            e.status = status;
            e.tcnt_back = back;
            if let Some(h) = hold {
                e.tcnt_hold = h;
            }
        }
        i
    }

    /// The event's `fade` (case 145) and `fade_more` (146) on element
    /// `*num` (`eventMng.fadeNum`). From Mutation on (`reset`), `fade`
    /// empties the fader first (`ccScFade::Init`), and `fade_more` with no
    /// element (`*num` outside 0-3) starts a fade from `alpha` to nothing
    /// (MUT SLUS_205.62:0x001c6f50, 0x001c6fc0).
    pub fn event(&mut self, num: &mut i32, count: i16, alpha: i16, more: bool, reset: bool) {
        let col = (alpha as u32 & 0xff) << 24;
        let own = (0..4).contains(num);
        if more && (own || !reset) {
            self.continue_fade(*num, count, col);
            return;
        }
        if reset {
            self.init();
        }
        *num = if more { self.entry(count, col, 0) } else { self.entry(count, 0, col) };
    }

    /// `ContinueFade(i, n, col1)`.
    pub fn continue_fade(&mut self, i: i32, n: i16, col1: u32) {
        let Some(e) = usize::try_from(i).ok().and_then(|i| self.elems.get_mut(i)) else { return };
        e.status = 1;
        e.tcnt = n;
        e.cnt = 0;
        e.col0 = e.col1;
        e.col1 = col1;
    }

    /// `Init` (0x0015fb40): every element free.
    pub fn init(&mut self) {
        self.elems.iter_mut().for_each(|e| e.status = 0);
    }

    /// `CheckFade(i)` (0x001604d0): element `i` is still ramping.
    pub fn check(&self, i: usize) -> bool {
        self.elems.get(i).is_some_and(|e| e.cnt < e.tcnt)
    }

    /// Whether any element draws.
    pub fn active(&self) -> bool {
        self.elems.iter().any(|e| e.status & 1 != 0)
    }

    /// What `SendPacket` draws this frame, `(col0, col1, cnt, tcnt)` for
    /// each live element, the counts then moved on.
    pub fn advance(&mut self) -> Vec<(u32, u32, i16, i16)> {
        if self.off != 0 {
            return Vec::new();
        }
        let live = self.elems.iter().filter(|e| e.status & 1 != 0);
        let drawn = live.map(|e| (e.col0, e.col1, e.cnt, e.tcnt)).collect();
        self.count();
        drawn
    }

    /// `SendPacket`'s counting, after each live element is drawn.
    pub fn count(&mut self) {
        if self.off != 0 {
            return;
        }
        for e in self.elems.iter_mut().filter(|e| e.status & 1 != 0) {
            e.cnt = e.cnt.wrapping_add(1);
            if e.cnt <= e.tcnt {
                continue;
            }
            if e.status & 2 != 0 {
                e.status = 0;
            } else if e.status & 4 != 0 {
                e.status = (e.status & !4) | 2;
                e.cnt = 0;
                e.tcnt = e.tcnt_back;
                e.col0 = e.col1;
                e.col1 &= 0x00ff_ffff;
            } else if e.status & 8 != 0 {
                e.status = (e.status & !8) | 4;
                e.cnt = 0;
                e.tcnt = e.tcnt_hold;
                e.col0 = e.col1;
            } else {
                e.cnt = e.tcnt;
            }
        }
    }

    /// `SendPacket`: each live element drawn on `layer`, then counted.
    pub fn send(&mut self, ctx: &mut Ctx, layer: i16) {
        for (c0, c1, cnt, tcnt) in self.advance() {
            draw_on(ctx, layer, c0, c1, cnt.max(0) as u32, tcnt.max(0) as u32);
        }
    }

    /// The alpha of the first live element, for the title and the checks.
    pub fn alpha(&self) -> Option<u8> {
        self.elems.iter().find(|e| e.status & 1 != 0).map(|e| {
            let cnt = u32::try_from(e.cnt).unwrap_or(0);
            let tcnt = u32::try_from(e.tcnt).unwrap_or(0).max(1);
            colour(e.col0, e.col1, cnt, tcnt)[3]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Agent-checked in eemu: 0, 6, 12, 19, 25, 32 ... 121, then 128.
    #[test]
    fn world_fade_alpha() {
        let a: Vec<u8> = (0..22).map(|k| colour(WORLD_FROM, WORLD_TO, k, 20)[3]).collect();
        assert_eq!(&a[..6], &[0, 6, 12, 19, 25, 32]);
        assert_eq!(a[19], 121);
        assert_eq!(a[20], 128);
        assert_eq!(a[21], 128);
    }

    /// The whole frame: (0x7000, 0x7200)-(0x9000, 0x8dff).
    #[test]
    fn full_frame_corners() {
        assert_eq!(corners(FULL), [(0x7000, 0x7200), (0x7000, 0x8dff), (0x9000, 0x7200), (0x9000, 0x8dff)]);
    }

    fn alphas(f: &mut ScFade, frames: usize) -> Vec<u8> {
        (0..frames)
            .map(|_| f.advance().first().map_or(0xff, |&(c0, c1, cnt, t)| colour(c0, c1, cnt as u32, t as u32)[3]))
            .collect()
    }

    #[test]
    fn flash3_goes_in_holds_and_out() {
        let mut f = ScFade::default();
        assert_eq!(f.flash3(20, 1, 1, 0x8000_0000), 0);
        let a = alphas(&mut f, 26);
        // In over 21 frames (0 .. 128), hold 2, out 2, then gone.
        assert_eq!(&a[..3], &[0, 6, 12]);
        assert_eq!(a[20], 128);
        assert_eq!(&a[21..23], &[128, 128]);
        assert_eq!(&a[23..25], &[128, 0]);
        assert_eq!(a[25], 0xff);
        assert!(!f.active());
    }

    #[test]
    fn flash_fades_to_clear() {
        let mut f = ScFade::default();
        f.flash(50, 0x80ff_ffff);
        let a = alphas(&mut f, 52);
        assert_eq!(a[0], 128);
        assert_eq!(a[50], 0);
        assert_eq!(a[51], 0xff);
    }

    #[test]
    fn fade_holds() {
        let mut f = ScFade::default();
        f.entry(20, 0, 0x8000_0000);
        let a = alphas(&mut f, 30);
        assert_eq!(a[20], 128);
        assert_eq!(a[29], 128);
        assert!(!f.check(0));
    }
}
