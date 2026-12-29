//! What becomes of a triangle that is not wholly in view (docs/engine/render.md,
//! Culling and clipping): VU1 draws, cuts or drops it, and a picture wider
//! than the PS2's has none of the plain program's dropped.

use glam::{Vec2, Vec4};

/// The view's w range: `ccLayer::Init` (0x00108260) sets `clipMin.w` and
/// `bboxClipMin.w` to 8, `clipMax.w` and `bboxClipMax.w` to 2^20; VU1 takes a
/// vertex outside it as outside the view, and `mc_ScissorTriPolyXYZ` cuts at
/// the near one.
pub const NEAR_W: f32 = 8.0;
pub const FAR_W: f32 = 1_048_576.0;
/// `clipMin` and `clipMax` across: the GS's primitive space, the frame in the
/// middle of it.
pub const SPACE: f32 = 4095.0;
pub const MIDDLE: f32 = 2048.0;

/// What a drawing program does with a triangle that has a vertex outside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edge {
    /// The lit, the bone and the skin programs: it is dropped.
    Drop,
    /// The unlit rigid one (`mc_DrawTriSFast`, 0x0fe): cut at [`NEAR_W`] when
    /// a vertex of it is inside and its last one's w is below the view's
    /// `divZ`, and dropped otherwise.
    Nearer(f32),
    /// Not the game's: cut, whatever it is, for a wide picture.
    Cut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Whole,
    Cut,
    Gone,
}

impl Edge {
    /// What becomes of the triangle `qs`, its vertices homogeneous on a frame
    /// buffer of `size` and in the strip's order.
    pub fn fate(self, qs: [Vec4; 3], size: Vec2) -> Fate {
        let inside = qs.map(|q| {
            let p = Vec2::new(q.x, q.y) / q.w + MIDDLE - size / 2.0;
            q.w > NEAR_W && q.w < FAR_W && p.min_element() > 0.0 && p.max_element() < SPACE
        });
        match self {
            _ if inside == [true; 3] => Fate::Whole,
            Edge::Cut => Fate::Cut,
            Edge::Nearer(div_z) if inside.contains(&true) && qs[2].w < div_z => Fate::Cut,
            Edge::Nearer(_) | Edge::Drop => Fate::Gone,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Vec2 = Vec2::new(512.0, 448.0);

    /// `w` deep at (`x`, `y`) of the frame.
    fn at(x: f32, y: f32, w: f32) -> Vec4 {
        Vec4::new(x * w, y * w, 0.0, w)
    }

    #[test]
    fn a_triangle_in_view_is_drawn_as_it_is() {
        let tri = [at(0.0, 0.0, 500.0), at(300.0, 0.0, 2000.0), at(0.0, 300.0, 9.0)];
        for edge in [Edge::Drop, Edge::Nearer(1000.0), Edge::Cut] {
            assert_eq!(edge.fate(tri, SIZE), Fate::Whole);
        }
    }

    /// A floor that goes on behind the camera.
    #[test]
    fn one_across_the_near_plane_goes_by_the_program() {
        let (behind, near, far) = (at(100.0, 400.0, -50.0), at(100.0, 400.0, 900.0), at(200.0, 300.0, 1100.0));
        let fates = |tri| [Edge::Drop, Edge::Nearer(1000.0), Edge::Cut].map(|e: Edge| e.fate(tri, SIZE));
        assert_eq!(fates([behind, far, near]), [Fate::Gone, Fate::Cut, Fate::Cut]);
        assert_eq!(fates([behind, near, far]), [Fate::Gone, Fate::Gone, Fate::Cut]);
        // Its last corner is near and none is in view.
        let aside = [at(3000.0, 0.0, 900.0), at(-3000.0, 0.0, 900.0), behind];
        assert_eq!(fates(aside), [Fate::Gone, Fate::Gone, Fate::Cut]);
    }

    #[test]
    fn the_space_ends_a_pixel_short_of_4096() {
        let to = |x: f32| [at(0.0, 0.0, 100.0), at(0.0, 9.0, 100.0), at(x - MIDDLE + SIZE.x / 2.0, 0.0, 100.0)];
        assert_eq!(Edge::Drop.fate(to(4094.0), SIZE), Fate::Whole);
        assert_eq!(Edge::Drop.fate(to(4095.0), SIZE), Fate::Gone);
        assert_eq!(Edge::Drop.fate(to(0.0), SIZE), Fate::Gone);
    }
}
