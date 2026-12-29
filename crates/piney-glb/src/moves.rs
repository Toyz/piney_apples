//! The movements in a `.glb`, glTF's animations: where each of a skeleton's
//! bones is at every frame of each.

use std::collections::HashMap;

use glam::{Mat4, Quat, Vec3, Vec4};

use crate::json::{Animation, Keys};
use crate::read::{Reader, fault, opened};
use crate::{Bone, Fault};

/// How many frames of a movement are in a second.
pub(crate) const RATE: f32 = 30.0;
/// The most frames one may have, two minutes.
const LONGEST: usize = 3600;
/// The most bones, or nodes where nothing says which are.
const MOST_BONES: usize = 1024;

/// A movement of a skeleton's bones, 30 frames a second.
#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub name: String,
    /// At each frame the space of every bone in the shape's, as
    /// [`Bone::rest`] is at rest.
    pub frames: Vec<Vec<Mat4>>,
}

/// A file's skeleton and how it moves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moves {
    pub bones: Vec<Bone>,
    pub all: Vec<Move>,
}

/// The movements in the file `bytes`, which needs no meshes.
pub fn read_moves(bytes: &[u8]) -> Result<Moves, Fault> {
    opened(bytes, |r| r.moves())
}

/// One thing of a node an animation moves, by its keys.
enum Track {
    Place(Curve<3>),
    Turn(Curve<4>),
    Size(Curve<3>),
}

struct Curve<const N: usize> {
    times: Vec<f32>,
    /// One for each time; of a cubic curve three, how it comes, is and goes.
    values: Vec<[f32; N]>,
    kind: Between,
}

/// What a curve does from one key to the next.
#[derive(Clone, Copy, PartialEq)]
enum Between {
    Line,
    Step,
    Cubic,
}

/// Where a time is among a curve's keys.
enum At {
    Key(usize),
    /// After this key, so far of the way to the next, which is so many seconds
    /// from it.
    After(usize, f32, f32),
}

impl<const N: usize> Curve<N> {
    fn at(&self, time: f32) -> At {
        let next = self.times.partition_point(|&t| t <= time);
        match (next.checked_sub(1), self.times.get(next)) {
            (None, _) => At::Key(0),
            (Some(last), None) => At::Key(last),
            (Some(k), Some(&to)) => {
                let long = to - self.times[k];
                At::After(k, (time - self.times[k]) / long, long)
            }
        }
    }

    /// Its value at `time`, on a line by `line`.
    fn value(&self, time: f32, line: impl Fn([f32; N], [f32; N], f32) -> [f32; N]) -> [f32; N] {
        let each = if self.kind == Between::Cubic { 3 } else { 1 };
        let key = |k: usize| self.values[k * each + each / 2];
        match self.at(time) {
            At::Key(k) => key(k),
            At::After(k, ..) if self.kind == Between::Step => key(k),
            At::After(k, part, _) if self.kind == Between::Line => line(key(k), key(k + 1), part),
            At::After(k, t, long) => {
                let (goes, comes) = (self.values[k * 3 + 2], self.values[k * 3 + 3]);
                let (t2, t3) = (t * t, t * t * t);
                let (a, b) = (key(k), key(k + 1));
                std::array::from_fn(|i| {
                    (2.0 * t3 - 3.0 * t2 + 1.0) * a[i]
                        + long * (t3 - 2.0 * t2 + t) * goes[i]
                        + (3.0 * t2 - 2.0 * t3) * b[i]
                        + long * (t3 - t2) * comes[i]
                })
            }
        }
    }

    /// The times of its first key and its last.
    fn ends(&self) -> (f32, f32) {
        (self.times[0], self.times[self.times.len() - 1])
    }
}

fn along(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    Vec3::from(a).lerp(b.into(), t).to_array()
}

/// The short way round from `a` to `b`.
fn round(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    turn(a).slerp(turn(b), t).to_array()
}

fn turn(q: [f32; 4]) -> Quat {
    Quat::from_vec4(Vec4::from(q).normalize_or(Vec4::W))
}

