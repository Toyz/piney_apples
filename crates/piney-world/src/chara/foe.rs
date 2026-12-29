//! The enemies and the magic portals drawn on the field: what an enemy's row
//! loads (`ccEntryCtrl::initEntryCCS`, `ccEnemy::initEnemyCCS`, the race
//! constructors), `ccChar::Draw` (gcmn 0x0056b1c0) at the matrix
//! `ccEnemy::dispEnemy` (0x004348b0) builds, a middle boss's second model
//! (its fourth letter 'X'), and the portal's model (`ccMagicCircle`, gcmn
//! 0x00455900) at the transparency `ccMagicCircle::main` (0x00455b60) draws
//! it at. `ccSetFogBlendColor` (main 0x0013df20) turns the draw environment's
//! blend into each model's fog (docs/engine/battle.md).

use piney_data::keyed::Keyed;
use piney_data::le::Le;
use std::collections::HashMap;
use std::sync::Arc;

use glam::Mat4;
use piney_battle::chara::{AffectState, Char as Fighter};
use piney_battle::enemy;
use piney_battle::enemy::motion::{CLIP_SLOTS, Kind};
use piney_battle::enemy::races::boss_anm_name;
use piney_battle::geom::M4;
use piney_battle::param::cond;
use piney_battle::tables::Tables;
use piney_data::archive::Archive;
use piney_data::cc::{FREEZE_DIST, FadeBox};
use piney_data::names;
use piney_data::tables::types::GimmickTable;
use piney_data::volume::Volume;
use piney_data::{Error, Result};
use piney_desktop::assets::SceneFile;
use piney_desktop::draw::layers::Layers;
use piney_render::Fog;

use crate::chara::body::Body;
use crate::chara::char::Faded;
use crate::chara::kite::light_matrix;
use crate::chara::pose::Play;
use crate::draw::{self, CHAR_LAYER, Draw, EFF_LAYER, Target};
use crate::ee::{self, F, ONE, V4};
use crate::town::TownLights;

/// The skeleton every enemy file carries (`initEnemyCCS`).
pub const CLUMP: &str = names::CMP_TRALL;
/// The material `ccEntryChangeCLUT` recolours with the entry's `clut`.
pub const MAT_CLUT: &str = names::MAT_CLUT;
/// `ccEnemyG::ccEnemyG`'s second swap, rows 154-157 (Martina's rod).
pub const G_MAT: &str = names::MAT_CLUT2;
pub const G_CLUT: &str = names::CLT_EGMFROD1C1;
/// `enemyTbl` rows whose `ccEnemyG` constructor makes [`G_MAT`]'s swap.
pub const G_CLUT_ROWS: std::ops::RangeInclusive<i32> = 154..=157;

/// `gimmickTbl`'s row of the magic portal.
pub const CIRCLE_GIMMICK: i32 = 15;
/// The portal's clump, its two animations and its particles' effect
/// (`ccMagicCircle::ccMagicCircle`, `main`).
pub const CIRCLE_CLUMP: &str = names::CMP_XMAGCIR0;
pub const CIRCLE_ANIMS: [&str; 2] = [names::ANM_XMAGCIR1, names::ANM_XMAGCIR2];
pub const CIRCLE_EFF: &str = "EFF_xmagpat1";

/// `ccChar::Draw`'s camera distances (`ccGetCameraTransparency`'s far end
/// and fade): a town (`game.area` 0) 4000 and 400, a field or dungeon 7000
/// and 600; the magic portal and a middle boss's second model use the
/// field's.
pub use piney_battle::geom::{AREA_FADE, AREA_FAR, TOWN_FADE, TOWN_FAR};
/// `hitAttribute` bit: shaded ground (`WORLD_MAN::SleepDistantLight`
/// around the draw).
pub const SHADED: u32 = 0x4_0000;

/// `ccChar::Draw`'s jump table (gcmn 0x006e10d0): the tint of each
/// `conditionNum` 0-6 (2 none), as `SetFogBlend` takes a colour (red in
/// the low byte).
pub const CONDITION_COLOURS: [u32; 7] =
    [0x0070_00e0, 0x0000_e0e0, 0, 0x00b0_70e0, 0x0000_00e0, 0x0000_e0e0, 0x0010_0010];
/// The blends of the dead states (`condition.dead` 4, and 2, 3 and the
/// rest but 5): rate 60.
pub const DEAD_BLEND: F = 0x4270_0000;
pub const DEAD4_COLOUR: u32 = 0x00c0_c060;

// files ---------------------------------------------------------------------------------

/// The scene files of the area's enemies and portals, each read once
/// (`ccStream::GetCCSAdrs` of a file the area loaded).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Files {
    #[serde(with = "piney_data::keyed::archive")]
    archive: Arc<Archive>,
    files: HashMap<String, Keyed<SceneFile>>,
}

impl Files {
    pub fn new(archive: Arc<Archive>) -> Files {
        Files { archive, files: HashMap::new() }
    }

    /// The `DATA.BIN` member `stem` (`egn1`).
    pub fn get(&mut self, stem: &str) -> Result<Keyed<SceneFile>> {
        if let Some(f) = self.files.get(stem) {
            return Ok(f.clone());
        }
        let f = SceneFile::read(&self.archive, stem)?;
        self.files.insert(stem.to_string(), f.clone());
        Ok(f)
    }
}

/// `initEntryCCS`'s file name: the fileList name cut at its first '.' and
/// lower-cased (`strlwr`).
pub fn stem_of(name: &[u8]) -> String {
    let cut = name.iter().position(|&c| c == b'.').map_or(name, |k| &name[..k]);
    String::from_utf8_lossy(cut).to_ascii_lowercase()
}

/// A middle boss's second file: its fileList name with the fourth letter
/// made 'X' (`ccAddRequestFileListEntry`, `initEntryCCS`), then as
/// [`stem_of`].
pub fn second_stem_of(name: &[u8]) -> String {
    let mut n = name.to_vec();
    if n.len() > 3 {
        n[3] = b'X';
    }
    stem_of(&n)
}

// a posed clump -------------------------------------------------------------------------

/// `ccClump::ChangeClut(clut, material)` (main 0x0013d610) as a swap: the
/// `ccMaterial` of `material` (object `mat`) drawn through `clut` (`to`),
/// whatever other material shares its texture's palette.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ClutSwap {
    pub material: String,
    pub clut: String,
    pub mat: u32,
    pub to: u32,
}

/// A clump of a scene file as `ccClump::Init` makes it and a `ccAnm` draws
/// it: its nodes, its morphers, and the palette swaps made on it.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Model {
    pub body: Body,
    pub swaps: Vec<ClutSwap>,
    /// The objects' shadow switch (`ccAnm::SetShadowSw`; on unless set
    /// off).
    pub shadow: bool,
}

