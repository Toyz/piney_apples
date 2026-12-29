//! The Root Towns as `ccThFieldDisp` (priority 96) draws them each frame, and
//! what else their constructors set up: the collision mesh, the lights and
//! the fog. Each town is a class of its own in the game (`ROOTTOWN01` ..
//! `06`); here each is a [`TownDef`] (town/mac_anu.rs .. town/lia_fail.rs):
//! [`BASE_TOWN`] with its files, lights, fog, its systems
//! (`crate::systems`) and its `Draw`'s steps. A [`Town`] is the def, the
//! core every area holds and its systems; [`Town::step`] runs the steps,
//! [`Town::requests`] hands back what they drew (docs/engine/root-towns.md).

#[doc(alias = "ROOTTOWN03")]
pub mod carmina_gadelica;
pub mod cast;
#[doc(alias = "ccDog")]
pub mod dog;
#[doc(alias = "ROOTTOWN02")]
pub mod dun_loireag;
#[doc(alias = "ROOTTOWN04")]
pub mod fort_ouph;
#[doc(alias = "ROOTTOWN06")]
pub mod lia_fail;
#[doc(alias = "ROOTTOWN01")]
pub mod mac_anu;
#[doc(alias = "ccMerchan")]
pub mod merchant;
#[doc(alias = "ROOTTOWN05")]
pub mod net_slum;
pub mod party;
#[doc(alias = "ccRtownPC")]
#[doc(alias = "rtownpc")]
pub mod pc;
pub mod ways;

use std::collections::HashMap;
use std::sync::Arc;

use glam::Mat4;
use piney_data::archive::{Archive, FileKey};
use piney_data::classes::TownGameClass;
use piney_data::dungeon::Rng;
use piney_data::light::{AnimLight, Light};
use piney_data::volume::{Game, Revision, Volume};
use piney_data::{Error, Result};
use piney_desktop::assets::SceneFile;
use piney_rules::Air;
use piney_rules::town_map::TownMap;

use crate::area::{AreaCore, AreaMap, Disp, MapFrame};
use crate::camera::Sight;
use crate::chara::pose::Play;
use crate::draw::{self, Draw};
use crate::ee::{self, F, ONE, V4};
use crate::map::given::GivenMap;
use crate::map::town::MinimapDef;
use crate::systems::{BuildCx, Carried, DrawCx, Drawn, Request, Step, SystemDef, Systems};
use crate::systems::{MapEvent, MapView, StepCx};

/// `vftoi12`'s 4096.
const K4096: F = 0x4580_0000;

/// `cc3d->SetFog(near, far, near rate, far rate, colour)` as a town's
/// constructor calls it: no fog at `near`, `far_rate` percent at `far`.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FogParams {
    pub near: f32,
    pub far: f32,
    pub near_rate: f32,
    pub far_rate: f32,
    /// R, G, B.
    pub colour: [u8; 3],
}

/// Not the game's: the lights' draw distance before the first frame
/// writes it.
fn reach_one() -> f32 {
    1.0
}

impl FogParams {
    /// VU1's fog by depth as this `SetFog` leaves `ccDrawEnv`.
    pub fn depth(&self) -> piney_render::DepthFog {
        piney_render::DepthFog::set_fog(self.near, self.far, self.near_rate, self.far_rate, self.colour)
    }

    /// Not the game's: `near` and `far` moved out with the port's draw
    /// distance, the rates and the colour the fog's own.
    fn moved_out(self, reach: f32) -> FogParams {
        if reach == 1.0 { self } else { FogParams { near: self.near * reach, far: self.far * reach, ..self } }
    }

    /// Not the game's: with what a rule has of its own in it.
    fn aired(self, air: &Air) -> FogParams {
        let share = |own: Option<i32>, games: f32| own.map_or(games, |n| n.clamp(0, 100) as f32);
        let away = |own: Option<i32>, games: f32| own.map_or(games, |n| n.clamp(-FARTHEST, FARTHEST) as f32);
        let near = away(air.near, self.near);
        FogParams {
            near,
            far: away(air.far, self.far).max(near + 1.0),
            near_rate: share(air.least, self.near_rate),
            far_rate: share(air.most, self.far_rate),
            colour: air.colour.unwrap_or(self.colour),
        }
    }
}

/// The farthest a rule's fog goes.
const FARTHEST: i32 = 100_000;
/// What a rule's fog begins from in a place that has none.
const NO_FOG: FogParams = FogParams { near: 1000.0, far: 10000.0, near_rate: 0.0, far_rate: 80.0, colour: [0; 3] };

/// The light group a draw environment holds (`ccDrawEnv`'s group at +0x80,
/// its ambient at +0x30) and the fog it draws with.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TownLights {
    /// The ambient (`SetAmbient`; w unused).
    pub ambient: V4,
    /// In the order added (`town00Light`'s for a town); `AddGrp` keeps the
    /// group in descending priority.
    pub lights: Vec<Light>,
    /// The lights the area's `STATICOBJECT`s' anms put in the group, added
    /// before [`TownLights::lights`] (`SetLightEnv(1)` then `SetAnm`), as
    /// their last step left them.
    pub objects: Vec<Light>,
    /// The draw environment's fog (`cc3d->SetFog`'s arguments), which VU1
    /// puts on every model drawn with PRIM.FGE (`SetFogSw` on: the
    /// characters, a town's buildings) by each vertex's depth, and the
    /// effects' sprites take at their centre; None, none.
    pub fog: Option<FogParams>,
    /// The disc whose code lights the group (its `CheckRange`s' `sqrt`).
    pub volume: Volume,
    /// Not the game's: the port's draw distance multiplier as the camera
    /// list carries it, written into the area's lights every frame (exactly
    /// 1 the game unchanged, so it is not the save's to keep).
    #[serde(skip, default = "reach_one")]
    pub reach: f32,
    /// Not the game's: what a rule has of its own in the place's air, taken
    /// from the rules every frame.
    #[serde(skip)]
    pub air: Air,
}

