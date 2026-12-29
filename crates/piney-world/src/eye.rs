//! Not the game's: an eye that flies through a place by itself, what is solid
//! there laid over the picture, and the point it looks at, for whoever makes
//! mods (docs/port/eye.md). While it is open the game sees by it as it does by
//! an event's camera, so that people, land and fog are there for it.

use glam::{Mat4, Vec3, Vec4Swizzles};
use piney_data::field::{CELL, MAP};
use piney_data::vu0;
use piney_render::{AlphaTest, Blend, Cmd, Depth, DrawState, Prim, PrimKind, Rgba, Scissor, Vertex, ZTest};

use crate::hit::{CAMERA_MASK, CEILING, FLOOR, Hits, WALL};

/// How far from it something solid is laid over the picture, and how far it
/// looks for the point ahead of it.
const FAR: f32 = 9000.0;
/// The least a corner has to be ahead of it to be drawn.
const NEAR: f32 = 10.0;
/// How wide the rim of a face is.
const RIM: f32 = 5.0;
/// How far off its face, and how much nearer all of it is drawn, so that it lies
/// on what the place draws there: a field's ground cover is 2.5 over its ground.
const LIFT: f32 = 4.0;
const NEARER: f32 = 0.996;
/// The depths of the picture have four bits of fraction (`vftoi4`).
const DEPTH: f32 = 16.0;

/// Where it is and looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub at: Vec3,
    /// Its heading in radians: 0 along y, a quarter to the left along -x.
    pub turn: f32,
    /// How far up from the level it looks.
    pub tilt: f32,
}

impl Eye {
    /// The most it looks up or down: straight up there is no upright picture.
    const TILT: f32 = 1.5;

    /// At `at`, looking to `to`.
    pub fn between(at: Vec3, to: Vec3) -> Eye {
        let d = to - at;
        let turn = if d.truncate().length() > 0.0 { (-d.x).atan2(d.y) } else { 0.0 };
        Eye { at, turn, tilt: d.z.atan2(d.truncate().length()) }.turned([0.0; 2])
    }

    /// The way it looks, 1 long.
    pub fn ahead(&self) -> Vec3 {
        let (up, level) = self.tilt.sin_cos();
        Vec3::new(-self.turn.sin() * level, self.turn.cos() * level, up)
    }

    /// Turned by so much to the left and up.
    pub fn turned(self, [left, up]: [f32; 2]) -> Eye {
        let tilt = (self.tilt + up).clamp(-Self::TILT, Self::TILT);
        Eye { turn: (self.turn + left).rem_euclid(std::f32::consts::TAU), tilt, ..self }
    }

    /// Flown by so much ahead, to the right and up.
    pub fn flown(self, [ahead, right, up]: [f32; 3]) -> Eye {
        let aside = Vec3::new(self.turn.cos(), self.turn.sin(), 0.0);
        Eye { at: self.at + self.ahead() * ahead + aside * right + Vec3::Z * up, ..self }
    }
}

/// What a solid face is to whoever comes to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// One stands on it.
    Floor,
    /// One is stopped by it.
    Wall,
    /// It is over one, and stops nobody.
    Ceiling,
}

/// A solid face, where it is beside the eye on a map that goes round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub at: [Vec3; 3],
    pub stands: Stands,
    /// The camera stops at it too.
    pub blinds: bool,
    /// A mod has put it there.
    pub own: bool,
}

/// Where the eye looks to: a point of a solid face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub at: Vec3,
    pub face: Face,
}

/// One of the game's places as a point.
pub(crate) fn point(v: [u32; 4]) -> Vec3 {
    Vec3::from_array([v[0], v[1], v[2]].map(f32::from_bits))
}

/// A point as the game has a place.
pub(crate) fn raw(v: Vec3) -> [u32; 4] {
    v.extend(1.0).to_array().map(f32::to_bits)
}

/// How far `at` is to be moved to be beside `eye` between `bounds`.
fn round(at: Vec3, eye: Vec3, bounds: Option<[u32; 4]>) -> Vec3 {
    let Some(bounds) = bounds.map(|b| b.map(f32::from_bits)) else { return Vec3::ZERO };
    let laps = |k: usize| {
        let whole = bounds[k + 2] - bounds[k];
        -((at[k] - eye[k]) / whole).round() * whole
    };
    Vec3::new(laps(0), laps(1), 0.0)
}