impl Model {
    /// `ccClump::Init` of `clump` in `file`.
    pub fn new(file: Keyed<SceneFile>, clump: &str) -> Result<Model> {
        Ok(Model { body: Body::of(file, clump)?, swaps: Vec::new(), shadow: true })
    }

    pub fn file(&self) -> &Keyed<SceneFile> {
        &self.body.file
    }

    /// `ccAnm::SetAnm` of the named animation of the file: frame 0.
    pub fn play(&self, anim: &str) -> Option<Play> {
        self.body.play(anim)
    }

    /// `ccClump::Duplicate(0x2000)` then `ChangeClut(clut, material)`:
    /// every node model's material `material` drawn through `clut`. The GS
    /// draw swaps palettes by the texture's own; in the files checked
    /// (`only_material_uses_swapped_palettes`) no other material draws the
    /// swapped material's texture, so that is a swap by material.
    pub fn change_clut(&mut self, material: &str, clut: &str) -> Result<()> {
        let f = self.body.file.clone();
        let m = f.ccs.find_object(material).ok_or_else(|| Error::NotFound(material.into()))?;
        let to = f.ccs.find_object(clut).ok_or_else(|| Error::NotFound(clut.into()))?;
        if !f.scene.materials.contains_key(&m) {
            return Err(Error::NotFound(material.into()));
        }
        self.swaps.push(ClutSwap { material: material.into(), clut: clut.into(), mat: m, to });
        Ok(())
    }

    /// The swaps as the draw takes them: (MAT_, CLT_), by material.
    pub fn clut_swaps(&self) -> Vec<(u32, u32)> {
        self.swaps.iter().map(|s| (s.mat, s.to)).collect()
    }

    /// [`Body::worlds`] of the model's body.
    pub fn worlds(&self, play: &Play, root: Mat4) -> HashMap<u32, Mat4> {
        self.body.worlds(play, root)
    }

    /// [`Body::node_alphas`] of the model's body.
    pub fn node_alphas(&self, play: &Play) -> HashMap<u32, f32> {
        self.body.node_alphas(play)
    }

    /// `ccAnm::Draw` (main 0x001524d0) of the clump posed by `play` under
    /// `root` on `layer`: each of the anm's objects with a model
    /// ([`Play::instances`], in the index's order), at its world matrix and
    /// `alpha` times its transparency; lit models lit by `lights` at their
    /// position (the main light asleep when shaded); skinned and boned
    /// models over every node's matrix; the animation's texture offsets and
    /// morph weights, the palette swaps, and `fog`.
    pub fn draw(
        &self,
        t: &mut Target,
        play: &Play,
        root: Mat4,
        alpha: f32,
        lights: Option<(&TownLights, bool)>,
        fog: Option<Fog>,
    ) {
        // No blend: the draw environment's fog, by each vertex's depth.
        let fog = match (fog, lights.and_then(|(l, _)| l.depth_fog())) {
            (Some(f), _) => draw::Fogging::Const(f),
            (None, Some(d)) => draw::Fogging::Depth(d),
            (None, None) => draw::Fogging::None,
        };
        let lit = lights.map(|(l, shaded)| move |world: Mat4| light_matrix(l, world, shaded));
        let lit = lit.as_ref().map(|f| f as &dyn Fn(Mat4) -> piney_render::Lights);
        self.draw_with(t, play, root, alpha, lit, fog);
    }

    /// [`Model::draw`] with another draw environment's lights: `lights`
    /// gives a lit model's light matrix at its world matrix (a stream's,
    /// for `ccThDrainEnemy`).
    pub fn draw_with(
        &self,
        t: &mut Target,
        play: &Play,
        root: Mat4,
        alpha: f32,
        lights: Option<&dyn Fn(Mat4) -> piney_render::Lights>,
        fog: draw::Fogging,
    ) {
        let (layers, layer, to_screen) = (&mut *t.layers, t.layer, t.to_screen);
        let file = &self.body.file;
        let nodes = &self.body.nodes;
        let mut posed = self.body.under(play, root);
        let instances = posed.instances();
        let node_mats: Vec<Mat4> = nodes.iter().map(|&o| posed.node(o).unwrap_or(root)).collect();
        let rows = play.uv_rows(file);
        let morph = play.morph(file);
        let swaps = self.clut_swaps();
        for inst in &instances {
            let Some((model, info)) = file.drawn_model(inst.object) else { continue };
            let world = inst.world;
            let lit = info.mtype & 1 != 0;
            let m = self.body.morph_of(&morph, model);
            let d = Draw {
                file,
                model,
                world,
                // ccObj::Draw: the anm's transparency times the node's (mul.s).
                alpha: ee::f(ee::mul(alpha.to_bits(), inst.alpha.to_bits())),
                rows: &rows,
                lights: lights.filter(|_| lit).map(|l| l(world)),
                nodes: if info.mtype & 6 != 0 { &node_mats } else { &[] },
                morph: m,
                clut_swaps: swaps.clone(),
            };
            draw::model(
                &mut draw::Target { layers, layer, to_screen },
                &d,
                &draw::ModelOpts { edits: None, fog, ..Default::default() },
            );
        }
        if self.shadow {
            let tp = |a: f32| ee::f(ee::mul(alpha.to_bits(), a.to_bits()));
            draw::cast_shadows(layers, file, instances.iter().map(|i| (i.object, i.world, tp(i.alpha))));
        }
    }
}

// an enemy's look -----------------------------------------------------------------------

/// What an `enemyTbl` row draws with, as the area's loading and the race's
/// constructor leave it.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct EnemyLook {
    pub ene_id: i32,
    /// The row the file, animations and palette come from: the row itself,
    /// or a middle boss's base form (`ccCheckMiddleBoss`).
    pub src: i32,
    /// `CMP_trall` of the row's file, with its palette swaps.
    pub model: Model,
    /// `ccEntry.anm` (`anmTbl`): the animation names by slot.
    pub anm_tbl: u32,
    pub clips: Vec<String>,
    /// A middle boss's second model (`anm2`, `ccEnemy` +0x1bc).
    pub second: Option<Model>,
    /// The base's +0x18 height and +0x1c width (`ccGetCameraTransparency`).
    pub height: F,
    pub width: F,
}