impl Default for TownLights {
    fn default() -> TownLights {
        TownLights {
            ambient: [0; 4],
            lights: Vec::new(),
            objects: Vec::new(),
            fog: None,
            volume: Volume::default(),
            reach: 1.0,
            air: Air::default(),
        }
    }
}

impl TownLights {
    /// [`TownLights::fog`] as VU1 fogs a model by depth.
    pub fn depth_fog(&self) -> Option<piney_render::DepthFog> {
        self.depth_of(self.fog)
    }

    /// `fog` as VU1 fogs a model of this place by depth.
    pub fn depth_of(&self, fog: Option<FogParams>) -> Option<piney_render::DepthFog> {
        self.aired(fog.map(|f| f.moved_out(self.reach))).map(|f| f.depth())
    }

    /// `fog` with what a rule has of its own in it.
    pub fn aired(&self, fog: Option<FogParams>) -> Option<FogParams> {
        if self.air.has_fog() { Some(fog.unwrap_or(NO_FOG).aired(&self.air)) } else { fog }
    }

    /// What lies over the sky: nothing in the game, a rule's fog where it
    /// says how much.
    pub fn over_sky(&self) -> Option<piney_render::Fog> {
        let share = self.air.sky?.clamp(0, 100);
        let colour = self.aired(self.fog).map_or([0; 3], |f| f.colour);
        Some(piney_render::Fog { f: (255 - 255 * share / 100) as u8, colour })
    }

    /// `ccSys.bgColor`, `clear`, with the same over it.
    pub fn behind(&self, clear: [u8; 3]) -> [u8; 3] {
        let Some(fog) = self.over_sky() else { return clear };
        let (f, rest) = (u32::from(fog.f), 255 - u32::from(fog.f));
        std::array::from_fn(|k| ((u32::from(clear[k]) * f + u32::from(fog.colour[k]) * rest) / 255) as u8)
    }

    /// `lit` in a rule's light.
    pub(crate) fn coloured(&self, mut lit: piney_render::Lights) -> piney_render::Lights {
        if let Some(by) = self.air.light {
            for of in lit.colours.iter_mut().chain([&mut lit.ambient]) {
                of.iter_mut().zip(by).for_each(|(c, by)| *c *= f32::from(by) / 128.0);
            }
        }
        lit
    }
}

/// An Anime chunk's ambient (`ccAnm::GetAmbient` of the last 0x0601
/// record at or before frame 1) and its light records
/// ([`piney_data::light::anim_lights`]).
pub fn anim_lights(file: &SceneFile, anim: usize) -> Result<(Option<V4>, Vec<AnimLight>)> {
    let (packed, lights) = piney_data::light::anim_lights(&file.ccs.data, file.anims[anim].offset)?;
    Ok((packed.map(piney_data::light::ambient), lights))
}

/// One model of a file: disc data, held by the file's stem and its `MDL_`
/// object.
#[derive(Clone, Debug)]
pub struct FileModel(pub piney_data::model::Model);

impl piney_data::keyed::Disc for FileModel {
    type Key = (FileKey, u32);

    fn build(key: &(FileKey, u32), from: &piney_data::keyed::Source<'_>) -> Result<FileModel> {
        FileModel::read(&*from.with_archive(&key.0.from, |a| SceneFile::read(a, &key.0.stem))?, key.1)
    }
}

impl FileModel {
    fn read(file: &SceneFile, object: u32) -> Result<FileModel> {
        let found = piney_data::model::models(&file.ccs)?.into_iter().find(|m| m.object == object);
        found.map(FileModel).ok_or_else(|| Error::NotFound(format!("{}'s model {object:#x}", file.stem)))
    }

    /// `file`'s model of `MDL_` object `object`, held by key.
    pub fn of(file: &SceneFile, object: u32) -> Result<piney_data::keyed::Keyed<FileModel>> {
        piney_data::keyed::Keyed::made_by((file.file_key(), object), |_| FileModel::read(file, object))
    }
}

impl std::ops::Deref for FileModel {
    type Target = piney_data::model::Model;

    fn deref(&self) -> &piney_data::model::Model {
        &self.0
    }
}

/// An Anime chunk's light records as a holder keeps them: disc data, held
/// by the file's stem and the chunk's index.
#[derive(Clone, Debug)]
pub struct AnimLights(pub Vec<AnimLight>);

impl piney_data::keyed::Disc for AnimLights {
    type Key = (FileKey, usize);

    fn build(key: &(FileKey, usize), from: &piney_data::keyed::Source<'_>) -> Result<AnimLights> {
        AnimLights::read(&*from.with_archive(&key.0.from, |a| SceneFile::read(a, &key.0.stem))?, key.1)
    }
}

impl AnimLights {
    fn read(file: &SceneFile, anim: usize) -> Result<AnimLights> {
        Ok(AnimLights(anim_lights(file, anim)?.1))
    }

    /// [`anim_lights`]' records of `file`'s chunk `anim`, held by key.
    pub fn of(file: &SceneFile, anim: usize) -> Result<piney_data::keyed::Keyed<AnimLights>> {
        piney_data::keyed::Keyed::made_by((file.file_key(), anim), |_| AnimLights::read(file, anim))
    }
}

