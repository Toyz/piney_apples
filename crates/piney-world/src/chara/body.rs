//! A character's model as the field draws it: a scene file's clump
//! (`ccClump::Init`), models hung on its nodes (`ccObj::SetModel` 0x0013b8f0,
//! the weapons), palette swaps (`ccAnm::ChangeClut`), posed by an animation
//! ([`Play`]) and drawn by `ccAnm::Draw` (0x001524d0) through `ccObj::Draw`
//! (0x0013f220) at each node's world matrix under `T(pos) Rx Ry Rz(dirc)`.
//! Kite, the towns' merchants and walking PCs and every `CMP_trall` skeleton
//! share it.

use piney_data::keyed::Keyed;
use std::collections::HashMap;
use std::sync::Arc;

use glam::Mat4;
use piney_battle::param::SpcParam;
use piney_battle::tables::Tables;
use piney_data::archive::Archive;
use piney_data::ccs::ObjId;
use piney_data::names;
use piney_data::save::SaveData;
use piney_data::{Error, Result};
use piney_desktop::assets::SceneFile;
use piney_desktop::draw::layers::Layers;
use piney_render::Wears;

use crate::chara::kite::light_matrix;
use crate::chara::pose::{Play, Posed};
use crate::draw::{self, CHAR_LAYER, Draw, Fogging, Target};
use crate::ee::{self, V4};
use crate::town::TownLights;

/// The skeleton every playable and non-playable character file carries.
pub const TRALL: &str = names::CMP_TRALL;

/// A weapon somebody holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Weapon {
    /// The scene file of its models, the table's `ccsname`.
    pub file: String,
    /// Whose it is, 0 to 5, and its row in that job's table.
    pub job: i16,
    pub row: i16,
}

impl Weapon {
    /// The name a mod has for it: its place in the tables
    /// ([`piney_render::ModelDraw::item`]).
    fn item(&self) -> String {
        format!("weapon{}.{}", self.job + 1, self.row)
    }

    /// The hands it hangs on and the model of its file on each, by its class:
    /// job 0's two blades `r` on the right and `l` on the left, job 3's one
    /// model on the left, every other job's on the right.
    pub fn models(&self) -> Vec<(&'static str, String)> {
        let hands: &[_] = match self.job {
            0 => &[(names::OBJ_T0_R_HAND, "r"), (names::OBJ_T0_L_HAND, "l")],
            3 => &[(names::OBJ_T0_L_HAND, "")],
            _ => &[(names::OBJ_T0_R_HAND, "")],
        };
        hands.iter().map(|&(hand, side)| (hand, format!("MDL_{}{side}", self.file))).collect()
    }
}

/// Member `id`'s weapon as `ccAddRequestFileListEquip` (gcmn 0x005a14b0)
/// finds it for [`Body::equip_weapon`]: `saveData.spcParam[id]`'s job (+0xd8)
/// and weapon (+0xd0) through `ccGetJobWeaponParam`.
pub fn weapon_of(t: &Tables, save: &SaveData, id: i32) -> Option<Weapon> {
    let id = usize::try_from(id).ok().filter(|&i| i < t.chars.len())?;
    let p = SpcParam::from_save(save, id);
    let (job, row) = (p.job, p.equipment[4]);
    let w = t.job_weapon(i32::from(job), i32::from(row))?;
    let file = String::from_utf8(w.ccsname.clone()).ok().filter(|s| !s.is_empty())?;
    Some(Weapon { file, job, row })
}

/// What member `id` has on in `save`, as a mod may call it ([`Body::wears`]).
fn worn_by(t: &Tables, save: &SaveData, id: i32) -> Wears {
    const LISTS: [(usize, &str); 4] = [(1, "body"), (0, "head"), (2, "arm"), (3, "leg")];
    let id = usize::try_from(id).ok().filter(|&i| i < t.chars.len())?;
    let on = SpcParam::from_save(save, id).equipment;
    let pieces = LISTS.into_iter().filter(|&(slot, _)| on[slot] >= 0);
    let names: Vec<String> = pieces.map(|(slot, list)| format!("{list}.{}", on[slot])).collect();
    (!names.is_empty()).then(|| names.into())
}

