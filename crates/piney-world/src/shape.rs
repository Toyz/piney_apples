//! Not the game's: a mod's model as ground, stairs and walls
//! (docs/port/spots.md, "Solid by its shape"). Its triangles are asked as
//! those of a scene file's Hit chunk are ([`crate::hit`]).

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use glam::{IVec2, Vec2, Vec3};
use piney_data::keyed::{Keyed, Source};
use piney_data::volume::Volume;
use piney_data::vu0::{invers, pos_rot_zyx};
use piney_data::{Error, Result};
use piney_rules::ground::{Gap, Ground, Kind};

use crate::chara::char::SHADED;
use crate::ee::{F, V4, le, lt};
use crate::hit::{CAMERA_MASK, FLOOR, HitKey, HitModel, HitPolys, Polygon, set_hit_data};

/// The most triangles of a model that is solid. The game's largest town has
/// about 1,000, and all of Lia Fail as it is drawn 5,000.
pub const MOST: usize = 8192;

/// A triangle in the game's units and axes, its front where it is seen
/// counter-clockwise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub at: [Vec3; 3],
    pub ground: Ground,
}

/// What of a model is solid.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Solids {
    pub faces: Vec<Face>,
    /// Nobody goes over the edges of its floors where they end over nothing:
    /// a wall that is not seen stands there.
    pub fenced: bool,
    /// But not where one of these is.
    pub gaps: Vec<Gap>,
}

impl From<Vec<Face>> for Solids {
    fn from(faces: Vec<Face>) -> Solids {
        Solids { faces, fenced: false, gaps: Vec::new() }
    }
}

/// The type's bits as the game's own grounds have them.
fn bits(kind: Kind) -> u32 {
    match kind {
        Kind::Stone => 0x60_6060,
        Kind::Grass => 0x00_c000,
        Kind::Earth => 0x00_6040,
        Kind::Sand => 0x90_b0c0,
        Kind::Snow => 0xe0_e0e0,
        Kind::Wood => 0x70_c0e0,
    }
}

/// The attribute a town's polygon of `ground` and of `class` has: every
/// character's masks and the camera's, and of a floor its type.
fn attribute(ground: Ground, class: u32) -> u32 {
    let of = if class == FLOOR { bits(ground.kind) | 0x0f0f } else { 0xe0_0fef };
    let shade = if ground.shade && class == FLOOR { SHADED } else { 0 };
    (of | shade) & if ground.rail { !CAMERA_MASK } else { !0 }
}

/// What is solid of the model a mod calls so, from its own files or the disc's.
pub type Read = dyn Fn(&str, &Source) -> std::result::Result<Solids, String> + Send + Sync;

static READ: OnceLock<Box<Read>> = OnceLock::new();

/// `read` is asked for every model that is to be solid from now on; the first
/// to be set holds.
pub fn read_by(read: impl Fn(&str, &Source) -> std::result::Result<Solids, String> + Send + Sync + 'static) {
    let _ = READ.set(Box::new(read));
}

/// The polygons of `name` in `size` percent of what it was made.
pub(crate) fn polygons(from: &Source, volume: Volume, name: &str, size: i32) -> Result<HitPolys> {
    let read = READ.get().ok_or_else(|| "nothing reads the mods' models".to_string());
    let made = read.and_then(|read| read(name, from)).and_then(|made| solid(volume, &made, size));
    made.map_err(|why| Error::Format(format!("the model {name}: {why}")))
}

