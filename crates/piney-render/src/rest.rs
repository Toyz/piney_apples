//! Not the game's: a body at rest, the pose its artists put its bones into it
//! in. The disc has only its animations. But a skin's vertex that two bones
//! move is kept in the space of each, and at rest, only there, both have it
//! in one place: so each bone is turned from the one it is on until what
//! they share meets.

use std::collections::HashMap;

use glam::{DMat3, DVec3, Mat3, Mat4, Quat, Vec3};
use piney_data::scene::Transform;

use crate::assets::File;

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

/// A vertex a bone shares with another: where it is in the space of each.
struct Shared {
    own: Vec3,
    with: usize,
    there: Vec3,
}

/// The bones of body `model` of `file`, its clump's nodes in their order, in
/// the space the body itself is in; None for a model that does not bend.
pub(crate) fn rest(file: &File, model: u32) -> Option<Vec<Mat4>> {
    let body = file.models.get(&model).filter(|m| m.bends())?;
    let nodes = file.scene.clump_of(*file.scene.model_owner.get(&model)?)?;
    let at: HashMap<u32, usize> = nodes.iter().enumerate().map(|(i, &o)| (o, i)).collect();
    let on: Vec<Option<usize>> = nodes.iter().map(|o| at.get(file.scene.parent.get(o)?).copied()).collect();
    let mut shared: Vec<Vec<Shared>> = nodes.iter().map(|_| Vec::new()).collect();
    for entries in body.mmats.iter().flat_map(|mm| &mm.skin) {
        for a in entries {
            for b in entries.iter().filter(|b| b.slot != a.slot && usize::from(b.slot) < nodes.len()) {
                let Some(of) = shared.get_mut(usize::from(a.slot)) else { continue };
                let place = |e: &piney_data::model::SkinEntry| body.body_position(e.position);
                of.push(Shared { own: place(a), with: b.slot.into(), there: place(b) });
            }
        }
    }
    let first = file.scene.animes.iter().filter_map(|a| file.scene.anime_frame0(&file.ccs, a).ok());
    let first: Vec<HashMap<u32, Transform>> = first.collect();
    let placed: Vec<Placed> =
        nodes.iter().zip(&on).map(|(o, on)| Placed::of(first.iter().filter_map(|f| f.get(o)), on.is_none())).collect();
    let mut rest: Vec<Option<Mat4>> = vec![None; nodes.len()];
    for i in crate::figure::in_order(&on) {
        let start = on[i].and_then(|p| rest[p]).unwrap_or(Mat4::IDENTITY) * placed[i].place;
        let pairs = shared[i].iter().filter_map(|s| {
            let other = rest[s.with]?;
            Some((start.transform_vector3(s.own).as_dvec3(), other.transform_point3(s.there).as_dvec3()))
        });
        let joint = start.w_axis.truncate().as_dvec3();
        rest[i] = Some(met(start, &pairs.collect::<Vec<_>>(), joint, if placed[i].steady { FIXED } else { LOOSE }));
    }
    rest.into_iter().collect()
}

/// `start` turned and moved so that its vertices, from its joint on, meet
/// where they are to be; the `joint` counts for so much.
fn met(start: Mat4, pairs: &[(DVec3, DVec3)], joint: DVec3, counts: f64) -> Mat4 {
    if pairs.is_empty() {
        return start;
    }
    let sum = pairs.len() as f64 + counts;
    let (from, to) = pairs.iter().fold((DVec3::ZERO, joint * counts), |(f, t), p| (f + p.0, t + p.1));
    let (from, to) = (from / sum, to / sum);
    let outer = |a: DVec3, b: DVec3| DMat3::from_cols(b * a.x, b * a.y, b * a.z);
    let all = pairs.iter().fold(outer(-from, joint - to) * counts, |m, p| m + outer(p.0 - from, p.1 - to));
    let turn = (0..TIMES).fold(glam::DQuat::IDENTITY, |turn, _| {
        let so_far = DMat3::from_quat(turn);
        // `so_far` as what the turn is held to, in place of none at all.
        nearest_turn(all + so_far * PULL)
    });
    let moved = (to - turn * from).as_vec3();
    let turn = Mat3::from_quat(turn.as_quat().normalize());
    let linear = turn * Mat3::from_mat4(start);
    Mat4::from_mat3_translation(linear, moved)
}

/// The turn that is most of `m`: Horn's quaternion, the axis of the largest
/// value of a symmetric matrix of 4 by 4, by Jacobi's rotations.
fn nearest_turn(m: DMat3) -> glam::DQuat {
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
    glam::DQuat::from_xyzw(v[1][k], v[2][k], v[3][k], v[0][k]).normalize()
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
            let turn = glam::DQuat::from_axis_angle(axis.normalize(), angle);
            // Turned and drawn out: the turn is what is left.
            let long = DMat3::from_diagonal(DVec3::new(5.0, 2.0, 0.5));
            let found = nearest_turn(DMat3::from_quat(turn) * long);
            assert!(found.dot(turn).abs() > 1.0 - 1e-12, "{axis} {angle}: {found}");
        }
    }

    /// A bone turned in an animation comes back to where its vertices meet.
    #[test]
    fn a_bone_is_where_its_vertices_meet() {
        let is = Mat4::from_rotation_translation(Quat::from_rotation_y(0.6), Vec3::new(3.0, 0.0, 1.0));
        let start = Mat4::from_rotation_translation(
            Quat::from_euler(glam::EulerRot::XYZ, 0.2, 1.0, -0.7),
            Vec3::new(3.0, 0.0, 1.0),
        );
        let own = [[0.0, 9.0, 0.0], [0.0, -9.0, 2.0], [4.0, 0.0, 9.0], [2.0, 1.0, -9.0]].map(Vec3::from);
        let pair = |v: Vec3| (start.transform_vector3(v).as_dvec3(), is.transform_point3(v).as_dvec3());
        let found = met(start, &own.map(pair), start.w_axis.truncate().as_dvec3(), FIXED);
        for v in own {
            assert!((found.transform_point3(v) - is.transform_point3(v)).length() < 0.15, "{found} {is}");
        }
    }
}
