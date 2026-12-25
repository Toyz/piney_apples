//! The scrolls a map's `Draw` steps each frame and writes into its
//! materials' texture offsets: a town's `DrawBG` statics, a story map's
//! `EA_moveTex` rows (`MoveTexture`), the arena's, the disc's, a field's
//! (with its turns) and a lake's `DrawBG` statics. Each lane is stepped and
//! wrapped ([`Wrap`]); the materials take `vftoi12` of a lane less their
//! crop (docs/engine/root-towns.md, docs/engine/evarea.md,
//! docs/engine/field.md).

use std::collections::HashMap;

use piney_data::Result;
use piney_data::volume::Revision;
#[cfg(doc)]
use piney_desktop::ExeStatics;
use piney_desktop::assets::SceneFile;
use piney_desktop::{ExeScroll, MoveTexTable};

use super::{BuildCx, Hook, MapSystem, Others, StepCx};
use crate::ee::{self, F, ONE};

/// How a scroll comes back once a step takes it past its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Wrap {
    /// Above 1, back to 0 (`DrawBG`'s scrolls, `MoveTexture`).
    Past,
    /// At 1 or above, back to 0 (Dun Loireag's and Carmina Gadelica's water).
    AtOrPast,
    /// Above 1, less 1 (Mac Anu's water, the arena's sky).
    Less,
    /// Down by the step; below 0, back to 1 (the disc's sky).
    Under,
    /// Down by the step; below 0, on by 1 (a hacked field's sky).
    Below,
}

impl Wrap {
    /// `u` stepped by `step`, wrapped.
    pub fn step(self, u: F, step: F) -> F {
        match self {
            Wrap::Under => {
                let u = ee::sub(u, step);
                return if ee::lt(u, 0) { ONE } else { u };
            }
            Wrap::Below => {
                let u = ee::sub(u, step);
                return if ee::lt(u, 0) { ee::add(u, ONE) } else { u };
            }
            _ => {}
        }
        let u = ee::add(u, step);
        match self {
            Wrap::Past if !ee::le(u, ONE) => 0,
            Wrap::AtOrPast if !ee::lt(u, ONE) => 0,
            Wrap::Less if !ee::le(u, ONE) => ee::sub(u, ONE),
            _ => u,
        }
    }
}

/// Whether a material takes its lanes as the step leaves them or as it
/// found them (`EVENTAREAB0::DrawBG` and `WORLD::DrawBG` write the sky's,
/// then step).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Shown {
    After,
    Before,
}

/// Where the lanes live between visits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Home {
    /// Statics of the executable.
    Exe(ExeScroll),
    /// A gcmn `EA_moveTex` table, a row's (u, v) two lanes.
    MoveTex(MoveTexTable),
}

/// Which materials a [`MatScroll`] offsets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mat {
    /// The material of that name.
    Named(#[serde(with = "piney_data::keyed::name")] piney_data::keyed::Name),
    /// `WORLD::DrawBG`'s: the background row's sky material (`BgMatName`,
    /// `BgMatName2` hacked).
    Sky,
    /// `WORLD::DrawBG`'s `ccModel::SetUV(u, 0, 0, 2)`: the materials of the
    /// aurora clump's first object's model.
    Aurora,
}

/// A material the scrolls offset: its U by one lane, its V by one (None
/// leaves that offset 0), and when it takes them.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct MatScroll {
    pub mat: Mat,
    pub u: Option<usize>,
    pub v: Option<usize>,
    pub shown: Shown,
}

impl MatScroll {
    /// U by lane `lane`.
    pub const fn u(mat: &'static str, lane: usize) -> MatScroll {
        MatScroll { mat: Mat::Named(mat), u: Some(lane), v: None, shown: Shown::After }
    }

    /// V by lane `lane`.
    pub const fn v(mat: &'static str, lane: usize) -> MatScroll {
        MatScroll { mat: Mat::Named(mat), u: None, v: Some(lane), shown: Shown::After }
    }

