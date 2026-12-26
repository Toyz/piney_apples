//! The Chaos Gate: `ccChgate` (gcmn chgate.cpp), the gimmick of
//! `gimmickTbl[16]` (`CHGATE.CCS`) every Root Town puts at its `DMY_gate`
//! (`ccSetChaosGate` 0x00458df0), where the game saves and leaves for the
//! fields. Two anms: the gate (`CMP_xmgtwav0`, a 91-frame loop whose omni
//! light lights whoever stands in it) and the magic circle (`CMP_xmgtcir0`),
//! drawn only while the gate menu has it open (`chaosGateInfluence`: command
//! 11 opens, 0 closes). `ccChgate::main` (0x00459280) draws within 4500 of
//! Kite (docs/engine/field-game.md).

use piney_data::keyed::Keyed;
use std::sync::Arc;

use glam::Mat4;
use piney_data::archive::Archive;
use piney_data::cc::FadeBox;
use piney_data::light::Light;
use piney_data::names;
use piney_data::{Error, Result};
use piney_desktop::assets::SceneFile;
use piney_desktop::draw::layers::Layers;

use crate::chara::char::CharFade;
use crate::chara::kite::light_matrix;
use crate::chara::pose::Play;
use crate::draw::{self, CHAR_LAYER, OBJ_LAYER};
use crate::ee::{self, F, ONE, V4};
use crate::town::{self, AnimDraw, TownLights, anim_draw};

/// `gimmickTbl[16]` (gcmn 0x0061e7f0): its file, and the size
/// `ccGetCameraTransparency` fades it by (+0x18 height, +0x1c width).
pub const FILE: &str = "chgate";
pub const HEIGHT: F = 0x42c8_0000; // 100.0
pub const WIDTH: F = 0x4270_0000; // 60.0
/// Its row of `gimmickTbl` (and so its code).
pub const GIMMICK: i16 = 16;
/// `ccSetChaosGate`'s dummy in the town's file.
pub const DUMMY: &str = names::DMY_GATE;
/// The gate and its idle loop; the circle and its three animations.
pub const BODY_CLUMP: &str = names::CMP_XMGTWAV0;
pub const BODY_ANIM: &str = names::ANM_XMGTCIR1;
pub const RING_CLUMP: &str = names::CMP_XMGTCIR0;
pub const RING_ANIMS: [&str; 3] = [names::ANM_XMGTCIR2, names::ANM_XMGTCIR3, names::ANM_XMGTCIR4];
/// `ccChgate::main` draws only within this of the player (4500).
const NEAR: F = 0x458c_a000;
/// `ccChar::Draw` in a town: `ccGetCameraTransparency(pos, width, height,
/// 4000, 400)`, and nothing under 0.05.
const FADE_FAR: F = 0x457a_0000;
const FADE_LEN: F = 0x43c8_0000;
/// Sound effects `gateAnm` starts (`ccSeOn3D`).
pub const SE_OPENED: i32 = 71;
pub const SE_CLOSE: i32 = 72;

pub use crate::chara::char::{camera_transparency, w2p};

/// What the gate did in a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GateFrame {
    /// Within 4500 of the player: the gate's anm stepped.
    pub near: bool,
    /// `ccChar::Draw` drew it.
    pub drawn: bool,
    /// The circle stepped and drew.
    pub ring: bool,
    /// `ccSeOn3D`, if a sound started.
    pub sound: Option<i32>,
}

/// One scene file's animation on a clump.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Anm {
    play: Play,
    nodes: Vec<u32>,
    /// Its light records, and the light as the last step left it (black,
    /// `ccOmniLight::Init`, before the first).
    lights: Option<piney_data::keyed::Keyed<town::AnimLights>>,
    light: Light,
}