/// An Anime chunk's lights at frame 1 (`SetAnm` then one `_AnimateForward`,
/// under the anm's unit matrix) in the order of the class's light table
/// (`town00Light`, `town02Light`: the distant light, then the omnis), and
/// its ambient, lit by `volume`'s code.
pub(crate) fn read_lights(file: &SceneFile, anim: usize, table: &[(i32, &str)], volume: Volume) -> Result<TownLights> {
    let (ambient, lights) = anim_lights(file, anim)?;
    let mut out = Vec::new();
    for (_, name) in table {
        let obj = file.ccs.find_object(name).ok_or_else(|| Error::NotFound((*name).into()))?;
        if let Some(l) = lights.iter().find(|l| l.object == obj) {
            out.push(l.at(256, &piney_data::vu0::UNIT));
        }
    }
    Ok(TownLights { ambient: ambient.unwrap_or([0; 4]), lights: out, fog: None, volume, ..TownLights::default() })
}

/// A clump's models as `ccClump::Draw` draws them: each node's own
/// (morph targets, mtype bit 3, left out), in object order.
pub(crate) fn clump_models(file: &SceneFile, name: &str) -> Vec<u32> {
    let (c, sc) = (&file.ccs, &file.scene);
    c.find_object(name)
        .and_then(|o| sc.clumps.iter().find(|(cl, _)| *cl == o))
        .map(|(_, nodes)| {
            let mut m: Vec<u32> =
                sc.model_owner.iter().filter(|(_, owner)| nodes.contains(owner)).map(|(m, _)| *m).collect();
            m.retain(|m| file.models.get(m).is_some_and(|i| i.mtype & 8 == 0));
            m.sort_unstable();
            m
        })
        .unwrap_or_default()
}

/// `waterUVModifi2`'s screen: the frame buffer's corner in GS pixels and
/// its size; 256 the texture's width and height.
const SCREEN_X: F = 0x44e0_0000; // 1792
const SCREEN_Y: F = 0x44e4_0000; // 1824
const SCREEN_W: F = 0x4400_0000; // 512
const SCREEN_H: F = 0x43e0_0000; // 448
const K256: F = 0x4380_0000;

/// `waterUVModifi2(obj, eye, reach)` (gcmn 0x005025d0), which the towns'
/// `Draw` run on water 0 just before it steps: nothing when the object is out
/// of view or farther than `reach` from the eye on the ground; else each
/// vertex of the model's first mmat, through the object's world matrix and
/// `sceVu0RotTransPers`, becomes its screen point as a fraction of the frame
/// buffer, `fptoui(256 x)`: the water samples the picture behind it where its
/// unbent vertex would be (docs/engine/town02.md). From Outbreak on the
/// point is first held to the frame buffer, 0-512 across and 0-448 down
/// (OUT gcmn 0x005183cc; `waterUVModifi` 0x00517fe4 the same). A wider
/// picture's fractions, and what holds them, are of its whole width.
pub fn water_st(
    volume: piney_data::volume::Volume,
    model: &piney_data::model::Model,
    lw: &[V4; 4],
    at: V4,
    eye: V4,
    reach: F,
    sight: Sight,
) -> Option<Vec<[u16; 2]>> {
    let (dx, dy) = (ee::sub(eye[0], at[0]), ee::sub(eye[1], at[1]));
    // OUT gcmn 0x00518170.
    let d = ee::ground_dist(volume, dx, dy);
    if !ee::le(d, reach) {
        return None;
    }
    let scale = ee::div(model.scale.to_bits(), K4096);
    let mm = model.mmats.first()?;
    let (world, screen) = (ee::Rows::of(lw), ee::Rows::of(sight.world_screen));
    let held = volume.revision() >= Revision::Out;
    let left = ee::sub(SCREEN_X, ee::from_int(sight.margin.into()));
    let width = ee::add(SCREEN_W, ee::from_int(2 * i32::from(sight.margin)));
    // `x < 0` to 0, else anything not `<= top` (a NaN too) to `top`.
    let hold = |x: F, top: F| {
        if ee::lt(x, 0) {
            0
        } else if ee::le(x, top) {
            x
        } else {
            top
        }
    };
    Some(
        mm.positions
            .iter()
            .map(|p| {
                let v = p.map(|c| ee::mul(ee::from_int(i32::from(c)), scale));
                let r = ee::on_screen(screen.apply(world.apply([v[0], v[1], v[2], ONE])));
                let (sx, sy) = (ee::from_int(r[0] / 16), ee::from_int(r[1] / 16));
                let (mut u, mut v) = (ee::sub(sx, left), ee::sub(sy, SCREEN_Y));
                if held {
                    u = hold(u, width);
                    v = hold(v, SCREEN_H);
                }
                let (u, v) = (ee::div(u, width), ee::div(v, SCREEN_H));
                let st = |x: F| soft_fptoui(ee::mul(K256, x)) as u16;
                [st(u), st(v)]
            })
            .collect(),
    )
}

/// libgcc's soft-float `fptoui` (main 0x00129d08, through `__unpack_f`),
/// as `waterUVModifi2` calls it: truncation toward zero, but 0 for any
/// negative value and all ones from 2^32 up.
fn soft_fptoui(v: F) -> u32 {
    let e = ((v >> 23) & 0xff) as i32 - 127;
    if v & 0x8000_0000 != 0 || v & 0x7f80_0000 == 0 || e < 0 {
        return 0;
    }
    if e >= 32 {
        return u32::MAX;
    }
    let frac = u64::from((v & 0x7f_ffff) | 0x80_0000);
    (if e >= 23 { frac << (e - 23) } else { frac >> (23 - e) }) as u32
}