impl Hits {
    /// Every solid face that begins within [`FAR`] of `eye`: the place's, the
    /// mods', and the ground of a field.
    pub fn faces(&self, eye: Vec3) -> Vec<Face> {
        let near = |at: [Vec3; 3]| {
            let (low, high) = (at[0].min(at[1]).min(at[2]), at[0].max(at[1]).max(at[2]));
            eye.distance(eye.clamp(low, high)) < FAR
        };
        let models = self.models.iter().map(|m| (m, false)).chain(self.own.iter().map(|m| (m, true)));
        let of = |(m, own): (&crate::hit::HitModel, bool)| {
            let to_world = vu0::to_mat4(&m.rm);
            let bounds = self.bounds;
            m.polys
                .iter()
                .filter_map(|p| {
                    let at = p.vp.map(|v| to_world.transform_point3(point(v)));
                    let by = round((at[0] + at[1] + at[2]) / 3.0, eye, bounds);
                    let stands = match p.att {
                        a if a & FLOOR != 0 => Stands::Floor,
                        a if a & WALL != 0 => Stands::Wall,
                        a if a & CEILING != 0 => Stands::Ceiling,
                        _ => return None,
                    };
                    Some(Face { at: at.map(|v| v + by), stands, blinds: p.att & CAMERA_MASK != 0, own })
                })
                .collect::<Vec<_>>()
        };
        let mut faces: Vec<Face> = models.flat_map(of).filter(|f| near(f.at)).collect();
        if self.area == 1 && !self.event_area {
            faces.extend(self.ground(eye).filter(|f| near(f.at)));
        }
        faces
    }

    /// The ground of a field about `eye`, two faces a cell as the game has
    /// them.
    fn ground(&self, eye: Vec3) -> impl Iterator<Item = Face> {
        let reach = (FAR / CELL).ceil() as i32;
        let [x, y] = [eye.x, eye.y].map(|v| (v / CELL).floor() as i32);
        let cells = (x - reach..=x + reach).flat_map(move |x| (y - reach..=y + reach).map(move |y| [x, y]));
        let of = move |cell: [i32; 2]| {
            let on_map = cell.map(|v| v.rem_euclid(MAP as i32));
            let laps = Vec3::new((cell[0] - on_map[0]) as f32, (cell[1] - on_map[1]) as f32, 0.0) * CELL;
            let face = move |at: [[u32; 3]; 3]| {
                let at = at.map(|v| Vec3::from_array(v.map(f32::from_bits)) + laps);
                Face { at, stands: Stands::Floor, blinds: false, own: false }
            };
            self.heights.as_ref().and_then(|h| h.ground_in(on_map)).into_iter().flatten().map(face)
        };
        cells.flat_map(of)
    }
}

/// The nearest point of `faces` straight ahead of `eye`.
pub fn seen(eye: &Eye, faces: &[Face]) -> Option<Seen> {
    let way = eye.ahead();
    let along = |f: &Face| {
        let [a, b, c] = f.at;
        let (ab, ac) = (b - a, c - a);
        let across = way.cross(ac);
        let of = ab.dot(across);
        if of.abs() < 1e-6 {
            return None;
        }
        let from = eye.at - a;
        let (u, turned) = (from.dot(across) / of, from.cross(ab));
        let (v, far) = (way.dot(turned) / of, ac.dot(turned) / of);
        (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (NEAR..FAR).contains(&far)).then_some(far)
    };
    let found = faces.iter().filter_map(|f| Some((along(f)?, f)));
    let (far, face) = found.min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some(Seen { at: eye.at + way * far, face: *face })
}

/// The colour of a face: green to stand on, red where one is stopped, yellow
/// where the camera is not, blue overhead; a mod's is paler.
fn colour(f: &Face) -> [u8; 3] {
    let c = match (f.stands, f.blinds) {
        (Stands::Floor, _) => [30, 170, 60],
        (Stands::Wall, true) => [210, 40, 40],
        (Stands::Wall, false) => [220, 180, 30],
        (Stands::Ceiling, _) => [60, 90, 220],
    };
    if f.own { c.map(|v| v / 2 + 110) } else { c }
}

/// `faces` over what is drawn, each with a rim.
pub(crate) fn drawn(faces: &[Face], eye: &Eye, to_screen: Mat4) -> Option<Cmd> {
    let mut verts = Vec::new();
    for f in faces {
        let [r, g, b] = colour(f);
        let middle = (f.at[0] + f.at[1] + f.at[2]) / 3.0;
        let [a, b_, c] = f.at;
        let round = a.distance(b_) + b_.distance(c) + c.distance(a);
        let off = (b_ - a).cross(c - a).normalize_or_zero();
        let lift = off * (eye.at - a).dot(off).signum() * LIFT;
        // The radius of the circle in it.
        let inside = (b_ - a).cross(c - a).length() / round.max(1e-3);
        let within = 1.0 - (RIM / inside.max(1e-3)).min(0.5);
        let inner = f.at.map(|v| middle + (v - middle) * within);
        let mut give = |at: [Vec3; 3], alpha: u8| {
            let at = at.map(|v| eye.at + (v + lift - eye.at) * NEARER);
            verts.extend(cut(at, eye).into_iter().flatten().map(|v| {
                let p = to_screen * v.extend(1.0);
                let s = p.xyz() / p.w;
                Vertex {
                    x: s.x,
                    y: s.y,
                    z: (s.z * DEPTH).max(0.0) as u32,
                    u: 0.0,
                    v: 0.0,
                    rgba: Rgba([r, g, b, alpha]),
                }
            }));
        };
        give(inner, 0x28);
        for k in 0..3 {
            let n = (k + 1) % 3;
            give([f.at[k], f.at[n], inner[n]], 0x70);
            give([f.at[k], inner[n], inner[k]], 0x70);
        }
    }
    let state = DrawState {
        blend: Some(Blend::MIX),
        alpha_test: AlphaTest::Off,
        depth: Depth { test: ZTest::Greater, write: false },
        texture: None,
        scissor: Scissor::FULL,
        fog: None,
    };
    (!verts.is_empty()).then_some(Cmd::Prim(Prim { kind: PrimKind::Triangles, gouraud: false, state, verts }))
}

