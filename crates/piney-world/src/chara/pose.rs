//! A `ccAnm` playing one Anime chunk of a scene file: its time, one
//! `_AnimateForward` a frame (`docs/engine/animation.md`), the notes a step
//! passes, and what it poses - object matrices through the Obj parents
//! under the anm's own root, texture offsets, morph weights.

use std::collections::HashMap;

use glam::Mat4;
use piney_data::anim::{Animation, Ticks};
use piney_data::scene::Scene;
use piney_data::vu0::{self, M4, mul_matrix};
use piney_desktop::assets::SceneFile;

use crate::ee::{ONE, V4};

/// One object of a `ccAnm` ([`Posed::instances`]).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Instance {
    /// The object the index names (an ExtObj copy is its own).
    pub entry: u32,
    /// The Obj it is an instance of: whose model and shadow it draws.
    pub object: u32,
    pub world: Mat4,
    /// Its own transparency (`localtp`).
    pub alpha: f32,
}

/// One animation's playback.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Play {
    /// Index into [`SceneFile::anims`].
    pub anim: usize,
    /// `frameNow * 256 + frameCnt`.
    pub time: Ticks,
    /// The time the controllers were last evaluated at.
    pub posed: Ticks,
    pub frame_spd: u32,
    /// Entries ([`Instance::entry`]) their owner hid after the step
    /// (transparency 0 on the `ccObj`, until the next step's
    /// `SetAnmCtrlWork`): not drawn.
    pub hidden: Vec<u32>,
}

impl Play {
    /// `ccAnm::SetAnm` of the named animation: frame 0.
    pub fn new(file: &SceneFile, name: &str) -> Option<Self> {
        Some(Play { anim: file.anim(name)?, time: 0, posed: 0, frame_spd: 256, hidden: Vec::new() })
    }

    /// `_AnimateForward(frameSpd)`: true when a play-once animation ends.
    pub fn forward(&mut self, file: &SceneFile) -> bool {
        let f = file.anims[self.anim].forward(self.time, self.frame_spd);
        if let Some(t) = f.pose_at {
            self.posed = t;
        }
        self.time = f.time;
        f.ended
    }

    /// [`Play::forward`], and the (event, param) of each note the step passed, in
    /// the order `ccAnm::NoteProcess` (main 0x00152210) hands them on
    /// ([`piney_data::anim::Animation::passed_notes`]). Empty when the frame did
    /// not change. The game keeps these on the anm (`noteRoot`) until its next
    /// `_AnimateForward`, so a caller that hands notes on after a clip change
    /// without a step in between should keep the last ones.
    pub fn forward_notes(&mut self, file: &SceneFile) -> (bool, Vec<(u32, u32)>) {
        let (f, notes) = file.anims[self.anim].forward_notes(self.time, self.frame_spd);
        if let Some(t) = f.pose_at {
            self.posed = t;
        }
        self.time = f.time;
        (f.ended, notes)
    }

    /// The frame whose records were last applied (morph weights).
    pub fn frame(&self) -> u32 {
        self.posed >> 8
    }

    /// The anm's objects under `root`, and those of `nodes` (a clump's)
    /// that its index does not name.
    pub fn under<'a>(&self, file: &'a SceneFile, root: Mat4, nodes: &'a [u32]) -> Posed<'a> {
        let anim = &file.anims[self.anim];
        Posed {
            anim,
            scene: &file.scene,
            time: self.posed,
            root: vu0::of_mat4(root),
            nodes,
            entries: vec![None; anim.objects.len()],
            at_rest: HashMap::new(),
        }
    }

    /// [`Posed::worlds`] of the anm under `root` with `nodes`.
    pub fn worlds(&self, file: &SceneFile, root: Mat4, nodes: &[u32]) -> HashMap<u32, Mat4> {
        self.under(file, root, nodes).worlds()
    }

    /// [`Posed::instances`] of the anm under `root`.
    pub fn instances(&self, file: &SceneFile, root: Mat4) -> Vec<Instance> {
        self.under(file, root, &[]).instances()
    }

    /// The animated `ccMaterial::u/v` as STROW values, by material.
    pub fn uv_rows(&self, file: &SceneFile) -> HashMap<u32, [u8; 2]> {
        file.anims[self.anim]
            .materials
            .iter()
            .map(|m| {
                let (cu, cv) = file.scene.materials.get(&m.material).map_or((0, 0), |mt| (mt.crop_u, mt.crop_v));
                let [u, v] = m.offsets(self.posed, cu, cv);
                (m.material, [(u >> 4) as u8, (v >> 4) as u8])
            })
            .collect()
    }

    /// The morph targets and weights of each morpher at the current frame.
    pub fn morph(&self, file: &SceneFile) -> Vec<(u32, Vec<(u32, f32)>)> {
        file.anims[self.anim].morph_weights_at(self.frame()).into_iter().map(|(m, t)| (m, t.to_vec())).collect()
    }
}