impl EnemyLook {
    /// Row `ene_id` of `enemyTbl` from the volume's battle tables.
    pub fn load(files: &mut Files, t: &Tables, ene_id: i32) -> Result<EnemyLook> {
        let row = usize::try_from(ene_id)
            .ok()
            .and_then(|i| t.enemies.get(i))
            .ok_or(Error::NotFound(format!("enemyTbl row {ene_id}")))?;
        let base = enemy::ai::middle_boss(t, ene_id);
        let src = if base >= 0 { base } else { ene_id };
        let e = t.enemies.get(src as usize).ok_or(Error::NotFound(format!("enemyTbl row {src}")))?;
        let name = e.file.as_bytes().to_vec();
        let clut = e.clut.as_bytes().to_vec();
        // Whose animation names: the row + 1, 0 for none.
        let anm_tbl = if e.anm.is_some() { src as u32 + 1 } else { 0 };
        let clips = e.anm.unwrap_or_default().iter().take(CLIP_SLOTS as usize).map(|s| s.to_string()).collect();
        let mut model = Model::new(files.get(&stem_of(&name))?, CLUMP)?;
        if !clut.is_empty() {
            model.change_clut(MAT_CLUT, &String::from_utf8_lossy(&clut))?;
        }
        if Kind::of_row(t, ene_id) == Kind::G && G_CLUT_ROWS.contains(&t.enemy_like(ene_id)) {
            model.change_clut(G_MAT, G_CLUT)?;
        }
        // initEnemyCCS: the second model's shadow off.
        let second = if base >= 0 {
            Some(Model { shadow: false, ..Model::new(files.get(&second_stem_of(&name))?, CLUMP)? })
        } else {
            None
        };
        Ok(EnemyLook {
            ene_id,
            src,
            model,
            anm_tbl,
            clips,
            second,
            height: row.param.base.height,
            width: row.param.base.width,
        })
    }

    /// The file drawn (`egn1`).
    pub fn stem(&self) -> &str {
        &self.model.body.file.stem
    }

    /// Slot `anm_num` of the animation table (empty past it).
    pub fn clip(&self, anm_num: i16) -> &str {
        usize::try_from(anm_num).ok().and_then(|k| self.clips.get(k)).map_or("", |s| s.as_str())
    }

    /// `ccAnm::SetAnm` of the named animation (`ANM_egn1nut0`).
    pub fn play(&self, name: &str) -> Option<Play> {
        self.model.play(name)
    }

    /// The second model's player for the main one's clip `name`
    /// (`ccGetNameBossAnm`: its eighth letter 'x').
    pub fn play_second(&self, name: &str) -> Option<Play> {
        self.second.as_ref()?.play(&boss_anm_name(name))
    }

    /// `ccChar::Draw`'s `ccAnm::Draw` as `how` decided it: at `dispEnemy`'s
    /// matrix (`Call::Draw`), on the character layer, lit by the area's
    /// lights, with the fog blend.
    pub fn draw(
        &self,
        layers: &mut Layers,
        to_screen: Mat4,
        play: &Play,
        matrix: &M4,
        how: &CharDraw,
        lights: &TownLights,
    ) {
        if !how.drawn {
            return;
        }
        let root = piney_data::vu0::to_mat4(matrix);
        let fog = how.blend.fog();
        self.model.draw(
            &mut Target { layers: &mut *layers, layer: CHAR_LAYER, to_screen },
            play,
            root,
            ee::f(how.transparency),
            Some((lights, how.shaded)),
            fog,
        );
    }

    /// A middle boss's second model (`Call::DrawSecond`): `ccAnm::Draw` on
    /// layer 5 at the matrix and the alpha `dispEnemy` gives, without
    /// `ccChar::Draw`'s blend or the shade.
    pub fn draw_second(
        &self,
        layers: &mut Layers,
        to_screen: Mat4,
        play: &Play,
        matrix: &M4,
        alpha: F,
        lights: &TownLights,
    ) {
        if let Some(m) = &self.second {
            m.draw(
                &mut Target { layers: &mut *layers, layer: CHAR_LAYER, to_screen },
                play,
                piney_data::vu0::to_mat4(matrix),
                ee::f(alpha),
                Some((lights, false)),
                None,
            );
        }
    }
}

// ccThDrainEnemy ------------------------------------------------------------------------

/// `ccThDrainEnemy` (gcmn 0x00432000): Data Drain's movie draws the drained
/// enemy into its scene: its clump, palette and animation slot 6 (and a
/// middle boss's second model), animated forward and drawn at (0, -900, 130)
/// turned half about z, on the stream's layer and draw environment. `state`
/// (+0x18) is `DataDrainMenu`'s: 0 nothing drawn; 1 from the stream's frame
/// 30, on Japan's Vols. 1 and 2 from its first; 3 from 229. The race's base form it
/// builds for a state 2 no caller sets is not ported (docs/engine/battle.md).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct DrainEnemy {
    look: EnemyLook,
    /// Not the game's: the shape of a mod's it is drawn as.
    model: Option<String>,
    play: Option<Play>,
    second: Option<Play>,
    pub state: i32,
}

/// `DataDrainMenu`'s frames (0x00532f68): the enemy on at 30, off at 229.
pub const DRAIN_ENEMY_ON: u32 = 30;
/// Its `SetMatrix_PosRotZYX` vectors: (0, -900, 130) turned pi about z.
const DRAIN_ENEMY_POS: V4 = [0, 0xc461_0000, 0x4302_0000, ONE];
const DRAIN_ENEMY_ROT: V4 = [0, 0, ee::PI, 0];
pub const DRAIN_ENEMY_OFF: u32 = 229;

impl DrainEnemy {
    /// The task's start: its animation slot 6 at frame 0.
    pub fn new(look: EnemyLook, model: Option<String>, volume: Volume) -> DrainEnemy {
        let clip = look.clip(6).to_string();
        let play = look.play(&clip);
        let second = look.play_second(&clip);
        DrainEnemy { look, model, play, second, state: i32::from(volume.early()) }
    }

    /// The menu task's switch on the stream's frame (`ccGetStreamFrame`,
    /// its scene 0).
    pub fn at_frame(&mut self, frame: u32) {
        match frame {
            DRAIN_ENEMY_ON => self.state = 1,
            DRAIN_ENEMY_OFF => self.state = 3,
            _ => {}
        }
    }