fn solid(volume: Volume, Solids { faces, fenced, gaps }: &Solids, size: i32) -> std::result::Result<HitPolys, String> {
    if faces.len() > MOST {
        return Err(format!("it has {} triangles, and {MOST} are the most that can be solid", faces.len()));
    }
    let faces = faces.iter().map(|f| Face { at: f.at.map(|p| p * size as f32 / 100.0), ..*f });
    let (faces, mut made): (Vec<Face>, Vec<Polygon>) =
        faces.filter_map(|f| polygon(volume, &f).map(|made| (f, made))).unzip();
    if made.is_empty() {
        return Err("it has no triangle to be solid".into());
    }
    if *fenced {
        let floors: Vec<_> = faces.iter().zip(&made).filter(|(_, m)| m.att & FLOOR != 0).map(|(f, _)| f.at).collect();
        // The camera is not kept in by what is not seen.
        let ground = Ground { rail: true, ..Ground::default() };
        let gaps: Vec<_> = gaps.iter().map(|gap| gap.sized(size)).collect();
        made.extend(fence(&floors, &gaps).into_iter().filter_map(|at| polygon(volume, &Face { at, ground })));
    }
    Ok(made.into())
}

/// How high a fence is.
const FENCE: f32 = 300.0;
/// How much over one's feet a floor may be to be landed on.
const STEP: f32 = 105.0;
/// An edge is gone along in pieces of no more than twice this, and looked over
/// so far out.
const PIECE: f32 = 25.0;
const OVER: f32 = 4.0;

/// The walls, their fronts inwards, where one of `floors` ends and nobody who
/// goes on would land on another, `gaps` left out. Under a floor, a bridge's,
/// one ends there: it is in nobody's way on that.
fn fence(floors: &[[Vec3; 3]], gaps: &[Gap]) -> Vec<[Vec3; 3]> {
    let key = |p: Vec3| p.round().as_ivec3();
    let edges = || floors.iter().flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)]);
    let shared: HashSet<_> = edges().map(|(p, q)| (key(p), key(q))).collect();
    let below = Floors::of(floors);
    let mut fence = Vec::new();
    for (p, q) in edges().filter(|&(p, q)| !shared.contains(&(key(q), key(p)))) {
        // The floor is to the left of its edge.
        let Some(out) = (-(q - p).truncate().perp()).try_normalize() else { continue };
        let n = ((q - p).length() / PIECE).floor().max(1.0) as usize;
        let along = |k: f32| p.lerp(q, k / n as f32);
        let ends = |k: usize| {
            let [from, at, to] = [0.0, 0.5, 1.0].map(|on| along(k as f32 + on));
            let open = !below.lands(at + (out * OVER).extend(0.0)) && !gaps.iter().any(|gap| gap.has(at.x, at.y));
            open.then(|| (k, [from, at, to].map(|p| below.over(p)).into_iter().fold(FENCE, f32::min)))
        };
        let open: Vec<(usize, f32)> = (0..n).filter_map(ends).collect();
        for run in open.chunk_by(|a, b| a.0 + 1 == b.0 && a.1 == b.1) {
            let (from, high) = run[0];
            let (a, b, up) = (along(from as f32), along((from + run.len()) as f32), Vec3::Z * high);
            fence.extend([[a, a + up, b + up], [a, b + up, b]]);
        }
    }
    fence
}

/// Floors by where they are, seen from above.
struct Floors<'a> {
    all: &'a [[Vec3; 3]],
    /// Those in each square of a side of `side`.
    squares: HashMap<IVec2, Vec<usize>>,
    side: f32,
}