/// How a body is drawn ([`Body::draw`]): its transparency and lights, and
/// what the character changes on it.
#[derive(Clone, Copy)]
pub struct BodyLook<'a> {
    /// The character's transparency.
    pub alpha: f32,
    /// Lit models lit at their position.
    pub lights: &'a TownLights,
    /// The main light dimmed.
    pub shaded: bool,
    /// The body's own models' palettes swapped (`ccClump::ChangeClut`).
    pub clut_swaps: &'a [(u32, u32)],
    /// The character's blend (`ccDrawEnv::SetFogBlend`, each model's fog
    /// forced to it); none, the draw environment's fog by depth.
    pub fog: Fogging,
    /// The attached models (the blades) at their own transparency
    /// (`GateHackingOut`'s `ghoCamArmsT`; 0 hides them, their `dispSW`
    /// 0); none, the character's.
    pub arms: Option<f32>,
    /// `ccAnm::SetBlendType` on the clip it is drawn by; none, the body's.
    pub blend: Option<u8>,
}

impl<'a> BodyLook<'a> {
    /// At `alpha` under `lights`, nothing else changed.
    pub fn new(alpha: f32, lights: &'a TownLights) -> Self {
        BodyLook { alpha, lights, shaded: false, clut_swaps: &[], fog: Fogging::None, arms: None, blend: None }
    }
}

/// A model hung on a clump node: `ccObj::SetModel(model)` on the node,
/// the model from `file` (the body's own file or another, a weapon's).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Attached {
    pub node: u32,
    pub file: Keyed<SceneFile>,
    pub model: u32,
    /// Not the game's: what a mod may call it by, beside its file
    /// ([`piney_render::ModelDraw::item`]).
    pub item: Option<String>,
}

/// A character's clump and what is hung on it.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Body {
    pub file: Keyed<SceneFile>,
    /// Its feet (`OBJ_t0 l foot`, `OBJ_t0 r foot`), where a step's dust
    /// goes; none on a body without them.
    pub feet: Option<[ObjId; 2]>,
    /// The clump's node objects, by slot (`ccClump`'s node table: skin and
    /// bone meshes index it).
    pub nodes: Vec<u32>,
    /// Models replacing their nodes' own.
    pub attached: Vec<Attached>,
    /// Not the game's, which shows no armour: what a mod may draw it by
    /// ([`piney_render::ModelDraw::wears`]).
    pub wears: Wears,
    /// Materials drawn with another texture of the file (MAT_, TEX_):
    /// `ccClump::ChangeTex`, the walking PCs' `changeTEX`.
    pub tex_swaps: Vec<(u32, u32)>,
    /// `ccAnm::SetBlendType(t)` (main 0x00152be0): every model drawn with
    /// `alphaBlendTbl[t]` instead of its own blend (the spring's water, 4).
    pub blend: Option<u8>,
    /// The file's morphers (`MPH_` to the `MDL_` it bends). `ccAnm::SetAnm`
    /// makes each anm its own `ccMorpher`, which its clip's `F_Morpher`
    /// records set and `ccModel::Draw` applies (Kyvia's gomoras' and core's).
    pub morphers: HashMap<u32, u32>,
    /// A bone or skin model on an object outside the clump indexes the
    /// node list of the file's clump that lists its object
    /// (`ccStream::CompleteChunk` 0x00147c20, `ccAnm::SetAnm` 0x00151950):
    /// Tartarga's `cts1` (`cts2`, `cts4` too) hangs his skin on
    /// `OBJ_cts1body`, a node of `CMP_t0`. (object, that clump's nodes,
    /// resolved as `nodes` are; worklog 558.)
    pub model_clumps: Vec<(u32, Vec<u32>)>,
}

impl Body {
    /// `ccClump::Init` of `clump` in the scene file `stem`.
    pub fn read(archive: &Arc<Archive>, stem: &str, clump: &str) -> Result<Body> {
        Body::of(SceneFile::read(archive, stem)?, clump)
    }

    /// The clump `clump` of an already read file. Its nodes are the
    /// objects `ccClump::Init` finds for them: an ExtObj copy followed to
    /// the object it stands for, as `ccMatchIndex` (0x00101ad0) follows
    /// them (a file whose first clump of the name is an animation's - the
    /// Grunties' - poses and draws the model's objects through it).
    pub fn of(file: Keyed<SceneFile>, clump: &str) -> Result<Body> {
        let c = file.ccs.find_object(clump).ok_or_else(|| Error::NotFound(clump.into()))?;
        Ok(Body::of_clump(file, c))
    }

