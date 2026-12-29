//! Not the game's: clips made again, for a mod's own movements
//! (docs/port/moves.md). A clip keeps its place in the file and its name, and
//! what is not said anew: what its other objects do, when it is heard and when
//! it hits.

use std::collections::BTreeMap;

use glam::{EulerRot, Mat3, Quat, Vec3};

use super::{MATERIAL, NoteRecord, OBJECT, Pose, resolve};
use crate::ccs::{self, Ccs};
use crate::le::Le;
use crate::scene::{Anime, Scene};
use crate::{Result, format_err};

const TAG: u32 = 0xcccc_0000;
const HOLDS: u32 = 0xffff_ffff;
/// What an object's place, turn, size and transparency are, in a record's
/// flags, three bits each.
const NONE: u32 = 0;
const CONST: u32 = 1;
const KEYED: u32 = 2;
/// So little is no change: of a place, a size or a turn's columns.
const STILL: f32 = 1e-4;

/// A clip made again.
#[derive(Clone, Debug, Default)]
pub struct Clip {
    /// How many it has; the game's clip is made as long, with all in it that
    /// is not said here.
    pub frames: u32,
    /// What each of these objects does, a pose for every frame. A record of the
    /// game's that names another in its place ([`super::Track::target`]) is its.
    pub moved: BTreeMap<u32, Vec<Pose>>,
    /// Whether it begins again at its end, and its notes, where neither is to
    /// be as in the game's.
    pub ends: Option<(bool, Vec<NoteRecord>)>,
}

/// The file `c`, whose scene is `scene`, with these of its clips made again.
pub fn remade(c: &Ccs, scene: &Scene, clips: &[(Anime, Clip)]) -> Result<Vec<u8>> {
    let mut clips: Vec<&(Anime, Clip)> = clips.iter().collect();
    clips.sort_by_key(|(a, _)| a.offset);
    let (mut out, mut at) = (Vec::with_capacity(c.data.len()), 0);
    for (anime, clip) in clips {
        let words = c.data.try_le::<u32>(anime.offset + 16)? as usize;
        let from = anime.offset + 20;
        out.extend_from_slice(c.data.try_slice(at, anime.offset.saturating_sub(at))?);
        at = from + 4 * words;
        let body = body(c.data.try_slice(from, 4 * words)?, scene, anime.frames, clip)?;
        let head = [TAG | u32::from(ccs::ANIME), body.len() as u32 + 3, anime.object, clip.frames, body.len() as u32];
        put(&mut out, &head);
        put(&mut out, &body);
    }
    out.extend_from_slice(c.data.get(at..).unwrap_or_default());
    Ok(out)
}

fn put(out: &mut Vec<u8>, words: &[u32]) {
    out.extend(words.iter().flat_map(|w| w.to_le_bytes()));
}

/// The records of `clip`, of which `d` holds the game's, `frames` long.
fn body(d: &[u8], scene: &Scene, frames: u32, clip: &Clip) -> Result<Vec<u32>> {
    if clip.frames == 0 || clip.moved.values().any(|poses| poses.len() != clip.frames as usize) {
        return format_err("a clip of no frames, or an object without a pose for each");
    }
    let to = |frame: u32| stretched(frame, frames, clip.frames);
    let (mut out, mut events) = (Vec::new(), BTreeMap::<u32, Vec<u32>>::new());
    let mut left = clip.moved.clone();
    let (mut now, mut end, mut p) = (0, HOLDS, 0);
    record(&mut out, ccs::TOP, &[0]);
    while p < d.len() {
        let (kind, long) = (d.try_le::<u32>(p)? as u16, d.try_le::<u32>(p + 4)? as usize);
        let words = d.try_slice(p + 8, 4 * long)?.as_chunks().0.iter().map(|w| u32::from_le_bytes(*w));
        let words: Vec<u32> = words.collect();
        p += 8 + 4 * long;
        match kind {
            ccs::TOP => match words.first() {
                Some(&frame) if frame < 0xffff_ff00 => now = frame,
                Some(&last) => end = last,
                None => return format_err("a frame without its number"),
            },
            OBJECT => {
                let mut kept = stretch(&words, &[3, 3, 3, 1], to)?;
                if let Some(poses) = left.remove(&resolve(&scene.ext, kept[0])) {
                    kept = posed(kept[0], &poses, alpha(&kept));
                }
                record(&mut out, OBJECT, &kept);
            }
            MATERIAL => record(&mut out, MATERIAL, &stretch(&words, &[1, 1], to)?),
            super::F_NOTE if clip.ends.is_some() => {}
            _ => record(events.entry(to(now)).or_default(), kind, &words),
        }
    }
    for (object, poses) in left {
        record(&mut out, OBJECT, &posed(object, &poses, (NONE, &[])));
    }
    if let Some((again, notes)) = &clip.ends {
        end = if *again { super::END_LOOP } else { HOLDS };
        for n in notes {
            record(events.entry(n.frame).or_default(), super::F_NOTE, &[n.object, n.event, n.param]);
        }
    }
    out.extend(events.remove(&0).unwrap_or_default());
    for frame in 1..clip.frames {
        record(&mut out, ccs::TOP, &[frame]);
        out.extend(events.remove(&frame).unwrap_or_default());
    }
    record(&mut out, ccs::TOP, &[end]);
    Ok(out)
}