    /// U and V by the same lane.
    pub const fn uv(mat: &'static str, lane: usize) -> MatScroll {
        MatScroll { mat: Mat::Named(mat), u: Some(lane), v: Some(lane), shown: Shown::After }
    }

    /// `MOVETEX` row `row` of a table: U by its lane `2 row`, V by `2 row + 1`.
    pub const fn move_tex(mat: &'static str, row: usize) -> MatScroll {
        MatScroll { mat: Mat::Named(mat), u: Some(2 * row), v: Some(2 * row + 1), shown: Shown::After }
    }

    /// Taking the lanes as the step found them.
    pub const fn before(self) -> MatScroll {
        MatScroll { shown: Shown::Before, ..self }
    }
}

/// `WORLD::DrawBG`'s turns of its layers (`rot2$4526.z`, `rot3$4527.z`,
/// statics of the executable beside its scroll, [`ExeStatics::scroll_mut`]):
/// the first up by `step`, past `max` to `-max`, the second down by it,
/// below `-max` to `max`. Only the hacked drawing steps them (`stepped`);
/// the sky's clumps turn by them either way.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Turns {
    pub step: F,
    pub max: F,
    pub stepped: bool,
}

/// A static with a first-use guard: the first step sets the lanes to
/// `value` and the flag, a static of its own ([`ExeStatics::scroll_mut`]).
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct First {
    pub value: F,
}

/// A map's scrolls: each lane's step a frame, how it wraps, where it lives
/// and what its first use sets, the materials, and a field's turns.
#[derive(Clone, Copy, Debug)]
pub struct ScrollsDef {
    pub steps: &'static [F],
    pub wrap: Wrap,
    pub home: Option<Home>,
    pub first: Option<First>,
    pub mats: &'static [MatScroll],
    pub turns: Option<Turns>,
    /// The first program that scrolls the map at all.
    pub since: Revision,
}

impl Turns {
    /// One frame's turn of `rot2.z` and `rot3.z`.
    fn turn(self, [r2, r3]: &mut [F; 2]) {
        *r2 = ee::add(*r2, self.step);
        if !ee::le(*r2, self.max) {
            *r2 = ee::neg(self.max);
        }
        *r3 = ee::sub(*r3, self.step);
        if ee::lt(*r3, ee::neg(self.max)) {
            *r3 = self.max;
        }
    }
}

impl ScrollsDef {
    /// One frame's step of `lanes`: the first use's value where the flag
    /// is clear, the lanes as found into `before`, then each stepped and
    /// wrapped.
    fn step(&self, lanes: &mut [F], used: Option<&mut bool>, before: &mut Vec<F>) {
        if let (Some(f), Some(used)) = (self.first, used)
            && !*used
        {
            lanes.fill(f.value);
            *used = true;
        }
        before.clear();
        before.extend_from_slice(lanes);
        for (x, &step) in lanes.iter_mut().zip(self.steps) {
            *x = self.wrap.step(*x, step);
        }
    }

    /// A town's `DrawBG`: the executable's statics `k`, each above 1 back
    /// to 0.
    pub const fn statics(steps: &'static [F], k: ExeScroll, mats: &'static [MatScroll]) -> ScrollsDef {
        let home = Some(Home::Exe(k));
        ScrollsDef { steps, wrap: Wrap::Past, home, first: None, mats, turns: None, since: Revision::InfJp }
    }

    /// A story map's `EA_moveTex` table `t`, gcmn's: each `MOVETEX`'s
    /// (u_step, v_step) in `steps`.
    pub const fn move_tex(steps: &'static [F], t: MoveTexTable, mats: &'static [MatScroll]) -> ScrollsDef {
        let home = Some(Home::MoveTex(t));
        ScrollsDef { steps, wrap: Wrap::Past, home, first: None, mats, turns: None, since: Revision::InfJp }
    }
}

