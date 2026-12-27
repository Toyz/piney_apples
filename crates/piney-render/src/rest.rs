//! Not the game's: a body at rest, the pose its artists put its bones into it
//! in. The disc has only its animations. But a skin's vertex that two bones
//! move is kept in the space of each, and at rest, only there, both have it
//! in one place: so each bone is turned from the one it is on until what
//! they share meets.

use std::collections::HashMap;

use glam::{DMat3, DMat4, DQuat, DVec3, Mat3, Mat4, Quat, Vec3};
use piney_data::model::Model;
use piney_data::scene::Transform;

use crate::assets::File;
use crate::figure::joint;

/// What of an animation's turn a bone keeps against its vertices, which may
/// all lie on one line.
const PULL: f64 = 3.0;
/// How often a bone is turned, each time from where the last one left it: so
/// the vertices have their way in the end where they do say something.
const TIMES: u32 = 8;
/// How much a joint that no animation moves counts for, and one that some do;
/// a vertex counts 1.
const FIXED: f64 = 1000.0;
const LOOSE: f64 = 0.3;
/// How far a joint that stays where it is may be found from there.
const STEADY: f32 = 0.25;

/// The vertices a bone shares with another, summed up: a fit asks no more of
/// them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Seam {
    pub with: usize,
    vertices: f64,
    /// Where they are in the bone's space, and in the other's.
    own: DVec3,
    there: DVec3,
    /// Each `there` by its `own`.
    both: DMat3,
}

/// What each of so many `bones` shares with others in `body`'s skin.
pub(crate) fn seams(body: &Model, bones: usize) -> Vec<Vec<Seam>> {
    let mut all: Vec<Vec<Seam>> = vec![Vec::new(); bones];
    for entries in body.mmats.iter().flat_map(|mm| &mm.skin) {
        for a in entries {
            for b in entries.iter().filter(|b| b.slot != a.slot && usize::from(b.slot) < bones) {
                let Some(of) = all.get_mut(usize::from(a.slot)) else { continue };
                let with = usize::from(b.slot);
                let at = of.iter().position(|s| s.with == with).unwrap_or_else(|| {
                    of.push(Seam { with, ..Seam::default() });
                    of.len() - 1
                });
                let [own, there] = [a, b].map(|e| body.body_position(e.position).as_dvec3());
                let seam = &mut of[at];
                seam.vertices += 1.0;
                seam.own += own;
                seam.there += there;
                seam.both += outer(own, there);
            }
        }
    }
    all
}

/// `b` by `a`: summed up, what most takes the one to the other.
fn outer(a: DVec3, b: DVec3) -> DMat3 {
    DMat3::from_cols(b * a.x, b * a.y, b * a.z)
}

/// The bones of body `model` of `file`, its clump's nodes in their order, in
/// the space the body itself is in; None for a model that does not bend.
pub(crate) fn rest(file: &File, model: u32) -> Option<Vec<Mat4>> {
    let body = file.models.get(&model).filter(|m| m.bends())?;
    let nodes = file.scene.clump_of(*file.scene.model_owner.get(&model)?)?;
    let at: HashMap<u32, usize> = nodes.iter().enumerate().map(|(i, &o)| (o, i)).collect();
    let on: Vec<Option<usize>> = nodes.iter().map(|o| at.get(file.scene.parent.get(o)?).copied()).collect();
    let first = file.scene.animes.iter().filter_map(|a| file.scene.anime_frame0(&file.ccs, a).ok());
    let first: Vec<HashMap<u32, Transform>> = first.collect();
    let placed: Vec<Placed> =
        nodes.iter().zip(&on).map(|(o, on)| Placed::of(first.iter().filter_map(|f| f.get(o)), on.is_none())).collect();
    let seams = seams(body, nodes.len());
    let mut rest: Vec<Option<DMat4>> = vec![None; nodes.len()];
    for i in crate::figure::in_order(&on) {
        let start = on[i].and_then(|p| rest[p]).unwrap_or(DMat4::IDENTITY) * placed[i].place.as_dmat4();
        let others = seams[i].iter().filter_map(|s| Some((s, rest[s.with]?)));
        rest[i] = Some(met(start, others, if placed[i].steady { FIXED } else { LOOSE }));
    }
    let rest: Vec<Mat4> = rest.into_iter().map(|b| Some(b?.as_mat4())).collect::<Option<_>>()?;
    let named = |part| nodes.iter().position(|&o| file.ccs.object_name(o).is_some_and(|n| joint(n) == part));
    let ahead = named("l thigh").zip(named("r thigh")).map_or(Mat4::IDENTITY, |(l, r)| ahead(rest[l], rest[r]));
    Some(rest.into_iter().map(|b| ahead * b).collect())
}