fn record(out: &mut Vec<u32>, kind: u16, words: &[u32]) {
    out.extend([TAG | u32::from(kind), words.len() as u32]);
    out.extend_from_slice(words);
}

/// Frame `frame` of a clip of `from` in one of `to`: its first and its last
/// stay those.
pub fn stretched(frame: u32, from: u32, to: u32) -> u32 {
    let [last, new_last] = [from, to].map(|n| u64::from(n.saturating_sub(1)));
    match last {
        _ if from == to => frame,
        0 => 0,
        _ => ((u64::from(frame).min(last) * new_last + last / 2) / last) as u32,
    }
}

/// The controllers of a record, `widths` numbers each, with their keys at the
/// frames `to` makes of theirs. Of two that come to one frame the later goes.
fn stretch(words: &[u32], widths: &[usize], to: impl Fn(u32) -> u32) -> Result<Vec<u32>> {
    let Some((head, mut rest)) = words.split_first_chunk::<2>() else { return format_err("a record cut short") };
    let mut out = head.to_vec();
    for (i, &wide) in widths.iter().enumerate() {
        let kind = head[1] >> (3 * i) & 7;
        let count = if kind == KEYED { rest.first().map_or(0, |&n| n as usize) } else { 0 };
        let long = match kind {
            NONE => Some(0),
            CONST => Some(wide),
            KEYED => count.checked_mul(1 + wide).map(|n| n + 1),
            _ => None,
        };
        let Some((own, after)) = long.and_then(|n| rest.split_at_checked(n)) else {
            return format_err("a controller cut short, or of no known kind");
        };
        rest = after;
        if kind != KEYED {
            out.extend_from_slice(own);
            continue;
        }
        let mut keys: Vec<(u32, &[u32])> = Vec::with_capacity(count);
        for key in own[1..].chunks_exact(1 + wide) {
            let frame = to(key[0]);
            if keys.last().is_none_or(|k| k.0 < frame) {
                keys.push((frame, &key[1..]));
            }
        }
        out.push(keys.len() as u32);
        keys.into_iter().for_each(|(frame, value)| {
            out.push(frame);
            out.extend_from_slice(value);
        });
    }
    out.extend_from_slice(rest);
    Ok(out)
}

/// The transparency in a record of an object's: its kind and what there is of
/// it.
fn alpha(record: &[u32]) -> (u32, &[u32]) {
    let kind = |i: usize| record[1] >> (3 * i) & 7;
    let at = (0..3).fold(2, |at, i| match kind(i) {
        CONST => at + 3,
        KEYED => at + 1 + 4 * record[at] as usize,
        _ => at,
    });
    (kind(3), &record[at..])
}

/// The record of `object` with `poses`, and the transparency it had.
fn posed(object: u32, poses: &[Pose], alpha: (u32, &[u32])) -> Vec<u32> {
    let place: Vec<Vec3> = poses.iter().map(|p| p.pos).collect();
    let turn: Vec<Vec3> = poses.iter().map(|p| degrees(p.rot)).collect();
    let size: Vec<Vec3> = poses.iter().map(|p| p.scale).collect();
    let turns = !poses.iter().all(|p| p.rot.abs_diff_eq(poses[0].rot, STILL));
    let sized = size.iter().any(|s| !s.abs_diff_eq(Vec3::ONE, STILL));
    let mut out = vec![object, 0];
    let changes = |all: &[Vec3]| !all.iter().all(|v| v.abs_diff_eq(all[0], STILL));
    let kinds = [
        controller(&mut out, &place, changes(&place)),
        controller(&mut out, &turn, turns),
        if sized { controller(&mut out, &size, changes(&size)) } else { NONE },
        alpha.0,
    ];
    out[1] = kinds.iter().enumerate().map(|(i, kind)| kind << (3 * i)).sum();
    out.extend_from_slice(alpha.1);
    out
}