/// Water 0 as `waterUVModifi2` and the town's frame-buffer copy leave it:
/// the model's first mmat's texture coordinates (its own until a call
/// within reach writes them; the game writes them into the model, so they
/// stay until the next), drawn with the picture so far as its texture
/// (`ccModel::ChangeTex` of the texture `ccLayer::MakePacketDrawBuffTrans`
/// fills each frame).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WaterZero {
    /// The water's model: `OBJ_wat00`'s (`wat1`) or `OBJ_sr2wat00`'s.
    pub model: piney_data::keyed::Keyed<FileModel>,
    /// What the last call within reach wrote.
    pub st: Option<Vec<[u16; 2]>>,
    /// 9000 in Mac Anu, 32000 in Dun Loireag.
    pub reach: F,
}

impl WaterZero {
    /// `obj`'s model (its Obj chunk's model word), as the game reaches it
    /// from `watername`'s object. The name's first object is an ExtObj
    /// copy, followed to the Obj it stands for.
    pub(crate) fn new(file: &SceneFile, obj: &str, reach: F) -> Result<WaterZero> {
        let not_found = || Error::NotFound(obj.into());
        let o = file.ccs.find_object(obj).ok_or_else(not_found)?;
        let o = piney_data::anim::resolve(&file.scene.ext, o);
        let m = file.scene.model_of.get(&o).copied().ok_or_else(not_found)?;
        Ok(WaterZero { model: FileModel::of(file, m)?, st: None, reach })
    }

    /// `model` written as `waterUVModifi` writes it: with no reach.
    pub(crate) fn sampled(model: piney_data::keyed::Keyed<FileModel>) -> WaterZero {
        WaterZero { model, st: None, reach: 0x7f7f_ffff }
    }

    /// `waterUVModifi2(obj, eye, reach)` with the object's world matrix and
    /// place.
    pub fn modify(&mut self, volume: piney_data::volume::Volume, lw: &[V4; 4], at: V4, eye: V4, sight: Sight) {
        if let Some(st) = water_st(volume, &self.model, lw, at, eye, self.reach, sight) {
            self.st = Some(st);
        }
    }

    /// The model's texture coordinates and texture as the draw sends them.
    pub(crate) fn edits(&self) -> piney_data::keyed::SharedSync<piney_render::VertexEdits> {
        let st = self.st.iter().flatten().enumerate().map(|(i, &st)| (0, i as u32, st)).collect();
        // MakePacketDrawBuffTrans: the picture point-sampled into the
        // 128 x 128 texture the water samples (WORLD +0x53bc, a town's
        // +0x1d4).
        let tex = piney_render::TexRef::SampledFrame { width: 128, height: 128 };
        piney_data::keyed::SharedSync::new(piney_render::VertexEdits { st, tex: Some(tex), ..Default::default() })
    }
}

/// What `WORLD_MAN::GO(0)` makes a town from: the disc and the save's
/// crisis byte (its constructor draws `fieldrand` in place).
#[derive(Clone)]
pub struct TownEnv<'a> {
    pub archive: &'a Arc<Archive>,
    pub volume: Volume,
    pub crisis: bool,
}

/// What a Root Town is: its class, the discs that have it, its files
/// (normal and crisis), its lights, fog and clear colour, where Kite
/// starts, its systems as its constructor makes them and its `Draw`'s
/// steps in the game's order. One `static` a town, so a def is its address.
#[derive(Clone, Debug)]
pub struct TownDef {
    /// `game.town`: 0 Mac Anu .. 4 Net Slum, 5 Lia Fail (Quarantine's only).
    pub no: i32,
    pub class: TownGameClass,
    /// What the window's title calls it.
    pub name: piney_data::keyed::Name,
    /// The games that have it, on every disc of theirs.
    pub games: &'static [Game],
    pub file: piney_data::keyed::Name,
    /// `town0Nd`, loaded when the save's crisis byte is set.
    pub crisis_file: Option<piney_data::keyed::Name>,
    /// The light animation and the class's light table (`town00Light`
    /// ..: the distant light, then the omnis).
    pub light_anim: piney_data::keyed::Name,
    pub lights: &'static [(i32, &'static str)],
    pub fog: FogParams,
    /// `ccSys.bgColor` as the constructor sets it: None keeps
    /// `ccSetupGameCtrl`'s black.
    pub clear: Option<[u8; 3]>,
    /// `WORLD_MAN::SetCharPosition`'s place and heading for Kite (main
    /// 0x001a1190); None where it has no case (`StartPos` keeps what the
    /// scene before left, QUA main 0x001b3ac0).
    pub start: Option<(V4, V4)>,
    /// Its `DrawMap`'s minimap (`crate::map::town`), None where it draws
    /// none (the sixth's returns at once).
    pub minimap: Option<&'static MinimapDef>,
    pub systems: &'static [SystemDef],
    pub order: &'static [Step],
}

