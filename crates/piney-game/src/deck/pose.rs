//! A render-only sample between two consecutive, eligible field frames.
//! There is no image blending and no extra simulation or audio tick.
use piney_render::{Cmd, Frame, Mat4, ModelDraw};

/// Projection, placement and each skinned node are already composed into
/// homogeneous matrices. Interpolate before perspective division. Refuse
/// non-finite inputs, large rotations and singular midpoints (lit geometry
/// needs the inverse). Negative scales are fine if the handedness agrees.
fn between(a: &Mat4, b: &Mat4) -> Option<Mat4> {
    let a = glam::Mat4::from_cols_array_2d(a);
    let b = glam::Mat4::from_cols_array_2d(b);
    if !a.is_finite() || !b.is_finite() {
        return None;
    }
    if a == b {
        return Some(a.to_cols_array_2d());
    }
    let m = a * 0.5 + b * 0.5;
    let (da, db, dm) = (a.determinant(), b.determinant(), m.determinant());
    if ![da, db, dm].iter().all(|d| d.is_finite() && *d != 0.0)
        || da.signum() != db.signum()
        || da.signum() != dm.signum()
        || dm.abs() < 0.60 * da.abs().max(db.abs())
    {
        return None;
    }
    Some(m.to_cols_array_2d())
}

pub(super) fn is_water(cmd: &Cmd) -> bool {
    matches!(cmd, Cmd::Model(m) if m.file.eq_ignore_ascii_case("wat1"))
}

// Mac Anu uses a 0.005 repeat per tick scroll, quantised to 1 or 2
// 1/256 units. The two copies advance on opposite axes. Water zero
// uses edited vertices and its own reflection, never manufacture those.
fn scroll(a: [u8; 2], b: [u8; 2]) -> Option<(usize, u8)> {
    match [b[0].wrapping_sub(a[0]), b[1].wrapping_sub(a[1])] {
        [n @ 1..=2, 0] => Some((0, n)),
        [0, n @ 1..=2] => Some((1, n)),
        _ => None,
    }
}
pub(super) fn water(old: &Frame, mid: &mut Frame, show: bool) -> [usize; 3] {
    let mut counts = [0; 3];
    for cmd in mid.cmds.iter_mut().filter(|cmd| is_water(cmd)) {
        let Cmd::Model(m) = cmd else { continue };
        counts[0] += 1;
        if m.mmats.is_empty() || m.edits.is_some() {
            continue;
        }
        let mut matches = old.cmds.iter().filter_map(|c| {
            let Cmd::Model(a) = c else { return None };
            if !compatible(a, m) || a.edits.is_some() {
                return None;
            }
            let step = scroll(a.mmats[0].uv_row, m.mmats[0].uv_row)?;
            a.mmats
                .iter()
                .zip(&m.mmats)
                .all(|(x, y)| x.wrap == y.wrap && scroll(x.uv_row, y.uv_row) == Some(step))
                .then_some(step)
        });
        let Some((axis, delta)) = matches.next() else { continue };
        if matches.next().is_some() {
            continue;
        }
        counts[1] += 1;
        if show {
            for mm in &mut m.mmats {
                mm.uv_row[axis] = mm.uv_row[axis].wrapping_sub(1);
                mm.uv_half[axis] = delta == 1;
            }
            counts[2] += 1;
        }
    }
    counts
}

#[test]
fn water_wrap_is_forward_only_and_single_axis() {
    assert_eq!(scroll([255, 0], [0, 0]), Some((0, 1)));
    assert_eq!(scroll([0, 255], [0, 1]), Some((1, 2)));
    for b in [[0, 0], [1, 1], [255, 0], [3, 0]] {
        assert_eq!(scroll([0, 0], b), None);
    }
}

pub(super) fn compatible(a: &ModelDraw, b: &ModelDraw) -> bool {
    a.file == b.file
        && a.model == b.model
        && a.finer == b.finer
        && a.shape == b.shape
        && a.item == b.item
        && a.wears == b.wears
        && a.nodes.len() == b.nodes.len()
        && a.mmats.iter().map(|m| m.index).eq(b.mmats.iter().map(|m| m.index))
        && a.state.scissor == b.state.scissor
        && a.state.blend == b.state.blend
        && a.reject_outside == b.reject_outside
        && a.div_z == b.div_z
}

/// A model can occur more than once. A changing draw-list index alone
/// does not identify it. Compare projected origins for repeated meshes
/// and reject jumps over a quarter screen or across the eye plane.
fn distance(a: &Mat4, b: &Mat4) -> Option<f32> {
    let (p, q) = (a[3], b[3]);
    if p == q {
        return Some(0.0);
    }
    let depth = p[3].abs().max(q[3].abs());
    if depth < 0.001 || (p[3] - q[3]).abs() > depth * 0.45 {
        return None;
    }
    let x = p[0] / p[3] - q[0] / q[3];
    let y = p[1] / p[3] - q[1] / q[3];
    let z = (p[3] - q[3]) / depth * 128.0;
    let d = x * x + y * y + z * z;
    (d <= 128.0 * 128.0).then_some(d)
}

/// Match in both directions. If two identical instances tie, leave them
/// alone instead of moving a character into its neighbour's position.
fn nearest<'a>(target: &ModelDraw, frame: &'a Frame) -> Option<(usize, &'a ModelDraw)> {
    let mut best = f32::INFINITY;
    let mut result = None;
    for (idx, cmd) in frame.cmds.iter().enumerate() {
        let Cmd::Model(m) = cmd else { continue };
        if !compatible(m, target) {
            continue;
        }
        let Some(d) = distance(&target.to_screen, &m.to_screen) else { continue };
        if d < best {
            result = Some((idx, m.as_ref()));
            best = d;
        } else if d == best {
            result = None;
        }
    }
    result
}