impl Reader<'_> {
    fn moves(&self) -> Result<Moves, Fault> {
        let mut bones = self.bones()?;
        if bones.all.is_empty() {
            // A skeleton exported by itself is bound to no mesh: it is at rest
            // as its nodes are.
            for (n, at) in self.world.iter().enumerate() {
                let Some(at) = at else { continue };
                bones.of.insert(n, bones.all.len());
                bones.all.push(Bone { name: self.gltf.nodes[n].name.clone(), on: None, rest: at.world });
            }
            for (&n, &i) in &bones.of {
                bones.all[i].on = self.over(n).find_map(|n| bones.of.get(&n).copied());
            }
        }
        if bones.all.len() > MOST_BONES {
            return fault(format!("it has {} bones, and {MOST_BONES} are the most", bones.all.len()));
        }
        let of = |a: &Animation| {
            let frames = self.frames(a, &bones.of).map_err(|e| Fault(format!("its animation {}: {e}", a.name)))?;
            Ok(Move { name: a.name.clone(), frames })
        };
        let all = self.gltf.animations.iter().map(of).collect::<Result<_, Fault>>()?;
        Ok(Moves { bones: bones.all, all })
    }

    /// Where the bones `of` the nodes are at each frame of `a`, from its first
    /// key to its last.
    fn frames(&self, a: &Animation, of: &HashMap<usize, usize>) -> Result<Vec<Vec<Mat4>>, Fault> {
        let mut tracks: HashMap<usize, Vec<Track>> = HashMap::new();
        let (mut from, mut to) = (f32::INFINITY, f32::NEG_INFINITY);
        for c in &a.channels {
            let Some(node) = c.target.node.filter(|&n| self.world.get(n).is_some_and(Option::is_some)) else {
                continue;
            };
            let Some(keys) = a.samplers.get(c.sampler) else { return fault("it has keys that are nowhere") };
            let (track, ends) = match c.target.path.as_str() {
                "translation" => self.track(keys, Track::Place)?,
                "rotation" => self.track(keys, Track::Turn)?,
                "scale" => self.track(keys, Track::Size)?,
                // Shape keys, and whatever else there may be.
                _ => continue,
            };
            (from, to) = (from.min(ends.0), to.max(ends.1));
            tracks.entry(node).or_default().push(track);
        }
        if tracks.is_empty() {
            return fault("it moves nothing");
        }
        let long = ((to - from) * RATE).round();
        if long >= LONGEST as f32 {
            return fault(format!("it is longer than {} seconds", LONGEST as f32 / RATE));
        }
        let count = long as usize + 1;
        let frame = |i: usize| self.worlds(&tracks, from + i as f32 / RATE);
        let bones = |world: Vec<Mat4>| {
            let mut all = vec![Mat4::IDENTITY; of.len()];
            of.iter().for_each(|(&n, &i)| all[i] = world[n]);
            all
        };
        let frames: Vec<_> = (0..count).map(|i| bones(frame(i))).collect();
        if !frames.iter().flatten().all(|m| m.is_finite()) {
            return fault("a bone of it goes nowhere");
        }
        Ok(frames)
    }

    /// What `keys` are as a track, and when it begins and ends.
    fn track<const N: usize>(&self, keys: &Keys, of: fn(Curve<N>) -> Track) -> Result<(Track, (f32, f32)), Fault> {
        let curve = self.curve(keys)?;
        let ends = curve.ends();
        Ok((of(curve), ends))
    }

    fn curve<const N: usize>(&self, keys: &Keys) -> Result<Curve<N>, Fault> {
        let kind = match keys.interpolation.as_deref() {
            None | Some("LINEAR") => Between::Line,
            Some("STEP") => Between::Step,
            Some("CUBICSPLINE") => Between::Cubic,
            Some(other) => return fault(format!("it goes from key to key by {other}")),
        };
        let times: Vec<f32> = self.floats::<1>(keys.input)?.into_iter().flatten().collect();
        let values = self.floats::<N>(keys.output)?;
        let sound = times.iter().all(|t| t.is_finite()) && times.is_sorted_by(|a, b| a < b);
        let each = if kind == Between::Cubic { 3 } else { 1 };
        if times.is_empty() || !sound || values.len() != times.len() * each {
            return fault("its keys are not in order");
        }
        Ok(Curve { times, values, kind })
    }

    /// Where every node of the scene is at `time`.
    fn worlds(&self, tracks: &HashMap<usize, Vec<Track>>, time: f32) -> Vec<Mat4> {
        let local = |n: usize| {
            let still = crate::read::local(&self.gltf.nodes[n]);
            let Some(tracks) = tracks.get(&n) else { return still };
            let (mut size, mut turned, mut place) = still.to_scale_rotation_translation();
            for t in tracks {
                match t {
                    Track::Place(c) => place = c.value(time, along).into(),
                    Track::Turn(c) => turned = turn(c.value(time, round)),
                    Track::Size(c) => size = c.value(time, along).into(),
                }
            }
            Mat4::from_scale_rotation_translation(size, turned, place)
        };
        let mut world: Vec<Option<Mat4>> = vec![None; self.world.len()];
        for n in 0..world.len() {
            // From it up to one that is known, and down again.
            let mut up: Vec<usize> =
                std::iter::once(n).chain(self.over(n)).take_while(|&n| world[n].is_none()).collect();
            while let Some(n) = up.pop() {
                let on = self.world[n].and_then(|p| p.on).and_then(|on| world[on]).unwrap_or(Mat4::IDENTITY);
                world[n] = Some(on * local(n));
            }
        }
        world.into_iter().map(Option::unwrap_or_default).collect()
    }
}