/// One def is one town.
impl PartialEq for TownDef {
    fn eq(&self, other: &TownDef) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for TownDef {}

/// What `ROOTTOWN` gives every town: every disc, no crisis file,
/// no clear colour; no systems and an empty `Draw`.
pub static BASE_TOWN: TownDef = TownDef {
    no: -1,
    class: TownGameClass::Roottown,
    name: "a Root Town",
    games: &Game::ALL,
    file: "",
    crisis_file: None,
    light_anim: "",
    lights: &[],
    fog: FogParams { near: 0.0, far: 0.0, near_rate: 0.0, far_rate: 0.0, colour: [0; 3] },
    clear: None,
    start: None,
    minimap: None,
    systems: &[],
    order: &[],
};

/// `GO(0)`'s towns.
pub static TOWNS: [&TownDef; 6] = [
    &mac_anu::MAC_ANU,
    &dun_loireag::DUN_LOIREAG,
    &carmina_gadelica::CARMINA_GADE,
    &fort_ouph::FORT_OUPH,
    &net_slum::NET_SLUM,
    &lia_fail::LIA_FAIL,
];

impl TownDef {
    /// `game.town` `no`'s def on `volume`.
    pub fn of(no: i32, volume: Volume) -> Option<&'static TownDef> {
        TOWNS.iter().copied().find(|d| d.no == no && d.games.contains(&volume.game()))
    }
}

/// A Root Town as the field holds it: its def, the core every area holds,
/// its systems and what its last `Draw` made.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Town {
    #[serde(with = "piney_data::keyed::fixed")]
    pub def: &'static TownDef,
    /// The file (the crisis one in crisis), the lights, the collision, and
    /// `fieldrand` when a system draws from it.
    pub core: AreaCore,
    /// `WORLD_MAN::SetCharPosition`'s place and heading for Kite: the def's,
    /// else `StartPos` as the scene before left it ([`Town::keep_start`]).
    start: (V4, V4),
    /// Its `DrawMap`'s minimap ([`AreaMap::setup_map`]).
    map: Option<Box<crate::map::town::TownMap>>,
    /// Not the game's: the one a rule has in its place ([`Town::give_map`]).
    given: Option<Box<GivenMap>>,
    systems: Systems,
    /// The last `Draw`'s pieces, the offsets its scrolls wrote into the
    /// file's materials, and the effects and sounds its steps started since
    /// the host last took them.
    frame: Vec<Drawn>,
    rows: HashMap<u32, [u8; 2]>,
    events: Vec<MapEvent>,
}

impl Town {
    /// The town `WORLD_MAN::GO(0)` builds for `game.town` `no`, `crisis` the
    /// save's crisis byte.
    pub fn open(archive: &Arc<Archive>, volume: Volume, no: i32, crisis: bool) -> Result<Town> {
        let mut rng = Rng::POWER_ON;
        Town::open_with(archive, volume, no, crisis, &mut rng)
    }

    /// [`Town::open`] with `fieldrand` as the game has it (`rng`), which
    /// the constructors draw from in place (`GO(0)`'s town branch, OUT main
    /// 0x001ab39c-0x001ab3f4, neither saves nor sets it).
    pub fn open_with(archive: &Arc<Archive>, volume: Volume, no: i32, crisis: bool, rng: &mut Rng) -> Result<Town> {
        let def = TownDef::of(no, volume).ok_or_else(|| Error::NotFound(format!("town {no}: {volume:?} has none")))?;
        Town::build(def, &TownEnv { archive, volume, crisis }, rng)
    }

    /// `def`'s constructor: its file, the light animation's lights at
    /// frame 1, the collision mesh (the disc's square root), the fog, and
    /// its systems, which draw from `fieldrand` (`rng`).
    pub fn build(def: &'static TownDef, env: &TownEnv, rng: &mut Rng) -> Result<Town> {
        let stem = def.crisis_file.filter(|_| env.crisis).unwrap_or(def.file);
        let core = AreaCore::read(env.archive, env.volume, stem, def.light_anim, def.lights, def.fog)?;
        let file = core.file.clone();
        let mut cx = BuildCx {
            archive: env.archive,
            volume: env.volume,
            file: &file,
            stem: def.file,
            crisis: env.crisis,
            rng,
            map: None,
            cc: None,
            field: None,
            made: Vec::new(),
            rooms: None,
        };
        let systems = Systems::build(def.systems, &mut cx)?;
        let rows = systems.rows(&core.file);
        let start = def.start.unwrap_or(([0; 4], [0; 4]));
        Ok(Town { def, core, start, map: None, given: None, systems, frame: Vec::new(), rows, events: Vec::new() })
    }

    /// `StartPos` as the scene before left it: Kite's start where the def
    /// gives none (the sixth town's `SetCharPosition` has no case, QUA main
    /// 0x001b3ac0).
    pub fn keep_start(&mut self, before: (V4, V4)) {
        if self.def.start.is_none() {
            self.start = before;
        }
    }

    /// Not the game's: this map, which a rule has asked for, or none and the
    /// town's own again.
    pub fn give_map(&mut self, archive: &Arc<Archive>, volume: Volume, plan: Option<&TownMap>) {
        if self.given.as_ref().map(|m| &m.plan) != plan {
            self.given = plan.map(|plan| Box::new(GivenMap::open(archive, volume, plan.clone())));
        }
    }

    /// The systems, for tests and probes to read by kind.
    pub fn systems(&self) -> &Systems {
        &self.systems
    }

    /// The town's `Draw` for this frame: its def's steps in order.
    pub fn step(&mut self, v: &MapView, carried: &mut Carried) {
        self.frame.clear();
        // The group as this frame's characters see it: they draw (49, 50,
        // 64) before the town (96) steps its objects' anms.
        self.systems.object_lights(&mut self.core.lights.objects);
        let mut cx = StepCx {
            core: &mut self.core,
            carried: carried.reborrow(),
            view: v,
            frame: &mut self.frame,
            events: &mut self.events,
            cc: None,
        };
        self.systems.run(self.def.order, &mut cx);
        self.rows = self.systems.rows(&self.core.file);
    }

