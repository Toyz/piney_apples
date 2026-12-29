//! Per-step observations on the game thread. No state enters a save or a replay.
use std::cell::Cell;
#[derive(Default, Clone, Copy)]
pub struct Probe {
    town: bool,
    pub desired: Option<f32>,
    pub release: bool,
    pub target_delta: Option<f32>,
    pub axis_dot: Option<f32>,
    pub smoke: usize,
    pub ships: Option<u32>,
    pub line_face: Option<usize>,
    pub sphere_face: Option<usize>,
    pub sphere_offset: f32,
    pub area: Option<i32>,
    pub centre: Option<(i32, i32)>,
    pub ground: u32,
    pub covers: u32,
    pub fading: u32,
    pub selection: u64,
    pub opacity: u64,
    pub raw_return: f32,
    pub shown_radius: Option<f32>,
    pub candidate: Option<f32>,
    pub screen: Option<glam::Mat4>,
    pub follow: Option<Follow>,
    scene: Option<[i32; 6]>,
    show: bool,
    pub player_steps: u32,
    pub player_dust: u32,
    pub other_dust: u32,
    pub camera: u32,
    pub line: bool,
    pub sphere: bool,
    pub offset: f32,
    pub radius: f32,
    pub lights: usize,
    pub draws: u32,
    pub holds: u32,
    pub pattern: Option<u16>,
    pub alpha: Option<i32>,
}
thread_local! {
    static STEP: Cell<Option<Probe>> = const {Cell::new(None)};
}
pub fn begin() {
    STEP.set(Some(Probe::default()));
}
pub fn end() -> Probe {
    STEP.take().unwrap_or_default()
}
/// Record a running footstep effect request after the effect system ran.
/// A successful allocation may still be outside the camera view.
pub fn dust(player: bool, made: bool) {
    observe(|p| {
        if player {
            p.player_steps += 1;
            p.player_dust += u32::from(made);
        } else {
            p.other_dust += u32::from(made);
        }
    });
}
pub(crate) fn observe(f: impl FnOnce(&mut Probe)) {
    if let Some(mut p) = STEP.get() {
        f(&mut p);
        STEP.set(Some(p));
    }
}
/// Compare the same ordinary follow view in two consecutive game steps.
/// Held only in the Deck clock. This cannot enter a memory card or rewind.
#[derive(Clone, Copy)]
pub struct Follow {
    scene: [i32; 6],
    target: glam::Vec3,
    axis: glam::Vec3,
    radius: f32,
    distance: f32,
    contact: bool,
    shown: f32,
}

/// Town-only opt-in. Accept sphere corrections immediately, even during recovery.
pub fn enable_town() {
    observe(|p| p.town = true);
}
pub fn begin_view(scene: Option<[i32; 6]>, last: Option<Follow>, show: bool) {
    STEP.set(Some(Probe { scene, follow: last, show, ..Default::default() }));
}

// Commutative signatures let us distinguish a changed set from a reordered
// set, and a changing fade from changing membership. No disc data is logged.
fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
pub(crate) fn terrain(cover: bool, i: usize, alpha: f32) {
    use piney_desktop::draw::anm::MIN_TRANSPARENCY;
    if alpha < MIN_TRANSPARENCY {
        return;
    }
    observe(|p| {
        if cover {
            p.covers += 1
        } else {
            p.ground += 1
        }
        p.fading += u32::from(alpha < 1.0);
        let key = ((i as u64 + 1) << 1) | u64::from(cover);
        p.selection ^= mix(key);
        p.opacity ^= mix((key << 32) | u64::from(alpha.to_bits()));
    });
}

/// Only ease a large release after contact. Accept every inward correction
/// immediately. A normal zoom, discontinuity or fresh view resets the filter.
fn returning(last: Follow, now: Follow) -> Option<f32> {
    let gap = now.radius - last.shown;
    if last.scene != now.scene
        || last.target.distance(now.target) > 100.0
        || last.axis.dot(now.axis) < 0.98
        || (last.distance - now.distance).abs() > 0.1
        || now.contact
        || !gap.is_finite()
        || gap <= 320.0
        || gap > 2048.0
        || !(last.contact && gap > 350.0 || last.shown < last.radius)
        || last.shown < min_radius(now.scene[0])
        || !last.shown.is_finite()
    {
        return None;
    }
    Some(last.shown + 320.0)
}

// A town wall in the Deck capture held the eye at 47.95 units. Keep the
// old minimum elsewhere and reject collapsed views in every area.
fn min_radius(area: i32) -> f32 {
    if area == 0 { 24.0 } else { 50.0 }
}

