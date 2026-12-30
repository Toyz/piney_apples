//! Hold all changes in the presentation frame. Keep game ticks, item grants,
//! deadlines and the originals used by framebuffer feedback intact.
use piney_fieldui::bubble_sample::Bubble;
use piney_render::{Cmd, Frame, Prim, TexRef, VertexEdits};

#[derive(Clone, Copy, Default)]
pub(crate) struct Options {
    pub smooth: bool,
    pub hud: bool,
    pub gate: bool,
    pub field: bool,
    pub bubbles_off: bool,
    pub owners: bool,
    pub ember: bool,
    pub reflection: bool,
    pub fine: bool,
}

fn label(p: &Prim, id: u32) -> bool {
    matches!(p.state.texture.as_ref().map(|t| &t.tex),Some(TexRef::Upload(n)) if *n==id)
}

// Each window is a seven-part packet group. Find it and all its text
// before writing any vertices. Partial groups must never slide apart.
pub(super) fn bubbles(frame: &mut Frame, old: &[Bubble], new: &[Bubble], apply: bool) -> [usize; 3] {
    let mut stats = [new.len(), 0, 0];
    for b in new {
        let Some(id) = b.upload else { continue };
        if b.pieces.len() != 7 || new.iter().filter(|p| p.slot == b.slot || p.upload == Some(id)).count() != 1 {
            continue;
        }
        let mut candidates = old.iter().filter(|a| a.slot == b.slot && a.who == b.who);
        let Some(a) = candidates.next() else { continue };
        if candidates.next().is_some()
            || a.pieces.len() != 7
            || a.upload.is_none()
            || a.width != b.width
            || a.lift != b.lift
            || b.life <= 0
            || a.life.checked_sub(1) != Some(b.life)
        {
            continue;
        }
        let Some((p, q)) = a.pieces[0].verts.first().zip(b.pieces[0].verts.first()) else { continue };
        let (dx, dy) = (p.x - q.x, p.y - q.y);
        if !dx.is_finite() || !dy.is_finite() || dx.abs() > 64. || dy.abs() > 48. {
            continue;
        }
        let mut window = frame
            .cmds
            .windows(7)
            .enumerate()
            .filter(|(_, slice)| slice.iter().zip(&b.pieces).all(|(c, p)| matches!(c,Cmd::Prim(x) if x==p)));
        let Some((start, _)) = window.next() else { continue };
        if window.next().is_some() || !frame.cmds.iter().any(|c| matches!(c,Cmd::Prim(p) if label(p,id))) {
            continue;
        }
        stats[1] += 1;
        if !apply || (dx == 0. && dy == 0.) {
            continue;
        }
        for (i, c) in frame.cmds.iter_mut().enumerate() {
            let Cmd::Prim(p) = c else { continue };
            if (start..start + 7).contains(&i) || label(p, id) {
                for v in &mut p.verts {
                    v.x += dx * 0.5;
                    v.y += dy * 0.5;
                }
            }
        }
        stats[2] += 1;
    }
    stats
}

fn reflection(e: &VertexEdits) -> bool {
    matches!(
        e.tex,
        Some(TexRef::SampledFrame { width: 128, height: 128 } | TexRef::SampledFrame { width: 512, height: 512 })
    ) && !e.st.is_empty()
        && e.z.is_empty()
        && e.rgb.is_empty()
}
pub(super) fn resolution(frame: &mut Frame) {
    for cmd in frame.cmds.iter_mut().filter(|c| super::pose::is_water(c)) {
        if let Cmd::Model(m) = cmd
            && let Some(ed) = &mut m.edits
            && reflection(ed)
        {
            std::sync::Arc::make_mut(&mut ed.0).tex = Some(TexRef::SampledFrame { width: 512, height: 512 });
        }
    }
}
// Compare identity and ST topology before changing any part of WaterZero.
// Reject large on-screen projection jumps and unsigned coordinate wraps.
fn half_st(a: &VertexEdits, b: &mut VertexEdits, show: bool) -> Option<bool> {
    if !reflection(a) || !reflection(b) || a.tex != b.tex || a.st.len() != b.st.len() {
        return None;
    }
    let mut changed = false;
    for ((m, i, u), (n, j, v)) in a.st.iter().zip(&b.st) {
        if (m, i) != (n, j) {
            return None;
        }
        for k in 0..2 {
            if u[k].abs_diff(v[k]) > 64 {
                return None;
            }
        }
    }
    if show {
        for ((_, _, u), (_, _, v)) in a.st.iter().zip(&mut b.st) {
            for k in 0..2 {
                let mid = u[k].midpoint(v[k]);
                changed |= mid != v[k];
                v[k] = mid;
            }
        }
    }
    Some(changed)
}
pub(super) fn water(old: &Frame, mid: &mut Frame, show: bool) -> [usize; 3] {
    let mut stats = [0; 3];
    for cmd in mid.cmds.iter_mut().filter(|c| super::pose::is_water(c)) {
        let Cmd::Model(m) = cmd else { continue };
        if !m.edits.as_ref().is_some_and(|e| reflection(e)) {
            continue;
        }
        stats[0] += 1;
        let mut matches = old.cmds.iter().filter_map(|c| {
            let Cmd::Model(a) = c else { return None };
            let e = a.edits.as_ref()?;
            (super::pose::compatible(a, m) && reflection(e)).then_some(e)
        });
        let Some(prev) = matches.next() else { continue };
        if matches.next().is_some() {
            continue;
        }
        let cur = m.edits.as_mut().unwrap();
        if let Some(changed) = half_st(prev, std::sync::Arc::make_mut(&mut cur.0), show) {
            stats[1] += 1;
            stats[2] += usize::from(changed)
        }
    }
    stats
}

