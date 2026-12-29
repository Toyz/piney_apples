//! A character on the field: `ccChar` (gcmn chara.cpp, 0xe0 bytes) as every
//! entry-controlled character extends it (`ccEntryObj`, entctrl.cpp, 0x1d0
//! bytes; `ccGimmick`; `ccMerchan`, `ccRtownPC`): a body posed by one
//! animation, a place and heading, a transparency, a ground attribute, a
//! collision body. [`Char::fade`] and [`Char::draw`] are `ccChar::Draw`
//! (0x0056b1c0) in a town, with `ccGetCameraTransparency` (INF main
//! 0x001da8b0). The layouts are in docs/engine/field-game.md.

use glam::Mat4;
use piney_data::cc::{FREEZE_DIST, FadeBox};
use piney_data::names;
use piney_data::volume::{Revision, Volume};
use piney_desktop::assets::MoveSet;
use piney_desktop::draw::layers::Layers;

use crate::camera::Sight;
use crate::chara::body::{Body, BodyLook, root};
use crate::chara::pose::Play;
use crate::ee::{self, F, ONE, V4};
use crate::hit;
use crate::town::TownLights;

/// `ccChar::Draw` in a town: `ccGetCameraTransparency(.., 4000, 400)`, and
/// nothing drawn under 0.05.
pub const FADE_FAR: F = 0x457a_0000;
pub const FADE_LEN: F = 0x43c8_0000;
pub const MIN_DRAWN: F = 0x3d4c_cccd;
/// `WORLD_MAN::GO`'s bounds in a town, which `ccPlayer::W2PPos` wraps by.
const BOUND: F = 0x46bb_8000; // 24000
/// `hitAttribute` bit: shaded ground (`WORLD_MAN::SleepDistantLight`).
pub const SHADED: u32 = 0x4_0000;

/// `ccCalcTagPosChar(c, out, offset, mode)` (gcmn 0x0051a500) for a
/// character at `pos`: `ccCalcTagPos` (0x0051a640) puts `pos + offset`
/// (w 1) through `sceVu0RotTransPers(world_screen)`, and with the depth in
/// (0, 0x0fffffff) the point less the GS offset in pixels,
/// `fptosi(x - 28672.0) / 16` and `(y - 29184) / 16` (rounding toward
/// zero); None when behind the camera. The answer: with `mode` 0, 1 when
/// the point is in (-127..640, -31..480), else 0; otherwise 1 inside
/// (-19..532, -15..464), else 2. A wider picture's margin is inside both.
pub fn calc_tag_pos(sight: Sight, pos: V4, offset: V4, mode: i32) -> Option<(i32, i32, i32)> {
    let mut p = ee::vadd(pos, offset);
    p[3] = ONE;
    let v = ee::rot_trans_pers(sight.world_screen, p);
    if !(v[2] > 0 && v[2] < 0x0fff_ffff) {
        return None;
    }
    let x = ee::to_int(ee::sub(ee::from_int(v[0]), 0x46e0_0000)) / 16;
    let y = v[1].wrapping_sub(0x8000).wrapping_add(0xe00) / 16;
    let m = i32::from(sight.margin);
    let r = if mode == 0 {
        i32::from((-127 - m..640 + m).contains(&x) && (-31..480).contains(&y))
    } else if (-19 - m..532 + m).contains(&x) && (-15..464).contains(&y) {
        1
    } else {
        2
    };
    Some((x, y, r))
}

/// Where a foe's life bar stands (`ccMenuCtrl::Disp`, gcmn 0x00520c64):
/// `ccCalcTagPosChar`'s answer 160 over its feet, mode 1, and the point: 0.9
/// of the height up when that is 1, else the very point it asked for, by
/// which "ENEMY" stands at the screen's edge. Japan's Vol. 1 (`first`, INFJ
/// gcmn 0x004d4014) asks at the feet and keeps that point. 0 is behind the
/// camera.
pub fn life_bar_pos(sight: Sight, pos: V4, height: F, first: bool) -> (i32, (i32, i32)) {
    let at = |z: F| calc_tag_pos(sight, pos, [0, 0, z, 0], 1);
    let asked = at(if first { 0 } else { 0x4320_0000 });
    let res = asked.map_or(0, |t| t.2);
    let point = if res == 1 && !first { at(ee::mul(height, 0x3f66_6666)) } else { asked };
    (res, point.map_or((0, 0), |t| (t.0, t.1)))
}

