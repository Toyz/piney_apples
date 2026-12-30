//! Optional render-only field snow. systems/snow.rs owns all simulation,
//! including spawn, wrapping, random numbers and the ten startup falls.
//! Collect the normal effects-layer requests in stable flake order BEFORE
//! visibility filtering. Depth sorting can change their final positions in
//! Frame::cmds. This side table is transient and never enters a save state.
use piney_render::{Cmd, Frame, Prim};
use piney_world::sprite::EffSprite;
use std::cell::RefCell;
use std::collections::HashMap;

struct Flake {
    file: &'static str,
    name: &'static str,
    xyz: [f32; 3],
    prim: Option<Prim>,
}

thread_local! {
    static CAPTURE: RefCell<Option<Vec<Flake>>> = const { RefCell::new(None) };
}

fn is_flake(s: &EffSprite) -> bool {
    s.layer == piney_world::draw::EFF_LAYER
        && s.pattern == 0
        && matches!(
            s.eff,
            "EFF_sfg8sno1"
                | "EFF_sfg8sno2"
                | "EFF_sfg8sno3"
                | "EFF_sfg8sno4"
                | "EFF_sfh8sno1"
                | "EFF_sfh8sno2"
                | "EFF_sfh8sno3"
                | "EFF_sfh8sno4"
        )
}

pub(crate) fn watching(s: &EffSprite) -> bool {
    is_flake(s) && CAPTURE.with_borrow(Option::is_some)
}

pub(crate) fn remember(s: &EffSprite, prim: Option<&Prim>) {
    CAPTURE.with_borrow_mut(|slot| {
        if let Some(batch) = slot {
            batch.push(Flake {
                file: s.file,
                name: s.eff,
                xyz: std::array::from_fn(|i| f32::from_bits(s.pos[i])),
                prim: prim.cloned(),
            });
        }
    });
}

#[derive(Default)]
pub(crate) struct Frames {
    previous: Vec<Flake>,
    current: Vec<Flake>,
}

impl Frames {
    pub fn capture(&mut self, step: impl FnOnce() -> Frame) -> Frame {
        CAPTURE.set(Some(std::mem::take(&mut self.previous)));
        CAPTURE.with_borrow_mut(|batch| batch.as_mut().unwrap().clear());
        let result = step();
        self.previous = std::mem::replace(&mut self.current, CAPTURE.take().unwrap_or_default());
        super::widen_sprites(result.width, self.current.iter_mut().filter_map(|s| s.prim.as_mut()));
        result
    }

    pub fn visible(&self) -> usize {
        self.current.iter().filter(|f| f.prim.is_some()).count()
    }