    /// What the last [`Town::step`] put in the frame, in its order.
    pub fn frame(&self) -> &[Drawn] {
        &self.frame
    }

    /// The last frame's pieces as generic draws.
    pub fn requests(&self) -> Vec<Request<'_>> {
        let cx = DrawCx { core: &self.core, fog: self.depth_fog(), rows: &self.rows };
        self.systems.requests(&self.frame, &cx)
    }

    /// What the draws started since the last call: effects and sounds.
    pub fn take_events(&mut self) -> Vec<MapEvent> {
        std::mem::take(&mut self.events)
    }

    /// The town's `SetFog` as VU1 fogs its buildings and objects (the sky,
    /// clouds and water have `SetFogSw(0)`).
    pub fn depth_fog(&self) -> draw::Fogging {
        self.core.lights.depth_of(Some(self.def.fog)).into()
    }
}

/// `WORLD_MAN`'s calls on a Root Town (`ROOTTOWN0n`, area 0).
impl AreaMap for Town {
    fn core(&self) -> &AreaCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut AreaCore {
        &mut self.core
    }

    /// `SetCharPosition`'s town case (INF main 0x001a120c-0x001a13d4): Kite
    /// at the town's place, the others (+200, +100), (-200, +100) and
    /// (0, +300) from him facing as he does, as in a field.
    fn start(&self, scene: &crate::area::Scene) -> (V4, F, [V4; 3]) {
        let (pos, dirc) = self.start;
        (pos, dirc[2], crate::area::map::party_starts(scene.area, pos, dirc[2]))
    }

    fn clear(&self) -> Option<[u8; 3]> {
        self.def.clear
    }

    /// `ROOTTOWN0n::Draw`: its def's steps, its pieces painted, its
    /// `ccEff`s and what its steps started handed back.
    fn disp(&mut self, cx: &mut Disp) {
        self.core.lights.reach = cx.camera.list.reach();
        self.step(&MapView::of(cx.camera, cx.player, cx.odd), &mut cx.carried);
        for r in self.requests() {
            crate::systems::paint(cx.layers, cx.to_screen, &r, &mut cx.sprites);
        }
        cx.events.append(&mut self.events);
    }

    /// `ccEvMarker2Pos` reads the town's own file.
    fn marker_file(&self) -> Option<&SceneFile> {
        Some(&self.core.file)
    }

    fn setup_map(&mut self, archive: &Arc<Archive>, volume: Volume, _scene: &crate::area::Scene) -> Result<()> {
        if let Some(m) = self.def.minimap {
            self.map = Some(Box::new(crate::map::town::TownMap::open(archive, volume, m, &self.core.file.stem)?));
        }
        Ok(())
    }

    /// `ROOTTOWN0n::DrawMap`.
    fn minimap(&mut self, f: &mut MapFrame) -> bool {
        match (&mut self.given, &mut self.map) {
            (Some(given), _) => crate::map::given_minimap(given, f),
            (None, Some(map)) => crate::map::town_minimap(map, f),
            (None, None) => {}
        }
        false
    }

    fn map_hidden(
        &self,
        modes: &crate::map::MapModes,
        _: &crate::map::Entries,
        _: V4,
    ) -> Option<Vec<crate::map::Mark>> {
        ((self.map.is_some() || self.given.is_some()) && modes.town != 1).then(Vec::new)
    }
}

/// `ccModel::SetUV` (0x0013abe0) of every material of `file`: the offset
/// less each material's crop, in U for water 1 and V for water 2.
pub(crate) fn water_rows(file: &SceneFile, k: usize, u: u16) -> HashMap<u32, [u8; 2]> {
    let mut rows = HashMap::new();
    for (&mat, m) in &file.scene.materials {
        let (du, dv) = if k == 1 { (u.wrapping_sub(m.crop_u), 0) } else { (0, u.wrapping_sub(m.crop_v)) };
        rows.insert(mat, [(du >> 4) as u8, (dv >> 4) as u8]);
    }
    rows
}

/// `ccModel::Draw`'s morph of an anm's `entry`: the targets and weights
/// `morph` (this frame's, by morpher) holds for the entry's own modifier,
/// the morpher its Obj2 chunk names (`Decode_ExtObj` keeps it for a copy,
/// INF 0x0014cb80). Copies of one model morph each by their own: the
/// ending's book draws `MDL_xdhdpag_a0` as three pages, each its own flip.
pub fn object_morph(file: &SceneFile, morph: &[(u32, Vec<(u32, f32)>)], entry: u32) -> Vec<(u32, f32)> {
    let Some(m) = file.scene.modifier.get(&entry) else { return Vec::new() };
    morph.iter().find(|(mph, _)| mph == m).map(|(_, t)| t.clone()).unwrap_or_default()
}

/// What `ccAnm::Draw` draws of `play` under `root`, as (entry, piece,
/// world): each index entry at its own place (an ExtObj copy draws its
/// piece again, [`Play::instances`]), then each object of `extra` no entry
/// names, by piece and in the index's order within one.
pub(crate) fn anm_pieces(file: &SceneFile, play: &Play, root: Mat4, extra: &[u32]) -> Vec<(u32, u32, Mat4)> {
    let mut posed = play.under(file, root, extra);
    let mut out: Vec<(u32, u32, Mat4)> = posed.instances().into_iter().map(|i| (i.entry, i.object, i.world)).collect();
    let named: std::collections::HashSet<u32> = out.iter().map(|p| p.1).collect();
    let rest: std::collections::HashSet<u32> = extra.iter().copied().filter(|o| !named.contains(o)).collect();
    out.extend(rest.into_iter().filter_map(|o| Some((o, o, posed.node(o)?))));
    out.sort_by_key(|p| p.1);
    out
}