/// `ccPlayer::W2PPos` (gcmn 0x0059b5a0) in a town: x and y less the
/// player's, wrapped into the map's bounds; z kept; w 1.
pub fn w2p(pos: V4, player: V4) -> V4 {
    let (lo, hi) = (ee::neg(BOUND), BOUND);
    let span = ee::sub(hi, lo);
    let half = ee::div(ee::add(lo, hi), 0x4000_0000);
    let wrap = |v: F| -> F {
        if ee::lt(v, ee::sub(lo, half)) {
            ee::add(v, span)
        } else if !ee::le(v, ee::sub(hi, half)) {
            ee::add(v, ee::sub(lo, hi))
        } else {
            v
        }
    };
    [wrap(ee::sub(pos[0], player[0])), wrap(ee::sub(pos[1], player[1])), pos[2], ONE]
}

/// `ccPlayer::P2WPos` (gcmn 0x0059b710) in a town: `pp` plus the
/// player's position (every lane, w then 1), x and y wrapped back into the
/// map's bounds on the player's side of its centre; z `pp`'s own.
pub fn p2w(pp: V4, player: V4) -> V4 {
    let (lo, hi) = (ee::neg(BOUND), BOUND);
    let half = ee::div(ee::add(lo, hi), 0x4000_0000);
    let wrap = |v: F, p: F, pl: F| -> F {
        if ee::lt(pl, half) {
            if ee::le(p, ee::sub(hi, half)) { v } else { ee::add(v, ee::sub(lo, hi)) }
        } else if ee::lt(p, ee::sub(lo, half)) {
            ee::add(v, ee::sub(hi, lo))
        } else {
            v
        }
    };
    let s = ee::vadd(pp, player);
    [wrap(s[0], pp[0], player[0]), wrap(s[1], pp[1], player[1]), pp[2], ONE]
}

/// `ccGetCameraTransparency(pos, width, height, far, fadeLen, &hide)`
/// (`INF SLUS_202.67:0x001da8b0`) for anyone at `pos`, the player at
/// `player` and the camera at `cam` with pitch `deg1`: both points through
/// `ccTransPosW2P`, then the one port ([`piney_battle::geom::camera_transparency`]).
pub fn camera_transparency(volume: Volume, pos: V4, player: V4, cam: V4, deg1: i16, b: FadeBox, hide: &mut bool) -> F {
    piney_battle::geom::camera_transparency(volume, w2p(pos, player), w2p(cam, player), deg1, b, hide)
}

/// `ccChar::Draw`'s fade (gcmn 0x0056b1c0), one rule for every character:
/// `transparency` (+0x88) the camera's times `setTransparency` (+0x8c);
/// not drawn under 0.05 unless the near fade hid it; the shadow's alpha
/// (drawEnv +0xa4) `setTransparency` while the near fade hides it, else
/// `transparency` (INF gcmn 0x0056b4e4-0x0056b54c).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CharFade {
    pub transparency: F,
    pub shadow: F,
    pub hide: bool,
    pub drawn: bool,
}

impl CharFade {
    /// The fade of a character at `set_transparency`: `whole` (its
    /// `transDist` (+0x90) off, or the eye view) starts `hide` set for
    /// `ccGetCameraTransparency` (`fade`), which then skips the near fade.
    /// Japan's Vol. 1 (gcmn 0x00519cbc) does not ask it then: drawn as it is.
    pub fn by_camera(volume: Volume, set_transparency: F, whole: bool, fade: impl FnOnce(&mut bool) -> F) -> CharFade {
        if whole && volume.revision() == Revision::InfJp {
            return CharFade::new(set_transparency, ONE, false);
        }
        let mut hide = whole;
        let fade = fade(&mut hide);
        CharFade::new(set_transparency, fade, hide)
    }