    /// The clump an animation the game sets up poses, where the code names
    /// the animation and no clump (INF `ccBoss02Slave::ccBoss02Slave`,
    /// SLUS_202.67:0x00486f84, sets `ANM_ex21mon1` on x21): the first clump
    /// whose nodes hold the object the animation's first track drives.
    pub fn posed_by(file: Keyed<SceneFile>, anim: &str) -> Result<Body> {
        let not_found = || Error::NotFound(anim.into());
        let target = file.anim(anim).and_then(|k| file.anims[k].tracks.first()).ok_or_else(not_found)?.target;
        let ext = &file.scene.ext;
        let poses = |n: &Vec<u32>| n.iter().any(|&o| piney_data::anim::resolve(ext, o) == target);
        let c = file.scene.clumps.iter().find(|(_, n)| poses(n)).ok_or_else(not_found)?.0;
        Ok(Body::of_clump(file, c))
    }

    /// Every clump an animation of the file poses (one whose nodes hold
    /// the object some animation's first track drives), in the file's
    /// order. A clip's [`Body::posed_by`] clump is the first of them that
    /// holds its first track's object.
    pub fn every_posed(file: &Keyed<SceneFile>) -> Vec<Body> {
        let ext = &file.scene.ext;
        let targets: std::collections::HashSet<u32> =
            file.anims.iter().filter_map(|a| a.tracks.first()).map(|t| t.target).collect();
        let posed = |n: &Vec<u32>| n.iter().any(|&o| targets.contains(&piney_data::anim::resolve(ext, o)));
        let clumps: Vec<u32> = file.scene.clumps.iter().filter(|(_, n)| posed(n)).map(|(c, _)| *c).collect();
        clumps.into_iter().map(|c| Body::of_clump(file.clone(), c)).collect()
    }

    fn of_clump(file: Keyed<SceneFile>, c: u32) -> Body {
        let resolve = |o: u32| piney_data::anim::resolve(&file.scene.ext, o);
        let nodes: Vec<u32> = file
            .scene
            .clumps
            .iter()
            .find(|(o, _)| *o == c)
            .map(|(_, n)| n.iter().map(|&o| resolve(o)).collect())
            .unwrap_or_default();
        let morphers = piney_data::anim::morphers(&file.ccs).unwrap_or_default();
        let clumps: Vec<Vec<u32>> =
            file.scene.clumps.iter().map(|(_, n)| n.iter().map(|&o| resolve(o)).collect()).collect();
        let model_clumps = (file.scene.model_of.keys().copied())
            .filter(|o| !nodes.contains(o))
            .filter_map(|o| clumps.iter().find(|n| n.contains(&o)).map(|n| (o, n.clone())))
            .collect();
        let feet = file.ccs.obj(names::OBJ_T0_L_FOOT).zip(file.ccs.obj(names::OBJ_T0_R_FOOT)).map(|(l, r)| [l, r]);
        Body {
            file,
            feet,
            nodes,
            attached: Vec::new(),
            wears: None,
            tex_swaps: Vec::new(),
            blend: None,
            morphers,
            model_clumps,
        }
    }

    /// The targets and weights `model` is bent by in `morph` (its
    /// morpher's, [`Play::morph`]).
    pub fn morph_of(&self, morph: &[(u32, Vec<(u32, f32)>)], model: u32) -> Vec<(u32, f32)> {
        morph
            .iter()
            .filter(|(mph, _)| self.morphers.get(mph) == Some(&model))
            .flat_map(|(_, t)| t.iter().copied())
            .collect()
    }

    /// Its feet's places, posed by `play` under `root`.
    pub fn feet_at(&self, play: &Play, root: Mat4) -> Option<[V4; 2]> {
        let [l, r] = self.feet?;
        let mut posed = self.under(play, root);
        Some([posed.place(l.index())?, posed.place(r.index())?])
    }