/// A close camera can move an actor across the screen in one tick.
/// For a missed skinned draw, require a unique compatible model in
/// *both* frames, a short world-space root step and a nearby first bone.
/// Never steal a match from another instance of the same outfit.
fn recover_skin<'a>(
    m: &ModelDraw,
    old: &'a Frame,
    new: &Frame,
    cameras: (glam::Mat4, glam::Mat4),
) -> Option<&'a ModelDraw> {
    if m.nodes.is_empty() || !m.morph.is_empty() {
        return None;
    }
    fn only<'a>(frame: &'a Frame, m: &ModelDraw) -> Option<&'a ModelDraw> {
        let mut it = frame.cmds.iter().filter_map(|c| match c {
            Cmd::Model(d) if compatible(d, m) => Some(d.as_ref()),
            _ => None,
        });
        let result = it.next()?;
        it.next().is_none().then_some(result)
    }
    only(new, m)?;
    let last = only(old, m)?;
    if !last.morph.is_empty() || last.tex_swaps != m.tex_swaps || last.clut_swaps != m.clut_swaps {
        return None;
    }
    let a = cameras.0.as_dmat4().inverse();
    let b = cameras.1.as_dmat4().inverse();
    let origin = |inv: glam::DMat4, t: &Mat4| {
        let v = glam::DVec4::from_array(t[3].map(f64::from));
        if v.w <= 0.001 {
            return None;
        }
        let u = inv * v;
        (u.is_finite() && (u.w - 1.).abs() < 0.01).then_some(u.truncate() / u.w)
    };
    for (prev, next, bound) in [(&last.to_screen, &m.to_screen, 64.), (&last.nodes[0], &m.nodes[0], 96.)] {
        let x = origin(a, prev)?;
        let y = origin(b, next)?;
        if x.distance(y) > bound {
            return None;
        }
    }
    Some(last)
}

/// Compare model placements after undoing the two real field cameras.
/// A town object can stay still while its projected origin moves very far
/// (especially for geometry spanning the eye plane). Do not guess a previous
/// placement for newly visible geometry, characters or morph targets.
struct Scenery {
    old: Vec<(usize, glam::DMat4)>,
    inverse: glam::DMat4,
}

fn rigid(m: &ModelDraw) -> bool {
    m.nodes.is_empty() && m.morph.is_empty() && m.lights.is_none()
}

fn world(inv: glam::DMat4, m: &ModelDraw) -> glam::DMat4 {
    inv * glam::Mat4::from_cols_array_2d(&m.to_screen).as_dmat4()
}

const STRICT_TRAVEL: f64 = 350.0;
// The field boom extends to 1950 units. A wall can retract almost all
// of it without a cut. Permit that only if the tracked point stays close.
const FOLLOW_TRAVEL: f64 = 2048.0;
const TARGET_STEP: f32 = 100.0;

impl Scenery {
    fn new(frame: &Frame, cameras: (glam::Mat4, glam::Mat4)) -> Option<Self> {
        Self::bounded(frame, cameras, STRICT_TRAVEL)
    }

    fn bounded(frame: &Frame, cameras: (glam::Mat4, glam::Mat4), limit: f64) -> Option<Self> {
        let (a, b) = (cameras.0.as_dmat4(), cameras.1.as_dmat4());
        if a == b || !a.is_finite() || !b.is_finite() || a.determinant() == 0.0 || b.determinant() == 0.0 {
            return None;
        }
        let (ia, ib) = (a.inverse(), b.inverse());
        // The field projection's W row gives the view direction. The
        // inverse's Z column is the homogeneous eye. Reject abrupt cuts.
        let direction = |m: glam::DMat4| m.row(3).truncate().normalize_or_zero();
        let eye = |m: glam::DMat4| m.z_axis.truncate() / m.z_axis.w;
        let travel = eye(ia).distance(eye(ib));
        if !travel.is_finite() || travel > limit || direction(a).dot(direction(b)) < 0.98 {
            return None;
        }
        let old = frame
            .cmds
            .iter()
            .enumerate()
            .filter_map(|(i, c)| match c {
                Cmd::Model(m) if rigid(m) => Some((i, world(ia, m))),
                _ => None,
            })
            .collect();
        Some(Self { old, inverse: ib })
    }

    fn previous<'a>(&self, target: &ModelDraw, frame: &'a Frame) -> Option<&'a ModelDraw> {
        if !rigid(target) {
            return None;
        }
        let w = world(self.inverse, target);
        if !w.is_finite() {
            return None;
        }
        let mut result = None;
        for (idx, last) in &self.old {
            let Cmd::Model(m) = &frame.cmds[*idx] else { continue };
            if m.model != target.model || !compatible(m, target) {
                continue;
            }
            // Tolerate f32 projection roundoff but reject moving instances.
            if w.w_axis.abs_diff_eq(last.w_axis, 0.125)
                && w.x_axis.abs_diff_eq(last.x_axis, 0.0005)
                && w.y_axis.abs_diff_eq(last.y_axis, 0.0005)
                && w.z_axis.abs_diff_eq(last.z_axis, 0.0005)
            {
                if result.is_some() {
                    return None;
                }
                result = Some(m.as_ref());
            }
        }
        result
    }
}

/// Halve a short rigid camera move in view space. For an orbit this
/// preserves the centre of rotation. Averaging two projected matrices
/// can shrink a rotating scene on every other picture. The same half
/// transform must compose with itself to reproduce the full move.
fn half_camera(cameras: (glam::Mat4, glam::Mat4)) -> Option<glam::DMat4> {
    use glam::{DMat3, DMat4, DQuat, DVec4};
    let p = piney_world::draw::screen(&piney_world::camera::VIEW_SCREEN).as_dmat4();
    let inv = p.inverse();
    let a = inv * cameras.0.as_dmat4();
    let b = inv * cameras.1.as_dmat4();
    let step = b * a.inverse();
    let rot = DMat3::from_mat4(step);
    if !step.is_finite()
        || !step.row(3).abs_diff_eq(DVec4::W, 0.00001)
        || !(rot.transpose() * rot).abs_diff_eq(DMat3::IDENTITY, 0.0001)
        || rot.determinant() < 0.9999
    {
        return None;
    }
    let q = DQuat::from_mat3(&rot).normalize();
    if q.w.abs() < 0.995 || q.w.abs() > 0.9999999999 {
        return None;
    }
    let r = DQuat::IDENTITY.slerp(q, 0.5);
    // (R,t)^2 = (R*R, (I+R)t). This accounts for the camera orbiting
    // the player rather than simply translating the eye between samples.
    let t = (DMat3::IDENTITY + DMat3::from_quat(r)).inverse() * step.w_axis.truncate();
    let half = DMat4::from_rotation_translation(r, t);
    if !(half * half).abs_diff_eq(step, 0.002) {
        return None;
    }
    Some(p * half * inv)
}