/// A `ccAnm`'s objects posed under a root ([`Play::under`]). Each world
/// matrix is worked out when first asked for and kept: a hand alone costs
/// its own ancestors, a whole body each of its tracks once.
#[derive(Clone)]
pub struct Posed<'a> {
    anim: &'a Animation,
    scene: &'a Scene,
    time: Ticks,
    root: M4,
    nodes: &'a [u32],
    /// By the index's entry: its world matrix and transparency.
    entries: Vec<Option<(M4, f32)>>,
    /// Those of `nodes` no entry names.
    at_rest: HashMap<u32, M4>,
}

/// How far up a parent chain is followed: past any file's, so that one
/// that closes on itself ends.
const DEEPEST: u32 = 64;

impl Posed<'_> {
    /// The object `o` hangs from, an ExtObj copy's by its own chunk: a node
    /// can have another parent in each animation than in its clump
    /// (`ebl1`'s `OBJ_dummy05` is under the tail there and under the head
    /// in every animation).
    fn parent(&self, o: u32) -> Option<u32> {
        let p = self.scene.ext_parent.get(&o).or_else(|| self.scene.parent.get(&o)).copied()?;
        (p != 0 && p != o).then_some(p)
    }

    /// Entry `k`: under the entry its chunk names, or `root` when the
    /// index has none (`ccAnm::SetAnm`, main 0x00151a24), its world matrix
    /// `_SetLWMatrix`'s product (main 0x00138380) of the parent's and its
    /// local one.
    fn entry(&mut self, k: usize, depth: u32) -> (M4, f32) {
        if let Some(posed) = self.entries[k] {
            return posed;
        }
        let objects = &self.anim.objects;
        let parent = self.parent(objects[k].0).and_then(|p| objects.iter().position(|&(o, _)| o == p));
        let over = match parent {
            Some(p) if depth < DEEPEST => self.entry(p, depth + 1).0,
            _ => self.root,
        };
        let (local, alpha) = self.anim.entry_local_at(k, self.time).map_or((vu0::UNIT, 1.0), |l| (l.matrix, l.alpha));
        *self.entries[k].insert((mul_matrix(&over, &local), alpha))
    }

    /// The world matrix of `object`, by float bits: the last entry's that
    /// names it (`SetAnm` gives the clump's node to it), else, for one of
    /// `nodes`, at rest (the identity) under its Obj parent, or under
    /// `root` when nothing here poses that. None for any other object.
    pub fn node_bits(&mut self, object: u32) -> Option<M4> {
        self.node_at(object, 0)
    }

    fn node_at(&mut self, object: u32, depth: u32) -> Option<M4> {
        if let Some(k) = self.anim.objects.iter().rposition(|&(_, target)| target == object) {
            return Some(self.entry(k, 0).0);
        }
        if !self.nodes.contains(&object) {
            return None;
        }
        if let Some(m) = self.at_rest.get(&object) {
            return Some(*m);
        }
        let parent = self
            .parent(object)
            .filter(|p| depth < DEEPEST && (self.nodes.contains(p) || self.anim.drives(*p, self.time)));
        let over = parent.and_then(|p| self.node_at(p, depth + 1)).unwrap_or(self.root);
        let m = mul_matrix(&over, &vu0::UNIT);
        self.at_rest.insert(object, m);
        Some(m)
    }

    /// [`Posed::node_bits`] as the draw takes it.
    pub fn node(&mut self, object: u32) -> Option<Mat4> {
        self.node_bits(object).map(|m| vu0::to_mat4(&m))
    }

    /// `object`'s place in the world (w 1).
    pub fn place(&mut self, object: u32) -> Option<V4> {
        self.node_bits(object).map(|[.., [x, y, z, _]]| [x, y, z, ONE])
    }

    /// The world matrix of every object the index names and of every one
    /// of `nodes`.
    pub fn worlds(&mut self) -> HashMap<u32, Mat4> {
        let named = self.anim.objects.iter().map(|&(_, target)| target);
        named.chain(self.nodes.iter().copied()).filter_map(|o| Some((o, self.node(o)?))).collect()
    }

    /// The objects `ccAnm::SetAnm` (main 0x00150f50) makes and `ccAnm::Draw`
    /// (0x001524d0) draws, in the index's order: one `ccObj` per entry of
    /// [`Animation::objects`] (the clump's node for the last entry naming
    /// it, a new one for each other). A clump node no entry names is not
    /// drawn.
    pub fn instances(&mut self) -> Vec<Instance> {
        let objects = self.anim.objects.iter().enumerate();
        objects
            .map(|(k, &(entry, object))| {
                let (world, alpha) = self.entry(k, 0);
                Instance { entry, object, world: vu0::to_mat4(&world), alpha }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::town::tests::archive_of;

    /// `entry`'s or `node`'s chain multiplied out from the root down, all
    /// of the animation's local matrices worked out first.
    struct Whole<'a> {
        file: &'a SceneFile,
        play: &'a Play,
        root: M4,
        nodes: &'a [u32],
        locals: HashMap<u32, M4>,
    }

    impl Whole<'_> {
        fn parent(&self, o: u32) -> u32 {
            let sc = &self.file.scene;
            sc.ext_parent.get(&o).or_else(|| sc.parent.get(&o)).copied().unwrap_or(0)
        }

        fn instances(&self) -> Vec<Instance> {
            let a = &self.file.anims[self.play.anim];
            let poses = a.entry_locals_at(self.play.posed);
            let at = |o: u32| a.objects.iter().position(|e| e.0 == o);
            let world = |k: usize| {
                let mut chain = vec![k];
                while let Some(p) = at(self.parent(a.objects[chain[chain.len() - 1]].0)) {
                    chain.push(p);
                }
                chain.iter().rev().fold(self.root, |m, &k| mul_matrix(&m, &poses[k].map_or(vu0::UNIT, |p| p.matrix)))
            };
            (a.objects.iter().enumerate())
                .map(|(k, &(entry, object))| {
                    let alpha = poses[k].map_or(1.0, |p| p.alpha);
                    Instance { entry, object, world: vu0::to_mat4(&world(k)), alpha }
                })
                .collect()
        }

        fn worlds(&self) -> HashMap<u32, Mat4> {
            let mut out: HashMap<u32, Mat4> = self.instances().into_iter().map(|i| (i.object, i.world)).collect();
            let drawn = out.clone();
            for &n in self.nodes.iter().filter(|n| !drawn.contains_key(n)) {
                let (mut chain, mut top) = (vec![n], self.root);
                loop {
                    let p = self.parent(chain[chain.len() - 1]);
                    if p == 0 || !(self.nodes.contains(&p) || self.locals.contains_key(&p)) {
                        break;
                    }
                    if let Some(m) = drawn.get(&p) {
                        top = vu0::of_mat4(*m);
                        break;
                    }
                    chain.push(p);
                }
                let m = chain.iter().rev().fold(top, |m, n| mul_matrix(&m, self.locals.get(n).unwrap_or(&vu0::UNIT)));
                out.insert(n, vu0::to_mat4(&m));
            }
            out
        }
    }

    /// Every `step`-th file of the disc's archive: each animation at its
    /// start, middle and end under a turned root, with each clump's nodes.
    fn held(disc: &str, step: usize) {
        let Some(archive) = archive_of(disc) else { return };
        let bits = |m: &Mat4| m.to_cols_array().map(f32::to_bits);
        let root = crate::chara::body::root([0x4316_0000, 0xc2c8_0000, 0x4090_0000, ONE], [0, 0x3fa0_0000, 0, 0]);
        let (mut files, mut poses, mut rest) = (0, 0, 0);
        for m in archive.members().iter().step_by(step) {
            let Ok(file) = SceneFile::read(&archive, &m.stem()) else { continue };
            files += 1;
            let clumps = file.scene.clumps.iter().map(|(_, n)| n.as_slice());
            for (nodes, anim) in clumps.chain([&[][..]]).flat_map(|n| (0..file.anims.len()).map(move |a| (n, a))) {
                let last = file.anims[anim].last();
                for posed in [0, last / 2, last] {
                    let play = Play { anim, time: posed, posed, frame_spd: 256, hidden: Vec::new() };
                    let locals = file.anims[anim].local_bits_at(posed);
                    let whole = Whole { file: &file, play: &play, root: vu0::of_mat4(root), nodes, locals };
                    let (at, want) = (|| format!("{disc} {} {anim} at {posed}", m.stem()), whole.worlds());
                    assert_eq!(play.instances(&file, root), whole.instances(), "{}", at());
                    let got = play.worlds(&file, root, nodes);
                    assert_eq!(got.len(), want.len(), "{}", at());
                    for (o, w) in &want {
                        // Alone, or after the others: the same.
                        assert_eq!(bits(&got[o]), bits(w), "{} object {o}", at());
                        let alone = play.under(&file, root, nodes).node(*o).unwrap();
                        assert_eq!(bits(&alone), bits(w), "{} object {o} alone", at());
                    }
                    poses += 1;
                    rest += want.len() - file.anims[anim].objects.len().min(want.len());
                }
            }
        }
        eprintln!("{disc}: {files} files, {poses} poses, {rest} nodes at rest");
        assert!(poses > 0);
    }

    #[test]
    fn a_pose_is_its_chains_multiplied_out() {
        held("infection", 250);
    }

    #[test]
    #[ignore = "every file of the four discs, on a release build"]
    fn a_pose_is_its_chains_multiplied_out_everywhere() {
        for disc in ["infection", "mutation", "outbreak", "quarantine"] {
            held(disc, 1);
        }
    }
}
