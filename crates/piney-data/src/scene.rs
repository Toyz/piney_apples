//! What a model needs from the rest of its file: Obj parents and models
//! (`Decode_Obj` 0x0014ca40), clump node lists (`Decode_Clump` 0x0014c200),
//! material textures (`Decode_Material` 0x0014d300), ExtObj targets
//! (`Decode_ExtObj` 0x0014cb80) and Anime chunks. A node's local matrix is
//! `T(pos) * Rx * Ry * Rz * S(scale)` in degrees
//! (`ccCoord::SetMatrix_PosRotZYXScale` 0x00138120), its world matrix its
//! parent's times that. Bone and skin vertices are in clump-node space, slot
//! `i` the clump's `i`-th node (`ccModel::DrawBoneType` 0x0013f860); Z is up.

use std::collections::{HashMap, HashSet};

use glam::{Mat4, Vec3};

use crate::ccs::{self, Ccs};
use crate::le::Le;
use crate::model::{self, Kind, Mmat, Model};
use crate::{Result, format_err};

/// Obj2 flag bit 1, `partFlag` (`ccObj::Init` main 0x0013b5c0).
const OBJ2_PART: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub pos: Vec3,
    /// Degrees.
    pub rot: Vec3,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Transform { pos: Vec3::ZERO, rot: Vec3::ZERO, scale: Vec3::ONE }
    }
}

impl Transform {
    /// `T(pos) Rx Ry Rz S(scale)` in host floats: piney-viewer's and the
    /// dungeon placement checks' geometry, which no game value reads.
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_translation(self.pos)
            * Mat4::from_rotation_x(self.rot.x.to_radians())
            * Mat4::from_rotation_y(self.rot.y.to_radians())
            * Mat4::from_rotation_z(self.rot.z.to_radians())
            * Mat4::from_scale(self.scale)
    }
}

/// A Material chunk (`Decode_Material` 0x0014d300).
#[derive(Clone, Copy, Debug)]
pub struct Material {
    /// The TEX_ object.
    pub texture: u32,
    /// VU1 writes vertex alpha as `128 * transparency`.
    pub transparency: f32,
    /// The reference point of a UV animation: `ccModel::SetUV` (0x0013abe0)
    /// sets the material's runtime offset to `u - crop_u`, and at rest that
    /// offset is 0 (`ccMaterial::Init`, 0x001399f0) - so a static model draws
    /// with no offset whatever these say.
    pub crop_u: u16,
    pub crop_v: u16,
}

/// A DummyPos (0x1300: u32 object, f32 pos[3]) or DummyPosRot (0x1400:
/// the same, then f32 rot[3] in degrees) chunk: a named point the game
/// places things at, e.g. `DMY_floor_01pos` for a town's pieces.
#[derive(Clone, Copy, Debug)]
pub struct Dummy {
    pub pos: Vec3,
    pub rot: Option<Vec3>,
}

#[derive(Clone, Debug)]
pub struct Anime {
    pub object: u32,
    pub offset: usize,
    pub frames: u32,
}

#[derive(Clone, Default)]
pub struct Scene {
    /// object -> parent object (0 = none).
    pub parent: HashMap<u32, u32>,
    /// MDL_ object -> the object that owns it.
    pub model_owner: HashMap<u32, u32>,
    /// Obj object -> its model (the Obj chunk's third word), as `ccObj`
    /// holds it (+0x94); several Objs can name one model.
    pub model_of: HashMap<u32, u32>,
    /// Obj object -> its shadow model (the Obj chunk's fourth word).
    pub shadow_of: HashMap<u32, u32>,
    /// (clump object, node objects).
    pub clumps: Vec<(u32, Vec<u32>)>,
    /// MAT_ object -> its material.
    pub materials: HashMap<u32, Material>,
    /// ExtObj object -> the object it drives.
    pub ext: HashMap<u32, u32>,
    /// ExtObj object -> its own parent. An animation places a shared piece
    /// many times through ExtObj copies (a dungeon room puts one floor tile
    /// 20 times), each under its own parent.
    pub ext_parent: HashMap<u32, u32>,
    /// Object -> its modifier, the `MPH_` morpher its Obj2 chunk names
    /// (`ccObj`'s, which `ccModel::Draw` morphs it by). ExtObj copies of one
    /// model can each have their own.
    pub modifier: HashMap<u32, u32>,
    /// Objects whose Obj2 chunk sets flag bit 1 (`partFlag`, which
    /// `ccObj::Init` puts at +0xa1): an F_Obj record at the origin leaves
    /// them hidden.
    pub parts: HashSet<u32>,
    /// DMY_ object -> its position.
    pub dummies: HashMap<u32, Dummy>,
    pub animes: Vec<Anime>,
}