/// What turns a body whose thighs are so to face straight ahead or behind, as
/// it did, and puts it in the middle, for its author to mirror: its root says
/// nothing of it but how it stands in an animation.
fn ahead(left: Mat4, right: Mat4) -> Mat4 {
    let (left, right) = (left.w_axis.truncate(), right.w_axis.truncate());
    let across = (left - right).normalize_or(Vec3::X);
    let turn = Quat::from_rotation_arc(across, Vec3::X * across.x.signum());
    let middle = turn * (left + right) / 2.0;
    Mat4::from_rotation_translation(turn, Vec3::new(-middle.x, -middle.y, 0.0))
}

/// `start` turned and moved so that its vertices meet those of the bones it
/// shares them with, each there; its joint counts for so much.
pub(crate) fn met<'a>(start: DMat4, others: impl Iterator<Item = (&'a Seam, DMat4)>, counts: f64) -> DMat4 {
    let (linear, joint) = (DMat3::from_mat4(start), start.w_axis.truncate());
    let (mut sum, mut from, mut to, mut all) = (counts, DVec3::ZERO, joint * counts, DMat3::ZERO);
    for (s, there) in others {
        let (turned, at) = (DMat3::from_mat4(there), there.w_axis.truncate());
        sum += s.vertices;
        from += linear * s.own;
        to += turned * s.there + at * s.vertices;
        all += (turned * s.both + outer(s.own, at)) * linear.transpose();
    }
    if sum == counts {
        return start;
    }
    // Each as it is from the middle of them all.
    let (from, to) = (from / sum, to / sum);
    let all = all - outer(from, to) * sum;
    let turn = (0..TIMES).fold(DQuat::IDENTITY, |turn, _| {
        let so_far = DMat3::from_quat(turn);
        // `so_far` as what the turn is held to, in place of none at all.
        nearest_turn(all + so_far * PULL)
    });
    DMat4::from_mat3_translation(DMat3::from_quat(turn) * linear, to - turn * from)
}

/// The turn that is most of `m`: Horn's quaternion, the axis of the largest
/// value of a symmetric matrix of 4 by 4, by Jacobi's rotations.
fn nearest_turn(m: DMat3) -> DQuat {
    // `m` takes what is turned to where it goes: its entry of row r, column c.
    let s = |c: usize, r: usize| m.col(c)[r];
    let mut n = [
        [s(0, 0) + s(1, 1) + s(2, 2), s(1, 2) - s(2, 1), s(2, 0) - s(0, 2), s(0, 1) - s(1, 0)],
        [0.0, s(0, 0) - s(1, 1) - s(2, 2), s(0, 1) + s(1, 0), s(2, 0) + s(0, 2)],
        [0.0, 0.0, -s(0, 0) + s(1, 1) - s(2, 2), s(1, 2) + s(2, 1)],
        [0.0, 0.0, 0.0, -s(0, 0) - s(1, 1) + s(2, 2)],
    ];
    for r in 0..4 {
        for c in 0..r {
            n[r][c] = n[c][r];
        }
    }
    let mut v = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
    for _ in 0..32 {
        let off: f64 = (0..4).flat_map(|r| (0..r).map(move |c| (r, c))).map(|(r, c)| n[r][c].abs()).sum();
        let whole: f64 = (0..4).map(|i| n[i][i].abs()).sum();
        if off <= whole * 1e-15 {
            break;
        }
        for p in 0..3 {
            for q in p + 1..4 {
                turned_out(&mut n, &mut v, p, q);
            }
        }
    }
    let k = (0..4).max_by(|&a, &b| n[a][a].total_cmp(&n[b][b])).unwrap_or(0);
    DQuat::from_xyzw(v[1][k], v[2][k], v[3][k], v[0][k]).normalize()
}

/// One of Jacobi's rotations: `n`'s entry at `p`, `q` made 0, and `v` turned
/// with it.
fn turned_out(n: &mut [[f64; 4]; 4], v: &mut [[f64; 4]; 4], p: usize, q: usize) {
    if n[p][q] == 0.0 {
        return;
    }
    let half = (n[q][q] - n[p][p]) / (2.0 * n[p][q]);
    let t = half.signum() / (half.abs() + (half * half + 1.0).sqrt());
    let c = 1.0 / (t * t + 1.0).sqrt();
    let s = t * c;
    for row in n.iter_mut() {
        (row[p], row[q]) = (c * row[p] - s * row[q], s * row[p] + c * row[q]);
    }
    for k in 0..4 {
        (n[p][k], n[q][k]) = (c * n[p][k] - s * n[q][k], s * n[p][k] + c * n[q][k]);
    }
    for row in v.iter_mut() {
        (row[p], row[q]) = (c * row[p] - s * row[q], s * row[p] + c * row[q]);
    }
}

/// Where the animations begin a bone on the one it is on.
struct Placed {
    /// As one of them has it.
    place: Mat4,
    /// Its joint is in the same place in them all.
    steady: bool,
}