impl Floors<'_> {
    fn of(all: &[[Vec3; 3]]) -> Floors<'_> {
        let ends = |f: &[Vec3; 3]| {
            let [a, b, c] = f.map(Vec3::truncate);
            (a.min(b).min(c), a.max(b).max(c))
        };
        let whole = all.iter().map(ends).reduce(|(a, b), (c, d)| (a.min(c), b.max(d)));
        // Some 64 squares to the longer side of it all.
        let side = whole.map_or(1.0, |(min, max)| ((max - min).max_element() / 64.0).max(1.0));
        let mut squares: HashMap<IVec2, Vec<usize>> = HashMap::new();
        for (i, floor) in all.iter().enumerate() {
            let (min, max) = ends(floor);
            let [min, max] = [min, max].map(|p| square(p, side));
            for (x, y) in (min.x..=max.x).flat_map(|x| (min.y..=max.y).map(move |y| (x, y))) {
                squares.entry(IVec2::new(x, y)).or_default().push(i);
            }
        }
        Floors { all, squares, side }
    }

    /// Whether one lands on any at `p`: from 105 above to 1000 below, as
    /// [`crate::hit::Hits::land`] has it.
    fn lands(&self, p: Vec3) -> bool {
        self.at(p.truncate()).any(|z| (p.z - 1000.0..=p.z + STEP).contains(&z))
    }

    /// How far over `p` the next is that is no step up from there.
    fn over(&self, p: Vec3) -> f32 {
        self.at(p.truncate()).map(|z| z - p.z).filter(|&up| up > STEP).fold(f32::INFINITY, f32::min)
    }

    /// How high those at `p` are there.
    fn at(&self, p: Vec2) -> impl Iterator<Item = f32> {
        let here = self.squares.get(&square(p, self.side)).into_iter().flatten();
        here.filter_map(move |&i| height(&self.all[i], p))
    }
}

fn square(p: Vec2, side: f32) -> IVec2 {
    (p / side).floor().as_ivec2()
}

/// How high the floor `f` is at `p`; None beside it.
fn height(f: &[Vec3; 3], p: Vec2) -> Option<f32> {
    let [a, b, c] = *f;
    let inside = |a: Vec3, b: Vec3| (b - a).truncate().perp_dot(p - a.truncate()) >= -1e-3;
    let up = (b - a).cross(c - a);
    (inside(a, b) && inside(b, c) && inside(c, a)).then(|| a.z - up.truncate().dot(p - a.truncate()) / up.z)
}

/// `face` as a polygon; None for one with no area.
fn polygon(volume: Volume, face: &Face) -> Option<Polygon> {
    let at = face.at;
    if (at[1] - at[0]).cross(at[2] - at[0]).length() < 1e-2 {
        return None;
    }
    // The EE has no use for a zero's sign.
    let mut made = set_hit_data(volume, at.map(|p| p.to_array().map(|c| (c + 0.0).to_bits())), 0);
    made.att |= attribute(face.ground, made.att);
    Some(made)
}

/// The model `name` in `size` percent, solid where a thing at `pos` that looks
/// to `dirc` is drawn, under the key `id` of who stands there.
pub(crate) fn stands(from: &Source, name: &str, size: i32, at: [V4; 2], id: u32) -> Result<HitModel> {
    let key = HitKey::Shape { volume: from.volume, name: name.to_string(), size };
    let polys = Keyed::made_by(key, |_| polygons(from, from.volume, name, size))?;
    Ok(placed(polys, at, id))
}