/// One `ccAnm::Draw` ([`anim_draw`]): the animation's file and pose, under
/// `root`, and what the draw changes.
#[derive(Clone, Copy)]
pub struct AnimDraw<'a> {
    pub file: &'a SceneFile,
    pub play: &'a Play,
    pub root: Mat4,
    /// Objects posed beyond the animation's own (a clump's other nodes).
    pub extra: &'a [u32],
    pub alpha: f32,
    /// The texture offsets in place of the animation's own.
    pub rows: Option<&'a HashMap<u32, [u8; 2]>>,
    /// Lights for the lit models (mtype bit 0) at their world matrices.
    pub lights: Option<&'a dyn Fn(Mat4) -> piney_render::Lights>,
    pub fog: draw::Fogging,
    /// The anm's blend (`ccAnm::SetBlendType(t)`).
    pub blend: Option<u8>,
}

impl<'a> AnimDraw<'a> {
    /// `play` of `file` under `root`, opaque, as its own data has it.
    pub fn new(file: &'a SceneFile, play: &'a Play, root: Mat4) -> Self {
        AnimDraw {
            file,
            play,
            root,
            extra: &[],
            alpha: 1.0,
            rows: None,
            lights: None,
            fog: draw::Fogging::None,
            blend: None,
        }
    }
}

/// `ccAnm::Draw`: every object the animation poses that has a model, under
/// `root`, each morphed by its own modifier ([`object_morph`]).
pub fn anim_draw(t: &mut draw::Target, a: &AnimDraw) {
    let AnimDraw { file, play, root, extra, alpha, rows, lights, fog, blend } = *a;
    let own = play.uv_rows(file);
    let rows = rows.unwrap_or(&own);
    let morph = play.morph(file);
    for (entry, obj, world) in anm_pieces(file, play, root, extra) {
        let target = file.scene.ext.get(&obj).copied().unwrap_or(obj);
        let Some(&model) = file.obj_model.get(&target) else { continue };
        let m = object_morph(file, &morph, entry);
        let lit = file.models.get(&model).is_some_and(|i| i.mtype & 1 != 0);
        let lights = lights.filter(|_| lit).map(|l| l(world));
        let d = Draw { file, model, world, alpha, rows, lights, nodes: &[], morph: m, clut_swaps: Vec::new() };
        draw::model(t, &d, &draw::ModelOpts { fog, blend, ..Default::default() });
    }
}

/// A def is written as its place in the list of them.
impl piney_data::keyed::Static for TownDef {
    fn all() -> Vec<&'static TownDef> {
        TOWNS.to_vec()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use piney_data::names;

    /// The draw distance moves the game's fog out, not a rule's; what a rule
    /// leaves out is the place's, and a place without a fog can have one.
    #[test]
    fn a_rules_fog_lies_over_the_places() {
        let games = FogParams { near: 1000.0, far: 7500.0, near_rate: 0.0, far_rate: 85.0, colour: [0x70, 0x48, 0x14] };
        let mut l = TownLights { fog: Some(games), reach: 2.0, ..TownLights::default() };
        let out = |near, far, most, colour| Some(piney_render::DepthFog::set_fog(near, far, 0.0, most, colour));
        assert_eq!(l.depth_fog(), out(2000.0, 15000.0, 85.0, games.colour));
        assert_eq!((l.over_sky(), l.behind([1, 2, 3])), (None, [1, 2, 3]));
        l.air = Air { far: Some(3000), most: Some(300), ..Air::default() };
        assert_eq!(l.depth_fog(), out(2000.0, 3000.0, 100.0, games.colour));
        l.air.near = Some(5000);
        assert_eq!(l.depth_fog(), out(5000.0, 5001.0, 100.0, games.colour), "never the wrong way round");
        l.air = Air { colour: Some([200, 100, 0]), sky: Some(100), ..Air::default() };
        assert_eq!(l.depth_of(None), out(1000.0, 10000.0, 80.0, [200, 100, 0]));
        assert_eq!(l.over_sky(), Some(piney_render::Fog { f: 0, colour: [200, 100, 0] }));
        assert_eq!(l.behind([1, 2, 3]), [200, 100, 0]);
        l.air = Air { light: Some([128, 0, 255]), ..Air::default() };
        assert_eq!(l.depth_of(None), None, "the light alone brings no fog");
    }

    #[test]
    fn root_is_translated_rotation() {
        let pos = [1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits(), ONE];
        let m = piney_data::vu0::pos_rot_zyx(pos, [0; 4]);
        assert_eq!(m[3], pos);
        assert_eq!(m[0], [ONE, 0, 0, 0]);
    }

    pub(crate) fn archive() -> Option<Arc<Archive>> {
        archive_of("infection")
    }

    /// The archive of `work/{disc}/{disc}.iso`, if it is there.
    pub(crate) fn archive_of(disc: &str) -> Option<Arc<Archive>> {
        let iso = format!("../../work/{disc}/{disc}.iso");
        if !std::path::Path::new(&iso).exists() {
            eprintln!("skipped: no {iso}");
            return None;
        }
        let mut iso = piney_data::iso::Iso::open(&iso).unwrap();
        Some(Arc::new(Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap()))
    }