    /// `ccClump::GetObjAdrsF(name)` (0x0013d300): the first of the clump's
    /// own nodes with that name. A character file also has an object of each
    /// node's name in every animation (ExtObj copies) that nothing poses;
    /// only the clump's count.
    pub fn node(&self, name: &str) -> Option<u32> {
        self.nodes.iter().copied().find(|&o| self.file.ccs.object_name(o) == Some(name))
    }

    /// `ccObj::SetModel` of `model` from `file` on the node `node`: true
    /// when both exist. `item` is what it is of the game's tables.
    pub fn attach(&mut self, node: &str, file: Keyed<SceneFile>, model: &str, item: Option<String>) -> bool {
        let (Some(n), Some(m)) = (self.node(node), file.ccs.find_object(model)) else { return false };
        self.attached.retain(|a| a.node != n);
        self.attached.push(Attached { node: n, file, model: m, item });
        true
    }

    /// `ccSpcChar::EquipWeapon` (gcmn 0x0059d650) as `ccPlayer::ccPlayer`
    /// calls it: the models of the weapon file `weapon` (`ccMakeModelName`:
    /// `MDL_` and the file's name, then `r`, `l` or nothing) on the hands
    /// (`ccPlayer`'s +0x12c `OBJ_t0 l hand`, +0x130 `OBJ_t0 r hand`) by
    /// job ([`Weapon::models`]). False when the file cannot be read.
    /// Not the game's, where nobody's class changes: what the weapon before
    /// had in the other hand goes.
    pub fn equip_weapon(&mut self, archive: &Arc<Archive>, weapon: &Weapon) -> bool {
        let Ok(file) = SceneFile::read(archive, &weapon.file) else { return false };
        let hands = [names::OBJ_T0_R_HAND, names::OBJ_T0_L_HAND].map(|hand| self.node(hand));
        self.attached.retain(|a| !hands.contains(&Some(a.node)));
        for (hand, model) in weapon.models() {
            self.attach(hand, file.clone(), &model, Some(weapon.item()));
        }
        true
    }

    /// What `save` has member `id` wear, and the weapon in its hands as
    /// `ccPlayer::ccPlayer` has `EquipWeapon` hang it: that weapon, if there
    /// is one whose file can be read.
    pub fn equip(&mut self, archive: &Arc<Archive>, t: &Tables, save: &SaveData, id: i32) -> Option<Weapon> {
        self.wear(t, save, id);
        weapon_of(t, save, id).filter(|w| self.equip_weapon(archive, w))
    }

    /// What `save` has member `id` wear.
    pub fn wear(&mut self, t: &Tables, save: &SaveData, id: i32) {
        self.wears = worn_by(t, save, id);
    }

    /// `ccStream::GetChunkAdrsF` of an Anime chunk in the body's file.
    pub fn anim(&self, name: &str) -> Option<usize> {
        self.file.anim(name)
    }

    /// `ccAnm::SetAnm` of the named animation: frame 0.
    pub fn play(&self, name: &str) -> Option<Play> {
        Play::new(&self.file, name)
    }

    /// Each clump node's transparency from the animation (`ccCoord::
    /// _GetTransparency`, main 0x00138490): its own animated value.
    /// `SetAnmCtrlWork` (0x001507c8) multiplies the parent's in only for a
    /// node whose Obj2 flags (`succession`) have bit 0, and no Obj2 chunk
    /// of any volume's `DATA.BIN` sets it; a node without one has flags 0.
    /// So a root keyed to 0 (the d, f, l and w Gott statues' `OBJ_trall`
    /// as they fall) hides nothing under it.
    pub fn node_alphas(&self, play: &Play) -> HashMap<u32, f32> {
        let a = self.file.clip(play.anim);
        // The node is the last entry's object that names it (`SetAnm`).
        let local: HashMap<u32, f32> = a
            .objects
            .iter()
            .zip(a.entry_locals_at(play.posed))
            .map(|(&(_, target), pose)| (target, pose.map_or(1.0, |p| p.alpha)))
            .collect();
        self.nodes.iter().map(|&n| (n, local.get(&n).copied().unwrap_or(1.0))).collect()
    }

    /// The world matrix of every clump node and every object `play` poses,
    /// under `root`.
    pub fn worlds(&self, play: &Play, root: Mat4) -> HashMap<u32, Mat4> {
        self.under(play, root).worlds()
    }

