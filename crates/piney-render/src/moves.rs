//! Not the game's: how a body moves, as movements of the skeleton a mod's
//! author has of it, and back (docs/port/moves.md). What an author changes is
//! told by how far it is from rest, so that it is the body's whatever axes a
//! program gives the bones; what another body does, by the bones' own turns,
//! which the game's bodies have alike.

use std::collections::{BTreeMap, HashMap};

use glam::{Mat3, Mat4, Vec3};
use piney_data::anim::{Animation, Clip, NoteRecord, Pose, stretched, ticks};
use piney_data::scene::Anime;
use piney_glb as glb;

use crate::assets::File;
use crate::figure::{in_order, joint};
use crate::rest::rest;
use crate::shape::{feet, skeleton, to_shape};

/// What the names of the game's clips begin with.
const ANM: &str = "ANM_";
/// How far a bone may be from where the game has it, and be there: in the
/// game's units, and for a turn in parts of one axis.
const NEAR: f32 = 0.05;
const TURNED: f32 = 2e-3;
/// A joint that moves less than so on the bone it is on, in metres, stays.
const STAYS: f32 = 2e-4;

/// The body of a file and its bones, in the order of its clump.
pub struct Body<'a> {
    file: &'a File,
    model: u32,
    nodes: &'a [u32],
    on: Vec<Option<usize>>,
    order: Vec<usize>,
    rest: Vec<Mat4>,
}

/// How a clip of the file's goes: where each bone is at each frame, on the one
/// it is on.
struct Goes {
    frames: Vec<Vec<Mat4>>,
    /// The bones it says something of.
    moved: Vec<bool>,
}