impl Scene {
    pub fn read(c: &Ccs) -> Result<Self> {
        let d = &c.data;
        let mut s = Scene::default();
        for ch in c.walk().chunks {
            if ch.in_frames {
                break;
            }
            let q = ch.payload();
            match ch.kind {
                ccs::OBJ => {
                    let obj = d.try_le::<u32>(q)?;
                    s.parent.insert(obj, d.try_le::<u32>(q + 4)?);
                    let model = d.try_le::<u32>(q + 8)?;
                    if model != 0 {
                        s.model_of.insert(obj, model);
                    }
                    // A shadow model word follows from version 0x96 on.
                    let shadow = if c.version >= 0x96 { d.try_le::<u32>(q + 12)? } else { 0 };
                    if shadow != 0 {
                        s.shadow_of.insert(obj, shadow);
                    }
                    for m in [model, shadow] {
                        if m != 0 {
                            s.model_owner.entry(m).or_insert(obj);
                        }
                    }
                }
                ccs::CLUMP => {
                    let obj = d.try_le::<u32>(q)?;
                    let n = d.try_le::<u16>(q + 4)? as usize;
                    let nodes = (0..n).map(|k| d.try_le::<u32>(q + 8 + 4 * k)).collect::<Result<_>>()?;
                    s.clumps.push((obj, nodes));
                }
                ccs::MATERIAL => {
                    // The decoder keeps the first chunk for an object and
                    // skips later ones (0x0014d36c).
                    s.materials.entry(d.try_le::<u32>(q)?).or_insert(Material {
                        texture: d.try_le::<u32>(q + 4)?,
                        transparency: d.try_le::<f32>(q + 8)?,
                        crop_u: d.try_le::<u16>(q + 12)?,
                        crop_v: d.try_le::<u16>(q + 14)?,
                    });
                }
                ccs::EXT_OBJ => {
                    let obj = d.try_le::<u32>(q)?;
                    s.ext.insert(obj, d.try_le::<u32>(q + 8)?);
                    s.ext_parent.insert(obj, d.try_le::<u32>(q + 4)?);
                }
                ccs::OBJ2 => {
                    let obj = d.try_le::<u32>(q)?;
                    if d.try_le::<u32>(q + 4)? & OBJ2_PART != 0 {
                        s.parts.insert(obj);
                    }
                    let modifier = d.try_le::<u32>(q + 8)?;
                    if modifier != 0 {
                        s.modifier.insert(obj, modifier);
                    }
                }
                ccs::DUMMY_POS | ccs::DUMMY_POS_ROT => {
                    let v3 = |at: usize| -> Result<Vec3> {
                        Ok(Vec3::new(d.try_le::<f32>(at)?, d.try_le::<f32>(at + 4)?, d.try_le::<f32>(at + 8)?))
                    };
                    let rot = if ch.kind == ccs::DUMMY_POS_ROT { Some(v3(q + 16)?) } else { None };
                    s.dummies.insert(d.try_le::<u32>(q)?, Dummy { pos: v3(q + 4)?, rot });
                }
                ccs::ANIME => {
                    s.animes.push(Anime {
                        object: d.try_le::<u32>(q)?,
                        offset: ch.offset,
                        frames: d.try_le::<u32>(q + 4)?,
                    });
                }
                _ => {}
            }
        }
        Ok(s)
    }

    pub fn clump_of(&self, obj: u32) -> Option<&[u32]> {
        self.clumps.iter().find(|(_, nodes)| nodes.contains(&obj)).map(|(_, n)| n.as_slice())
    }

    /// Where a scene's first frames put each object: its first F_Obj record
    /// (`DecodeF_Obj`: u32 object, u32 flag, the transform), an ExtObj's for
    /// the object it drives. Of a file cut short, what is there.
    pub fn first_places(&self, c: &Ccs) -> HashMap<u32, Transform> {
        let d = &c.data;
        let mut places = HashMap::new();
        for ch in c.walk().chunks.iter().filter(|ch| ch.in_frames && ch.kind == ccs::F_OBJ) {
            let q = ch.payload();
            let v3 = |at: usize| -> Result<Vec3> {
                Ok(Vec3::new(d.try_le::<f32>(at)?, d.try_le::<f32>(at + 4)?, d.try_le::<f32>(at + 8)?))
            };
            let read = || Ok::<_, crate::Error>((d.try_le::<u32>(q)?, v3(q + 8)?, v3(q + 20)?, v3(q + 32)?));
            let Ok((object, pos, rot, scale)) = read() else { continue };
            let object = self.ext.get(&object).copied().unwrap_or(object);
            places.entry(object).or_insert(Transform { pos, rot, scale });
        }
        places
    }