impl Placed {
    /// Of all the animations' the one most like the others; or, where a bone
    /// goes on from the end of the one it is on, the one bent least: nothing
    /// better is known of a finger or a tail no vertex says anything of.
    fn of<'a>(all: impl Iterator<Item = &'a Transform>, root: bool) -> Placed {
        let all: Vec<Mat4> = all.map(Transform::matrix).collect();
        let turns: Vec<Quat> = all.iter().map(|m| turn_of(*m)).collect();
        let middle = |k: usize| {
            let mut at: Vec<f32> = all.iter().map(|m| m.w_axis[k]).collect();
            at.sort_by(f32::total_cmp);
            at.get(at.len() / 2).copied().unwrap_or(0.0)
        };
        let joint = Vec3::new(middle(0), middle(1), middle(2));
        let goes_on = !root && joint.x > 1.0 && joint.x > 2.0 * joint.y.abs().max(joint.z.abs());
        let far = |i: usize| match goes_on {
            true => turns[i].angle_between(Quat::IDENTITY),
            false => turns.iter().map(|t| turns[i].angle_between(*t)).sum(),
        };
        let best = (0..all.len()).map(|i| (far(i), i)).min_by(|a, b| a.0.total_cmp(&b.0));
        Placed {
            place: best.map_or(Mat4::IDENTITY, |(_, i)| all[i]),
            steady: all.iter().all(|m| (m.w_axis.truncate() - joint).abs().max_element() < STEADY),
        }
    }
}

/// The turn in `m`, whatever else it does.
pub(crate) fn turn_of(m: Mat4) -> Quat {
    let m = Mat3::from_mat4(m);
    let axis = |a: Vec3| a.normalize_or_zero();
    // One that mirrors has a turn once an axis of it is the other way.
    let sign = if m.determinant() < 0.0 { -1.0 } else { 1.0 };
    Quat::from_mat3(&Mat3::from_cols(axis(m.x_axis) * sign, axis(m.y_axis), axis(m.z_axis))).normalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_turn_of_a_matrix_is_found() {
        for (axis, angle) in [(DVec3::X, 0.4), (DVec3::new(1.0, 2.0, -3.0), 2.9), (DVec3::Y, 3.1), (DVec3::Z, 0.0)] {
            let turn = DQuat::from_axis_angle(axis.normalize(), angle);
            // Turned and drawn out: the turn is what is left.
            let long = DMat3::from_diagonal(DVec3::new(5.0, 2.0, 0.5));
            let found = nearest_turn(DMat3::from_quat(turn) * long);
            assert!(found.dot(turn).abs() > 1.0 - 1e-12, "{axis} {angle}: {found}");
        }
    }

    #[test]
    fn a_body_faces_straight_ahead() {
        for (degrees, is) in [(-51.5, 0.0), (43.0, 0.0), (179.0, 180.0), (-163.0, 180.0)] {
            let stands = Mat4::from_rotation_translation(
                Quat::from_rotation_z(f32::to_radians(degrees)) * Quat::from_rotation_y(0.05),
                Vec3::new(4.0, -7.0, 80.0),
            );
            let thigh = |x: f32| stands * Mat4::from_translation(Vec3::new(x, 1.0, -3.0));
            let ahead = ahead(thigh(9.0), thigh(-9.0));
            let [left, right] = [9.0, -9.0].map(|x| (ahead * thigh(x)).w_axis.truncate());
            let side = f32::cos(f32::to_radians(is)) * 9.0;
            assert!((left - Vec3::new(side, 0.0, left.z)).length() < 1e-3, "{degrees}: {left}");
            assert!((right - Vec3::new(-side, 0.0, left.z)).length() < 1e-3, "{degrees}: {right}");
        }
    }

    /// A bone turned in an animation comes back to where its vertices meet.
    #[test]
    fn a_bone_is_where_its_vertices_meet() {
        let joint = DVec3::new(3.0, 0.0, 1.0);
        let is = DMat4::from_rotation_translation(DQuat::from_rotation_y(0.6), joint);
        let start = DMat4::from_rotation_translation(DQuat::from_euler(glam::EulerRot::XYZ, 0.2, 1.0, -0.7), joint);
        let there = DMat4::from_rotation_translation(DQuat::from_rotation_x(-1.1), DVec3::new(0.0, 8.0, -2.0));
        let own = [[0.0, 9.0, 0.0], [0.0, -9.0, 2.0], [4.0, 0.0, 9.0], [2.0, 1.0, -9.0]].map(DVec3::from);
        let mut seam = Seam::default();
        for v in own {
            let other = there.inverse().transform_point3(is.transform_point3(v));
            seam.vertices += 1.0;
            seam.own += v;
            seam.there += other;
            seam.both += outer(v, other);
        }
        let found = met(start, [(&seam, there)].into_iter(), FIXED);
        for v in own {
            assert!((found.transform_point3(v) - is.transform_point3(v)).length() < 0.15, "{found} {is}");
        }
        assert_eq!(met(start, [].into_iter(), FIXED), start);
    }
}
