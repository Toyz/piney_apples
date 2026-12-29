//! Not the game's: a [`Frame`] drawn wider than the PS2's, with more of the
//! scene at its sides (`docs/port/widescreen.md`). The game's drawing stays
//! as it is, in the middle of a wider buffer: every coordinate moves right by
//! the margin, and only what covers the whole picture grows.

use crate::{CUT_ALL, Cmd, Depth, Frame, Mat4, ModelDraw, Prim, SCREEN_WIDTH, Scissor, TexRef, TexState, Vertex};

/// How wide a margin may be: 21:9 and a little more.
pub const MAX_MARGIN: u16 = 208;

/// The columns to add at each side of the game's picture, shown at 4:3, for
/// one of the shape `width` to `height`: none for a narrower one.
pub fn margin_of(width: u32, height: u32) -> u16 {
    let shape = width as f32 / height.max(1) as f32;
    let columns = f32::from(SCREEN_WIDTH) * (shape * 3.0 / 4.0 - 1.0) / 2.0;
    columns.round().clamp(0.0, MAX_MARGIN.into()) as u16
}

impl Frame {
    /// The frame with `margin` more columns at each side, what the game drew
    /// between them. 0 leaves it as it is.
    pub fn widen(&mut self, margin: u16) {
        if margin == 0 {
            return;
        }
        let w = Widen { margin, from: self.width };
        for cmd in &mut self.cmds {
            match cmd {
                Cmd::Prim(p) => w.prim(p),
                Cmd::Model(m) => w.model(m),
                Cmd::Shadow(s) => {
                    s.rect[0] += f32::from(margin);
                    s.rect[2] += f32::from(margin);
                }
            }
        }
        self.width = w.to();
    }
}

/// From a frame `from` wide, `margin` more columns at each side.
#[derive(Clone, Copy)]
struct Widen {
    margin: u16,
    from: u16,
}

impl Widen {
    fn to(self) -> u16 {
        self.from + 2 * self.margin
    }

    /// An end on the picture's edge stays there, another goes with what it
    /// cuts.
    fn scissor(self, s: &mut Scissor) {
        s.x0 = if s.x0 == 0 { 0 } else { s.x0 + self.margin };
        s.x1 += if s.x1 + 1 == self.from { 2 * self.margin } else { self.margin };
    }

    fn prim(self, p: &mut Prim) {
        self.scissor(&mut p.state.scissor);
        let [margin, from, to] = [self.margin, self.from, self.to()].map(f32::from);
        // A texture of the picture itself: the columns it counts, before and
        // after.
        let columns = match p.state.texture.as_mut().map_or(Texels::Own, |t| self.texture(t)) {
            Texels::Own => None,
            Texels::Picture => Some((from, to)),
            Texels::Copy(width) => Some((width, width)),
        };
        // What covers the whole picture grows with it: a fade or a dim from
        // edge to edge, a blur that shows all of a picture, however large.
        let covers = match columns {
            None => p.state.depth == Depth::NONE && spans(p, |v| v.x, from),
            Some((before, _)) => spans(p, |v| v.u, before),
        };
        for v in &mut p.verts {
            v.x = if covers { v.x * to / from } else { v.x + margin };
            if let Some((before, after)) = columns {
                let across = v.u / before;
                v.u = after * if covers { across } else { (across * from + margin) / to };
            }
        }
    }

    /// `t` moved to the wider picture where it is one of it, and what its
    /// texel coordinates count.
    fn texture(self, t: &mut TexState) -> Texels {
        match &mut t.tex {
            TexRef::PreviousFrame | TexRef::Kept => Texels::Picture,
            TexRef::FrameBuffer { x: 0, width, .. } if *width == self.from => {
                *width = self.to();
                Texels::Picture
            }
            TexRef::FrameBuffer { x, .. } => {
                *x += self.margin as i16;
                Texels::Own
            }
            &mut (TexRef::ScaledFrame { width, .. } | TexRef::SampledFrame { width, .. }) => Texels::Copy(width.into()),
            TexRef::Ccs { .. } | TexRef::Upload(_) | TexRef::Picture { .. } => Texels::Own,
        }
    }

    fn model(self, m: &mut ModelDraw) {
        self.scissor(&mut m.state.scissor);
        for to_screen in std::iter::once(&mut m.to_screen).chain(&mut m.nodes) {
            self.matrix(to_screen);
        }
        // VU1 drops a triangle with a corner outside its space, which leaves
        // holes by the edges of the 512 columns and more past them: here it
        // is cut instead.
        m.div_z = CUT_ALL;
    }

    /// x / w moved right by the margin, for a matrix of columns.
    fn matrix(self, m: &mut Mat4) {
        for c in m {
            c[0] += f32::from(self.margin) * c[3];
        }
    }
}

/// Whether `of` runs from 0 to `width` over `p`, to a column.
fn spans(p: &Prim, of: impl Fn(&Vertex) -> f32, width: f32) -> bool {
    let (lo, hi) = p.verts.iter().map(of).fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
    lo.abs() < 1.0 && (hi - width).abs() < 1.0
}