    /// Object transforms at frame 0 of an Anime chunk: each object record's
    /// (0x0102) position, rotation (degrees) and scale controllers, a keyed one
    /// holding its first value before its first key (`ccAnmCtrlFVec3_SetCtrl`
    /// 0x00146be0, `ccAnmCtrlRot_SetCtrl` 0x001470c0; the layout is on
    /// `docs/engine/animation.md`).
    pub fn anime_frame0(&self, c: &Ccs, anime: &Anime) -> Result<HashMap<u32, Transform>> {
        let d = &c.data;
        let words = d.try_le::<u32>(anime.offset + 16)? as usize;
        let mut p = anime.offset + 20;
        let end = p + 4 * words;
        let mut out = HashMap::new();
        while p < end {
            let kind = d.try_le::<u32>(p)? as u16;
            let n = d.try_le::<u32>(p + 4)? as usize;
            if kind == 0x0102 {
                let obj = d.try_le::<u32>(p + 8)?;
                let flags = d.try_le::<u32>(p + 12)?;
                let mut q = p + 16;
                let mut vals = [Vec3::ZERO, Vec3::ZERO, Vec3::ONE];
                for (k, shift) in [0, 3, 6].into_iter().enumerate() {
                    let v3 = |at: usize| -> Result<Vec3> {
                        Ok(Vec3::new(d.try_le::<f32>(at)?, d.try_le::<f32>(at + 4)?, d.try_le::<f32>(at + 8)?))
                    };
                    match flags >> shift & 7 {
                        1 => {
                            vals[k] = v3(q)?;
                            q += 12;
                        }
                        2 => {
                            let keys = d.try_le::<u32>(q)? as usize;
                            vals[k] = v3(q + 8)?;
                            q += 4 + 16 * keys;
                        }
                        _ => {}
                    }
                }
                let target = self.ext.get(&obj).copied().unwrap_or(obj);
                out.entry(target).or_insert(Transform { pos: vals[0], rot: vals[1], scale: vals[2] });
            }
            p += 8 + 4 * n;
        }
        if p != end {
            return format_err(format!("anime sub-chunks overrun at 0x{p:x}"));
        }
        Ok(out)
    }

    /// Every object controller of an Anime chunk at frame 0, one per
    /// controller: unlike [`Scene::anime_frame0`], ExtObj copies of the same
    /// piece stay separate. Returns (controller object, local transform).
    pub fn anime_controllers0(&self, c: &Ccs, anime: &Anime) -> Result<Vec<(u32, Transform)>> {
        let d = &c.data;
        let words = d.try_le::<u32>(anime.offset + 16)? as usize;
        let mut p = anime.offset + 20;
        let end = p + 4 * words;
        let mut out = Vec::new();
        while p < end {
            let kind = d.try_le::<u32>(p)? as u16;
            let n = d.try_le::<u32>(p + 4)? as usize;
            if kind == 0x0102 {
                let obj = d.try_le::<u32>(p + 8)?;
                let flags = d.try_le::<u32>(p + 12)?;
                let mut q = p + 16;
                let mut vals = [Vec3::ZERO, Vec3::ZERO, Vec3::ONE];
                for (k, shift) in [0, 3, 6].into_iter().enumerate() {
                    let v3 = |at: usize| -> Result<Vec3> {
                        Ok(Vec3::new(d.try_le::<f32>(at)?, d.try_le::<f32>(at + 4)?, d.try_le::<f32>(at + 8)?))
                    };
                    match flags >> shift & 7 {
                        1 => {
                            vals[k] = v3(q)?;
                            q += 12;
                        }
                        2 => {
                            let keys = d.try_le::<u32>(q)? as usize;
                            vals[k] = v3(q + 8)?;
                            q += 4 + 16 * keys;
                        }
                        _ => {}
                    }
                }
                out.push((obj, Transform { pos: vals[0], rot: vals[1], scale: vals[2] }));
            }
            p += 8 + 4 * n;
        }
        if p != end {
            return format_err(format!("anime sub-chunks overrun at 0x{p:x}"));
        }
        Ok(out)
    }

    /// World matrices of animation controllers: (controller, the object
    /// whose model it draws, world). A controller's parent is its ExtObj
    /// parent, or its Obj parent; a parent that is itself a controller
    /// contributes its transform, any other its own chain at rest. Host
    /// float products: piney-viewer's, which no game value reads.
    pub fn controller_worlds(&self, controllers: &[(u32, Transform)]) -> Vec<(u32, u32, Mat4)> {
        let locals: Vec<(u32, Mat4)> = controllers.iter().map(|&(o, t)| (o, t.matrix())).collect();
        self.controller_worlds_m(&locals)
    }