    /// The animation's objects and the clump's nodes, posed by `play`
    /// under `root`.
    pub fn under(&self, play: &Play, root: Mat4) -> Posed<'_> {
        play.under(&self.file, root, &self.nodes)
    }

    /// `ccAnm::Draw` of the body posed by `play` under `root` into the
    /// target: each of the anm's objects with a model ([`Play::instances`];
    /// an attached one in place of its node's own), in the index's order,
    /// as `look` has it ([`BodyLook`]).
    pub fn draw(&self, t: &mut Target, play: &Play, root: Mat4, look: &BodyLook) {
        let BodyLook { alpha, lights, shaded, clut_swaps, fog, arms, blend } = *look;
        let blend = blend.or(self.blend);
        let arms = arms.unwrap_or(alpha);
        let mut nodes = self.nodes.clone();
        nodes.extend(self.model_clumps.iter().flat_map(|(_, n)| n.iter().copied()));
        let mut posed = play.under(&self.file, root, &nodes);
        let instances = posed.instances();
        let mut mats = |nodes: &[u32]| -> Vec<Mat4> { nodes.iter().map(|&o| posed.node(o).unwrap_or(root)).collect() };
        let node_mats = mats(&self.nodes);
        let clump_mats: Vec<(u32, Vec<Mat4>)> = self.model_clumps.iter().map(|(o, n)| (*o, mats(n))).collect();
        let rows = Default::default();
        // No blend: the draw environment's fog, by each vertex's depth.
        let fog = match (fog, lights.depth_fog()) {
            (Fogging::None, Some(d)) => Fogging::Depth(d),
            (f, _) => f,
        };
        // A model hung on a node is the clump's ccObj's: the last entry
        // naming the node (`ccAnm::SetAnm`); the others are the anm's own.
        let hung = |k: usize| {
            let obj = instances[k].object;
            let last = instances[k + 1..].iter().all(|i| i.object != obj);
            self.attached.iter().position(|a| a.node == obj).filter(|_| last && self.nodes.contains(&obj))
        };
        let hung: Vec<Option<usize>> = (0..instances.len()).map(hung).collect();
        let morph = play.morph(&self.file);
        for (inst, &k) in instances.iter().zip(&hung) {
            if (k.is_some() && arms <= 0.0) || play.hidden.contains(&inst.entry) {
                continue;
            }
            let (file, model, info) = match k {
                Some(k) => {
                    let a = &self.attached[k];
                    let Some(info) = a.file.models.get(&a.model) else { continue };
                    (&a.file, a.model, info)
                }
                None => {
                    let Some((model, info)) = self.file.drawn_model(inst.object) else { continue };
                    (&self.file, model, info)
                }
            };
            let world = inst.world;
            let lit = info.mtype & 1 != 0;
            let d = Draw {
                file,
                model,
                world,
                alpha: if k.is_some() { arms } else { ee::f(ee::mul(alpha.to_bits(), inst.alpha.to_bits())) },
                rows: &rows,
                lights: lit.then(|| light_matrix(lights, world, shaded)),
                nodes: match clump_mats.iter().find(|(o, _)| k.is_none() && *o == inst.object) {
                    _ if info.mtype & 6 == 0 => &[],
                    Some((_, m)) => m,
                    None => &node_mats,
                },
                // An attached model is another file's, which no anm morphs.
                morph: if k.is_some() { Vec::new() } else { self.morph_of(&morph, model) },
                // ChangeClut swaps the body's palette; models from another
                // file use their own.
                clut_swaps: if k.is_some() { Vec::new() } else { clut_swaps.to_vec() },
            };
            // ChangeTex is the body's clump's: attached models keep theirs.
            let swaps: &[(u32, u32)] = if k.is_some() { &[] } else { &self.tex_swaps };
            let item = k.and_then(|k| self.attached[k].item.as_deref());
            let wears = self.wears.as_ref().filter(|_| k.is_none());
            draw::model(t, &d, &draw::ModelOpts { fog, tex_swaps: swaps, blend, item, wears, ..Default::default() });
        }
        // The shadow models: the instances', and each attached model's own
        // object's, at the node it rides.
        let shown = instances.iter().filter(|i| !play.hidden.contains(&i.entry));
        let tp = |a: f32| ee::f(ee::mul(alpha.to_bits(), a.to_bits()));
        draw::cast_shadows(t.layers, &self.file, shown.map(|i| (i.object, i.world, tp(i.alpha))));
        for (inst, k) in instances.iter().zip(hung) {
            let Some(a) = k.map(|k| &self.attached[k]).filter(|_| arms > 0.0) else { continue };
            let Some(&owner) = a.file.scene.model_owner.get(&a.model) else { continue };
            draw::cast_shadows(t.layers, &a.file, [(owner, inst.world, arms)]);
        }
    }

    /// [`Body::draw`] on the character layer (`WORLD_MAN::SetActiveLayer(5)`,
    /// priority 10) at the character's place, as `ccChar::Draw` sets it.
    pub fn draw_char(&self, layers: &mut Layers, to_screen: Mat4, play: &Play, pos: V4, dirc: V4, look: &BodyLook) {
        let mut t = Target { layers, layer: CHAR_LAYER, to_screen };
        self.draw(&mut t, play, root(pos, dirc), look);
    }
}