/// What of a triangle is ahead of the eye: none, one or two of them.
fn cut(at: [Vec3; 3], eye: &Eye) -> Vec<[Vec3; 3]> {
    let way = eye.ahead();
    let far = at.map(|v| (v - eye.at).dot(way) - NEAR);
    let mut kept = Vec::with_capacity(4);
    for k in 0..3 {
        let n = (k + 1) % 3;
        if far[k] >= 0.0 {
            kept.push(at[k]);
        }
        if (far[k] >= 0.0) != (far[n] >= 0.0) {
            kept.push(at[k].lerp(at[n], far[k] / (far[k] - far[n])));
        }
    }
    (2..kept.len()).map(|k| [kept[0], kept[k - 1], kept[k]]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor(at: [[f32; 3]; 3]) -> Face {
        Face { at: at.map(Vec3::from_array), stands: Stands::Floor, blinds: false, own: false }
    }

    #[test]
    fn it_flies_the_way_it_looks() {
        let eye = Eye::between(Vec3::ZERO, Vec3::new(0.0, 100.0, 0.0));
        assert_eq!((eye.turn, eye.tilt, eye.ahead()), (0.0, 0.0, Vec3::Y));
        assert_eq!(eye.flown([10.0, 5.0, 2.0]).at, Vec3::new(5.0, 10.0, 2.0));
        // A quarter to the left it looks along -x, and its right is along y.
        let left = eye.turned([std::f32::consts::FRAC_PI_2, 0.0]).flown([10.0, 5.0, 0.0]);
        assert!(left.at.distance(Vec3::new(-10.0, 5.0, 0.0)) < 1e-3, "{}", left.at);
        let down = Eye::between(Vec3::new(3.0, 4.0, 500.0), Vec3::new(-97.0, 4.0, 400.0));
        assert!(down.ahead().distance(Vec3::new(-1.0, 0.0, -1.0).normalize()) < 1e-5);
        assert_eq!(eye.turned([0.0, 9.0]).tilt, Eye::TILT);
    }

    #[test]
    fn it_sees_the_nearest_from_either_side() {
        let low = floor([[-500.0, -500.0, 0.0], [500.0, -500.0, 0.0], [0.0, 500.0, 0.0]]);
        let high = Face { at: low.at.map(|v| v + Vec3::Z * 100.0), ..low };
        let from = |z: f32, to: f32| seen(&Eye::between(Vec3::new(1.0, 0.0, z), Vec3::new(1.0, 1.0, to)), &[low, high]);
        assert!((from(300.0, 0.0).unwrap().at.z - 100.0).abs() < 0.1);
        assert!(from(-200.0, 0.0).unwrap().at.z.abs() < 0.1);
        assert_eq!(from(300.0, 900.0), None);
    }

    #[test]
    fn what_is_behind_it_is_cut_off() {
        let eye = Eye::between(Vec3::ZERO, Vec3::Y);
        let all =
            |ys: [f32; 3]| cut([[0.0, ys[0], 0.0], [50.0, ys[1], 0.0], [0.0, ys[2], 50.0]].map(Vec3::from_array), &eye);
        assert_eq!(
            [[20.0; 3], [-20.0, 20.0, 20.0], [-20.0, -20.0, 20.0], [-20.0; 3]].map(|y| all(y).len()),
            [1, 2, 1, 0]
        );
        assert!(all([-20.0, 20.0, 20.0]).iter().flatten().all(|v| v.y >= NEAR - 1e-3));
    }

    #[test]
    fn it_is_beside_what_lies_over_the_edge() {
        let whole = Some([0.0f32, 0.0, 48_000.0, 48_000.0].map(f32::to_bits));
        let by = round(Vec3::new(47_900.0, 100.0, 5.0), Vec3::new(200.0, 47_000.0, 0.0), whole);
        assert_eq!(by, Vec3::new(-48_000.0, 48_000.0, 0.0));
        assert_eq!(round(Vec3::ONE, Vec3::new(200.0, 47_000.0, 0.0), None), Vec3::ZERO);
    }
}