pub(super) fn midpoint_with_snow(
    old: &Frame,
    new: &Frame,
    cameras: Option<(glam::Mat4, glam::Mat4)>,
    snow: &super::snow::Frames,
    stats: &mut super::Motion,
) -> Result<(Frame, usize, usize, usize), &'static str> {
    if old.field_mode || new.field_mode {
        return Err("field_mode");
    }
    if (old.width, old.height) != (new.width, new.height) {
        return Err("resize");
    }
    if old.reads_previous() || new.reads_previous() {
        return Err("feedback");
    }
    use super::Pivot;
    // After Frame::widen, model matrices include a translation in screen
    // space. Apply the same offset to both reference projections.
    let shift = margin(new);
    let cameras = cameras.map(|(a, b)| (shift * a, shift * b));
    let scenery = cameras.and_then(|c| Scenery::new(old, c));
    let mut travel = 0.0;
    if let Some((a, b)) = cameras
        && a != b
    {
        let dir = |m: glam::DMat4| m.row(3).truncate().normalize_or_zero();
        let eye = |m: glam::DMat4| {
            let v = m.inverse().z_axis;
            v.truncate() / v.w
        };
        let (a, b) = (a.as_dmat4(), b.as_dmat4());
        stats.turn_mdeg = (dir(a).dot(dir(b)).clamp(-1.0, 1.0).acos().to_degrees() * 1000.0).round() as u32;
        travel = eye(a).distance(eye(b));
        stats.travel = travel.round() as u32;
    }
    let strict = sample(old, new, cameras, snow, stats, scenery.as_ref());
    // A good overall match can still omit the skyline for one tick after
    // a wall retracts the boom. Only retry a successful sample when the
    // normal travel bound disabled scenery and there were unmatched draws.
    let partial = strict.is_ok()
        && stats.retry.partial_mode != Pivot::Off
        && travel > STRICT_TRAVEL
        && travel <= FOLLOW_TRAVEL
        && stats.locked == 0
        && stats.unmatched + stats.ambiguous + stats.invalid > 0;
    if stats.retry.mode == Pivot::Off || (!partial && !matches!(strict, Err("low_match"))) {
        return strict;
    }
    stats.retry.partial = partial;
    stats.retry.strict = Some(stats.matched);
    let Some(pair) = cameras else {
        stats.retry.status = "no_camera";
        return strict;
    };
    if !travel.is_finite() || travel <= STRICT_TRAVEL || travel > FOLLOW_TRAVEL {
        stats.retry.status = "travel";
        return strict;
    }
    let Some(delta) = stats.retry.target_travel else {
        stats.retry.status = "not_follow";
        return strict;
    };
    if !delta.is_finite() || delta > TARGET_STEP {
        stats.retry.status = "target_jump";
        return strict;
    }
    let started = std::time::Instant::now();
    let Some(wider) = Scenery::bounded(old, pair, FOLLOW_TRAVEL) else {
        stats.retry.status = "angle_or_matrix";
        return strict;
    };
    // Try the same two immutable frames with only the travel limit lifted.
    // The observation mode pays for the same work but discards its output.
    let mut candidate = super::Motion {
        // Retry only changes the camera guard. Keep requested visual options.
        prism: stats.prism,
        anchor_mode: stats.anchor_mode,
        anchors: stats.anchors,
        ripple: stats.ripple,
        glow_mode: stats.glow_mode,
        stride: super::Stride { mode: stats.stride.mode, ..Default::default() },
        enabled: stats.enabled,
        // A partial retry must leave skinned draws on the same path as the
        // accepted original, where scenery was unavailable above 350 units.
        models: stats.models && !partial,
        travel: stats.travel,
        turn_mdeg: stats.turn_mdeg,
        ..Default::default()
    };
    let result = sample(old, new, cameras, snow, &mut candidate, Some(&wider));
    stats.retry.micros = Some(started.elapsed().as_micros() as u64);
    stats.retry.candidate = Some(candidate.matched);
    stats.retry.locked = Some(candidate.locked);
    if let Err(reason) = &result {
        stats.retry.status = reason;
        return strict;
    }
    if candidate.locked < 2 {
        stats.retry.status = "few_static";
        return strict;
    }
    // For a partial match the original sample is usable. Never replace
    // it for a tie or for fewer matched animated draws.
    if partial && (candidate.matched <= stats.matched || candidate.skinned_matched < stats.skinned_matched) {
        stats.retry.status = "no_gain";
        return strict;
    }
    let choice = if partial { stats.retry.partial_mode } else { stats.retry.mode };
    if choice == Pivot::Observe {
        stats.retry.status = "would_show";
        return strict;
    }
    stats.retry.status = "shown";
    candidate.retry = stats.retry;
    *stats = candidate;
    result
}

// Keep the current authored pose intact. Move all nodes as one group by
// the change from the current model transform to the accepted halfway root.
// Reject bad endpoints, ambiguous actors, jumps and unsafe camera changes.
fn held_nodes(
    last: &ModelDraw,
    now: &ModelDraw,
    root: &Mat4,
    old: &Frame,
    new: &Frame,
    cameras: Option<(glam::Mat4, glam::Mat4)>,
) -> Option<Vec<Mat4>> {
    let pair = cameras?;
    if !std::ptr::eq(last, recover_skin(now, old, new, pair)?) {
        return None;
    }
    let mat = |n: &Mat4| glam::Mat4::from_cols_array_2d(n).as_dmat4();
    let delta = mat(root) * mat(&now.to_screen).inverse();
    if !delta.is_finite() {
        return None;
    }
    last.nodes
        .iter()
        .zip(&now.nodes)
        .map(|(a, b)| {
            let moved = (delta * mat(b)).as_mat4();
            let da = mat(a).determinant();
            let db = mat(b).determinant();
            let dm = f64::from(moved.determinant());
            if !moved.is_finite()
                || ![da, db, dm].iter().all(|d| d.is_finite() && *d != 0. && d.signum() == db.signum())
            {
                return None;
            }
            Some(moved.to_cols_array_2d())
        })
        .collect()
}

fn joint_reason(a: &Mat4, b: &Mat4) -> &'static str {
    let a = glam::Mat4::from_cols_array_2d(a);
    let b = glam::Mat4::from_cols_array_2d(b);
    let (p, q) = (a.determinant(), b.determinant());
    if !a.is_finite() || !b.is_finite() || !p.is_finite() || !q.is_finite() {
        "nonfinite"
    } else if p == 0. || q == 0. {
        "singular"
    } else if p.signum() != q.signum() {
        "flipped"
    } else {
        "midpoint"
    }
}

