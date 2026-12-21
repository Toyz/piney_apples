//! What an effect's `ccClump` and `ccAnm` hand `ccObj::Draw` (main 0x0013f220)
//! and so `ccModel::Draw`: each object's model, world matrix (`lwMatrix`) and
//! transparency, in the order they are drawn (`ccClump::Draw` 0x0013f470,
//! `ccAnm::Draw` 0x001524d0). A clump's nodes stay unit matrices, and every
//! `Obj2.succession` in the effect files is 0, so every node draws at the
//! clump's transparency; an animation's objects at the pose's times
//! `ccAnm.localtp`. Nothing at or below 1/128 is drawn. The rules are in
//! docs/engine/effects.md ("Drawing clumps and animations").

use std::collections::HashMap;

use piney_data::vu0::{self, M4};
use piney_world::chara::pose::Play;

use crate::ee::{self, F, ONE};
use crate::files::{Assets, ObjRef};

/// 1/128: `ccObj::Draw` draws nothing at or below it (0x0013f2a4).
pub const MIN_TRANSPARENCY: F = 0x3c00_0000;

/// One `ccModel::Draw` of an effect's clump or animation.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ObjDraw {
    /// The object drawn (an ExtObj copy is its own) and its model (MDL_).
    pub obj: u32,
    pub model: u32,
    /// `lwMatrix`: model space to world. A clump's are the game's bits; an
    /// animation's are the game's products of its poses, which match the
    /// game's but for keyed rotations (`piney_data::anim`: within 1e-5).
    pub world: M4,
    /// The transparency `ccModel::Draw` gets.
    pub alpha: F,
}

/// `ccClump::Draw` of an effect's clump (CMP_ object `obj`) whose matrix
/// is `matrix`, after `SetTransparency(alpha)`.
pub fn clump(assets: &Assets, obj: ObjRef, matrix: &M4, alpha: F) -> Vec<ObjDraw> {
    let file = &assets.files[obj.file];
    let tp = ee::mul(ONE, alpha);
    if ee::le(tp, MIN_TRANSPARENCY) {
        return Vec::new();
    }
    // A lone object (`ccObj::Draw(1.0)` of an `OBJ_` chunk): its model at
    // the matrix.
    let Ok(nodes) = assets.clump_nodes(obj) else {
        return file
            .obj_model
            .get(&obj.object)
            .filter(|&&m| has_mesh(file, m))
            .map(|&model| ObjDraw { obj: obj.object, model, world: *matrix, alpha: tp })
            .into_iter()
            .collect();
    };
    let depth = |mut n: u32| {
        let mut d = 1;
        while let Some(&p) = file.scene.parent.get(&n) {
            if p == 0 || p == n || !nodes.contains(&p) || d > nodes.len() {
                break;
            }
            d += 1;
            n = p;
        }
        d
    };
    nodes
        .iter()
        .filter_map(|&n| {
            let model = *file.obj_model.get(&n)?;
            if !has_mesh(file, model) {
                return None;
            }
            let mut world = *matrix;
            for _ in 0..depth(n) {
                world = vu0::mul_matrix(&world, &vu0::UNIT);
            }
            Some(ObjDraw { obj: n, model, world, alpha: tp })
        })
        .collect()
}

/// `ccAnm::Draw` of an effect's animation posed where `play` is, whose
/// matrix is `matrix` and localtp `alpha`: each object a track of the
/// animation names that has a model, in track order - an ExtObj copy (a
/// drain's `EXT_ene_pl_11`) its own instance of the object it drives, under
/// its own parent - at `matrix` times its parents' poses and its own
/// (VU0's product order), at `alpha` times its pose's transparency.
pub fn anm(assets: &Assets, obj: ObjRef, play: &Play, matrix: &M4, alpha: F) -> Vec<ObjDraw> {
    let file = &assets.files[obj.file];
    let sc = &file.scene;
    let mut locals: HashMap<u32, (M4, F)> = HashMap::new();
    let mut order = Vec::new();
    for (o, pose) in file.anims[play.anim].controllers_at(play.posed) {
        if locals.insert(o, (pose.bits(), pose.alpha.to_bits())).is_none() {
            order.push(o);
        }
    }
    fn world(sc: &piney_data::scene::Scene, l: &HashMap<u32, (M4, F)>, root: &M4, o: u32, d: usize) -> M4 {
        let local = l.get(&o).map_or(vu0::UNIT, |x| x.0);
        let parent = sc.ext_parent.get(&o).or_else(|| sc.parent.get(&o)).copied().unwrap_or(0);
        // A parent the animation does not name hangs from the ccAnm.
        if parent != 0 && parent != o && d < 64 && l.contains_key(&parent) {
            vu0::mul_matrix(&world(sc, l, root, parent, d + 1), &local)
        } else {
            vu0::mul_matrix(root, &local)
        }
    }
    let mut out = Vec::new();
    for o in order {
        let target = sc.ext.get(&o).copied().unwrap_or(o);
        let Some(&model) = file.obj_model.get(&target) else { continue };
        if !has_mesh(file, model) {
            continue;
        }
        let tp = ee::mul(alpha, locals[&o].1);
        if ee::le(tp, MIN_TRANSPARENCY) {
            continue;
        }
        out.push(ObjDraw { obj: o, model, world: world(sc, &locals, matrix, o, 0), alpha: tp });
    }
    out
}

/// A model `ccObj::Init` gives the object: a Model chunk with meshes (the
/// dummies' five-word chunks, MDL_x100 and the like, leave the object with
/// none, and `ccObj::Draw` draws nothing).
fn has_mesh(file: &piney_desktop::assets::SceneFile, model: u32) -> bool {
    file.models.get(&model).is_some_and(|m| !m.mmats.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use piney_data::names;

    const M: M4 = [[ONE, 0, 0, 0], [0, 0x4000_0000, 0, 0], [0, 0, ONE, 0], [0x4120_0000, 0, 0xc2c8_0000, ONE]];

    #[test]
    fn the_arrival_ring_and_a_fading_drain() {
        let Some(fx) = crate::testing::effects() else { return };
        let a = &fx.assets;
        // CMP_x032: one node, at the clump's matrix and transparency; none
        // at 1/128.
        let ring = a.find("particle", names::CMP_X032).unwrap();
        let d = clump(a, ring, &M, 0x3f00_0000);
        assert_eq!(d.len(), 1);
        assert_eq!(
            (a.name(ObjRef { file: ring.file, object: d[0].obj }), d[0].world, d[0].alpha),
            ("OBJ_x032", M, 0x3f00_0000)
        );
        assert!(clump(a, ring, &M, MIN_TRANSPARENCY).is_empty());
        // A dummy node's empty model is not drawn: CMP_x100 draws its two
        // children only.
        assert_eq!(clump(a, a.find("particle", names::CMP_X100).unwrap(), &M, ONE).len(), 2);
        // ANM_xdhdref0: ExtObj copies drawn one each (35 tracks), faded
        // one by one.
        let drain = a.find("drain", names::ANM_XDHDREF0).unwrap();
        let f = &a.files[drain.file];
        let mut play = Play::new(f, names::ANM_XDHDREF0).unwrap();
        for _ in 0..20 {
            play.forward(f);
        }
        let d = anm(a, drain, &play, &M, ONE);
        assert_eq!(d.len(), 35);
        assert!(d.iter().any(|x| x.alpha != ONE));
    }
}