#[cfg(test)]
mod tests {
    use super::*;
    use piney_render::{Blend, DrawState, PrimKind, TexState, Vertex};
    fn tile(x: f32, id: Option<u32>) -> Prim {
        Prim {
            kind: PrimKind::Sprite,
            gouraud: false,
            state: DrawState::sprite(Blend::MIX, id.map(|v| TexState::modulate(TexRef::Upload(v)))),
            verts: vec![Vertex { x, ..Default::default() }; 2],
        }
    }
    fn bubble(life: i16, x: f32) -> Bubble {
        Bubble {
            who: 3,
            life,
            upload: Some(9),
            pieces: (0..7).map(|i| tile(x + i as f32, None)).collect(),
            ..Default::default()
        }
    }
    #[test]
    fn all_pieces_and_label_move_together_in_wide() {
        let mut a = bubble(100, 10.);
        let mut b = bubble(99, 23.);
        let mut f = Frame::new();
        f.cmds.extend(b.pieces.iter().cloned().map(Cmd::Prim));
        for id in [9, 9, 10] {
            f.cmds.push(Cmd::Prim(tile(28., Some(id))))
        }
        f.widen(51);
        super::super::widen_sprites(f.width, a.pieces.iter_mut().chain(b.pieces.iter_mut()));
        let before = f.clone();
        assert_eq!(bubbles(&mut f, &[a], &[b], true), [1, 1, 1]);
        for (i, (x, y)) in before.cmds.iter().zip(f.cmds).enumerate() {
            let (Cmd::Prim(x), Cmd::Prim(y)) = (x, y) else { unreachable!() };
            assert_eq!(x.verts[0].x - y.verts[0].x, if i < 9 { 6.5 } else { 0. });
        }
    }
    #[test]
    fn skip_reopen_reflow_teleport_or_missing_text() {
        for i in 0..6 {
            let mut b = bubble(99, 20.);
            match i {
                0 => b.life = 119,
                1 => b.who = 7,
                2 => b.lift = 24,
                3 => b = bubble(99, 140.),
                4 => b.pieces.pop().map(drop).unwrap(),
                _ => {}
            }
            let mut f = Frame::new();
            f.cmds.extend(b.pieces.iter().cloned().map(Cmd::Prim));
            if i != 5 {
                f.cmds.push(Cmd::Prim(tile(24., Some(9))))
            }
            let orig = f.clone();
            assert_eq!(bubbles(&mut f, &[bubble(100, 10.)], &[b], true), [1, 0, 0]);
            assert_eq!(orig, f);
        }
    }
    #[test]
    fn water_rejects_a_bad_last_vertex_before_writing() {
        let a = VertexEdits {
            st: vec![(0, 1, [20, 22]), (0, 2, [30, 50])],
            tex: Some(TexRef::SampledFrame { width: 128, height: 128 }),
            ..Default::default()
        };
        let mut b = a.clone();
        b.st[0].2 = [28, 20];
        b.st[1].2 = [500, 50];
        assert_eq!(half_st(&a, &mut b, true), None);
        assert_eq!(b.st[0].2, [28, 20]);
        b.st[1] = a.st[1];
        assert_eq!(half_st(&a, &mut b, true), Some(true));
        assert_eq!(b.st[0].2, [24, 21]);
    }
}