    /// The fade of a character at `set_transparency` whose camera
    /// transparency came out `fade`, `hide` as it left it.
    pub fn new(set_transparency: F, fade: F, hide: bool) -> CharFade {
        let transparency = ee::mul(set_transparency, fade);
        CharFade {
            transparency,
            shadow: if hide { set_transparency } else { transparency },
            hide,
            drawn: !(ee::lt(transparency, MIN_DRAWN) && !hide),
        }
    }
}

/// A character's fade as the game has it, which its state keeps and its dice
/// ask (a running dog's dust), and as the port draws it at its draw distance
/// (not the game's). At a distance of 1 the two are one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Faded {
    pub game: CharFade,
    pub seen: CharFade,
}

impl Faded {
    /// [`CharFade::by_camera`] with the game's box, and with the one the
    /// port's draw distance makes of it.
    pub fn by_camera(
        volume: Volume,
        set_transparency: F,
        whole: bool,
        [own, port]: [FadeBox; 2],
        fade: impl Fn(FadeBox, &mut bool) -> F,
    ) -> Faded {
        let of = |b| CharFade::by_camera(volume, set_transparency, whole, |hide| fade(b, hide));
        let game = of(own);
        Faded { game, seen: if port == own { game } else { of(port) } }
    }
}

/// `ccCheckCameraDeg(pos, deg)` (main 0x001da710) with the camera `cam`
/// and Kite at `player`: `pos`, the eye and the point looked at through
/// `W2PPos` ([`w2p`]), then [`piney_battle::geom::camera_deg`].
pub fn check_camera_deg(pos: V4, deg: i16, cam: &crate::camera::Cam, player: V4) -> bool {
    piney_battle::geom::camera_deg(w2p(pos, player), w2p(cam.pos, player), w2p(cam.view, player), deg)
}

/// A character's drawable state.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Char {
    pub body: piney_data::keyed::Shared<Body>,
    /// `ccEntryChangeCLUT`: palette swaps of the body's own models.
    pub clut_swaps: Vec<(u32, u32)>,
    /// The base parameters' +0x18 height and +0x1c width.
    pub height: F,
    pub width: F,
    /// +0x40, +0x50, +0x60.
    pub pos: V4,
    pub pos_p: V4,
    pub dirc: V4,
    /// +0xd4: what the anm plays.
    pub play: Play,
    /// +0x80.
    pub hit_attribute: u32,
    /// +0x88 and +0x8c.
    pub transparency: F,
    pub set_transparency: F,
    /// +0x90 1: `ccChar::Draw`'s near fade on (`ccChar::ccChar` sets 1).
    pub trans_dist: bool,
    /// What the last [`Char::fade`] decided, and the transparency it draws
    /// at: `transparency` but for the port's draw distance ([`Faded`]).
    pub drawn: bool,
    pub alpha: F,
    /// And the transparency its shadow's alpha comes from:
    /// `setTransparency` while the camera fade is off (`hide`), else the
    /// transparency.
    pub shadow_t: F,
    /// +0x160 `bodyHit`.
    pub hit: hit::Body,
    /// +0xa6-+0xac: the affect's tint.
    pub affect: AffectColour,
    /// The blend the last [`Char::fade`] set (`ccDrawEnv::SetFogBlend`).
    pub blend: Option<piney_render::Fog>,
    /// Not the game's: whose movements it goes by ([`Char::move_as`]), said
    /// anew each frame.
    #[serde(skip)]
    set: MoveSet,
}

/// `affectColorFix` (+0xa6), `affectColorCnt` (+0xa8), `affectColorRate`
/// (+0xaa) and `affectColor` (+0xac).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AffectColour {
    pub fix: i16,
    pub cnt: i16,
    pub rate: i16,
    pub colour: u32,
}