type Mat = [[u32; 4]; 4];
/// The active eye and target remain untouched. In view space +Z is forward,
/// so subtracting the held distance from depth moves the eye towards Kite.
/// Keep both matrices together for models, shadows, sprites and interpolation.
pub(crate) fn projection(c: &crate::camera::Camera, area: i32, awake: bool) -> Option<(Mat, Mat)> {
    use crate::camera::{CamId, kind};
    let mut p = STEP.get()?;
    p.area = Some(area);
    let last = p.follow.take();
    STEP.set(Some(p));
    let scene = p.scene?;
    let a = c.list.active();
    if !awake
        || p.camera != 1
        || (p.sphere && area != 0)
        || !((area == 0 && p.town) || (1..=2).contains(&area))
        || scene[0] != area
        || c.list.id() != CamId::Field
        || a.kind != kind::FOLLOW
        || c.puppet_show
        || c.resetting
        || !(min_radius(area)..=1960.0).contains(&p.radius)
    {
        return None;
    }
    let [x, y, z, _] = a.view.map(f32::from_bits);
    let target = glam::Vec3::new(x, y, z);
    let view = piney_data::vu0::to_mat4(&c.world_view);
    let axis = view.row(2).truncate();
    let distance = f32::from_bits(a.dist);
    // Exclude shake, wrapping ambiguities and unusual views.
    let delta = view.transform_point3(target) - glam::Vec3::Z * p.radius;
    if !target.is_finite()
        || !view.is_finite()
        || !distance.is_finite()
        || (axis.length_squared() - 1.0).abs() > 0.001
        || delta.length() > 1.0
    {
        return None;
    }
    p.desired = Some(distance);
    let mut now =
        Follow { scene, target, axis, radius: p.radius, distance, contact: p.line || p.sphere, shown: p.radius };
    let mut result = None;
    if let Some(old) = last {
        if old.scene == scene {
            p.raw_return = p.radius - old.radius;
            p.release = old.contact && !now.contact;
            p.axis_dot = Some(old.axis.dot(now.axis));
            p.target_delta = Some(old.target.distance(now.target));
        }
        p.candidate = returning(old, now);
        if p.show
            && let Some(r) = p.candidate
        {
            let mut v = c.world_view;
            v[3][2] = (f32::from_bits(v[3][2]) - (p.radius - r)).to_bits();
            let screen = piney_data::vu0::mul_matrix(&crate::camera::VIEW_SCREEN, &v);
            p.screen = Some(crate::draw::screen(&screen));
            now.shown = r;
            result = Some((v, screen));
        }
    }
    p.shown_radius = Some(now.shown);
    p.follow = Some(now);
    STEP.set(Some(p));
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projection_only_shortens_the_drawn_view_and_leaves_the_camera_alone() {
        use crate::camera::{Camera, Scheme};
        let sp = [1500.5, -2500.25, 30., 1.].map(f32::to_bits);
        let mut c = Camera::new(piney_data::volume::Volume::Inf, sp, [0; 4], 3, Scheme::new(0));
        c.set(sp);
        let original = c.clone();
        let scene = [2; 6];
        begin_view(Some(scene), None, true);
        observe(|p| {
            p.camera = 1;
            p.radius = 970.;
        });
        assert!(projection(&c, 2, true).is_none());
        let f = end().follow.unwrap();
        let prior = Some(Follow { contact: true, radius: 120., shown: 120., ..f });
        begin_view(Some(scene), prior, false);
        observe(|p| {
            p.camera = 1;
            p.radius = 970.;
        });
        assert!(projection(&c, 2, true).is_none());
        assert_eq!(end().candidate, Some(440.));
        begin_view(Some(scene), prior, true);
        observe(|p| {
            p.camera = 1;
            p.radius = 970.;
        });
        let (view, screen) = projection(&c, 2, true).unwrap();
        let p = end();
        let head = piney_data::vu0::to_mat4(&view).transform_point3(f.target);
        assert!(head.abs_diff_eq(glam::Vec3::Z * 440., 0.05));
        assert_eq!(p.screen, Some(crate::draw::screen(&screen)));
        assert_eq!(c, original);
        // Town contact is retained as history but must never move the eye.
        begin_view(Some([0; 6]), None, true);
        enable_town();
        observe(|p| {
            p.camera = 1;
            p.radius = 970.;
            p.sphere = true;
        });
        assert!(projection(&c, 0, true).is_none());
        let last = end().follow.unwrap();
        assert!(last.contact);
        begin_view(Some([0; 6]), Some(Follow { radius: 47.95, shown: 47.95, ..last }), true);
        enable_town();
        observe(|p| {
            p.camera = 1;
            p.radius = 970.;
        });
        assert!(projection(&c, 0, true).is_some());
        let sample = end();
        assert!(sample.release);
        assert!((sample.shown_radius.unwrap() - 367.95).abs() < 0.01);
        assert_eq!(c, original);
        for (area, awake, hit) in [(0, true, false), (2, false, false), (2, true, true)] {
            begin_view(Some(scene), prior, true);
            observe(|p| {
                p.camera = 1;
                p.radius = 970.;
                p.line = hit;
            });
            assert!(projection(&c, area, awake).is_none());
            assert!(end().screen.is_none());
        }
    }
    #[test]
    fn town_wall_release_replays_observed_radius_and_rejects_new_contact() {
        let a = Follow {
            scene: [0; 6],
            target: glam::Vec3::ZERO,
            axis: glam::Vec3::Z,
            radius: 47.95,
            distance: 1950.,
            contact: true,
            shown: 47.95,
        };
        let b = Follow { target: glam::Vec3::X * 38., radius: 1950., shown: 1950., contact: false, ..a };
        let next = returning(a, b).unwrap();
        assert!((next - 367.95).abs() < 0.01);
        assert!(returning(Follow { shown: next, ..b }, a).is_none());
        assert!(returning(Follow { shown: 10., ..a }, b).is_none());
        assert!(returning(a, Follow { distance: 970., ..b }).is_none());
        assert!(returning(a, Follow { scene: [1; 6], ..b }).is_none());
    }
    #[test]
    fn only_contact_release_is_eased() {
        let a = Follow {
            scene: [1; 6],
            target: glam::Vec3::ZERO,
            axis: glam::Vec3::Z,
            radius: 119.,
            distance: 1950.,
            contact: true,
            shown: 119.,
        };
        let b = Follow { radius: 1950., shown: 1950., contact: false, ..a };
        let mut old = a;
        let mut steps = 0;
        while let Some(r) = returning(old, b) {
            assert!(r > old.shown && r < b.radius && r - old.shown <= 320.);
            old = Follow { shown: r, ..b };
            steps += 1;
            assert!(steps < 7);
        }
        assert_eq!(steps, 5);
        for n in [
            a,
            Follow { scene: [2; 6], ..b },
            Follow { axis: glam::Vec3::X, ..b },
            Follow { target: glam::Vec3::X * 101., ..b },
            Follow { distance: 1800., ..b },
            Follow { contact: true, ..b },
        ] {
            assert!(returning(a, n).is_none());
        }
        assert!(returning(Follow { contact: false, ..a }, b).is_none());
        assert!(returning(b, a).is_none());
    }
    #[test]
    fn tile_signatures_distinguish_fading_and_membership() {
        begin();
        terrain(false, 12, 1.);
        terrain(true, 1, 0.5);
        let a = end();
        begin();
        terrain(true, 1, 0.4);
        terrain(false, 12, 1.);
        terrain(false, 90, 0.);
        let b = end();
        assert_eq!(a.selection, b.selection);
        assert_ne!(a.opacity, b.opacity);
        assert_eq!((b.ground, b.covers, b.fading), (1, 1, 1));
        begin();
        terrain(false, 13, 1.);
        terrain(true, 1, 0.5);
        assert_ne!(end().selection, a.selection);
    }
    #[test]
    fn each_probe_is_opt_in_and_fresh() {
        observe(|p| p.line = true);
        begin();
        observe(|p| p.holds += 1);
        observe(|p| p.pattern = Some(0));
        dust(true, false);
        dust(true, true);
        dust(false, true);
        let p = end();
        assert_eq!((p.player_steps, p.player_dust, p.other_dust), (2, 1, 1));
        assert!(!p.line && p.holds == 1 && p.pattern == Some(0));
        assert!(end().pattern.is_none());
    }
}

type Observer = fn(usize, i16, &piney_render::Prim);
thread_local! {static MASK:Cell<Option<Observer>>=const{Cell::new(None)};}
pub fn with_masks<R>(observer: Observer, f: impl FnOnce() -> R) -> R {
    struct Reset(Option<Observer>);
    impl Drop for Reset {
        fn drop(&mut self) {
            MASK.set(self.0);
        }
    }
    let _reset = Reset(MASK.replace(Some(observer)));
    f()
}
pub(crate) fn mask(slot: usize, layer: i16, p: &piney_render::Prim) {
    if let Some(f) = MASK.get() {
        f(slot, layer, p)
    }
}