impl Anm {
    fn new(file: &SceneFile, clump: &str, anim: &str) -> Result<Anm> {
        let c = file.ccs.find_object(clump).ok_or_else(|| Error::NotFound(clump.into()))?;
        let nodes = file.scene.clumps.iter().find(|(o, _)| *o == c).map(|(_, n)| n.clone()).unwrap_or_default();
        let mut a = Anm {
            play: Play { anim: 0, time: 0, posed: 0, frame_spd: 256, hidden: Vec::new() },
            nodes,
            lights: None,
            light: BLACK,
        };
        a.set(file, anim)?;
        Ok(a)
    }

    /// `ccAnm::SetAnm`: frame 0, its light new and black.
    fn set(&mut self, file: &SceneFile, anim: &str) -> Result<()> {
        self.play = Play::new(file, anim).ok_or_else(|| Error::NotFound(anim.into()))?;
        self.lights = Some(town::AnimLights::of(file, self.play.anim)?);
        self.light = BLACK;
        Ok(())
    }

    /// `_AnimateForward(frameSpd)`, the light following (`SetAnmCtrlWork`
    /// under the anm's `root`, its parent).
    fn forward(&mut self, file: &SceneFile, root: &[V4; 4]) -> bool {
        let ended = self.play.forward(file);
        if let Some(l) = self.lights.as_ref().and_then(|l| l.0.first()) {
            self.light = l.at(self.play.posed, root);
        }
        ended
    }
}

/// `ccOmniLight::Init` (0x001397e0): black, intensity 1, no fall-off.
const BLACK: Light = Light::BLACK;

/// A Root Town's Chaos Gate.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Gate {
    pub file: Keyed<SceneFile>,
    /// +0x40 `pos` (DMY_gate's position) and +0x60 `dirc` (0, 0, -pi).
    pub pos: V4,
    pub dirc: V4,
    /// `SetMatrix_PosRotZYX(pos, dirc)` as stored.
    pub root: [V4; 4],
    /// +0xd4: the gate; +0x1e4: the magic circle.
    body: Anm,
    ring: Anm,
    /// The circle's light as the gate's `ccChar::Draw` saw it: the gate
    /// draws before the circle's `_AnimateForward` moves it (0x00459348,
    /// 0x0045937c).
    ring_at_body: Light,
    /// +0x1ec `gateAnm`'s state, +0x1f0 its frame count, +0x1e8 the
    /// circle's animation ended.
    pub state: u32,
    pub count: u32,
    pub ended: bool,
    /// ccChar +0x8c (1 from `ccChar::ccChar`; `routine`'s fades never run
    /// for the gate) and +0x88, what it is drawn at.
    pub cloak: F,
    pub transparency: F,
    /// The last frame's.
    pub frame: GateFrame,
}

impl Gate {
    /// `ccSetChaosGate` and `ccChgate::ccChgate`: `town` is the town's file,
    /// which holds `DMY_gate`.
    pub fn new(archive: &Arc<Archive>, town: &SceneFile) -> Result<Gate> {
        let file = SceneFile::read(archive, FILE)?;
        let dummy = town
            .ccs
            .find_object(DUMMY)
            .and_then(|d| town.scene.dummies.get(&d))
            .ok_or_else(|| Error::NotFound(DUMMY.into()))?;
        let pos = [dummy.pos.x.to_bits(), dummy.pos.y.to_bits(), dummy.pos.z.to_bits(), ONE];
        // (0, 0, DEG2RAD(-32768)); w is whatever the stack held.
        let dirc = [0, 0, ee::deg2rad(-32768), 0];
        let root = piney_data::vu0::pos_rot_zyx(pos, [dirc[0], dirc[1], dirc[2], 0]);
        let body = Anm::new(&file, BODY_CLUMP, BODY_ANIM)?;
        let ring = Anm::new(&file, RING_CLUMP, RING_ANIMS[0])?;
        if let Some(n) = RING_ANIMS.iter().find(|n| file.anim(n).is_none()) {
            return Err(Error::NotFound((*n).into()));
        }
        Ok(Gate {
            file,
            pos,
            dirc,
            root,
            body,
            ring,
            ring_at_body: BLACK,
            state: 0,
            count: 0,
            ended: false,
            cloak: ONE,
            transparency: ONE,
            frame: GateFrame::default(),
        })
    }