impl AffectColour {
    /// `ccChar::Draw`'s blend for a character alive (gcmn 0x0056b284): with
    /// the fix, the rate as it is; else a flash counting its rate down by
    /// its count, cleared at 0; none at rate 0 (the condition's tint, which
    /// a town's characters do not have, comes after).
    pub fn blend(&mut self) -> Option<piney_render::Fog> {
        if self.fix == 0 {
            if self.rate == 0 {
                return None;
            }
            self.rate = self.rate.wrapping_add(self.cnt);
            if self.rate <= 0 {
                self.rate = 0;
                self.colour = 0;
            }
        }
        crate::chara::foe::FogBlend { rate: ee::from_int(i32::from(self.rate)), colour: self.colour }.fog()
    }
}

impl Char {
    /// A character with `body` at `pos` facing `dirc`, playing `anim` from
    /// frame 0, of the given size; opaque, drawn.
    pub fn new(
        body: piney_data::keyed::Shared<Body>,
        anim: &str,
        pos: V4,
        dirc: V4,
        height: F,
        width: F,
    ) -> Option<Char> {
        let play = body.play(anim)?;
        Some(Char {
            body,
            clut_swaps: Vec::new(),
            height,
            width,
            pos,
            pos_p: pos,
            dirc,
            play,
            hit_attribute: 0,
            transparency: ONE,
            alpha: ONE,
            set_transparency: ONE,
            trans_dist: true,
            drawn: false,
            shadow_t: ONE,
            hit: hit::Body { pos, ..hit::Body::default() },
            affect: AffectColour::default(),
            blend: None,
            set: MoveSet::default(),
        })
    }

    /// `ccAnm::SetAnm` of the named animation of the body's file: frame 0,
    /// the same frame speed. False when the file has none by that name.
    pub fn set_anim(&mut self, name: &str) -> bool {
        match self.body.anim(name).map(|anim| self.body.file.in_set(self.set, anim)) {
            Some(anim) => {
                self.play = Play { anim, time: 0, posed: 0, frame_spd: self.play.frame_spd, hidden: Vec::new() };
                true
            }
            None => false,
        }
    }

    /// The name of the animation playing.
    pub fn anim_name(&self) -> Option<&str> {
        self.body.file.ccs.object_name(self.body.file.clip(self.play.anim).object)
    }

    /// Not the game's: moves from here on as the set `name` of a mod's has it
    /// (docs/port/moves.md), or as its file does. What goes round, he stands or
    /// runs, goes over to the other at the same part of it; what ends, a swing,
    /// is seen through first.
    pub fn move_as(&mut self, name: Option<&str>) {
        let file = &self.body.file;
        self.set = name.and_then(|name| file.set(name)).unwrap_or_default();
        let (was, anim) = (file.clip(self.play.anim), file.in_set(self.set, self.play.anim));
        if anim == self.play.anim || !was.looping {
            return;
        }
        let part = |time: u32| match was.last() {
            0 => 0,
            last => (u64::from(time) * u64::from(file.clip(anim).last()) / u64::from(last)) as u32,
        };
        (self.play.time, self.play.posed) = (part(self.play.time), part(self.play.posed));
        self.play.anim = anim;
    }

    /// `ccAnm::_AnimateForward(frameSpd)`: true when a play-once animation
    /// ends.
    pub fn forward(&mut self) -> bool {
        self.play.forward(&self.body.file)
    }

    /// `ccCoord::SetMatrix_PosRotZYX(pos, dirc)`.
    pub fn root(&self) -> Mat4 {
        root(self.pos, self.dirc)
    }

    /// Its feet (`OBJ_t0 l foot`, `OBJ_t0 r foot`) in the world as it
    /// stands posed now: where `ccEffPawSmoke` puts a running step's dust.
    pub fn feet(&self) -> Option<[V4; 2]> {
        let mut posed = self.body.under(&self.play, self.root());
        let mut foot = |name: &str| posed.place(self.body.node(name)?);
        Some([foot(names::OBJ_T0_L_FOOT)?, foot(names::OBJ_T0_R_FOOT)?])
    }