impl<'a> Body<'a> {
    /// The body of `file`; None where no model of it bends.
    pub fn of(file: &'a File) -> Option<Body<'a>> {
        let model = file.models.iter().filter(|(_, m)| m.bends()).map(|(&o, _)| o).min()?;
        let nodes = file.scene.clump_of(*file.scene.model_owner.get(&model)?)?;
        let on: Vec<_> = nodes.iter().map(|n| nodes.iter().position(|o| Some(o) == file.scene.parent.get(n))).collect();
        Some(Body { file, model, nodes, order: in_order(&on), on, rest: rest(file, model)? })
    }

    /// Its model.
    pub fn model(&self) -> u32 {
        self.model
    }

    /// Its clips by their names, without what the game's begin with.
    pub fn clips(&self) -> impl Iterator<Item = (&str, &Anime)> {
        let name = |a: &'a Anime| self.file.ccs.object_name(a.object)?.strip_prefix(ANM);
        self.file.scene.animes.iter().filter_map(move |a| Some((name(a)?, a)))
    }

    fn clip(&self, name: &str) -> Result<(&Anime, Animation), String> {
        let there = || self.clips().map(|c| c.0).collect::<Vec<_>>().join(", ");
        let (_, anime) =
            self.clips().find(|c| c.0 == name).ok_or_else(|| format!("no movement {name}; there are {}", there()))?;
        let read = Animation::read(&self.file.ccs, &self.file.scene, anime);
        Ok((anime, read.map_err(|e| format!("{name}: {e}"))?))
    }

    /// Its clips as movements of the bones [`crate::shape_of`] gives it.
    pub fn moves(&self) -> Vec<glb::Move> {
        let bones = skeleton(self.file, self.nodes, &self.rest, feet(&self.rest));
        // The ground of a movement is the game's.
        let (to, from) = (to_shape(0.0), to_shape(feet(&self.rest)).inverse());
        let moved = |(name, _): (&str, &Anime)| {
            let (_, clip) = self.clip(name).ok()?;
            let frame = |local: &Vec<Mat4>| {
                let world = self.worlds(local);
                let bone = |i: usize| to * world[i] * self.rest[i].inverse() * from * bones[i].rest;
                (0..self.nodes.len()).map(bone).collect()
            };
            Some(glb::Move { name: name.into(), frames: self.goes(&clip).frames.iter().map(frame).collect() })
        };
        self.clips().filter_map(moved).collect()
    }

    /// The clip `name` made again as `m` of `all` has it; None where that is
    /// how it goes already.
    pub fn remade(&self, name: &str, all: &glb::Moves, m: &glb::Move) -> Result<Option<(Anime, Clip)>, String> {
        let (anime, clip) = self.clip(name)?;
        let goes = self.goes(&clip);
        let names: Vec<&str> = all.bones.iter().map(|b| b.name.as_str()).collect();
        let own: Vec<Option<usize>> = (0..self.nodes.len()).map(|i| find(self.name(i), &names)).collect();
        if own.iter().all(Option::is_none) {
            return Err(format!("{name}: it has none of the body's bones"));
        }
        let still: Vec<Mat4> = all.bones.iter().map(|b| b.rest.inverse()).collect();
        let (to, from) = (to_shape(feet(&self.rest)), to_shape(0.0).inverse());
        // The bone it is on that the file has not, and the next above of those
        // it has. What carries the hips is none: with them he is where the
        // file has him.
        let carries = self.carries();
        let not_there = |i: usize| self.on[i].filter(|on| own[*on].is_none() && !carries.contains(on));
        let over = |i: usize| std::iter::successors(not_there(i), |&on| self.on[on]).find_map(|on| own[on]);
        let over: Vec<Option<usize>> = (0..self.nodes.len()).map(over).collect();
        // Whether bone `i`, `k` in the file, keeps its place on the one it is on
        // here, or on that next above; the file may have it on another.
        let at_rest: Vec<Mat4> = all.bones.iter().map(|b| b.rest).collect();
        let stays = |(i, k): (usize, Option<usize>)| {
            let (Some(k), Some(up)) = (k, self.on[i]) else { return false };
            let on = |world: &[Mat4]| {
                let on = own[up].or(over[i]).map_or(Mat4::IDENTITY, |on| world[on]);
                on.inverse().transform_point3(world[k].w_axis.truncate())
            };
            let held = own[up].is_some() || !carries.contains(&up);
            held && m.frames.iter().all(|world| on(world).abs_diff_eq(on(&at_rest), STAYS))
        };
        let stays: Vec<bool> = own.iter().copied().enumerate().map(stays).collect();
        let count = m.frames.len();
        let frame = |(f, theirs): (usize, &Vec<Mat4>)| {
            let was = &goes.frames[self.then(f, count, goes.frames.len())];
            let (mut world, mut local) = (vec![Mat4::IDENTITY; self.nodes.len()], was.clone());
            for &i in &self.order {
                let above = self.on[i].map_or(Mat4::IDENTITY, |on| world[on]);
                if let Some(k) = own[i] {
                    // On a bone the file has not it goes with that one, and
                    // from there on as far as it goes from the next above.
                    let on = not_there(i).map_or(Mat4::IDENTITY, |on| above * self.rest[on].inverse());
                    let over = over[i].map_or(Mat4::IDENTITY, |over| (theirs[over] * still[over]).inverse());
                    let there = on * from * over * theirs[k] * still[k] * to * self.rest[i];
                    local[i] = above.inverse() * there;
                    if stays[i] {
                        local[i].w_axis = self.offset(i).extend(1.0);
                    }
                }
                world[i] = above * local[i];
            }
            local
        };
        let frames: Vec<Vec<Mat4>> = m.frames.iter().enumerate().map(frame).collect();
        if !frames.iter().flatten().all(Mat4::is_finite) {
            return Err(format!("{name}: a bone of it has no size"));
        }
        let same = |(a, b): (&Mat4, &Mat4)| {
            let near = |a: Vec3, b: Vec3, by: f32| (a - b).abs().max_element() < by;
            near(a.w_axis.truncate(), b.w_axis.truncate(), NEAR)
                && (0..3).all(|c| near(a.col(c).truncate(), b.col(c).truncate(), TURNED))
        };
        let as_it_was = |(a, b): (&Vec<Mat4>, &Vec<Mat4>)| a.iter().zip(b).all(same);
        if count == goes.frames.len() && frames.iter().zip(&goes.frames).all(as_it_was) {
            return Ok(None);
        }
        let told = |i: usize| own[i].is_some();
        Ok(Some((anime.clone(), Clip { frames: count as u32, moved: self.poses(&frames, told), ends: None })))
    }

    /// The clip `name` as the clip `of` of `other` goes: its turns on these
    /// bones, its length, its end and its notes. A bone `other` has not goes on
    /// as it did.
    pub fn as_of(&self, name: &str, other: &Body, of: &str) -> Result<(Anime, Clip), String> {
        let (anime, clip) = self.clip(name)?;
        let (_, theirs) = other.clip(of)?;
        let (goes, go) = (self.goes(&clip), other.goes(&theirs));
        let names: Vec<&str> = (0..other.nodes.len()).map(|i| other.name(i)).collect();
        let there = |i: usize| find(self.name(i), &names).filter(|&k| go.moved[k]);
        let there: Vec<Option<usize>> = (0..self.nodes.len()).map(there).collect();
        // Who has longer legs has their hips higher, and what carries them.
        let high = |b: &Body| b.hips().map_or(1.0, |hips| b.rest[hips].w_axis.z - feet(&b.rest));
        let size = high(self) / high(other);
        let carries = self.carries();
        let count = go.frames.len();
        let frame = |(f, theirs): (usize, &Vec<Mat4>)| {
            let mut local = goes.frames[self.then(f, count, goes.frames.len())].clone();
            for (i, k) in there.iter().enumerate().filter_map(|(i, k)| Some((i, (*k)?))) {
                let place = theirs[k].w_axis.truncate();
                let place = match carries.contains(&i) || self.on[i].is_none() {
                    true => place * size,
                    false => self.offset(i) + (place - other.offset(k)) * size,
                };
                let (own, ..) = local[i].to_scale_rotation_translation();
                let (_, turn, _) = theirs[k].to_scale_rotation_translation();
                local[i] = Mat4::from_scale_rotation_translation(own, turn, place);
            }
            local
        };
        let mut frames: Vec<Vec<Mat4>> = go.frames.iter().enumerate().map(frame).collect();
        // Legs of another build bent as theirs do not end where theirs do: he
        // is as deep in the ground as they are.
        let root = self.order.first().copied().filter(|&root| there[root].is_some());
        if let (Some(root), Some(his), Some(low)) = (root, self.lowest(&frames), other.lowest(&go.frames)) {
            frames.iter_mut().for_each(|f| f[root].w_axis.z += low * size - his);
        }
        // As this clip names what they are of, or else the file.
        let note = |n: &NoteRecord| {
            let name = other.file.ccs.object_name(n.object)?;
            let of_clip = clip.objects.iter().find(|(o, _)| self.file.ccs.object_name(*o) == Some(name));
            let object = of_clip.map(|(o, _)| *o).or_else(|| self.file.ccs.find_object(name))?;
            Some(NoteRecord { object, ..*n })
        };
        let ends = Some((theirs.looping, theirs.notes.iter().filter_map(note).collect()));
        let moved = self.poses(&frames, |i| there[i].is_some());
        Ok((anime.clone(), Clip { frames: count as u32, moved, ends }))
    }

    fn name(&self, i: usize) -> &str {
        self.file.ccs.object_name(self.nodes[i]).unwrap_or_default()
    }

    /// The bone its legs and its back are on, or else its first.
    fn hips(&self) -> Option<usize> {
        let hips = (0..self.nodes.len()).find(|&i| joint(self.name(i)) == "pelvis");
        hips.or_else(|| self.order.first().copied())
    }

    /// How high its feet are at the lowest in `frames`, if it has any.
    fn lowest(&self, frames: &[Vec<Mat4>]) -> Option<f32> {
        let foot = |i: &usize| ["foot", "toe0"].iter().any(|part| joint(self.name(*i)).ends_with(part));
        let toes: Vec<usize> = (0..self.nodes.len()).filter(foot).collect();
        let low = |local: &Vec<Mat4>| {
            let world = self.worlds(local);
            toes.iter().map(|&i| world[i].w_axis.z).reduce(f32::min)
        };
        frames.iter().filter_map(low).reduce(f32::min)
    }

    /// The bones its hips are on.
    fn carries(&self) -> Vec<usize> {
        let on = self.hips().and_then(|hips| self.on[hips]);
        std::iter::successors(on, |&i| self.on[i]).collect()
    }

    /// Where bone `i` is at rest on the one it is on.
    fn offset(&self, i: usize) -> Vec3 {
        let on = self.on[i].map_or(Mat4::IDENTITY, |on| self.rest[on]);
        on.inverse().transform_point3(self.rest[i].w_axis.truncate())
    }

    /// The frame of one of `was` frames that goes with frame `f` of `count`.
    fn then(&self, f: usize, count: usize, was: usize) -> usize {
        (stretched(f as u32, count as u32, was as u32) as usize).min(was - 1)
    }

    fn goes(&self, clip: &Animation) -> Goes {
        let rest = |i: usize| self.on[i].map_or(self.rest[i], |on| self.rest[on].inverse() * self.rest[i]);
        let rest: Vec<Mat4> = (0..self.nodes.len()).map(rest).collect();
        let frame = |f: u32| -> Vec<Mat4> {
            let at: HashMap<u32, Mat4> = clip.locals_at(ticks(f as f32));
            self.nodes.iter().zip(&rest).map(|(n, rest)| at.get(n).copied().unwrap_or(*rest)).collect()
        };
        let moved = self.nodes.iter().map(|&n| clip.drives(n, clip.last())).collect();
        Goes { frames: (0..clip.frames().max(1)).map(frame).collect(), moved }
    }

    /// Where the bones are, each so on the one it is on.
    fn worlds(&self, local: &[Mat4]) -> Vec<Mat4> {
        let mut world = local.to_vec();
        for &i in &self.order {
            world[i] = self.on[i].map_or(Mat4::IDENTITY, |on| world[on]) * local[i];
        }
        world
    }

    /// What the bones that are `told` do in `frames`, by their objects.
    fn poses(&self, frames: &[Vec<Mat4>], told: impl Fn(usize) -> bool) -> BTreeMap<u32, Vec<Pose>> {
        let pose = |m: &Mat4| {
            let (scale, turn, pos) = m.to_scale_rotation_translation();
            Pose { pos, rot: Mat3::from_quat(turn), scale, alpha: 1.0 }
        };
        let of = |i: usize| (self.nodes[i], frames.iter().map(|f| pose(&f[i])).collect());
        (0..self.nodes.len()).filter(|&i| told(i)).map(of).collect()
    }
}

/// The bone of `names` that is the one called `name`: by that, or by the part
/// of the body it is.
fn find(name: &str, names: &[&str]) -> Option<usize> {
    names.iter().position(|n| *n == name).or_else(|| names.iter().position(|n| joint(n) == joint(name)))
}