    /// `chaosGateInfluence` (0x00459570): what the gate menu's command does
    /// to it; 11 opens the circle (or, open, keeps it looping), 0 closes it.
    pub fn influence(&mut self, cmnd: i16) {
        match cmnd {
            0 => self.state = 5,
            11 => self.state = if self.state == 0 { 1 } else { 3 },
            _ => {}
        }
    }

    /// `ccChgate::gateAnm` (0x004593e0): the circle's animations; a sound
    /// when one starts.
    fn gate_anm(&mut self) -> Result<Option<i32>> {
        let file = self.file.clone();
        let mut sound = None;
        match self.state {
            1 => {
                self.ring.set(&file, RING_ANIMS[0])?;
                self.state = 2;
                self.count = 0;
            }
            2 => {
                if self.ended {
                    self.ended = false;
                    self.state = 3;
                }
                self.count += 1;
                if self.count - 1 == 30 {
                    sound = Some(SE_OPENED);
                }
            }
            3 => {
                self.ring.set(&file, RING_ANIMS[1])?;
                self.state = 4;
            }
            5 => {
                self.ring.set(&file, RING_ANIMS[2])?;
                self.state = 6;
                sound = Some(SE_CLOSE);
            }
            6 if self.ended => {
                self.ended = false;
                self.state = 0;
            }
            _ => {}
        }
        Ok(sound)
    }

    /// One frame of `ccThEntryCtrl` for the gate: `ccEntryObj::routine`
    /// (nothing that shows) and `ccChgate::main` up to the draw, for Kite at
    /// `player` and the camera at `cam` (pitch `deg1`, the eye view when
    /// `eye`).
    pub fn step(
        &mut self,
        volume: piney_data::volume::Volume,
        player: V4,
        cam: V4,
        deg1: i16,
        eye: bool,
        reach: f32,
    ) -> GateFrame {
        let sound = self.gate_anm().unwrap_or(None);
        let mut f = GateFrame { sound, ..GateFrame::default() };
        let rel = w2p(self.pos, player);
        let d2 = ee::add(ee::add(ee::mul(rel[0], rel[0]), ee::mul(rel[1], rel[1])), ee::mul(rel[2], rel[2]));
        // fptodp, sqrt, dptofp: a rounded square root (sqrt.s from
        // Outbreak on, OUT gcmn 0x0046a524).
        if ee::lt(ee::dsqrt_on(volume, d2), NEAR) {
            f.near = true;
            let (file, root) = (self.file.clone(), self.root);
            self.body.forward(&file, &root);
            self.ring_at_body = self.ring.light;
            // ccChar::Draw: +0x90 is 1, so only the eye view draws it whole.
            // Not the game's: the port's draw distance moves the far end and its fade out with it.
            let b = FadeBox { width: WIDTH, height: HEIGHT, far: FADE_FAR, fade: FADE_LEN }.scaled(reach);
            let c = CharFade::by_camera(volume, self.cloak, eye, |hide| {
                camera_transparency(volume, self.pos, player, cam, deg1, b, hide)
            });
            self.transparency = c.transparency;
            f.drawn = c.drawn;
            if self.state != 0 {
                self.ended = self.ring.forward(&file, &root);
                f.ring = true;
            }
        }
        self.frame = f;
        f
    }

    /// The gate's animation times (the gate's, the circle's).
    pub fn times(&self) -> (u32, u32) {
        (self.body.play.time, self.ring.play.time)
    }

    /// The gate's two lights, which go after the town's in the draw
    /// environment (`ccLightGrp::AddGrp` keeps equal priorities in the
    /// order they came).
    pub fn lights(&self) -> [piney_data::light::Light; 2] {
        [self.body.light, self.ring.light]
    }