    pub fn apply(&self, mid: &mut Frame) -> usize {
        if self.current.is_empty() || self.previous.len() != self.current.len() {
            return 0;
        }
        // Match against the exact packet we just sent. Refuse a collision,
        // a changed packet or a non-snow command at the same screen position.
        let key = |p: &Prim| p.verts.first().map(|v| (v.x.to_bits(), v.y.to_bits(), v.z));
        let mut indices = HashMap::new();
        for (i, cmd) in mid.cmds.iter().enumerate() {
            if let Cmd::Prim(p) = cmd
                && p.verts.len() == 4
                && let Some(k) = key(p)
            {
                indices.entry(k).and_modify(|v| *v = None).or_insert(Some(i));
            }
        }
        let mut count = 0;
        for (old, new) in self.previous.iter().zip(&self.current) {
            let (Some(a), Some(b)) = (&old.prim, &new.prim) else { continue };
            if old.name != new.name
                || old.file != new.file
                || a.kind != b.kind
                || a.verts.len() != 4
                || b.verts.len() != 4
                || a.state.texture != b.state.texture
                || old.xyz.iter().zip(new.xyz).any(|(x, y)| !(x - y).is_finite() || (x - y).abs() > 64.0)
            {
                continue;
            }
            // The world-space bound rejects respawn and map wraps. Only
            // interpolate finite, modest changes through a moving camera.
            let mut moved = false;
            let valid = a.verts.iter().zip(&b.verts).all(|(x, y)| {
                moved |= x.x != y.x || x.y != y.y;
                x.u == y.u && x.v == y.v && (x.x - y.x).abs() <= 128.0 && (x.y - y.y).abs() <= 112.0
            });
            if !valid || !moved {
                continue;
            }
            let Some(&Some(idx)) = key(b).and_then(|k| indices.get(&k)) else { continue };
            let Cmd::Prim(p) = &mut mid.cmds[idx] else { continue };
            if p != b {
                continue;
            }
            for (v, prev) in p.verts.iter_mut().zip(&a.verts) {
                v.x = v.x.midpoint(prev.x);
                v.y = v.y.midpoint(prev.y);
                v.z = v.z.midpoint(prev.z);
            }
            count += 1;
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piney_render::{Blend, DrawState, PrimKind, Vertex};
    use piney_world::sprite::EffState;

    fn sprite(name: &'static str, pos: f32) -> EffSprite {
        EffSprite::new(
            "field",
            name,
            [pos.to_bits(), 0, 0, 1f32.to_bits()],
            0,
            piney_world::draw::EFF_LAYER,
            EffState::fogged(true),
        )
    }
    fn prim(x: f32) -> Prim {
        let verts = [(0.0, 0.0), (2.0, 0.0), (0.0, 2.0), (2.0, 2.0)]
            .map(|(dx, dy)| Vertex { x: x + dx, y: dy, z: 12, ..Default::default() })
            .to_vec();
        Prim { kind: PrimKind::Strip, gouraud: false, state: DrawState::sprite(Blend::MIX, None), verts }
    }
    fn frame(cmds: Vec<Cmd>) -> Frame {
        Frame { cmds, ..Frame::new() }
    }
    #[test]
    fn only_weather_flakes_on_the_effects_layer() {
        let mut s = sprite("EFF_sfg8sno2", 1.0);
        assert!(is_flake(&s));
        assert!(!watching(&s));
        s.layer = 0;
        assert!(!is_flake(&s));
        assert!(!is_flake(&sprite("EFF_sfa8fir1", 0.0)));
        assert!(!is_flake(&sprite("EFF_sfh8sno5", 0.0)));
    }
    #[test]
    fn wide_snow_keeps_the_same_translation_as_the_frame() {
        let mut h = Frames::default();
        let mut capture = |x| {
            h.capture(|| {
                let packet = prim(x);
                remember(&sprite("EFF_sfg8sno1", 1.), Some(&packet));
                let mut f = frame(vec![Cmd::Prim(packet)]);
                f.widen(51);
                f
            })
        };
        capture(10.);
        let mut f = capture(18.);
        assert_eq!(h.apply(&mut f), 1);
        let Cmd::Prim(p) = &f.cmds[0] else { unreachable!() };
        assert_eq!(p.verts[0].x, 65.);
    }
    #[test]
    fn sorted_and_culled_snow_keeps_identity_without_touching_hud_or_sources() {
        let mut h = Frames::default();
        let s = sprite("EFF_sfh8sno1", 1.0);
        h.capture(|| {
            assert!(watching(&s));
            remember(&s, Some(&prim(8.0)));
            remember(&s, None);
            remember(&s, Some(&prim(90.0)));
            Frame::new()
        });
        let new = h.capture(|| {
            remember(&s, Some(&prim(12.0)));
            remember(&s, Some(&prim(27.0)));
            remember(&s, Some(&prim(84.0)));
            frame([84.0, 101.0, 27.0, 12.0].map(|x| Cmd::Prim(prim(x))).to_vec())
        });
        let mut mid = new.clone();
        assert_eq!(h.apply(&mut mid), 2);
        assert_eq!(mid, frame([87.0, 101.0, 27.0, 10.0].map(|x| Cmd::Prim(prim(x))).to_vec()));
        assert_eq!(new.cmds[0], Cmd::Prim(prim(84.0)));
        assert!(!watching(&s));
    }
    #[test]
    fn reject_resets_new_ids_and_ambiguity() {
        for (name, pos, x, copies) in [
            ("EFF_sfg8sno1", 2600.0, 14.0, 1),
            ("EFF_sfg8sno2", 0.0, 14.0, 1),
            ("EFF_sfg8sno1", 0.0, 260.0, 1),
            ("EFF_sfg8sno1", 0.0, 14.0, 2),
        ] {
            let mut h = Frames::default();
            h.capture(|| {
                remember(&sprite("EFF_sfg8sno1", 0.0), Some(&prim(10.0)));
                Frame::new()
            });
            let mut new = h.capture(|| {
                remember(&sprite(name, pos), Some(&prim(x)));
                frame(vec![Cmd::Prim(prim(x)); copies])
            });
            assert_eq!(h.apply(&mut new), 0);
        }
    }
}