/// `ccCoord::SetMatrix_PosRotZYX(pos, dirc)` (main 0x001382f0): T(pos) Rx
/// Ry Rz, `sceVu0RotMatrix` then `sceVu0TransMatrix`, to the bit.
pub fn root(pos: V4, dirc: V4) -> Mat4 {
    piney_data::vu0::to_mat4(&piney_data::vu0::pos_rot_zyx(pos, [dirc[0], dirc[1], dirc[2], 0]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Issue #20: every Gott statue lies where it fell. Its fall
    /// (`ANM_xgs?dwn0`, last frame) and opened pose (`ANM_xgs?nut1`) key
    /// the ring and the box to 0, and in the d, f, l and w statues the
    /// root `OBJ_trall` too; the statue itself (`OBJ_o_god_m0_`) stays
    /// drawn, as no node inherits its parent's transparency.
    #[test]
    fn a_fallen_gott_statue_stays_drawn() {
        let Some(archive) = crate::town::tests::archive() else { return };
        for e in ["a", "d", "e", "f", "l", "t", "w"] {
            let b = Body::read(&archive, &format!("xgs{e}bod1"), names::CMP_TRALL).unwrap();
            for (anim, frame) in [(format!("ANM_xgs{e}dwn0"), 140u32), (format!("ANM_xgs{e}nut1"), 1)] {
                let mut p = crate::chara::pose::Play::new(&b.file, &anim).unwrap();
                (p.time, p.posed) = (frame * 256, frame * 256);
                let alphas = b.node_alphas(&p);
                let of = |name: &str| b.node(name).and_then(|n| alphas.get(&n).copied());
                assert_eq!(of("OBJ_o_god_m0_"), Some(1.0), "{anim}: the statue");
                assert_eq!(of("OBJ_o_magic_m0_"), Some(0.0), "{anim}: the ring");
            }
        }
    }

    /// A body's nodes are Obj chunks' own objects, never ExtObj copies
    /// (`drain`, the dogs and the effects list copies in their clumps), so
    /// one at rest hangs from its Obj parent whatever the animation does.
    #[test]
    #[ignore = "every file of the four discs, on a release build"]
    fn no_node_is_a_copy() {
        for disc in ["infection", "mutation", "outbreak", "quarantine"] {
            let Some(archive) = crate::town::tests::archive_of(disc) else { continue };
            let (mut nodes, mut listed) = (0, 0);
            for m in archive.members() {
                let Ok(file) = SceneFile::read(&archive, &m.stem()) else { continue };
                let sc = &file.scene;
                for (c, list) in &sc.clumps {
                    listed += list.iter().filter(|n| sc.ext.contains_key(n)).count();
                    let body = Body::of_clump(file.clone(), *c);
                    nodes += body.nodes.len();
                    let copy = body.nodes.iter().find(|n| sc.ext.contains_key(n) || sc.ext_parent.contains_key(n));
                    assert_eq!(copy, None, "{disc} {} clump {c}", m.stem());
                }
            }
            eprintln!("{disc}: {nodes} nodes, {listed} listed as copies");
            assert!(nodes > 0 && listed > 0);
        }
    }
}