    /// One frame of the task in state 1: `_AnimateForward`, then
    /// `SetMatrix_PosRotZYX((0, -900, 130), (0, 0, pi))` and `ccAnm::Draw`,
    /// the second model first.
    pub fn draw(
        &mut self,
        layers: &mut Layers,
        layer: i16,
        to_screen: Mat4,
        lights: &dyn Fn(Mat4) -> piney_render::Lights,
    ) {
        if self.state != 1 {
            return;
        }
        let root = piney_data::vu0::to_mat4(&piney_data::vu0::pos_rot_zyx(DRAIN_ENEMY_POS, DRAIN_ENEMY_ROT));
        if let (Some(m), Some(p)) = (&self.look.second, &mut self.second) {
            p.forward(&m.body.file);
            m.draw_with(
                &mut Target { layers: &mut *layers, layer, to_screen },
                p,
                root,
                1.0,
                Some(lights),
                draw::Fogging::None,
            );
        }
        if let Some(p) = &mut self.play {
            p.forward(&self.look.model.body.file);
            layers.in_shape(self.look.stem(), self.model.as_deref(), |layers| {
                let mut t = Target { layers, layer, to_screen };
                self.look.model.draw_with(&mut t, p, root, 1.0, Some(lights), draw::Fogging::None);
            });
        }
    }
}

// ccChar::Draw ---------------------------------------------------------------------------

/// Where the camera is, for `ccGetCameraTransparency` (main 0x001da8b0):
/// the player's position (`plw->pos`, the frame `ccTransPosW2P` measures
/// from), the active camera's eye and pitch (`activeCamPtr->pos`,
/// `->deg[1]`), the eye view (`checkCameraType() == 1`), the map's bounds
/// (`WORLD_MAN`'s: a field or dungeon 0..48000) and whether this is a town
/// (`game.area` 0).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Camera {
    pub player: V4,
    pub cam: V4,
    pub deg1: i16,
    pub eye: bool,
    pub bounds: [F; 4],
    pub town: bool,
    /// Not the game's: the port's draw distance, 1 the game's own.
    pub reach: f32,
    /// The disc's volume: its code's square root.
    pub volume: piney_data::volume::Volume,
}

impl Camera {
    /// `ccTransPosW2P` (gcmn 0x0059b940): `pos` in the player's frame.
    pub fn w2p(&self, pos: V4) -> V4 {
        crate::field::area::w2p(pos, self.player, self.bounds)
    }

    /// `ccGetCameraTransparency(pos, width, height, far, fade, &hide)`.
    pub fn transparency(&self, pos: V4, b: FadeBox, hide: &mut bool) -> F {
        camera_transparency(self.volume, self.w2p(pos), self.w2p(self.cam), self.deg1, b, hide)
    }

    /// The five-argument `ccGetCameraTransparency(pos, width, height, far,
    /// fade)` (main 0x001da880): `hide` starts clear. What
    /// `ccMagicCircle::main` (0, 0, 7000, 600) and `dispEnemy`'s second
    /// model (width, height, 7000, 600) ask.
    pub fn transparency5(&self, pos: V4, width: F, height: F, far: F, fade: F) -> F {
        self.transparency(pos, FadeBox { width, height, far, fade }, &mut false)
    }

    /// `ccChar::Draw`'s far end and fade by `game.area`.
    pub fn fade(&self) -> (F, F) {
        if self.town { (TOWN_FAR, TOWN_FADE) } else { (AREA_FAR, AREA_FADE) }
    }
}

pub use piney_battle::geom::camera_transparency;

/// `ccDrawEnv::SetFogBlend(rate, colour)` (main 0x001057f0): a rate of 0
/// is no blend.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FogBlend {
    pub rate: F,
    /// Red in the low byte.
    pub colour: u32,
}

impl FogBlend {
    /// `ccSetFogBlendColor` (main 0x0013df20) for a model with its fog on:
    /// the coefficient `2.55 (100 - rate)` (the GS takes its whole part)
    /// and the blend's colour; None without a blend
    /// (`ccSetMatrixPacket` 0x0013e5d0).
    pub fn fog(self) -> Option<Fog> {
        if ee::eq(self.rate, 0) {
            return None;
        }
        let f = ee::mul(0x4023_3333, ee::sub(0x42c8_0000, self.rate));
        let c = self.colour;
        Some(Fog { f: ee::to_int(f).clamp(0, 255) as u8, colour: [c as u8, (c >> 8) as u8, (c >> 16) as u8] })
    }
}

/// What `ccChar::Draw` decides before `ccAnm::Draw`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CharDraw {
    /// The blend it set (rate 0: none).
    pub blend: FogBlend,
    /// +0x88, and the anm's: `setTransparency` times the camera's.
    pub transparency: F,
    /// `ccGetCameraTransparency`'s `hide` as it left it.
    pub hide: bool,
    /// `ccDrawEnv::shadowAlpha` and `shadowLength` for the shadow model
    /// (`draw::shadow_env`).
    pub shadow_alpha: u8,
    pub shadow_length: F,
    /// `ccAnm::Draw` ran.
    pub drawn: bool,
    /// On shaded ground: `SleepDistantLight` around the draw.
    pub shaded: bool,
}

/// `ccChar::Draw`'s blend from `condition.dead` and the affect members:
/// alive (0, 1) the affect's flash while its rate lasts (its rate moving by
/// its count, the flash over at 0), else the condition's tint pulsing
/// between 0 and 60 (+12 up, -2 down) when condition effects are on
/// (`tint`: `ccSpcConditionEffectSW`, main 0x00378ce4; on Japan's Vol. 1
/// while no event runs, `eventMng.status` 0, gcmn 0x00519b9c); dead 4 (60, 0xc0c060), 5
/// none (the flash cleared), and 2, 3 and the rest (60, black). The
/// affect's `affectColorFix` (+0xa6) is 0 for every enemy (only
/// `ccRestoreSpcCondition` sets it) and is not modelled.
pub fn char_blend(dead: i16, condition_num: i32, tint: bool, a: &mut AffectState) -> FogBlend {
    match dead {
        0 | 1 => {
            if a.color_rate != 0 {
                a.color_rate = a.color_rate.wrapping_add(a.color_cnt);
                if a.color_rate <= 0 {
                    a.color_rate = 0;
                    a.color = 0;
                }
                return FogBlend { rate: ee::from_int(i32::from(a.color_rate)), colour: a.color };
            }
            a.cond_color = 0;
            if condition_num != -1 && tint && (condition_num as u32) < 7 {
                a.cond_color = CONDITION_COLOURS[condition_num as usize];
            }
            if a.cond_color == 0 {
                return FogBlend::default();
            }
            a.cond_color_rate = a.cond_color_rate.wrapping_add(a.cond_color_cnt);
            if a.cond_color_rate >= 60 {
                a.cond_color_rate = 60;
                a.cond_color_cnt = -2;
            } else if a.cond_color_rate <= 0 {
                a.cond_color_rate = 0;
                a.cond_color_cnt = 12;
            }
            FogBlend { rate: ee::from_int(i32::from(a.cond_color_rate)), colour: a.cond_color }
        }
        4 => FogBlend { rate: DEAD_BLEND, colour: DEAD4_COLOUR },
        5 => {
            a.color_rate = 0;
            a.color = 0;
            FogBlend::default()
        }
        _ => FogBlend { rate: DEAD_BLEND, colour: 0 },
    }
}