fn placed(polys: Keyed<HitPolys>, [pos, dirc]: [V4; 2], id: u32) -> HitModel {
    let of = |k: usize, pick: fn(F, F) -> bool, ends: fn(&Polygon) -> [F; 3]| {
        let all = polys.iter().map(|p| ends(p)[k]);
        all.reduce(|a, b| if pick(b, a) { b } else { a }).unwrap_or_default()
    };
    let min = std::array::from_fn(|k| of(k, lt, |p| p.min));
    let max = std::array::from_fn(|k| of(k, |b, a| !le(b, a), |p| p.max));
    let rm = pos_rot_zyx(pos, [dirc[0], dirc[1], dirc[2], 0]);
    HitModel { object: 0, parent: 0, min, max, polys, rm, im: invers(&rm), kind: 1, id }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hit::{CEILING, Hits, LAND_MASK, WALL, WALL_MASK};
    use crate::{ee, hit};

    /// A floor 400 across and 100 up, a wall over its far edge that looks to
    /// -y, and what is no triangle.
    fn stage() -> Solids {
        let v = Vec3::new;
        let face = |at, name| Face { at, ground: Ground::named(name).unwrap() };
        let [a, b, c, d] = [v(-200., -200., 100.), v(200., -200., 100.), v(200., 200., 100.), v(-200., 200., 100.)];
        let up = Vec3::Z * 300.0;
        let faces = vec![
            face([a, b, c], "wood"),
            face([a, c, d], "Wood.001"),
            face([d, c, c + up], "rail"),
            face([d, c + up, d + up], ""),
            face([a, a, b], ""),
        ];
        faces.into()
    }

    fn at(x: f32, y: f32, z: f32) -> V4 {
        [ee::k(x), ee::k(y), ee::k(z), ee::ONE]
    }

    fn hits(turn: f32, pos: V4, size: i32) -> Hits {
        let dirc = [0, 0, turn.to_radians().to_bits(), ee::ONE];
        let key = HitKey::Shape { volume: Volume::Inf, name: "stage".into(), size };
        let own = vec![placed(Keyed::with(key, solid(Volume::Inf, &stage(), size).unwrap()), [pos, dirc], 7)];
        Hits { own, ..Hits::new(Volume::Inf, Vec::new()) }
    }

    #[test]
    fn a_ground_has_the_bits_the_towns_have() {
        let wood = Ground { kind: Kind::Wood, ..Ground::default() };
        assert_eq!(attribute(Ground::default(), FLOOR), 0x0060_6f6f);
        assert_eq!(attribute(wood, FLOOR), 0x0070_cfef);
        let rail = Ground { rail: true, shade: true, ..wood };
        assert_eq!([attribute(rail, WALL), attribute(wood, CEILING)], [0x00e0_0feb, 0x00e0_0fef]);
    }

    /// The floor at `x`, `y` for one who stands `z` high, to a hundredth.
    fn floor(h: &mut Hits, [x, y, z]: [f32; 3]) -> f32 {
        (ee::f(h.land(at(x, y, z), LAND_MASK)) * 100.0).round() / 100.0
    }

    #[test]
    fn one_stands_on_it_and_walks_against_it() {
        // Turned a quarter: its wall, over +y as it is made, is over -x.
        for (turn, wall) in [(0.0, [0.0, 170.0]), (90.0, [-170.0, 0.0])] {
            let mut h = hits(turn, at(1000.0, 0.0, 20.0), 100);
            assert_eq!(floor(&mut h, [1000.0, 0.0, 60.0]), 120.0);
            assert_eq!(h.nearest.att, FLOOR | 0x0070_cfef);
            // Beside it, and under it by more than one steps up.
            assert_eq!(floor(&mut h, [1300.0, 0.0, 60.0]), 60.0);
            assert_eq!(floor(&mut h, [1000.0, 0.0, 10.0]), 10.0);
            let mut off = [0; 4];
            let [x, y] = wall;
            let near = h.sphere(&mut off, at(1000.0 + x, y, 215.0), ee::k(45.0), WALL_MASK, 1, false);
            assert!((ee::f(near.expect("the wall")) - 30.0).abs() < 0.01);
            let pushed = off.map(ee::f);
            assert!((pushed[0] + x / 170.0 * 15.0).abs() < 0.01 && (pushed[1] + y / 170.0 * 15.0).abs() < 0.01);
        }
    }

    /// What ends under 50 over one's feet is a step, and in nobody's way.
    #[test]
    fn a_step_is_no_wall() {
        let half = |z| [Vec3::new(-200.0, 0.0, 0.0), Vec3::new(200.0, 0.0, 0.0), Vec3::new(0.0, 0.0, z)];
        for (high, stops) in [(48.0, false), (60.0, true)] {
            let faces = [Face { at: half(high), ground: Ground::default() }];
            let key = HitKey::Shape { volume: Volume::Inf, name: "step".into(), size: 100 };
            let step = Keyed::with(key, solid(Volume::Inf, &faces.to_vec().into(), 100).unwrap());
            let mut h =
                Hits { own: vec![placed(step, [at(0.0, 0.0, 0.0), ee::VF0], 7)], ..Hits::new(Volume::Inf, Vec::new()) };
            let body = h.sphere(&mut [0; 4], at(0.0, -5.0, 95.0), ee::k(45.0), WALL_MASK, 1, false);
            assert_eq!(body.is_some(), stops, "{high} high");
        }
    }

    #[test]
    fn it_is_as_large_as_it_is_put() {
        let mut h = hits(0.0, at(0.0, 0.0, 0.0), 50);
        assert_eq!(floor(&mut h, [90.0, 90.0, 0.0]), 50.0);
        assert_eq!(floor(&mut h, [110.0, 0.0, 0.0]), 0.0);
        assert!(solid(Volume::Inf, &stage().faces[4..].to_vec().into(), 100).is_err());
        let many = vec![stage().faces[0]; MOST + 1];
        assert!(solid(Volume::Inf, &many.into(), 100).unwrap_err().starts_with("it has 8193 triangles"));
    }

    /// Two floors with a step of 50 between them and a third far under a part of
    /// the upper one's edge: a fence is where there is none to land on.
    #[test]
    fn a_fence_is_where_a_floor_ends_over_nothing() {
        let floor = |[x0, y0]: [f32; 2], [x1, y1]: [f32; 2], z: f32| {
            let [a, b, c, d] = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| Vec3::new(x, y, z));
            [[a, b, c], [a, c, d]]
        };
        let low = floor([0., 0.], [200., 100.], 0.0);
        let high = floor([0., 100.], [200., 200.], 50.0);
        let under = floor([200., 150.], [400., 300.], -900.0);
        let floors = [low, high, under].concat();
        let made = fence(&floors, &[]);
        // The walls whose every corner is over `p` to `q` or beyond it.
        let on = |at: &[Vec3; 3], [p, q]: [[f32; 2]; 2]| {
            at.iter().all(|v| {
                let [p, q] = [p, q].map(|[x, y]| Vec2::new(x, y));
                (q - p).perp_dot(v.truncate() - p).abs() < 1.0 && (q - p).dot(v.truncate() - p) >= -1.0
            })
        };
        let wide = |edge| {
            let xs = made.iter().filter(|at| on(at, edge)).flatten().map(|v| v.x.hypot(v.y));
            xs.fold(None, |m: Option<[f32; 2]>, x| Some(m.map_or([x; 2], |[a, b]| [a.min(x), b.max(x)])))
        };
        assert_eq!(wide([[0., 0.], [200., 0.]]), Some([0., 200.]), "the lower one's near edge");
        assert!(wide([[0., 100.], [200., 100.]]).is_none(), "the step, up as well as down");
        // Over the third one there is none: only from 100 to 150 along x = 200.
        let side = made.iter().filter(|at| at[0].z > 0.0 && on(at, [[200., 100.], [200., 200.]]));
        let side: Vec<_> = side.collect();
        assert_eq!(side.len(), 2);
        assert!(side.iter().flat_map(|at| at.iter()).all(|v| (100.0..=150.0).contains(&v.y)));
        for at in &made {
            let front = (at[1] - at[0]).cross(at[2] - at[0]).normalize();
            assert!(front.z.abs() < 1e-3);
            let middle = (at[0] + at[1] + at[2]) / 3.0;
            let inside = |p: Vec2| floors.iter().any(|f| height(f, p).is_some());
            assert!(inside(middle.truncate() + front.truncate() * 5.0), "{at:?} looks outwards");
        }

        // With a gap at a corner the wall ends short of that.
        let short = fence(&floors, &[Gap { x: 200, y: 150, within: 30 }]);
        let side: Vec<_> = short.iter().filter(|at| at[0].z > 0.0 && on(at, [[200., 100.], [200., 200.]])).collect();
        assert_eq!(side.len(), 2);
        assert!(side.iter().flat_map(|at| at.iter()).all(|v| (100.0..=125.0).contains(&v.y)), "{side:?}");

        // One who goes against it stays; the camera does not feel it.
        let faces: Vec<_> = floors.iter().map(|&at| Face { at, ground: Ground::default() }).collect();
        let fenced = Solids { fenced: true, ..faces.into() };
        for (made, holds) in [(fenced.clone(), true), (fenced.faces.into(), false)] {
            let key = HitKey::Shape { volume: Volume::Inf, name: format!("fence {holds}"), size: 100 };
            let polys = Keyed::with(key, solid(Volume::Inf, &made, 100).unwrap());
            let own = vec![placed(polys, [at(0.0, 0.0, 0.0), ee::VF0], 7)];
            let mut h = Hits { own, ..Hits::new(Volume::Inf, Vec::new()) };
            let near = h.sphere(&mut [0; 4], at(100.0, 20.0, 95.0), ee::k(45.0), WALL_MASK, 1, false);
            assert_eq!(near.is_some(), holds);
            let camera = h.sphere(&mut [0; 4], at(100.0, 20.0, 95.0), ee::k(45.0), CAMERA_MASK, 1, false);
            assert!(camera.is_none());
        }
    }

    /// A bridge 150 over the end of a floor: the fence there is no higher, and
    /// who goes over the bridge does not feel it.
    #[test]
    fn a_fence_ends_under_a_bridge() {
        let floor = |[x0, y0]: [f32; 2], [x1, y1]: [f32; 2], z: f32| {
            let [a, b, c, d] = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| Vec3::new(x, y, z));
            [[a, b, c], [a, c, d]]
        };
        let floors = [floor([-400., 0.], [400., 400.], 0.0), floor([-100., -400.], [100., 400.], 150.0)].concat();
        let edge = |v: &Vec3| v.y == 0.0;
        let walls: Vec<_> = fence(&floors, &[]).into_iter().filter(|at| at.iter().all(edge)).collect();
        let high = |x: f32| {
            let over = walls.iter().filter(|at| at.iter().any(|v| v.x <= x) && at.iter().any(|v| v.x >= x));
            over.flatten().map(|v| v.z).fold(0.0, f32::max)
        };
        assert_eq!([-300.0, 10.0, 300.0].map(high), [300.0, 150.0, 300.0]);

        let faces = floors.iter().map(|&at| Face { at, ground: Ground::default() }).collect::<Vec<_>>();
        let made = solid(Volume::Inf, &Solids { fenced: true, ..faces.into() }, 100).unwrap();
        let key = HitKey::Shape { volume: Volume::Inf, name: "bridge".into(), size: 100 };
        let own = vec![placed(Keyed::with(key, made), [at(0.0, 0.0, 0.0), ee::VF0], 7)];
        let mut h = Hits { own, ..Hits::new(Volume::Inf, Vec::new()) };
        let mut stops =
            |z: f32| h.sphere(&mut [0; 4], at(0.0, 20.0, z + 95.0), ee::k(72.0), WALL_MASK, 1, false).is_some();
        assert_eq!([0.0, 150.0].map(&mut stops), [true, false]);
    }

    /// Over a field's edge it is there from either side, and where the ground
    /// is higher than its floor one stands on the ground.
    #[test]
    fn a_field_goes_round_it() {
        let field = |z| Hits {
            bounds: Some([0.0, 0.0, 48000.0, 48000.0].map(ee::k)),
            area: 1,
            heights: Some(hit::Heights::Flat),
            ..hits(0.0, at(0.0, 0.0, z), 100)
        };
        let mut h = field(0.0);
        assert_eq!(floor(&mut h, [47_900.0, 47_900.0, 50.0]), 100.0);
        assert_eq!(floor(&mut h, [100.0, 47_900.0, 50.0]), 100.0);
        assert!(h.nearest.own);
        let mut h = field(-150.0);
        assert_eq!(floor(&mut h, [100.0, 100.0, 0.0]), 0.0);
        assert!(!h.nearest.own);
    }
}