/// `values`, one a frame, as keys or, where they do not change, one for all.
fn controller(out: &mut Vec<u32>, values: &[Vec3], changes: bool) -> u32 {
    let bits = |v: &Vec3| v.to_array().map(f32::to_bits);
    if !changes {
        out.extend(bits(&values[0]));
        return CONST;
    }
    out.push(values.len() as u32);
    for (frame, v) in values.iter().enumerate() {
        out.push(frame as u32);
        out.extend(bits(v));
    }
    KEYED
}

/// The degrees about x, y and z a record says a turn by.
fn degrees(turn: Mat3) -> Vec3 {
    let (x, y, z) = Quat::from_mat3(&turn).normalize().to_euler(EulerRot::XYZ);
    Vec3::new(x, y, z).map(f32::to_degrees)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anim::Animation;
    use crate::scene::Scene;

    const NAMES: [&str; 6] = ["", "ANM_run0", "OBJ_t0", "OBJ_t0 head", "OBJ_xnote", "OBJ_t0 head"];

    /// A file of one clip of 5 frames with these records, and nothing else but
    /// what is to stay behind it: a word of object 2, and that 5 is there for 3.
    fn file(records: &[(u16, &[u32])]) -> Ccs {
        let text = |name: &str, long: usize| [name.as_bytes(), &vec![0; long - name.len()]].concat();
        let mut out = Vec::new();
        let mut chunk = |kind: u16, body: &[u8]| {
            put(&mut out, &[TAG | u32::from(kind), body.len() as u32 / 4]);
            out.extend_from_slice(body);
        };
        let bytes = |words: &[u32]| words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
        chunk(ccs::HEADER, &[text("CCSF", 4), text("test", 32), bytes(&[0x110, 1, 0])].concat());
        let names = NAMES.iter().flat_map(|n| text(n, 32)).collect::<Vec<u8>>();
        chunk(ccs::INDEX, &[bytes(&[1, NAMES.len() as u32]), text("test.max", 32), names].concat());
        let mut all = Vec::new();
        records.iter().for_each(|(kind, words)| record(&mut all, *kind, words));
        chunk(ccs::ANIME, &bytes(&[&[1, 5, all.len() as u32], &all[..]].concat()));
        chunk(ccs::OBJ, &bytes(&[2, 0, 0, 0]));
        chunk(ccs::EXT_OBJ, &bytes(&[5, 2, 3]));
        Ccs::parse(out).unwrap()
    }

    fn clip(c: &Ccs) -> (Anime, Animation) {
        let scene = Scene::read(c).unwrap();
        assert!(scene.parent.contains_key(&2), "what comes after the clip is lost");
        let anime = scene.animes[0].clone();
        let read = Animation::read(c, &scene, &anime).unwrap();
        (anime, read)
    }

    fn again(c: &Ccs, anime: Anime, clip: Clip) -> Result<Vec<u8>> {
        remade(c, &Scene::read(c).unwrap(), &[(anime, clip)])
    }

    fn game() -> Ccs {
        with_head(3)
    }

    /// The clip, in which object `head` is the head's.
    fn with_head(head: u32) -> Ccs {
        let f = f32::to_bits;
        let place = [f(1.0), f(2.0), f(3.0)];
        // Kept in place, turned over all of it, half seen at the end.
        let head = [&[head, CONST | KEYED << 3 | KEYED << 9], &place[..], &[2, 0, 0, 0, 0, 4, 0, 0, f(90.0)]].concat();
        let head = [&head[..], &[2, 0, f(1.0), 4, f(0.5)]].concat();
        let root = [&[2, CONST], &place[..]].concat();
        let top = |n: u32| (ccs::TOP, [n]);
        let tops = [0, 1, 2, 3, 4, super::super::END_LOOP].map(top);
        let note: &[u32] = &[4, 0x8005, 7];
        let mut all: Vec<(u16, &[u32])> = vec![(tops[0].0, &tops[0].1), (OBJECT, &root), (OBJECT, &head)];
        for t in &tops[1..] {
            all.push((t.0, &t.1));
            if t.1 == [3] {
                all.push((super::super::F_NOTE, note));
            }
        }
        file(&all)
    }

    fn turned(x: f32, y: f32, z: f32) -> Pose {
        let rot = Mat3::from_euler(EulerRot::XYZ, x, y, z);
        Pose { pos: Vec3::new(x, 10.0 * y, -z), rot, scale: Vec3::ONE, alpha: 1.0 }
    }

    /// A clip with nothing said anew is the game's, to the byte.
    #[test]
    fn a_clip_is_what_it_was() {
        let c = game();
        let (anime, _) = clip(&c);
        let same = again(&c, anime, Clip { frames: 5, ..Clip::default() }).unwrap();
        assert!(same == c.data);
    }

    /// The poses given are those the game's own arithmetic makes of the file;
    /// all else of the clip is as long as they are.
    #[test]
    fn a_clip_moves_as_it_is_told() {
        let c = game();
        let (anime, old) = clip(&c);
        let poses: Vec<Pose> = (0..9).map(|i| i as f32 * 0.4).map(|t| turned(t, -t / 3.0, 2.0 * t)).collect();
        let moved = [(2, poses.clone())].into();
        let new = again(&c, anime, Clip { frames: 9, moved, ends: None }).unwrap();
        let (_, new) = clip(&Ccs::parse(new).unwrap());
        assert_eq!((new.frames, new.looping, new.object), (9, true, old.object));
        for (i, want) in poses.iter().enumerate() {
            let is = new.tracks[0].at((i as u32) << 8);
            assert!(is.rot.abs_diff_eq(want.rot, 1e-3) && is.pos.abs_diff_eq(want.pos, 1e-4), "{i}: {is:?} {want:?}");
        }
        // The head turns the slower, and is as clear.
        for i in 0..5 {
            let (was, is) = (old.tracks[1].at(i << 8), new.tracks[1].at((2 * i) << 8));
            assert!(is.rot.abs_diff_eq(was.rot, 1e-3) && is.pos == was.pos, "{i}: {is:?} {was:?}");
            assert!((is.alpha - was.alpha).abs() < 1e-5);
        }
        assert_eq!(new.notes, [NoteRecord { frame: 6, ..old.notes[0] }]);
    }

    /// One that was not in the clip comes into it, and its end and its notes
    /// may be others; what is transparent stays so.
    #[test]
    fn a_clip_ends_as_it_is_told() {
        let c = game();
        let (anime, old) = clip(&c);
        let note = NoteRecord { frame: 1, object: 4, event: 2, param: 5 };
        let moved = [
            (3, vec![turned(0.1, 0.2, 0.3); 5]),
            (4, vec![Pose { scale: Vec3::splat(2.0), ..turned(0.0, 0.0, 0.0) }; 5]),
        ];
        let new = Clip { frames: 5, moved: moved.into(), ends: Some((false, vec![note])) };
        let (_, new) = clip(&Ccs::parse(again(&c, anime, new).unwrap()).unwrap());
        assert!(!new.looping && new.notes == [note]);
        assert_eq!(new.tracks.iter().map(|t| t.object).collect::<Vec<_>>(), [2, 3, 4]);
        assert!(!new.tracks[1].at(0).rot.abs_diff_eq(old.tracks[1].at(0).rot, 0.1));
        assert_eq!(new.tracks[1].at(4 << 8).alpha, 0.5);
        assert_eq!(new.tracks[2].at(0).scale, Vec3::splat(2.0));
        // A pose for each frame, no more and no fewer.
        let (anime, _) = clip(&c);
        let short = Clip { frames: 5, moved: [(2, vec![turned(0.0, 0.0, 0.0); 4])].into(), ends: None };
        assert!(again(&c, anime, short).is_err());
    }

    /// The game's clips name objects of their own, each there for a bone: what
    /// is said of the bone is in its record, and in no second one.
    #[test]
    fn who_is_there_for_a_bone_moves_as_it_is_told() {
        let c = with_head(5);
        let (anime, old) = clip(&c);
        assert_eq!((old.tracks[1].object, old.tracks[1].target), (5, 3));
        let new = Clip { frames: 5, moved: [(3, vec![turned(0.1, 0.2, 0.3); 5])].into(), ends: None };
        let (_, new) = clip(&Ccs::parse(again(&c, anime, new).unwrap()).unwrap());
        assert_eq!(new.tracks.iter().map(|t| (t.object, t.target)).collect::<Vec<_>>(), [(2, 2), (5, 3)]);
        assert!(new.tracks[1].at(0).rot.abs_diff_eq(turned(0.1, 0.2, 0.3).rot, 1e-3));
    }

    #[test]
    fn a_frame_goes_with_its_clip() {
        assert_eq!([0, 5, 10, 20].map(|f| stretched(f, 21, 41)), [0, 10, 20, 40]);
        assert_eq!([0, 1, 20].map(|f| stretched(f, 21, 21)), [0, 1, 20]);
        assert_eq!([0, 3, 20].map(|f| stretched(f, 21, 2)), [0, 0, 1]);
        assert_eq!(stretched(4, 1, 9), 0);
    }
}