    /// `ccChar::Draw` up to the draw in a town, with Kite at `player`: the
    /// camera fade (`+0x90` on: hidden only in the eye view,
    /// `checkCameraType()` at gcmn 0x0056b448) by the active camera's eye
    /// and pitch as they stand at the call (`activeCamPtr`) into
    /// `transparency`; whether it is drawn.
    pub fn fade(&mut self, cams: &crate::camera::CamList, player: V4) -> bool {
        let cam = cams.active();
        let whole = !self.trans_dist || cam.kind == crate::camera::kind::EYE;
        let b = FadeBox { width: self.width, height: self.height, far: FADE_FAR, fade: FADE_LEN };
        // Over by where the game stops them: nobody is seen standing still.
        let boxes = [b, b.scaled(cams.reach()).over_by(FREEZE_DIST)];
        let f = Faded::by_camera(cams.volume(), self.set_transparency, whole, boxes, |b, hide| {
            camera_transparency(cams.volume(), self.pos, player, cam.pos, cam.deg[1], b, hide)
        });
        self.transparency = f.game.transparency;
        self.set_seen(f.seen);
        self.blend = self.affect.blend();
        self.drawn
    }

    /// What the port draws of a fade.
    pub fn set_seen(&mut self, f: CharFade) {
        (self.alpha, self.shadow_t, self.drawn) = (f.transparency, f.shadow, f.drawn);
    }

    /// `ccAnm::Draw` of the body as the last [`Char::fade`] left it, on the
    /// character layer, lit by `lights`.
    pub fn draw(&self, layers: &mut Layers, to_screen: Mat4, lights: &TownLights) {
        if !self.drawn {
            return;
        }
        crate::draw::char_shadow(layers, self.shadow_t, self.height, |layers| {
            let look = BodyLook {
                shaded: self.hit_attribute & SHADED != 0,
                clut_swaps: &self.clut_swaps,
                fog: self.blend.into(),
                ..BodyLook::new(ee::f(self.alpha), lights)
            };
            self.body.draw_char(layers, to_screen, &self.play, self.pos, self.dirc, &look)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn w2p_keeps_z_and_wraps() {
        let p = w2p([0x4000_0000, 0, 0x4416_0000, 0], [0x3f80_0000, 0, 0, ONE]);
        assert_eq!(p, [ONE, 0, 0x4416_0000, ONE]);
        let far = w2p([0x46c3_5000, 0, 0, ONE], [0xc6c3_5000, 0, 0, ONE]); // 25000 - -25000
        assert_eq!(ee::f(far[0]), 2000.0);
    }

    /// A camera at the origin looking along y: (256, 224) the screen's
    /// middle, 512 / y pixels a unit.
    #[test]
    fn a_life_bar_or_the_edge_tag() {
        let v = |a: [f32; 4]| a.map(f32::to_bits);
        let rows =
            [[512.0, 0.0, 0.0, 0.0], [2048.0, 2048.0, 1000.0, 1.0], [0.0, -512.0, 0.0, 0.0], [0.0, 0.0, 2.0e6, 0.0]];
        let ws = rows.map(v);
        let at = |x: f32, y: f32| v([x, y, 0.0, 1.0]);
        let sight = Sight::new(&ws);
        let bar = |pos, first| life_bar_pos(sight, pos, 100f32.to_bits(), first);
        assert_eq!(bar(at(0.0, 1024.0), false), (1, (256, 179)));
        assert_eq!(bar(at(0.0, 1024.0), true), (1, (256, 224)));
        // Past the right edge: 160 up, not 90.
        assert_eq!(bar(at(600.0, 1024.0), false), (2, (556, 144)));
        assert_eq!(bar(at(600.0, 1024.0), true), (2, (556, 224)));
        assert_eq!(bar(at(0.0, -1024.0), false).0, 0);
        // On a picture 85 columns wider he is in it.
        let wide = Sight { margin: 85, ..sight };
        assert_eq!(life_bar_pos(wide, at(600.0, 1024.0), 100f32.to_bits(), false), (1, (556, 179)));
    }
}