/// The scrolls as the last step left them: the lanes where they live
/// (the carry's for a scroll with a home, else its own), and for the
/// materials the lanes as the step left them and as it found them.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Scrolls {
    #[serde(with = "piney_data::keyed::fixed")]
    def: &'static ScrollsDef,
    pub v: Vec<F>,
    /// The lanes as the last step found them.
    pub before: Vec<F>,
    /// Each material's names as the file has them; none where nothing
    /// scrolls.
    mats: Vec<Vec<String>>,
}

impl Scrolls {
    pub fn new(def: &'static ScrollsDef, cx: &mut BuildCx) -> Result<Scrolls> {
        let v = vec![0; def.steps.len()];
        let mats = match cx.volume.revision() >= def.since {
            true => def.mats.iter().map(|m| mat_names(m.mat, cx)).collect(),
            false => Vec::new(),
        };
        Ok(Scrolls { def, before: v.clone(), v, mats })
    }

    /// `vftoi12` of lane `k` as the last step left it.
    pub fn uv(&self, k: usize) -> u16 {
        ee::vftoi12(self.v[k])
    }
}

/// The names `mat` stands for in the file: its own, or a field's sky's or
/// aurora's (none outside a field, or where the row has none).
fn mat_names(mat: Mat, cx: &BuildCx) -> Vec<String> {
    let background = || cx.field.and_then(|f| f.field).map(|f| &f.scene.background);
    match mat {
        Mat::Named(name) => vec![cx.name(name).into_owned()],
        Mat::Sky => background().and_then(|b| b.sky_material).map(String::from).into_iter().collect(),
        Mat::Aurora => {
            let file = &**cx.file;
            let first = background()
                .and_then(|b| b.aurora)
                .and_then(|a| file.ccs.find_object(a))
                .and_then(|o| file.scene.clumps.iter().find(|(c, _)| *c == o))
                .and_then(|(_, nodes)| nodes.first().copied());
            let Some(first) = first else { return Vec::new() };
            let mut mats: Vec<u32> = (file.scene.model_owner.iter())
                .filter(|(_, o)| **o == first)
                .filter_map(|(m, _)| file.models.get(m))
                .flat_map(|i| i.mmats.iter().filter_map(|m| m.material))
                .collect();
            mats.sort_unstable();
            mats.dedup();
            mats.iter().filter_map(|&m| file.ccs.object_name(m)).map(String::from).collect()
        }
    }
}

impl MapSystem for Scrolls {
    fn step(&mut self, hook: Hook, cx: &mut StepCx, _: &mut Others) {
        if hook != Hook::Draw {
            return;
        }
        let def = self.def;
        if cx.core.hits.volume.revision() < def.since {
            return;
        }
        match def.home {
            Some(Home::Exe(k)) => {
                let s = cx.carried.statics.scroll_mut(k);
                if let (Some(t), Some(turns)) = (def.turns.filter(|t| t.stepped), s.turns) {
                    t.turn(turns);
                }
                def.step(s.lanes, s.used, &mut self.before);
                self.v.copy_from_slice(s.lanes);
            }
            Some(Home::MoveTex(t)) => {
                let lanes = cx.carried.move_tex.rows_mut(t).as_flattened_mut();
                def.step(lanes, None, &mut self.before);
                self.v.copy_from_slice(lanes);
            }
            None => def.step(&mut self.v, None, &mut self.before),
        }
    }

    /// Each material's offsets: `vftoi12` of its lanes, as it takes them,
    /// less its crop.
    fn rows(&self, file: &SceneFile, out: &mut HashMap<u32, [u8; 2]>) {
        for (m, names) in self.def.mats.iter().zip(&self.mats) {
            let lanes = if m.shown == Shown::Before { &self.before } else { &self.v };
            let uv = |k: usize| ee::vftoi12(lanes[k]);
            for name in names {
                let Some(mat) = file.ccs.find_object(name) else { continue };
                let Some(info) = file.scene.materials.get(&mat) else { continue };
                let off = |lane: Option<usize>, crop: u16| lane.map_or(0, |k| uv(k).wrapping_sub(crop));
                out.insert(mat, [(off(m.u, info.crop_u) >> 4) as u8, (off(m.v, info.crop_v) >> 4) as u8]);
            }
        }
    }
}