/// What `ccChar::Draw` reads of a character besides its affect.
#[derive(Clone, Copy, Debug)]
pub struct DrawState {
    pub dead: i16,
    pub condition_num: i32,
    /// `effectSW`: the condition effects are shown.
    pub tint: bool,
    pub pos: V4,
    pub width: F,
    pub height: F,
    /// +0x8c `setTransparency`, +0x90 `transDist`.
    pub set_transparency: F,
    pub trans_dist: bool,
    /// The ground's attribute under it.
    pub hit_attribute: u32,
}

/// `ccChar::Draw` (gcmn 0x0056b1c0) up to `ccAnm::Draw`, for a character
/// at `pos` of the base's `width` and `height`: the blend
/// ([`char_blend`]), then the camera's transparency (`hide` starting set
/// when `trans_dist` (+0x90) is off or in the eye view) times
/// `set_transparency`, the shadow's alpha, and whether it draws.
pub fn char_draw_parts(p: &DrawState, a: &mut AffectState, camera: &Camera) -> CharDraw {
    let DrawState { dead, condition_num, tint, pos, width, height, set_transparency, trans_dist, hit_attribute } = *p;
    let blend = char_blend(dead, condition_num, tint, a);
    let (far, fade) = camera.fade();
    let (whole, b) = (!trans_dist || camera.eye, FadeBox { width, height, far, fade });
    // Over by where the game stops them: none is seen standing still.
    let boxes = [b, b.scaled(camera.reach).over_by(FREEZE_DIST)];
    let f =
        Faded::by_camera(camera.volume, set_transparency, whole, boxes, |b, hide| camera.transparency(pos, b, hide))
            .seen;
    let (transparency, drawn) = (f.transparency, f.drawn);
    let shadow_alpha = ((ee::to_int(ee::mul(0x4380_0000, f.shadow)).wrapping_add(1)) >> 1) as u8;
    CharDraw {
        blend,
        transparency,
        hide: f.hide,
        shadow_alpha,
        shadow_length: if drawn { ee::add(height, ee::mul(0x4000_0000, height)) } else { 0 },
        drawn,
        shaded: drawn && hit_attribute & SHADED != 0,
    }
}

/// [`char_draw_parts`] on a battle character (an enemy's `Char`, whose
/// affect members it moves on as the game does each frame it draws).
pub fn char_draw(
    ch: &mut Fighter,
    set_transparency: F,
    trans_dist: bool,
    tint: bool,
    hit_attribute: u32,
    camera: &Camera,
) -> CharDraw {
    let p = DrawState {
        dead: ch.cond[cond::DEAD],
        condition_num: ch.condition_num,
        tint,
        pos: ch.pos,
        width: ch.base().width,
        height: ch.base().height,
        set_transparency,
        trans_dist,
        hit_attribute,
    };
    let mut how = char_draw_parts(&p, &mut ch.affect, camera);
    // Not the game's: a colour of a rule's giving, where the game has none.
    if let Some(tint) = ch.foe_state().and_then(|f| f.own.as_ref()?.tint)
        && how.blend == FogBlend::default()
        && matches!(p.dead, 0 | 1)
    {
        how.blend = FogBlend { rate: tint.rate, colour: tint.colour };
    }
    how
}

// the magic portal ----------------------------------------------------------------------

/// The magic portal's model and effect, from `gimmickTbl[15]`.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Circle {
    /// `CMP_xmagcir0` with the entry's palette (`CLT_x031c2` for
    /// `MAT_clut`).
    pub model: Model,
    /// `patNum` of `EFF_xmagpat1` (`ccEff::Init`, main 0x0013ba20, from
    /// `Decode_Eff` 0x0014cca0): what `entry::Cx::part_pats` wants.
    pub pat_num: u16,
}

impl Circle {
    /// `ccMagicCircle::ccMagicCircle`'s clump of the gimmick row's file,
    /// with the row's `ccEntryChangeCLUT`.
    pub fn load(files: &mut Files, volume: Volume) -> Result<Circle> {
        let (file, clut) = gimmick_file(files, volume, CIRCLE_GIMMICK)?;
        let pat_num = eff_pat_num(&file, CIRCLE_EFF)?;
        let mut model = Model::new(file, CIRCLE_CLUMP)?;
        if !clut.is_empty() {
            model.change_clut(MAT_CLUT, clut)?;
        }
        Ok(Circle { model, pat_num })
    }

    pub fn play(&self, anim: &str) -> Option<Play> {
        self.model.play(anim)
    }

    /// `ccCoord::SetMatrix_PosRotZYX(pos, dirc)` as stored.
    pub fn root(pos: V4, dirc: V4) -> [V4; 4] {
        piney_data::vu0::pos_rot_zyx(pos, [dirc[0], dirc[1], dirc[2], 0])
    }

    /// `Out::CircleDraw`: `ccAnm::Draw` on layer 3 (priority 20) at the
    /// circle's position and heading (`at`), at `transparency` (the camera's
    /// times its own, as `ccMagicCircle::main` gives it); its fog is off.
    pub fn draw(
        &self,
        layers: &mut Layers,
        to_screen: Mat4,
        play: &Play,
        at: [V4; 2],
        transparency: F,
        lights: &TownLights,
    ) {
        let root = piney_data::vu0::to_mat4(&Self::root(at[0], at[1]));
        let mut t = Target { layers, layer: EFF_LAYER, to_screen };
        self.model.draw(&mut t, play, root, ee::f(transparency), Some((lights, false)), None);
    }
}

/// A box's, breakable's, idol's or Grunty food's look (`ccGimBox::
/// ccGimBox`, `ccGimIdol::ccGimIdol`, `ccGimFood::ccGimFood`): the clump of its gimmick row's file with the
/// row's `ccEntryChangeCLUT` (the trapped box, wooden box and barrel's
/// other palette), and the row's height and width.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct GimLook {
    pub row: i32,
    pub model: Model,
    pub height: F,
    pub width: F,
}

impl GimLook {
    pub fn load(files: &mut Files, volume: Volume, row: i32) -> Result<GimLook> {
        let clump = if (38..=44).contains(&row) {
            piney_battle::gimmick::IDOL_MODEL
        } else if piney_battle::gimmick::FOOD_ROWS.contains(&row) {
            piney_battle::gimmick::FOOD_MODEL
        } else if row == 17 {
            piney_battle::gimmick::SYMBOL_MODEL
        } else {
            piney_battle::gimmick::box_model(row).ok_or_else(|| Error::NotFound(format!("gimmick row {row}")))?.0
        };
        GimLook::load_clump(files, volume, row, clump)
    }