    /// [`Scene::controller_worlds`] from local matrices, as an animation at
    /// any time gives them (`anim::Animation::controllers_at`).
    pub fn controller_worlds_m(&self, controllers: &[(u32, Mat4)]) -> Vec<(u32, u32, Mat4)> {
        let locals: HashMap<u32, Mat4> = controllers.iter().copied().collect();
        let mut cache: HashMap<u32, Mat4> = HashMap::new();
        fn w(s: &Scene, locals: &HashMap<u32, Mat4>, cache: &mut HashMap<u32, Mat4>, o: u32, depth: u32) -> Mat4 {
            if let Some(m) = cache.get(&o) {
                return *m;
            }
            let mut m = locals.get(&o).copied().unwrap_or(Mat4::IDENTITY);
            let parent = s.ext_parent.get(&o).or_else(|| s.parent.get(&o)).copied().unwrap_or(0);
            if parent != 0 && parent != o && depth < 256 {
                m = w(s, locals, cache, parent, depth + 1) * m;
            }
            cache.insert(o, m);
            m
        }
        controllers
            .iter()
            .map(|&(o, _)| (o, self.ext.get(&o).copied().unwrap_or(o), w(self, &locals, &mut cache, o, 0)))
            .collect()
    }

    /// World matrices for every object with a parent chain or a transform,
    /// in host floats: piney-viewer's, which no game value reads.
    pub fn world(&self, locals: &HashMap<u32, Transform>) -> HashMap<u32, Mat4> {
        fn w(
            s: &Scene,
            locals: &HashMap<u32, Transform>,
            cache: &mut HashMap<u32, Mat4>,
            obj: u32,
            depth: u32,
        ) -> Mat4 {
            if let Some(m) = cache.get(&obj) {
                return *m;
            }
            let mut m = locals.get(&obj).copied().unwrap_or_default().matrix();
            let parent = s.parent.get(&obj).copied().unwrap_or(0);
            if parent != 0 && parent != obj && depth < 256 {
                m = w(s, locals, cache, parent, depth + 1) * m;
            }
            cache.insert(obj, m);
            m
        }
        let mut cache = HashMap::new();
        for &obj in self.parent.keys().chain(locals.keys()) {
            w(self, locals, &mut cache, obj, 0);
        }
        cache
    }
}

/// One mmat's vertices in world space (or model space when unposed).
#[derive(Clone)]
pub struct Placed<'a> {
    pub mmat: &'a Mmat,
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
}

/// Each mmat of `model` placed by `world`; None for bone and skin mmats when
/// there is no pose or no clump to place them with. Rigid and shadow mmats
/// without a pose stay in their own space.
pub fn place<'a>(scene: &Scene, m: &'a Model, world: Option<&HashMap<u32, Mat4>>) -> Vec<Option<Placed<'a>>> {
    let owner = scene.model_owner.get(&m.object).copied();
    let nodes = owner.and_then(|o| scene.clump_of(o));
    let node_matrix = |slot: usize| -> Mat4 {
        match (world, nodes.and_then(|n| n.get(slot))) {
            (Some(w), Some(node)) => w.get(node).copied().unwrap_or(Mat4::IDENTITY),
            _ => Mat4::IDENTITY,
        }
    };
    m.mmats
        .iter()
        .map(|mm| match mm.kind {
            Kind::Rigid | Kind::Shadow => {
                let mat = match (world, owner) {
                    (Some(w), Some(o)) => w.get(&o).copied().unwrap_or(Mat4::IDENTITY),
                    _ => Mat4::IDENTITY,
                };
                Some(Placed {
                    mmat: mm,
                    positions: mm.positions.iter().map(|&p| mat.transform_point3(m.position(p))).collect(),
                    normals: mm
                        .normals
                        .iter()
                        .map(|&n| mat.transform_vector3(model::normal(n)).normalize_or_zero())
                        .collect(),
                })
            }
            _ if world.is_none() || nodes.is_none() => None,
            Kind::Bone => {
                let mat = node_matrix(mm.slot.unwrap_or(0) as usize);
                Some(Placed {
                    mmat: mm,
                    positions: mm.positions.iter().map(|&p| mat.transform_point3(m.body_position(p))).collect(),
                    normals: mm
                        .normals
                        .iter()
                        .map(|&n| mat.transform_vector3(model::normal(n)).normalize_or_zero())
                        .collect(),
                })
            }
            Kind::Skin => {
                let mut positions = Vec::with_capacity(mm.skin.len());
                let mut normals = Vec::with_capacity(mm.skin.len());
                for entries in &mm.skin {
                    let (mut p, mut n) = (Vec3::ZERO, Vec3::ZERO);
                    for e in entries {
                        let mat = node_matrix(e.slot as usize);
                        let w = e.weight as f32 / 256.0;
                        p += w * mat.transform_point3(m.body_position(e.position));
                        n += w * mat.transform_vector3(model::normal(e.normal));
                    }
                    positions.push(p);
                    normals.push(n.normalize_or_zero());
                }
                Some(Placed { mmat: mm, positions, normals })
            }
        })
        .collect()
}