/// What a texture's u counts.
enum Texels {
    /// Its own texels, wherever it is drawn.
    Own,
    /// The picture's columns.
    Picture,
    /// This many texels across the whole picture.
    Copy(f32),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Blend, DrawState, PrimKind, Rgba};

    fn sprite(x: [f32; 2], u: [f32; 2], tex: Option<TexRef>) -> Prim {
        let v = |x, u| Vertex { x, u, rgba: Rgba::NEUTRAL, ..Default::default() };
        Prim {
            kind: PrimKind::Sprite,
            gouraud: false,
            state: DrawState::sprite(Blend::MIX, tex.map(TexState::modulate)),
            verts: vec![v(x[0], u[0]), v(x[1], u[1])],
        }
    }

    /// `p` in a frame widened by 64: its x and u, its scissor.
    fn widened(p: Prim) -> ([f32; 2], [f32; 2], Prim) {
        let mut f = Frame::new();
        f.cmds.push(Cmd::Prim(p));
        f.widen(64);
        assert_eq!(f.width, 640);
        let Some(Cmd::Prim(p)) = f.cmds.pop() else { unreachable!() };
        ([p.verts[0].x, p.verts[1].x], [p.verts[0].u, p.verts[1].u], p)
    }

    #[test]
    fn a_window_s_margin() {
        assert_eq!(margin_of(1280, 960), 0);
        assert_eq!(margin_of(1920, 1080), 85);
        assert_eq!(margin_of(1280, 800), 51);
        assert_eq!(margin_of(5120, 1440), MAX_MARGIN);
        assert_eq!((margin_of(600, 800), margin_of(600, 0)), (0, MAX_MARGIN));
    }

    #[test]
    fn no_margin_is_the_game_s_frame() {
        let mut f = Frame::new();
        f.cmds.push(Cmd::Prim(sprite([0.0, 512.0], [0.0, 16.0], None)));
        let was = f.clone();
        f.widen(0);
        assert_eq!(f, was);
    }

    /// A panel keeps its size and texels, a fade covers the new picture.
    #[test]
    fn a_panel_moves_and_a_fade_grows() {
        let (x, u, p) = widened(sprite([100.0, 140.0], [0.0, 40.0], Some(TexRef::Upload(1))));
        assert_eq!((x, u), ([164.0, 204.0], [0.0, 40.0]));
        assert_eq!((p.state.scissor.x0, p.state.scissor.x1), (0, 639));
        assert_eq!(widened(sprite([0.0, 512.0], [0.0, 16.0], None)).0, [0.0, 640.0]);
    }

    /// The last picture drawn back whole, and a piece of it where it was.
    #[test]
    fn the_picture_s_own_texels() {
        let (x, u, _) = widened(sprite([0.0, 512.0], [0.0, 512.0], Some(TexRef::PreviousFrame)));
        assert_eq!((x, u), ([0.0, 640.0], [0.0, 640.0]));
        // A blur larger than the screen stays about its middle.
        let (x, u, _) = widened(sprite([-32.0, 544.0], [0.0, 512.0], Some(TexRef::PreviousFrame)));
        assert_eq!((x, u), ([-40.0, 680.0], [0.0, 640.0]));
        let (x, u, _) = widened(sprite([100.0, 140.0], [100.0, 140.0], Some(TexRef::PreviousFrame)));
        assert_eq!((x, u), ([164.0, 204.0], [164.0, 204.0]));
        // A copy 128 texels wide: texel 25 was over column 100, now 164.
        let copy = TexRef::SampledFrame { width: 128, height: 128 };
        let (_, u, _) = widened(sprite([100.0, 140.0], [25.0, 35.0], Some(copy)));
        assert_eq!(u, [164.0 / 5.0, 204.0 / 5.0]);
        let part = TexRef::FrameBuffer { x: 10, y: 0, width: 32, height: 32 };
        let (_, u, p) = widened(sprite([10.0, 42.0], [0.0, 32.0], Some(part)));
        assert_eq!(u, [0.0, 32.0]);
        let moved = TexRef::FrameBuffer { x: 74, y: 0, width: 32, height: 32 };
        assert_eq!(p.state.texture.map(|t| t.tex), Some(moved));
    }

    /// A window's ends move with it, one at the picture's edge stays there.
    #[test]
    fn scissors_and_matrices() {
        let w = Widen { margin: 64, from: 512 };
        let mut s = Scissor { x0: 90, x1: 313, ..Scissor::FULL };
        w.scissor(&mut s);
        assert_eq!((s.x0, s.x1), (154, 377));
        // A point at (100, 7) over w 2 lands at column 50, then 114.
        let mut m: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 2.0]];
        w.matrix(&mut m);
        let x = 100.0 * m[0][0] + 7.0 * m[1][0] + m[3][0];
        assert_eq!(x / 2.0, 114.0);
    }
}