    /// The two as the gate's own draw saw them (the circle's not yet
    /// stepped).
    pub fn body_lights(&self) -> [piney_data::light::Light; 2] {
        [self.body.light, self.ring_at_body]
    }

    /// The last step's draws: the gate on layer 5 (`CHAR_LAYER`) at its
    /// transparency, lit by `body_lights` (the town's with
    /// [`Gate::body_lights`]); the circle, while used, on sysLayer
    /// (priority 0), lit by `lights` (with [`Gate::lights`]). Both anms are
    /// `SetFogSw(0)`: no fog, whatever the town's (the portal's additive
    /// plane would take the fog colour on its black border).
    pub fn draw(&self, layers: &mut Layers, to_screen: Mat4, body_lights: &TownLights, lights: &TownLights) {
        let root = piney_data::vu0::to_mat4(&self.root);
        let fm = &*self.file;
        let fog = draw::Fogging::None;
        if self.frame.drawn {
            let lit = |world: Mat4| light_matrix(body_lights, world, false);
            let alpha = ee::f(self.transparency);
            let b = &self.body;
            let a = AnimDraw { extra: &b.nodes, alpha, lights: Some(&lit), fog, ..AnimDraw::new(fm, &b.play, root) };
            anim_draw(&mut draw::Target { layers, layer: CHAR_LAYER, to_screen }, &a);
        }
        let lit = |world: Mat4| light_matrix(lights, world, false);
        if self.frame.ring {
            let r = &self.ring;
            let a = AnimDraw { extra: &r.nodes, lights: Some(&lit), fog, ..AnimDraw::new(fm, &r.play, root) };
            anim_draw(&mut draw::Target { layers, layer: OBJ_LAYER, to_screen }, &a);
        }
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

    #[test]
    fn transparency_fades_near_the_camera() {
        let gate = [0, 0x45c4_e000, 0x4416_0000, ONE]; // (0, 6300, 600)
        let player = [0, 0x45af_0000, 0x4416_0000, ONE];
        let mut hide = false;
        let far = [0, 0x45a0_0000, 0x4416_0000, ONE]; // 1000 away
        assert_eq!(
            camera_transparency(
                piney_data::volume::Volume::Inf,
                gate,
                player,
                far,
                1512,
                FadeBox { width: WIDTH, height: HEIGHT, far: FADE_FAR, fade: FADE_LEN },
                &mut hide
            ),
            ONE
        );
        assert!(!hide);
        let close = [0, 0x45c4_e000, 0x4416_0000, ONE];
        assert_eq!(
            camera_transparency(
                piney_data::volume::Volume::Inf,
                gate,
                player,
                close,
                1512,
                FadeBox { width: WIDTH, height: HEIGHT, far: FADE_FAR, fade: FADE_LEN },
                &mut hide
            ),
            0
        );
        assert!(hide);
    }

    fn gate() -> Option<Gate> {
        let archive = crate::town::tests::archive()?;
        let town = SceneFile::read(&archive, "town01").unwrap();
        Some(Gate::new(&archive, &town).unwrap())
    }

    /// At `DMY_gate` (0, 6300, 600) turned by -pi about z, its idle loop
    /// stepping each frame within 4500 of Kite, its light 166.8 above it.
    #[test]
    fn stands_at_the_gate_plaza() {
        let Some(mut g) = gate() else { return };
        assert_eq!(g.pos.map(ee::f), [0.0, 6300.0, 600.0, 1.0]);
        assert_eq!(g.root[0], [0xbf80_0000, 0, 0, 0]);
        assert_eq!(g.root[1], [0, 0xbf80_0000, 0, 0]);
        assert_eq!(g.root[3].map(ee::f), [0.0, 6300.0, 600.0, 1.0]);
        let kite = [0, 0x45af_0000, 0x4416_0000, ONE];
        let cam = [0, 0x45cd_0000, 0x445c_0000, ONE];
        let f = g.step(piney_data::volume::Volume::Inf, kite, cam, 1512, false, 1.0);
        assert_eq!((f.near, f.drawn, f.ring, f.sound), (true, true, false, None));
        assert_eq!((g.transparency, g.times()), (ONE, (256, 0)));
        let l = g.lights();
        let light = l[0];
        let piney_data::light::Kind::Omni { pos, far } = light.kind else { panic!("{light:?}") };
        assert_eq!((far.start, far.end, light.intensity), (ee::k(400.0), ee::k(500.0), ONE));
        let p = pos.map(ee::f);
        assert!(p[0].abs() < 0.01 && (p[1] - 6300.0).abs() < 0.01 && (p[2] - 766.819).abs() < 0.01, "{p:?}");
        let c = light.colour.map(ee::f);
        let want = [110.0, 137.0, 214.0].map(|x: f32| x / 255.0);
        assert!((0..3).all(|k| (c[k] - want[k]).abs() < 0.001), "{c:?}");
        // The circle's light: black until the circle steps.
        assert_eq!(l[1].colour, [0; 4]);
        // Far from Kite it neither steps nor draws.
        let far = [0, 0x4480_0000, 0, ONE];
        assert!(!g.step(piney_data::volume::Volume::Inf, far, cam, 1512, false, 1.0).near);
        assert_eq!(g.times().0, 256);
    }

    /// The gate menu's commands: 11 opens the circle (ANM_xmgtcir2, sound
    /// 71 once its count passes 30, then the ANM_xmgtcir3 loop), 0 closes
    /// it.
    #[test]
    fn the_circle_opens_and_closes() {
        let Some(mut g) = gate() else { return };
        let kite = [0, 0x45af_0000, 0x4416_0000, ONE];
        let cam = [0, 0x45cd_0000, 0x445c_0000, ONE];
        g.influence(11);
        let mut sounds = Vec::new();
        for i in 0..120 {
            let f = g.step(piney_data::volume::Volume::Inf, kite, cam, 1512, false, 1.0);
            assert!(f.ring);
            if let Some(s) = f.sound {
                sounds.push((i, s));
            }
        }
        assert_eq!(sounds, [(31, SE_OPENED)]);
        assert_eq!(g.state, 4);
        g.influence(0);
        let f = g.step(piney_data::volume::Volume::Inf, kite, cam, 1512, false, 1.0);
        assert_eq!((f.sound, g.state), (Some(SE_CLOSE), 6));
        for _ in 0..100 {
            g.step(piney_data::volume::Volume::Inf, kite, cam, 1512, false, 1.0);
        }
        assert_eq!(g.state, 0);
        assert!(!g.step(piney_data::volume::Volume::Inf, kite, cam, 1512, false, 1.0).ring);
    }

    /// A new game's arrival: the gate is drawn from the first frames, on the
    /// character layer.
    #[test]
    fn drawn_on_arrival() {
        let Some(archive) = crate::town::tests::archive() else { return };
        let mut iso = piney_data::iso::Iso::open("../../work/infection/infection.iso").unwrap();
        let tables = piney_demo::newgame::NewGameTables::of(iso.volume().unwrap());
        let mut save = crate::SaveState::fresh();
        piney_demo::newgame::new_game(&mut save.save, 0, &tables, piney_demo::newgame::SAVE_VA);
        let mut world = crate::World::log_in(&mut iso, archive, save).unwrap();
        let mut pad = piney_input::Pad::default();
        let mut drawn = 0;
        for _ in 0..40 {
            pad.read(&piney_input::Raw::default());
            let frame = world.step(&pad);
            let gate_models =
                frame.cmds.iter().filter(|c| matches!(c, piney_render::Cmd::Model(m) if m.file == FILE)).count();
            if world.cast().get::<crate::town::cast::TownCast>().unwrap().gate().frame.drawn {
                assert!(gate_models > 0);
                drawn += 1;
            }
        }
        assert!(drawn > 20, "{drawn}");
    }
}
