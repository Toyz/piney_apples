//! Presentation-only room glows. Identify the source before visibility and
//! sorting. A packet must still belong uniquely to this sprite in the frame.
//! Never tick the lamp, change its random phase or advance the UV pattern.
use piney_render::{Cmd, Frame, Prim};
use piney_world::sprite::EffSprite;
use std::cell::RefCell;

#[derive(Clone, Copy, Default)]
pub(crate) struct Counts {
    pub visible: usize,
    pub paired: usize,
    pub alpha: usize,
    pub moved: usize,
    pub applied: usize,
}
struct Lamp {
    file: &'static str,
    effect: &'static str,
    position: [u32; 4],
    prim: Option<Prim>,
}
thread_local! {static LAMPS:RefCell<Option<Vec<Lamp>>>=const {RefCell::new(None)};}
pub(crate) fn watching(s: &EffSprite) -> bool {
    s.layer == piney_world::draw::EFF_LAYER
        && matches!(s.eff, "EFF_0lel0_" | "EFF_0lec0_" | "EFF_0lec1_" | "EFF_0leb0_" | "EFF_0let0_" | "EFF_0let1_")
        && LAMPS.with_borrow(Option::is_some)
}
pub(crate) fn remember(s: &EffSprite, prim: Option<&Prim>) {
    LAMPS.with_borrow_mut(|v| {
        if let Some(v) = v {
            v.push(Lamp { file: s.file, effect: s.eff, position: s.pos, prim: prim.cloned() });
        }
    });
}
#[derive(Default)]
pub(crate) struct Frames {
    old: Vec<Lamp>,
    new: Vec<Lamp>,
}
fn same(a: &Lamp, b: &Lamp) -> bool {
    a.file == b.file && a.effect == b.effect && a.position == b.position
}
impl Frames {
    pub fn empty(&self) -> bool {
        self.new.is_empty()
    }
    pub fn capture(&mut self, step: impl FnOnce() -> Frame) -> Frame {
        struct Guard;
        impl Drop for Guard {
            fn drop(&mut self) {
                LAMPS.set(None);
            }
        }
        let _guard = Guard;
        self.old.clear();
        LAMPS.set(Some(std::mem::take(&mut self.old)));
        let f = step();
        self.old = std::mem::replace(&mut self.new, LAMPS.take().unwrap_or_default());
        super::widen_sprites(f.width, self.new.iter_mut().filter_map(|l| l.prim.as_mut()));
        f
    }
    pub fn apply(&self, frame: &mut Frame, show: bool) -> Counts {
        let mut c = Counts::default();
        if self.new.is_empty() {
            return c;
        }
        for lamp in &self.new {
            let Some(b) = lamp.prim.as_ref() else { continue };
            c.visible += 1;
            let mut old = self.old.iter().filter(|l| same(l, lamp));
            let Some(a) = old.next().and_then(|l| l.prim.as_ref()) else { continue };
            if old.next().is_some()
                || self.new.iter().filter(|l| same(l, lamp)).count() != 1
                || a.kind != b.kind
                || a.state.texture != b.state.texture
                || a.state.blend != b.state.blend
                || a.verts.len() != b.verts.len()
                || !matches!(b.verts.len(), 2 | 4)
                || !a.verts.iter().zip(&b.verts).all(|(u, v)| (u.x - v.x).abs() <= 128. && (u.y - v.y).abs() <= 112.)
            {
                continue;
            }
            let mut matches = frame.cmds.iter_mut().filter_map(|cmd| match cmd {
                Cmd::Prim(p) if *p == *b => Some(p),
                _ => None,
            });
            let Some(packet) = matches.next() else { continue };
            if matches.next().is_some() {
                continue;
            }
            c.paired += 1;
            let alpha = a.verts.iter().zip(&b.verts).any(|(u, v)| u.rgba.0[3] != v.rgba.0[3]);
            let moved = a.verts.iter().zip(&b.verts).any(|(u, v)| u.x != v.x || u.y != v.y);
            c.alpha += usize::from(alpha);
            c.moved += usize::from(moved);
            if !show || !(alpha || moved) {
                continue;
            }
            for (v, u) in packet.verts.iter_mut().zip(&a.verts) {
                v.x = v.x.midpoint(u.x);
                v.y = v.y.midpoint(u.y);
                v.z = v.z.midpoint(u.z);
                v.rgba.0[3] = v.rgba.0[3].midpoint(u.rgba.0[3]);
            }
            c.applied += usize::from(*packet != *b);
        }
        c
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use piney_render::{Blend, DrawState, PrimKind, Vertex};
    fn lamp(x: f32, a: u8) -> Lamp {
        let mut v = Vertex { x, u: x, ..Default::default() };
        v.rgba.0 = [30, 40, 50, a];
        Lamp {
            position: [1; 4],
            file: "room",
            effect: "EFF_0lel0_",
            prim: Some(Prim {
                kind: PrimKind::Strip,
                gouraud: false,
                state: DrawState::sprite(Blend::MIX, None),
                verts: vec![v; 4],
            }),
        }
    }
    #[test]
    fn only_intermediate_alpha_and_position_change() {
        let mut h = Frames { old: vec![lamp(20., 100)], new: vec![lamp(26., 120)] };
        let mut f = Frame::new();
        f.cmds.push(Cmd::Prim(h.new[0].prim.clone().unwrap()));
        let original = f.clone();
        assert_eq!(h.apply(&mut f, false).alpha, 1);
        assert_eq!(f, original);
        assert_eq!(h.apply(&mut f, true).applied, 1);
        let Cmd::Prim(p) = &f.cmds[0] else { unreachable!() };
        assert_eq!((p.verts[0].x, p.verts[0].u, p.verts[0].rgba.0), (23., 26., [30, 40, 50, 110]));
        assert_eq!(h.new[0].prim.as_ref().unwrap().verts[0].rgba.0[3], 120);
        let mut dup = original.clone();
        dup.cmds.push(dup.cmds[0].clone());
        assert_eq!(h.apply(&mut dup, true).paired, 0);
        h.old[0].position[0] += 1;
        assert_eq!(h.apply(&mut original.clone(), true).paired, 0);
        h.old[0] = lamp(600., 100);
        assert_eq!(h.apply(&mut original.clone(), true).paired, 0);
        h.old[0].prim = None;
        assert_eq!(h.apply(&mut original.clone(), true).paired, 0);
    }
}