fn margin(frame: &Frame) -> glam::Mat4 {
    glam::Mat4::from_translation(glam::Vec3::X * f32::from(frame.width.saturating_sub(piney_render::SCREEN_WIDTH) / 2))
}
// Only reuse proven model pairs. Don't interpolate a texture swap,
// a sudden UV reset, alpha cutoff or the transition to a different mesh.
fn materials(last: &ModelDraw, m: &mut ModelDraw, counts: &mut [usize; 4], show: bool) -> bool {
    counts[0] += 1;
    if last.clut_swaps != m.clut_swaps || last.tex_swaps != m.tex_swaps || last.state.depth != m.state.depth {
        return false;
    }
    let mut changed = false;
    for (a, b) in last.mmats.iter().zip(&mut m.mmats) {
        if a.wrap != b.wrap {
            continue;
        }
        if a.alpha != b.alpha && (a.alpha - b.alpha).abs() <= 0.25 && a.alpha_ref.abs_diff(b.alpha_ref) <= 32 {
            counts[1] += 1;
            if show {
                b.alpha = a.alpha.midpoint(b.alpha);
                b.alpha_ref = a.alpha_ref.midpoint(b.alpha_ref);
                changed = true;
            }
        }
        for k in 0..2 {
            let delta = b.uv_row[k].wrapping_sub(a.uv_row[k]) as i8;
            if delta != 0 && delta.unsigned_abs() <= 12 && !a.uv_half[k] && !b.uv_half[k] {
                counts[2] += 1;
                if show {
                    b.uv_row[k] = a.uv_row[k].wrapping_add_signed(delta.div_euclid(2));
                    b.uv_half[k] = delta % 2 != 0;
                    changed = true;
                }
            }
        }
    }
    counts[3] += usize::from(changed);
    changed
}

// During a stable Chaos Gate page, leave the UI and all other draws exact.
// No scene fallback, camera recovery or menu input on this path.
pub(super) fn gate(
    old: &Frame,
    new: &Frame,
    counts: &mut [usize; 4],
) -> Result<(Frame, usize, usize, usize), &'static str> {
    if (old.width, old.height) != (new.width, new.height)
        || old.field_mode
        || new.field_mode
        || old.reads_previous()
        || new.reads_previous()
    {
        return Err("gate_guard");
    }
    let mut mid = new.clone();
    for (i, c) in mid.cmds.iter_mut().enumerate() {
        let Cmd::Model(m) = c else { continue };
        if !m.file.eq_ignore_ascii_case("chgate") {
            continue;
        }
        counts[0] += 1;
        let Some((_, last)) = nearest(m, old) else { continue };
        if nearest(last, new).is_none_or(|(j, _)| i != j) {
            continue;
        }
        let Some(screen) = between(&last.to_screen, &m.to_screen) else { continue };
        let Some(nodes) = last.nodes.iter().zip(&m.nodes).map(|(a, b)| between(a, b)).collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        counts[1] += 1;
        let changed = materials(last, m, &mut [0; 4], true);
        counts[2] += usize::from(changed);
        counts[3] += usize::from(changed || m.to_screen != screen || m.nodes != nodes);
        m.to_screen = screen;
        m.nodes = nodes;
    }
    if counts[3] > 0 { Ok((mid, counts[3], 0, 0)) } else { Err("gate_hold") }
}