    /// The row's file with clump `clump` (the spring's two).
    pub fn load_clump(files: &mut Files, volume: Volume, row: i32, clump: &str) -> Result<GimLook> {
        let (file, clut) = gimmick_file(files, volume, row)?;
        let mut model = Model::new(file, clump)?;
        if !clut.is_empty() {
            model.change_clut(MAT_CLUT, clut)?;
        }
        let base = &gimmick_row(volume, row)?.param.base;
        Ok(GimLook { row, model, height: base.height.to_bits(), width: base.width.to_bits() })
    }
}

/// `gimmickTbl[row]` of the volume.
fn gimmick_row(volume: Volume, row: i32) -> Result<&'static GimmickTable> {
    let rows = piney_data::tables::battle::of(volume).gimmicks;
    usize::try_from(row).ok().and_then(|r| rows.get(r)).ok_or_else(|| Error::NotFound(format!("gimmick row {row}")))
}

/// A gimmick row's scene file (its `ccEntry`'s file list) and its
/// `ccEntryChangeCLUT` palette ("" for none).
fn gimmick_file(files: &mut Files, volume: Volume, row: i32) -> Result<(Keyed<SceneFile>, &'static str)> {
    let entry = &gimmick_row(volume, row)?.entry;
    let name = entry.file_list.name.ok_or_else(|| Error::NotFound(format!("gimmick row {row}'s file")))?;
    Ok((files.get(&stem_of(name.as_bytes()))?, entry.clut))
}

/// An Eff chunk's (0x0e00) `patNum`: after the object and texture words,
/// the flag, `zoffs` and a halfword, at +14 of the payload.
pub fn eff_pat_num(file: &SceneFile, name: &str) -> Result<u16> {
    let obj = file.ccs.find_object(name).ok_or_else(|| Error::NotFound(name.into()))?;
    let d = &file.ccs.data;
    for ch in file.ccs.walk().chunks {
        if ch.in_frames || ch.kind != 0x0e00 {
            continue;
        }
        let q = ch.payload();
        let word = |k: usize| d.get_le::<u32>(q + k);
        if word(0) == Some(obj) {
            return d.get(q + 14..q + 16).map(|b| b.read_le::<u16>(0)).ok_or(Error::Format("short Eff".into()));
        }
    }
    Err(Error::NotFound(name.into()))
}

// ccThStrParty --------------------------------------------------------------------------

/// `spcAnmTbl` (gcmn 0x00651890): each `charTbl` row's stream pose, the
/// last three from Mutation on (MUT gcmn 0x00682570).
pub const SPC_ANM: [&str; 21] = [
    names::ANM_CTU1NUT2,
    names::ANM_CBU3NUT2,
    names::ANM_CBU4NUT2,
    names::ANM_CBU2NUT2,
    names::ANM_CHB2NUT2,
    names::ANM_CLA1NUT2,
    names::ANM_CBU1NUT2,
    names::ANM_CTU3NUT2,
    names::ANM_CHA1NUT2,
    names::ANM_CWM3NUT2,
    names::ANM_CWM1NUT2,
    names::ANM_CTU2NUT2,
    names::ANM_CBU5NUT2,
    names::ANM_CLA2NUT2,
    names::ANM_CHA2NUT2,
    names::ANM_CHB1NUT2,
    names::ANM_CWM4NUT2,
    names::ANM_CWM2NUT2,
    names::ANM_CWM5NUT2,
    names::ANM_CHA3NUT2,
    names::ANM_CTU4NUT2,
];

/// `spcDmyTbl` (0x006518d8): where the members stand in the stream.
pub const SPC_DMY: [&str; 3] = [names::OBJ_DMY_SPC0, names::OBJ_DMY_SPC1, names::OBJ_DMY_SPC2];

/// `ccThStrParty` (gcmn 0x0056ab00), `StreamMenu`'s task: the party
/// members `streamFlag`'s low bits name (slots 0-2), each its own
/// `CMP_trall` posed by its `spcAnmTbl` clip (one `_AnimateForward` at the
/// start, shadow off), drawn each frame of the stream at the stream's
/// `OBJ_dmy_spcN` (N counting the members drawn): `_AnimateForward`,
/// the root the dummy's `lwMatrix`, `ccAnm::Draw` on the stream's layer
/// and draw environment.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct StrParty {
    members: Vec<(Model, Play)>,
    of: StrPartyOf,
    /// The task's first parameter: 1 until `StreamMenu` takes them off.
    shown: bool,
}

/// The streams that do more with the members.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum StrPartyOf {
    Any,
    /// Gorre's 71, from Japan's Vol. 3 on.
    Gorre,
    /// Tarvos's 103, from America's Mutation on.
    Tarvos,
}

impl StrPartyOf {
    fn stream(volume: Volume, num: i32) -> StrPartyOf {
        match num {
            71 if volume.after_inf() => StrPartyOf::Gorre,
            103 if volume.later() => StrPartyOf::Tarvos,
            _ => StrPartyOf::Any,
        }
    }

    /// The stream's frame from which the members are gone: Gorre's as
    /// `StreamMenu` sees it, Tarvos's two breaths after 500.
    fn gone_from(self) -> Option<u32> {
        match self {
            StrPartyOf::Any => None,
            StrPartyOf::Gorre => Some(450),
            StrPartyOf::Tarvos => Some(502),
        }
    }
}

/// Stream 103's member at the stream's `frame` (MUT gcmn 0x005900c0):
/// drawn out along its z, from 0.4 at 70 to whole at 100, and in a blend
/// of `0x103090`, 80 percent until 410 and none from 450.
fn tarvos_member(frame: u32) -> (f32, FogBlend) {
    let f = frame as f32;
    let long = ((f - 70.0).max(0.0) * 2.0 + 40.0).min(100.0) / 100.0;
    let rate = 80.0 - 2.0 * (f - 410.0).clamp(0.0, 40.0);
    (long, FogBlend { rate: rate.to_bits(), colour: 0x10_3090 })
}

impl StrParty {
    /// The task's start over stream `num`: `members` each (file, `charTbl`
    /// row).
    pub fn new(members: &[(Keyed<SceneFile>, i32)], volume: Volume, num: i32) -> StrParty {
        let mut out = Vec::new();
        for (file, id) in members {
            let Ok(model) = Model::new(file.clone(), names::CMP_TRALL) else { continue };
            let Some(clip) = usize::try_from(*id).ok().and_then(|i| SPC_ANM.get(i)) else { continue };
            let Some(mut play) = model.body.play(clip) else { continue };
            play.forward(&model.body.file);
            out.push((model, play));
        }
        StrParty { members: out, of: StrPartyOf::stream(volume, num), shown: true }
    }