    /// `ANM_sr1town1a`'s light records are controllers by flag: the omni
    /// lights (flags 0x9041) carry no intensity, which is then 1, and fall
    /// off from 600 to 800; the distant light (0x48) a rotation and a
    /// colour.
    #[test]
    fn town_lights() {
        let Some(archive) = archive() else { return };
        let t = Town::open(&archive, piney_data::volume::Volume::Inf, 0, false).unwrap();
        let l = &t.core.lights;
        assert_eq!(l.ambient, piney_data::light::ambient(0x0078_7171));
        assert_eq!(l.lights.len(), 6);
        let sun = &l.lights[0];
        assert!(
            matches!(sun.kind, piney_data::light::Kind::Distant { .. }) && sun.intensity == ONE && sun.priority == -1
        );
        let omni: Vec<([f32; 3], F, f32, f32)> = l.lights[1..]
            .iter()
            .map(|o| match o.kind {
                piney_data::light::Kind::Omni { pos, far } => {
                    ([0, 1, 2].map(|k| ee::f(pos[k])), o.intensity, ee::f(far.start), ee::f(far.end))
                }
                _ => panic!("{o:?}"),
            })
            .collect();
        assert_eq!(omni[0], ([2400.0, -2300.0, 0.0], ONE, 600.0, 800.0));
        assert_eq!(omni[4], ([-800.0, 3600.0, 300.0], ONE, 600.0, 800.0));
        assert_eq!(l.lights[1].colour, piney_data::light::colour_of(0x0094_dafa, ONE));
    }

    /// The Aura shrine's light (`LGT_se1_3lig1` of `ANM_se1_3_1a`, record
    /// 0x0605, flags 0x240041) is a direct light: its place (0, 0, 2500),
    /// white, no intensity (so 1), and the radii 498 and 500. At
    /// the floor under it the beam is full; halfway through its edge, half;
    /// outside it or above the light, nothing.
    #[test]
    fn the_shrine_has_a_direct_light() {
        let Some(archive) = archive() else { return };
        let file = SceneFile::read(&archive, "se1_3").unwrap();
        let ai = file.anim(names::ANM_SE1_3_1A).unwrap();
        let obj = file.ccs.find_object(names::LGT_SE1_3LIG1).unwrap();
        let (_, lights) = anim_lights(&file, ai).unwrap();
        let l = lights.iter().find(|l| l.object == obj).unwrap().at(256, &piney_data::vu0::UNIT);
        let piney_data::light::Kind::Direct { matrix, radius, .. } = l.kind else { panic!("{l:?}") };
        assert_eq!((l.priority, l.intensity, ee::f(radius.start), ee::f(radius.end)), (0, ONE, 498.0, 500.0));
        assert_eq!(matrix[3].map(ee::f), [0.0, 0.0, 2500.0, 1.0]);
        assert_eq!(l.colour, piney_data::light::colour_of(0x00ff_ffff, ONE));
        let lit = |at: [f32; 3]| {
            let group = TownLights { lights: vec![l], ..TownLights::default() };
            let world = glam::Mat4::from_translation(at.into());
            crate::chara::kite::light_matrix(&group, world, false).colours[2][0]
        };
        let full = lit([0.0; 3]);
        assert!(full > 0.0);
        assert!((lit([0.0, 499.0, 0.0]) - full / 2.0).abs() < 1e-3);
        assert_eq!(lit([501.0, 0.0, 0.0]), 0.0);
        assert_eq!(lit([0.0, 0.0, 2600.0]), 0.0);
    }

    /// Issue #75: the ending's book (`ANM_book_anm2`, Quarantine's
    /// `ending`) draws `MDL_xdhdpag_a0` as three pages (a0 and the ExtObj
    /// copies d and e) and `MDL_xdhdpag_b0` as two (b0, f). Each page bends
    /// by its own Obj2 modifier: three pages turning apart, where pairing a
    /// morpher with its base model summed all three flips into each page.
    #[test]
    fn book_pages_morph_by_their_own_morphers() {
        let Some(archive) = archive_of("quarantine") else { return };
        let file = SceneFile::read(&archive, "ending").unwrap();
        let mut play = Play::new(&file, names::ANM_BOOK_ANM2).unwrap();
        while play.frame() < 200 {
            play.forward(&file);
        }
        let morph = play.morph(&file);
        let name = |o: u32| file.ccs.object_name(o).unwrap_or_default().to_string();
        let draws_a0 = |o: u32| {
            let target = file.scene.ext.get(&o).copied().unwrap_or(o);
            file.obj_model.get(&target).is_some_and(|&m| name(m) == "MDL_xdhdpag_a0")
        };
        let objs: Vec<(u32, Vec<(u32, f32)>)> = anm_pieces(&file, &play, Mat4::IDENTITY, &[])
            .into_iter()
            .filter(|&(_, o, _)| draws_a0(o))
            .map(|(e, _, _)| (e, object_morph(&file, &morph, e)))
            .collect();
        let mut pages: Vec<(String, Vec<(u32, f32)>)> = objs.iter().map(|(o, m)| (name(*o), m.clone())).collect();
        pages.sort_by(|a, b| a.0.cmp(&b.0));
        let names: Vec<&str> = pages.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["OBJ_xdhdpag_a0", "OBJ_xdhdpag_d", "OBJ_xdhdpag_e"]);
        for (o, m) in &objs {
            let mph = file.scene.modifier[o];
            assert_eq!(name(mph), name(*o).replace("OBJ_", "MPH_"), "its Obj2's modifier");
            let own = morph.iter().find(|(k, _)| *k == mph).map(|(_, t)| t.clone()).unwrap_or_default();
            assert!(!own.is_empty() && m == &own, "{}: its own morpher's targets", name(*o));
        }
        assert!(pages[0].1 != pages[1].1 && pages[1].1 != pages[2].1, "the three pages turn apart");
    }
}