fn sample(
    old: &Frame,
    new: &Frame,
    cameras: Option<(glam::Mat4, glam::Mat4)>,
    snow: &super::snow::Frames,
    stats: &mut super::Motion,
    scenery: Option<&Scenery>,
) -> Result<(Frame, usize, usize, usize), &'static str> {
    let half = if stats.enabled && scenery.is_some() {
        cameras.and_then(|(a, b)| {
            let shift = margin(new);
            let inv = shift.inverse();
            half_camera((inv * a, inv * b)).map(|m| shift.as_dmat4() * m * inv.as_dmat4())
        })
    } else {
        None
    };
    let mut locked = 0;
    let mut mid = new.clone();
    let mut changed = 0;
    let mut total = 0;
    let mut matched = 0;
    for (idx, cmd) in mid.cmds.iter_mut().enumerate() {
        let Cmd::Model(m) = cmd else { continue };
        total += 1;
        let skinned = usize::from(!m.nodes.is_empty());
        stats.skinned += skinned;
        let placed = scenery.and_then(|s| s.previous(m, old));
        let mut rescued = false;
        let last = if let Some(last) = placed {
            last
        } else {
            let projected = nearest(m, old);
            if let Some((_, last)) = projected
                && nearest(last, new).is_some_and(|(i, _)| i == idx)
            {
                last
            } else if stats.models
                && skinned != 0
                && scenery.is_some()
                && let Some(pair) = cameras
                && let Some(last) = recover_skin(m, old, new, pair)
            {
                rescued = true;
                last
            } else {
                if projected.is_none() {
                    stats.unmatched += 1;
                    stats.skin_missing += skinned;
                } else {
                    stats.ambiguous += 1;
                    stats.skin_ambiguous += skinned;
                }
                continue;
            }
        };
        let field = m.file.starts_with("field") && m.file != "field_eff";
        if m.to_screen == last.to_screen && m.nodes == last.nodes {
            if field && materials(last, m, &mut stats.materials, stats.prism.field) {
                changed += 1;
            }
            matched += 1;
            stats.skinned_matched += skinned;
            continue;
        }
        let Some(screen) = between(&last.to_screen, &m.to_screen) else {
            stats.invalid += 1;
            stats.skin_invalid += skinned;
            stats.stride.root += skinned;
            continue;
        };
        let nodes = last
            .nodes
            .iter()
            .zip(&m.nodes)
            .enumerate()
            .map(|(i, (a, b))| between(a, b).ok_or(i))
            .collect::<Result<Vec<_>, _>>();
        let nodes = match nodes {
            Ok(nodes) => nodes,
            Err(i) => {
                let s = &mut stats.stride;
                s.joints += 1;
                let reason = joint_reason(&last.nodes[i], &m.nodes[i]);
                if s.node.is_none() {
                    s.node = Some(i);
                    s.model = Some(m.model);
                    s.reason = reason;
                }
                if s.mode != super::Pivot::Off
                    && reason == "midpoint"
                    && (scenery.is_some() || cameras.is_some_and(|(a, b)| a == b))
                    && let Some(held) = held_nodes(last, m, &screen, old, new, cameras)
                {
                    s.eligible += 1;
                    if s.mode == super::Pivot::Show {
                        s.applied += 1;
                        m.nodes = held;
                        m.to_screen = screen;
                    }
                }
                // Keep the original rejection in the normal counters. A held
                // pose must never promote a low-match frame or bypass Pivot.
                stats.invalid += 1;
                stats.skin_invalid += skinned;
                continue;
            }
        };
        stats.skinned_matched += skinned;
        stats.rescued += usize::from(rescued);
        m.to_screen = screen;
        // Never infer a transform for a newly appeared, moving, ambiguous
        // or skinned model. Keep the reference path on every failed guard.
        if placed.is_some()
            && let Some(h) = half
        {
            let corrected = (h * glam::Mat4::from_cols_array_2d(&last.to_screen).as_dmat4()).as_mat4();
            if corrected.is_finite() {
                m.to_screen = corrected.to_cols_array_2d();
                stats.curved += 1;
            }
        }
        if field {
            materials(last, m, &mut stats.materials, stats.prism.field);
        }
        m.nodes = nodes;
        matched += 1;
        changed += 1;
        locked += usize::from(placed.is_some());
    }
    // The scene still has to match. Weather can move while the player and
    // camera stand still. Shadow reconstruction runs separately on accepted poses.
    stats.matched = matched;
    stats.locked = locked;
    if total == 0 {
        return Err("no_models");
    }
    if matched * 2 < total {
        return Err("low_match");
    }
    let flakes = snow.apply(&mut mid);
    if changed == 0 && flakes == 0 {
        return Err("unchanged");
    }
    Ok((mid, changed, locked, flakes))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn midpoint(a: &Frame, b: &Frame, c: Option<(glam::Mat4, glam::Mat4)>) -> Option<(Frame, usize, usize)> {
        midpoint_with_snow(a, b, c, &Default::default(), &mut Default::default()).ok().map(|(f, n, r, _)| (f, n, r))
    }
    use piney_render::{Blend, DrawState, Filter, TexFunc, TexParams};
    fn tx(x: f32) -> Mat4 {
        glam::Mat4::from_translation(glam::Vec3::new(x, 0.0, 0.0)).to_cols_array_2d()
    }
    fn draw(id: u32, x: f32) -> Cmd {
        Cmd::Model(Box::new(ModelDraw {
            file: "fixture".into(),
            model: id,
            to_screen: tx(x),
            nodes: vec![tx(x + 4.0)],
            mmats: vec![],
            state: DrawState::sprite(Blend::MIX, None),
            tex: TexParams { func: TexFunc::Modulate, use_alpha: true, filter: Filter::Linear },
            clut_swaps: vec![],
            tex_swaps: vec![],
            fog: None,
            depth_fog: None,
            lights: None,
            morph: vec![],
            reject_outside: false,
            div_z: 1000.0,
            edits: None,
            finer: Some(42),
            shape: None,
            item: None,
            wears: None,
        }))
    }
    fn scene(cmds: Vec<Cmd>) -> Frame {
        Frame { cmds, ..Frame::new() }
    }
    #[test]
    fn field_uv_wrap_and_fade_respect_cuts() {
        let Cmd::Model(mut a) = draw(7, 0.) else { unreachable!() };
        a.mmats.push(piney_render::MmatDraw {
            index: 1,
            alpha: 0.5,
            alpha_ref: 32,
            wrap: piney_render::Wrap::Repeat,
            uv_row: [255, 0],
            uv_half: [false; 2],
        });
        let mut b = a.clone();
        b.mmats[0].uv_row = [0, 255];
        b.mmats[0].alpha = 0.625;
        let mut c = [0; 4];
        assert!(!materials(&a, &mut b, &mut c, false));
        assert_eq!(c, [1, 1, 2, 0]);
        assert_eq!(b.mmats[0].alpha, 0.625);
        assert!(materials(&a, &mut b, &mut c, true));
        assert_eq!(b.mmats[0].alpha, 0.5625);
        assert_eq!(b.mmats[0].uv_row, [255, 255]);
        assert_eq!(b.mmats[0].uv_half, [true, true]);
        b.mmats[0].uv_row = [90, 120];
        b.mmats[0].uv_half = [false; 2];
        b.mmats[0].alpha = 0.;
        assert!(!materials(&a, &mut b, &mut c, true));
    }
    #[test]
    fn gate_only_moves_matched_gate_models() {
        let pair = |x| {
            let mut a = draw(1, x);
            if let Cmd::Model(m) = &mut a {
                m.file = "chgate".into();
            }
            scene(vec![a, draw(2, x)])
        };
        let (a, b) = (pair(0.), pair(4.));
        let mut c = [0; 4];
        let (mid, ..) = gate(&a, &b, &mut c).unwrap();
        assert_eq!(c, [1, 1, 0, 1]);
        assert_eq!(mid.cmds[0], pair(2.).cmds[0]);
        assert_eq!(mid.cmds[1], b.cmds[1]);
        assert!(gate(&b, &b, &mut [0; 4]).is_err());
    }
    #[test]
    fn reflection_controls_are_independent_and_keep_the_input_frame() {
        use super::super::prism;
        use piney_render::{TexRef, VertexEdits};
        let make = |x| {
            let mut c = draw(4, 0.);
            let Cmd::Model(m) = &mut c else { unreachable!() };
            m.file = "wat1".into();
            m.edits = Some(
                VertexEdits {
                    st: vec![(0, 0, [x, 41])],
                    tex: Some(TexRef::SampledFrame { width: 128, height: 128 }),
                    ..Default::default()
                }
                .into(),
            );
            scene(vec![c])
        };
        for fine in [false, true] {
            for time in [false, true] {
                let mut old = make(20);
                let input = make(36);
                let mut mid = input.clone();
                if fine {
                    prism::resolution(&mut old);
                    prism::resolution(&mut mid);
                }
                assert_eq!(prism::water(&old, &mut mid, time), [1, 1, usize::from(time)]);
                let Cmd::Model(m) = &mid.cmds[0] else { unreachable!() };
                let e = m.edits.as_ref().unwrap();
                let size = if fine { 512 } else { 128 };
                assert_eq!(e.tex, Some(TexRef::SampledFrame { width: size, height: size }));
                assert_eq!(e.st[0].2, [if time { 28 } else { 36 }, 41]);
                assert_eq!(input, make(36));
            }
        }
    }
    #[test]
    fn only_scroll_wat1_and_reject_ambiguous_rows() {
        let make = |uv, file: &str| {
            let mut cmd = draw(1, 0.);
            let Cmd::Model(m) = &mut cmd else { unreachable!() };
            m.file = file.into();
            m.mmats.push(piney_render::MmatDraw {
                index: 0,
                alpha: 1.,
                alpha_ref: 0,
                wrap: piney_render::Wrap::Repeat,
                uv_row: uv,
                uv_half: [false; 2],
            });
            cmd
        };
        let old = scene(vec![make([255, 0], "wat1")]);
        let mut mid = scene(vec![make([0, 0], "wat1"), make([0, 0], "fixture")]);
        let original = mid.clone();
        assert_eq!(water(&old, &mut mid, false), [1, 1, 0]);
        assert_eq!(mid, original);
        let twice = scene(vec![old.cmds[0].clone(), old.cmds[0].clone()]);
        assert_eq!(water(&twice, &mut mid, true), [1, 0, 0]);
        assert_eq!(water(&old, &mut mid, true), [1, 1, 1]);
        let Cmd::Model(m) = &mid.cmds[0] else { unreachable!() };
        assert_eq!(m.mmats[0].uv_row, [255, 0]);
        assert_eq!(m.mmats[0].uv_half, [true, false]);
        assert_eq!(mid.cmds[1], original.cmds[1]);
    }
    #[test]
    fn projection_and_bones_move_halfway_without_mutating_either_game_frame() {
        let a = scene(vec![draw(1, 10.0)]);
        let b = scene(vec![draw(1, 18.0)]);
        let (out, n, _) = midpoint(&a, &b, None).unwrap();
        assert_eq!(n, 1);
        assert_eq!(out, scene(vec![draw(1, 14.0)]));
        assert_eq!(a, scene(vec![draw(1, 10.0)]));
        assert_eq!(b, scene(vec![draw(1, 18.0)]));
    }
    #[test]
    fn midpoint_keeps_latest_shadow_and_counts_partial_match() {
        use piney_render::{ShadowGroup, ShadowPass, ShadowTri};
        let shadow = |x| {
            Cmd::Shadow(Box::new(ShadowPass {
                width: 128,
                height: 64,
                rect: [0., 0., 640., 448.],
                darkness: 70,
                taps: vec![[0., 0.]],
                groups: vec![ShadowGroup {
                    alpha: 40,
                    tris: vec![ShadowTri { xy: [[x, 0], [x, 16], [x + 16, 0]], z: [10; 3], add: true }],
                }],
            }))
        };
        let old = scene(vec![draw(1, 10.), shadow(32)]);
        let new = scene(vec![draw(1, 20.), draw(2, 42.), shadow(64)]);
        let mut stats = Default::default();
        let (out, n, _, _) = midpoint_with_snow(&old, &new, None, &Default::default(), &mut stats).unwrap();
        assert_eq!((n, stats.skinned, stats.skinned_matched, stats.unmatched), (1, 2, 1, 1));
        assert_eq!(out, scene(vec![draw(1, 15.), draw(2, 42.), shadow(64)]));
    }

    #[test]
    fn draw_order_is_not_identity() {
        let a = scene(vec![draw(1, 30.0), draw(1, 100.0)]);
        let b = scene(vec![draw(1, 90.0), draw(1, 42.0)]);
        assert_eq!(midpoint(&a, &b, None).unwrap().0, scene(vec![draw(1, 95.0), draw(1, 36.0)]));
    }
    #[test]
    fn cuts_ambiguous_models_and_movies_fall_back() {
        let a = scene(vec![draw(1, 0.0)]);
        for b in [
            a.clone(),
            scene(vec![draw(2, 10.0)]),
            scene(vec![draw(1, 200.0)]),
            scene(vec![draw(1, 2.0), draw(1, -2.0)]),
            Frame { field_mode: true, ..scene(vec![draw(1, 2.0)]) },
        ] {
            assert!(midpoint(&a, &b, None).is_none());
        }
        let mut bad = tx(2.0);
        bad[0][0] = f32::NAN;
        assert!(between(&tx(1.0), &bad).is_none());
        let turn = glam::Mat4::from_rotation_y(std::f32::consts::PI).to_cols_array_2d();
        assert!(between(&tx(0.0), &turn).is_none());
    }
    #[test]
    fn camera_identifies_static_geometry_beyond_the_screen_radius() {
        use glam::{Mat4 as M, Vec3};
        let a = piney_world::draw::screen(&piney_world::camera::VIEW_SCREEN);
        let b = a * M::from_translation(Vec3::new(50.0, 0.0, 0.0));
        let building = |view: M, x: f32| {
            let mut cmd = draw(2, 0.0);
            let Cmd::Model(m) = &mut cmd else { unreachable!() };
            m.nodes.clear();
            m.to_screen = (view * M::from_translation(Vec3::new(x, 0.0, 150.0))).to_cols_array_2d();
            scene(vec![cmd])
        };
        let old = building(a, 0.0);
        let new = building(b, 0.0);
        assert!(midpoint(&old, &new, None).is_none());
        let (_, changed, rigid) = midpoint(&old, &new, Some((a, b))).unwrap();
        assert_eq!((changed, rigid), (1, 1));
        assert!(midpoint(&old, &building(b, 20.0), Some((a, b))).is_none());
        assert!(Scenery::new(&old, (a, M::ZERO)).is_none());
        assert!(Scenery::new(&old, (a, a * M::from_rotation_y(1.0))).is_none());
        assert!(Scenery::new(&old, (a, a * M::from_translation(Vec3::X * 1000.0))).is_none());
    }

    #[test]
    fn skin_recovery_requires_unique_close_anchors() {
        use glam::{Mat4 as M, Vec3};
        let p = piney_world::draw::screen(&piney_world::camera::VIEW_SCREEN);
        let b = p * M::from_translation(Vec3::X * 170.);
        let actor = |cam: M, x: f32| {
            let mut cmd = draw(1, 0.);
            let Cmd::Model(m) = &mut cmd else { unreachable!() };
            m.to_screen = (cam * M::from_translation(Vec3::new(x, 0., 150.))).to_cols_array_2d();
            m.nodes[0] = m.to_screen;
            cmd
        };
        let old = scene(vec![actor(p, 0.)]);
        let new = scene(vec![actor(b, 10.)]);
        assert!(midpoint(&old, &new, Some((p, b))).is_none());
        let run = |a: &Frame, c: &Frame| {
            let mut stats = super::super::Motion { models: true, ..Default::default() };
            let out = midpoint_with_snow(a, c, Some((p, b)), &Default::default(), &mut stats);
            (out.is_ok(), stats.rescued)
        };
        assert_eq!(run(&old, &new), (true, 1));
        assert_eq!(run(&old, &scene(vec![actor(b, 110.)])), (false, 0));
        assert_eq!(run(&old, &scene(vec![actor(b, 10.), actor(b, 15.)])), (false, 0));
        assert_eq!(run(&scene(vec![actor(p, 0.), actor(p, 1.)]), &new), (false, 0));
        let mut bad = new;
        if let Cmd::Model(m) = &mut bad.cmds[0] {
            m.nodes[0][3][3] = 0.;
        }
        assert_eq!(run(&old, &bad), (false, 0));
    }

    #[test]
    fn stride_only_moves_an_intact_pose_on_an_existing_midpoint() {
        use super::super::{Motion, Pivot, Stride};
        use glam::{Mat4 as M, Vec3};
        let cam = piney_world::draw::screen(&piney_world::camera::VIEW_SCREEN);
        let actor = |x, angle| {
            let mut cmd = draw(25, 0.);
            let Cmd::Model(m) = &mut cmd else { unreachable!() };
            let root = cam * M::from_translation(Vec3::new(x, 0., 500.));
            m.to_screen = root.to_cols_array_2d();
            m.nodes = vec![m.to_screen, (root * M::from_rotation_z(angle)).to_cols_array_2d()];
            cmd
        };
        let run = |old: &Frame, new: &Frame, mode| {
            let mut stats =
                Motion { models: true, stride: Stride { mode, ..Default::default() }, ..Default::default() };
            let r = midpoint_with_snow(old, new, Some((cam, cam)), &Default::default(), &mut stats);
            (r.map(|v| v.0), stats.stride)
        };
        let old = scene(vec![draw(2, 0.), actor(0., 0.)]);
        let new = scene(vec![draw(2, 3.), actor(10., 2.)]);
        let (control, o) = run(&old, &new, Pivot::Observe);
        assert_eq!(control, run(&old, &new, Pivot::Off).0);
        assert_eq!((o.node, o.eligible, o.applied), (Some(1), 1, 0));
        let (r, t) = run(&old, &new, Pivot::Show);
        assert_eq!(t.applied, 1);
        let Cmd::Model(m) = &r.unwrap().cmds[1] else { unreachable!() };
        let Cmd::Model(want) = actor(5., 2.) else { unreachable!() };
        for (a, b) in m.nodes.iter().zip(want.nodes.iter()) {
            assert!(M::from_cols_array_2d(a).abs_diff_eq(M::from_cols_array_2d(b), 0.05));
        }
        assert_eq!(new, scene(vec![draw(2, 3.), actor(10., 2.)]));
        let lone = scene(vec![actor(0., 0.)]);
        assert!(run(&lone, &scene(vec![actor(10., 2.)]), Pivot::Show).0.is_err());
        let mut bad = new.clone();
        if let Cmd::Model(m) = &mut bad.cmds[1] {
            m.nodes[1] = [[0.; 4]; 4];
        }
        assert_eq!(run(&old, &bad, Pivot::Show).1.eligible, 0);
        assert_eq!(run(&old, &scene(vec![draw(2, 3.), actor(10., 2.), actor(20., 2.)]), Pivot::Show).1.eligible, 0);
    }

    fn follow_scene(camera: glam::Mat4, count: u32) -> Frame {
        scene(
            (0..count)
                .map(|id| {
                    let mut cmd = draw(id, 0.0);
                    let Cmd::Model(m) = &mut cmd else { unreachable!() };
                    m.nodes.clear();
                    m.to_screen = (camera * glam::Mat4::from_translation(glam::Vec3::new(id as f32 * 5., 0., 150.)))
                        .to_cols_array_2d();
                    cmd
                })
                .collect(),
        )
    }

    #[test]
    fn partial_scenery_retry_keeps_the_control_and_requires_a_stable_target() {
        use super::super::{Motion, Pivot, Retry};
        use glam::{Mat4 as M, Vec3};
        let p = piney_world::draw::screen(&piney_world::camera::VIEW_SCREEN);
        let b = p * M::from_translation(Vec3::X * 592.);
        let mixed = |camera, x| {
            let mut f = follow_scene(camera, 2);
            f.cmds.extend((3..6).map(|id| draw(id, x)));
            f
        };
        let old = mixed(p, 0.);
        let new = mixed(b, 5.);
        let run = |partial_mode, target_travel| {
            let mut stats = Motion {
                enabled: true,
                models: true,
                retry: Retry { mode: Pivot::Show, partial_mode, target_travel, ..Default::default() },
                ..Default::default()
            };
            let frame = midpoint_with_snow(&old, &new, Some((p, b)), &Default::default(), &mut stats).unwrap().0;
            (frame, stats)
        };
        let (control, c) = run(Pivot::Off, Some(0.));
        assert_eq!(c.matched, 3);
        let (observe, o) = run(Pivot::Observe, Some(0.));
        assert_eq!(control, observe);
        assert!(o.retry.partial && o.retry.status == "would_show");
        assert_eq!(o.retry.candidate, Some(5));
        let (show, m) = run(Pivot::Show, Some(0.));
        assert_ne!(control, show);
        assert!(m.retry.partial && m.retry.status == "shown");
        assert_eq!((m.matched, m.locked, m.skinned_matched), (5, 2, 3));
        assert_eq!(run(Pivot::Show, None).0, control);
        assert_eq!(run(Pivot::Show, Some(101.)).0, control);
        assert_eq!(old, mixed(p, 0.));
        assert_eq!(new, mixed(b, 5.));
    }

    #[test]
    fn follow_retry_is_paired_and_render_only() {
        use super::super::{Motion, Pivot, Retry};
        use glam::{Mat4 as M, Vec3};
        let p = piney_world::draw::screen(&piney_world::camera::VIEW_SCREEN);
        let b = p * M::from_translation(Vec3::X * 600.);
        let old = follow_scene(p, 4);
        let new = follow_scene(b, 4);
        for mode in [Pivot::Off, Pivot::Observe, Pivot::Show] {
            let mut stats = Motion {
                enabled: true,
                retry: Retry { mode, target_travel: Some(5.), ..Default::default() },
                ..Default::default()
            };
            let res = midpoint_with_snow(&old, &new, Some((p, b)), &Default::default(), &mut stats);
            assert_eq!(res.is_ok(), mode == Pivot::Show);
            if mode != Pivot::Off {
                assert_eq!(stats.retry.strict, Some(0));
                assert_eq!(stats.retry.candidate, Some(4));
                assert_eq!(stats.retry.locked, Some(4));
                assert_eq!(stats.retry.status, if mode == Pivot::Show { "shown" } else { "would_show" });
            }
            assert_eq!(new, follow_scene(b, 4));
            assert_eq!(old, follow_scene(p, 4));
        }
    }

    #[test]
    fn retry_keeps_cuts_and_small_matches_out() {
        use super::super::{Motion, Pivot, Retry};
        use glam::{Mat4 as M, Vec3};
        let p = piney_world::draw::screen(&piney_world::camera::VIEW_SCREEN);
        for (travel, angle, target, count, why) in [
            (600., 0., None, 4, "not_follow"),
            (600., 0., Some(101.), 4, "target_jump"),
            (600., 0., Some(0.), 1, "few_static"),
            (600., 0.4, Some(0.), 4, "angle_or_matrix"),
            (2400., 0., Some(0.), 4, "travel"),
            (200., 0., Some(0.), 4, ""),
        ] {
            let b = p * M::from_rotation_y(angle) * M::from_translation(Vec3::X * travel);
            let mut stats = Motion {
                enabled: true,
                retry: Retry { mode: Pivot::Show, target_travel: target, ..Default::default() },
                ..Default::default()
            };
            let res = midpoint_with_snow(
                &follow_scene(p, count),
                &follow_scene(b, count),
                Some((p, b)),
                &Default::default(),
                &mut stats,
            );
            assert_eq!(stats.retry.status, why);
            assert_eq!(res.is_ok(), why.is_empty());
        }
    }

    #[test]
    fn camera_halfway_keeps_the_pivot_and_only_moves_confirmed_scenery() {
        use glam::{Mat4 as M, Vec3};
        let p = piney_world::draw::screen(&piney_world::camera::VIEW_SCREEN);
        let pivot = M::from_translation(Vec3::Z * 800.0);
        let turn = |theta| p * pivot * M::from_rotation_y(theta);
        let (a, b) = (turn(0.0), turn(0.08));
        let h = half_camera((a, b)).unwrap();
        let at_mid = h * a.as_dmat4();
        let point = Vec3::new(250.0, 20.0, 400.0).extend(1.0);
        let screen = |m: M, v| {
            let q: glam::Vec4 = m * v;
            q.truncate().truncate() / q.w
        };
        assert!(screen(at_mid.as_mat4(), point).distance(screen(turn(0.04), point)) < 0.01);
        assert!(screen(at_mid.as_mat4(), Vec3::ZERO.extend(1.0)).distance(screen(a, Vec3::ZERO.extend(1.0))) < 0.01);
        let building = |cam: M| {
            let mut cmd = draw(3, 0.0);
            let Cmd::Model(m) = &mut cmd else { unreachable!() };
            m.nodes.clear();
            m.to_screen = cam.to_cols_array_2d();
            scene(vec![cmd])
        };
        let mut stats = super::super::Motion { enabled: true, ..Default::default() };
        let (frame, _, _, _) =
            midpoint_with_snow(&building(a), &building(b), Some((a, b)), &Default::default(), &mut stats).unwrap();
        let Cmd::Model(mid) = &frame.cmds[0] else { unreachable!() };
        assert_eq!((stats.matched, stats.curved), (1, 1));
        assert!(screen(M::from_cols_array_2d(&mid.to_screen), point).distance(screen(turn(0.04), point)) < 0.01);
        let (mut left, mut right) = (building(a), building(b));
        left.widen(51);
        right.widen(51);
        let mut stats = super::super::Motion { enabled: true, ..Default::default() };
        let (wide, ..) = midpoint_with_snow(&left, &right, Some((a, b)), &Default::default(), &mut stats).unwrap();
        let Cmd::Model(mid) = &wide.cmds[0] else { unreachable!() };
        assert_eq!((stats.matched, stats.curved), (1, 1));
        let expected = screen(turn(0.04), point) + glam::Vec2::X * 51.;
        assert!(screen(M::from_cols_array_2d(&mid.to_screen), point).distance(expected) < 0.02);
        assert!(half_camera((a, turn(1.0))).is_none());
        assert!(half_camera((a, b * M::from_scale(Vec3::splat(1.25)))).is_none());
    }

    #[test]
    fn do_not_blend_replaced_figures_or_equipment() {
        let Cmd::Model(a) = draw(1, 0.0) else { unreachable!() };
        let mut b = a.clone();
        b.shape = Some("replacement".into());
        assert!(!super::compatible(&a, &b));
        b.shape = None;
        b.wears = Some(vec!["arm.30".into()].into());
        assert!(!super::compatible(&a, &b));
        b.wears = None;
        b.item = Some("weapon1.82".into());
        assert!(!super::compatible(&a, &b));
    }

    #[test]
    fn original_detail_only_changes_the_model_hint() {
        let mut a = scene(vec![draw(2, 0.0)]);
        let mut expected = a.clone();
        let Cmd::Model(m) = &mut expected.cmds[0] else { unreachable!() };
        m.finer = None;
        super::super::Clock { original_detail: true, ..Default::default() }.detail(&mut a);
        assert_eq!(a, expected);
    }

    #[test]
    fn queued_game_frames_survive_extra_poses_and_scene_cuts() {
        use crate::deck::History;
        use crate::extra::catch_up::CatchUp;
        let mut h = History::default();
        let mut queue = CatchUp::default();
        let key = Some([0; 6]);
        let mut poses = Vec::new();
        for tick in 0..30 {
            let source = scene(vec![draw(1, tick as f32 * 2.0)]);
            queue.stepped(source.clone(), None, |_, _| unreachable!());
            if let Ok((mid, count, _, _)) = h.advance(key, true, queue.pair(), None, None) {
                assert_eq!(count, 1);
                assert_eq!(mid, scene(vec![draw(1, tick as f32 * 2.0 - 1.0)]));
                poses.push(mid);
            }
            assert_eq!(queue.latest(), Some(&source));
            assert!(queue.pending());
            queue.draw(|f, _| poses.push(f.clone()));
            assert!(!queue.pending());
            assert_eq!(queue.latest(), Some(&source));
        }
        assert_eq!(poses.len(), 59);
        for (i, pose) in poses.iter().enumerate() {
            assert_eq!(*pose, scene(vec![draw(1, i as f32)]));
        }
        queue.stepped(scene(vec![draw(1, 62.0)]), None, |_, _| unreachable!());
        assert!(h.advance(Some([1; 6]), true, queue.pair(), None, None).is_err());
        assert!(h.advance(Some([1; 6]), false, queue.pair(), None, None).is_err());
        assert!(h.advance(None, true, queue.pair(), None, None).is_err());
    }
    #[test]
    fn fast_forward_is_opt_in_by_keyboard_in_the_trial_profile() {
        let profile = crate::settings::Settings::read("rewind = false\nfast_forward_button = \"none\"\n");
        let cfg = crate::extra::fast::Config::of(&profile);
        assert!(cfg.button.is_none());
    }
}