    /// `StreamMenu`'s look at the frame the scene draws (`ccGetStreamFrame`).
    pub fn at_frame(&mut self, frame: u32) {
        self.shown &= self.of.gone_from().is_none_or(|gone| frame < gone);
    }

    /// One frame, `frame` the scene's next (`ccGetStreamFrame` once it has
    /// drawn): each member at its dummy (`dummy(name)`, the stream's
    /// `lwMatrix`), stepped and drawn; a member whose dummy the stream lacks
    /// is skipped.
    pub fn draw(
        &mut self,
        Target { layers, layer, to_screen }: Target,
        frame: u32,
        lights: &dyn Fn(Mat4) -> piney_render::Lights,
        dummy: &dyn Fn(&str) -> Option<Mat4>,
    ) {
        if !self.shown {
            return;
        }
        let (long, blend) = match self.of {
            StrPartyOf::Tarvos => tarvos_member(frame),
            _ => (1.0, FogBlend::default()),
        };
        let long = Mat4::from_scale(glam::vec3(1.0, 1.0, long));
        for (k, (model, play)) in self.members.iter_mut().enumerate() {
            let Some(root) = SPC_DMY.get(k).and_then(|n| dummy(n)) else { continue };
            play.forward(&model.body.file);
            model.draw_with(
                &mut Target { layers: &mut *layers, layer, to_screen },
                play,
                root * long,
                1.0,
                Some(lights),
                blend.fog().into(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use piney_data::iso::Iso;

    use super::*;

    const ISO: &str = "../../work/infection/infection.iso";

    #[derive(Clone)]
    struct Disc {
        files: Files,
        t: Tables,
    }

    fn disc() -> Option<Disc> {
        if !std::path::Path::new(ISO).exists() {
            eprintln!("skipped: no {ISO}");
            return None;
        }
        let mut iso = Iso::open(ISO).unwrap();
        let archive = Arc::new(Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let t = Tables::read(&mut iso).unwrap();
        Some(Disc { files: Files::new(archive), t })
    }

    /// Who leaves a stream early, and what Tarvos's member goes through.
    #[test]
    fn stream_members_by_the_frame() {
        use StrPartyOf::*;
        let of = StrPartyOf::stream;
        assert_eq!([Volume::Inf, Volume::OutJp, Volume::Out].map(|v| of(v, 71)), [Any, Gorre, Gorre]);
        assert_eq!([Volume::OutJp, Volume::Qua].map(|v| of(v, 103)), [Any, Tarvos]);
        let rate = |f| f32::from_bits(tarvos_member(f).1.rate);
        assert_eq!([0, 70, 85, 100, 300].map(|f| tarvos_member(f).0), [0.4, 0.4, 0.7, 1.0, 1.0]);
        assert_eq!([0, 410, 430, 450, 600].map(rate), [80.0, 80.0, 40.0, 0.0, 0.0]);
        let mut p = StrParty { members: Vec::new(), of: Gorre, shown: true };
        p.at_frame(449);
        assert!(p.shown);
        p.at_frame(450);
        assert!(!p.shown);
    }

    #[test]
    fn stems() {
        assert_eq!(stem_of(b"EGN1"), "egn1");
        assert_eq!(stem_of(b"XMAGCIR.CCS"), "xmagcir");
        assert_eq!(second_stem_of(b"EBQX"), "ebqx");
        assert_eq!(second_stem_of(b"EGN1"), "egnx");
    }

    /// The first field's and dungeon's rows: their files, animations and
    /// palettes (`tools/test_foe_rs.py`'s `looks` checks them against the
    /// constructors run in the game).
    #[test]
    fn first_field_looks() {
        let Some(mut d) = disc() else { return };
        type Case = (i32, &'static str, &'static str, &'static [(&'static str, &'static str)]);
        let cases: [Case; 7] = [
            (67, "ebl1", names::ANM_EBL1NUT0, &[]),
            (130, "egn1", names::ANM_EGN1NUT0, &[]),
            (151, "egmf", names::ANM_EGMFNUT0, &[]),
            (185, "ekd1", names::ANM_EKD1NUT0, &[]),
            (189, "eks1", names::ANM_EKS1NUT0, &[(MAT_CLUT, names::CLT_EKS1BODYC2)]),
            (219, "epg1", names::ANM_EPG1NUT0, &[]),
            (268, "evm1", names::ANM_EVM1NUT0, &[]),
        ];
        for (id, stem, wait, swaps) in cases {
            let l = EnemyLook::load(&mut d.files, &d.t, id).unwrap();
            assert_eq!((l.stem(), l.clip(6)), (stem, wait), "row {id}");
            let got: Vec<(&str, &str)> = l.model.swaps.iter().map(|s| (s.material.as_str(), s.clut.as_str())).collect();
            assert_eq!(got, swaps, "row {id}");
            assert!(l.second.is_none());
            assert!(l.play(wait).is_some());
            assert!(!l.model.body.nodes.is_empty());
        }
        let m = EnemyLook::load(&mut d.files, &d.t, 155).unwrap();
        let got: Vec<(&str, &str)> = m.model.swaps.iter().map(|s| (s.material.as_str(), s.clut.as_str())).collect();
        assert_eq!(got, [(MAT_CLUT, names::CLT_EGMFBODYC3), (G_MAT, G_CLUT)]);
    }

    /// `ccClump::ChangeClut(clut, material)` changes that material's
    /// palette only: every other material of the file, whatever palette
    /// its texture has, draws with its own. Rows 87, 145 and 205 (ecs1,
    /// egk1, elg1) have other materials on `MAT_clut`'s palette.
    #[test]
    fn a_palette_swap_is_the_materials_own() {
        let Some(mut d) = disc() else { return };
        let mut looks: Vec<Model> = [67, 87, 130, 145, 151, 154, 185, 187, 189, 205, 219, 268]
            .iter()
            .map(|&id| EnemyLook::load(&mut d.files, &d.t, id).unwrap().model)
            .collect();
        looks.push(Circle::load(&mut d.files, Volume::Inf).unwrap().model);
        let mut shared = 0;
        for m in looks {
            let f = m.file();
            let (textures, _) = piney_data::texture::read(&f.ccs).unwrap();
            let swaps = m.clut_swaps();
            let own_of = |o: u32| {
                let tex = f.scene.materials.get(&o)?.texture;
                textures.iter().find(|t| t.object == tex).map(|t| t.clut)
            };
            shared += m
                .swaps
                .iter()
                .filter(|s| f.scene.materials.keys().any(|&o| o != s.mat && own_of(o) == own_of(s.mat)))
                .count();
            for (&o, mt) in &f.scene.materials {
                let Some(own) = textures.iter().find(|t| t.object == mt.texture).map(|t| t.clut) else { continue };
                let want = m.swaps.iter().rev().find(|s| s.mat == o).map_or(own, |s| s.to);
                assert_eq!(piney_render::clut_of(&swaps, Some(o), own), want, "{} material {o}", f.stem);
            }
        }
        assert_eq!(shared, 3, "the rows whose MAT_clut shares its palette");
    }

    /// The Chicken Hand's `OBJ_dummy05` hangs from the tail in the clump
    /// but from the head in its animations: six frames into
    /// `ANM_ebl1dmg1` at a `dispEnemy` matrix, as the game's animation code
    /// and `ccCoord::_SetLWMatrix` leave the head and the dummy
    /// (`tools/test_foe_rs.py`'s `pose`, which checks many more).
    #[test]
    fn dummies_follow_the_animation() {
        let Some(mut d) = disc() else { return };
        let l = EnemyLook::load(&mut d.files, &d.t, 67).unwrap();
        let mut p = l.play(names::ANM_EBL1DMG1).unwrap();
        (p.time, p.posed) = (1536, 1536);
        let m: M4 = [
            [0x3f60_a940, 0x3ef5_7744, 0, 0],
            [0xbef5_7744, 0x3f60_a940, 0, 0],
            [0, 0, ONE, 0],
            [0x447a_0000, 0x44fa_0000, 0x41f0_0000, ONE],
        ];
        let worlds = l.model.worlds(&p, piney_data::vu0::to_mat4(&m));
        #[rustfmt::skip]
        let cases: [(&str, [f32; 16]); 2] = [
            (names::OBJ_T0_HEAD, [-0.5254571, -0.1185403, 0.842519, 0.0, 0.7796808, -0.463468, 0.4210581, 0.0,
                0.3405692, 0.8781464, 0.3359567, 0.0, 956.4118, 2079.04, 303.0281, 1.0]),
            ("OBJ_dummy05", [-0.5254571, -0.1185403, 0.842519, 0.0, 0.7796808, -0.463468, 0.4210581, 0.0,
                0.3405692, 0.8781464, 0.3359567, 0.0, 942.27466, 2075.8506, 325.6956, 1.0]),
        ];
        for (name, want) in cases {
            let got = worlds[&l.model.body.node(name).unwrap()].to_cols_array();
            for (k, (g, w)) in got.iter().zip(want).enumerate() {
                let tolerance = if k >= 12 { 1e-2 } else { 1e-4 };
                assert!((g - w).abs() <= tolerance, "{name} element {k}: {g} against the game's {w}");
            }
        }
    }

    /// `ccAnm::Draw` draws the objects the animation's index names, one per
    /// entry (`tools/test_foe_rs.py`'s `index` checks the index against the
    /// game's): the Noisy Wisp one body of its eight, the mimic a closed
    /// chest while it waits, the swarm four bees, the knight's sword twice
    /// as it draws it (#35).
    #[test]
    fn the_anm_draws_what_its_animation_names() {
        let Some(mut d) = disc() else { return };
        let drawn = |d: &mut Disc, row: i32, clip: &str| -> Vec<(String, Mat4)> {
            let l = EnemyLook::load(&mut d.files, &d.t, row).unwrap();
            let f = l.model.file().clone();
            let p = l.play(clip).unwrap();
            p.instances(&f, Mat4::IDENTITY)
                .into_iter()
                .filter(|i| f.drawn_model(i.object).is_some())
                .map(|i| (f.ccs.object_name(i.object).unwrap().to_string(), i.world))
                .collect()
        };
        let names = |v: &[(String, Mat4)]| v.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
        assert_eq!(names(&drawn(&mut d, 281, names::ANM_EWW1NUT0)), [names::OBJ_EWW1BOD01]);
        assert_eq!(names(&drawn(&mut d, 240, names::ANM_ETN1NUT0)), [names::OBJ_ETN1BOD1, "OBJ_etn1bod2"]);
        let bees = drawn(&mut d, 271, names::ANM_EVB1NUT0);
        let bodies: Vec<Mat4> = bees.iter().filter(|(n, _)| n == "OBJ_evb1body").map(|(_, w)| *w).collect();
        assert_eq!((bees.len(), bodies.len()), (16, 4));
        assert!(bodies.windows(2).all(|w| w[0].w_axis != w[1].w_axis));
        let swords = drawn(&mut d, 246, names::ANM_EUS1SKI0).into_iter().filter(|(n, _)| n == "OBJ_eus1swo1").count();
        assert_eq!(swords, 2);
    }

    #[test]
    fn portal() {
        let Some(mut d) = disc() else { return };
        let c = Circle::load(&mut d.files, Volume::Inf).unwrap();
        assert_eq!(c.model.file().stem, "xmagcir");
        assert_eq!(c.pat_num, 111);
        assert_eq!(c.model.swaps[0].clut, names::CLT_X031C2);
        assert!(CIRCLE_ANIMS.iter().all(|a| c.play(a).is_some()));
    }

    /// The flash runs down by its count and ends at 0; a tint pulses up by
    /// 12 to 60 and back down by 2; the dead states' blends.
    #[test]
    fn blends() {
        let mut a = AffectState { color_rate: 30, color_cnt: -10, color: 0x00ff_ffff, ..AffectState::default() };
        let b = char_blend(0, -1, true, &mut a);
        assert_eq!((b.rate, b.colour), (ee::k(20.0), 0x00ff_ffff));
        char_blend(0, -1, true, &mut a);
        let b = char_blend(1, -1, true, &mut a);
        assert_eq!((b.rate, a.color_rate, a.color), (0, 0, 0));
        assert_eq!(b.fog(), None);
        let mut rates = Vec::new();
        for _ in 0..8 {
            rates.push(i32::from(char_blend(0, 0, true, &mut a).rate != 0) * i32::from(a.cond_color_rate));
        }
        assert_eq!(rates, [0, 12, 24, 36, 48, 60, 58, 56]);
        assert_eq!(char_blend(0, 0, false, &mut a), FogBlend::default());
        let dying = char_blend(2, -1, true, &mut a);
        assert_eq!(dying.fog(), Some(Fog { f: 101, colour: [0, 0, 0] }));
        assert_eq!(char_blend(4, -1, true, &mut a).fog(), Some(Fog { f: 101, colour: [0x60, 0xc0, 0xc0] }));
    }
}
