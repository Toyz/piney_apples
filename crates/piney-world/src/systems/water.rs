//! A town's water: `waterAnm[0..2]`, three copies of one animation each
//! stepped once after `SetAnm`; water 0 drawn through the picture behind it
//! (`waterUVModifi2`, [`WaterZero`]), 1 and 2 with the scroll `ccAnm::SetUV`
//! gives them, which steps by its [`WaterSpec`] and carries in the statics
//! (docs/engine/town02.md).

use piney_data::keyed::Keyed;
use std::rc::Rc;

use piney_data::{Error, Result};
use piney_desktop::assets::SceneFile;

use super::scrolls::Wrap;
use super::{BuildCx, DrawCx, Hook, Kind, MapSystem, Others, Piece, Request, StepCx};
use crate::chara::pose::Play;
use crate::draw::{self, OBJ_LAYER};
use crate::ee::{self, F, ONE, V4};
use crate::town::{WaterZero, water_rows};

/// A town's water scroll: its step a frame and how it wraps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WaterSpec {
    pub step: F,
    pub wrap: Wrap,
}

impl WaterSpec {
    pub fn step(self, u: F) -> F {
        self.wrap.step(u, self.step)
    }
}

/// The scene file the water's animation is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WaterFile {
    /// The town's own.
    Area,
    /// A file of its own (Mac Anu's `wat1`).
    Own(#[serde(with = "piney_data::keyed::name")] piney_data::keyed::Name),
}

/// What a town's water is made of and how its `Draw` steps it.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct WaterDef {
    pub file: WaterFile,
    /// `wateranmname[0]` and the model water 0 draws.
    #[serde(with = "piney_data::keyed::name")]
    pub anim: piney_data::keyed::Name,
    #[serde(with = "piney_data::keyed::name")]
    pub model: piney_data::keyed::Name,
    /// `waterUVModifi2`'s reach.
    pub reach: F,
    /// Its root's place (`SetMatrix_PosRotZYX`, no turn).
    pub root: V4,
    pub spec: WaterSpec,
    /// Its scroll's static in the executable.
    pub slot: piney_desktop::ExeScroll,
    /// The waters `Draw` steps and draws, in its order.
    #[serde(with = "piney_data::keyed::wired")]
    pub drawn: &'static [usize],
    /// The layer of waters 1 and 2 (water 0's is objLayer).
    pub layer: i16,
    /// Whether `Draw` copies the picture into water 0's texture after it
    /// (`MakePacketDrawBuffTrans` on objLayer).
    pub copy: bool,
}

/// The water as the last `Draw` left it.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Water {
    def: &'static WaterDef,
    file: Keyed<SceneFile>,
    /// `waterAnm[0..2]`.
    plays: [Play; 3],
    /// What the last draw passed `ccAnm::SetUV`: `vftoi12` of the scroll
    /// (`u$1841`, `u$1777`, `u$1875`, statics of the executable the carry
    /// holds).
    pub uv: u16,
    /// Water 0's texture coordinates and texture.
    pub zero: WaterZero,
}

impl Water {
    pub fn new(def: &'static WaterDef, cx: &mut BuildCx) -> Result<Water> {
        let file = match def.file {
            WaterFile::Area => cx.file.clone(),
            WaterFile::Own(stem) => SceneFile::read(cx.archive, stem)?,
        };
        let play = Play::new(&file, def.anim).ok_or_else(|| Error::NotFound(def.anim.into()))?;
        let mut plays = [play.clone(), play.clone(), play];
        for p in &mut plays {
            // SetMatrix_PosRotZYX, then one _AnimateForward.
            p.forward(&file);
        }
        let zero = WaterZero::new(&file, def.model, def.reach)?;
        Ok(Water { def, file, plays, uv: 0, zero })
    }

    /// `waterAnm[k]`'s animation time.
    pub fn time(&self, k: usize) -> u32 {
        self.plays[k].time
    }

    /// The root: `SetMatrix_PosRotZYX(root, 0)`.
    pub fn root(&self) -> [V4; 4] {
        piney_data::vu0::pos_rot_zyx(self.def.root, [0; 4])
    }
}

impl MapSystem for Water {
    /// `ccAnm::SetUV` of `vftoi12(u)` into water 1's U and water 2's V;
    /// `waterUVModifi2` of water 0 (its UVs, for the draw); the drawn ones
    /// stepped; the copy; the scroll stepped.
    fn step(&mut self, hook: Hook, cx: &mut StepCx, _: &mut Others) {
        if hook != Hook::Draw {
            return;
        }
        let slot = self.def.slot;
        self.uv = ee::vftoi12(cx.carried.statics.lanes(slot)[0]);
        let (volume, eye) = (cx.core.hits.volume, cx.view.eye());
        self.zero.modify(volume, &self.root(), [0, 0, 0, ONE], eye, cx.view.world_screen);
        for &k in self.def.drawn {
            self.plays[k].forward(&self.file);
            cx.put(Kind::Water, Piece::Anim(k));
        }
        if self.def.copy {
            cx.put(Kind::Water, Piece::Copy);
        }
        let u = &mut cx.carried.statics.lanes_mut(slot)[0];
        *u = self.def.spec.step(*u);
    }

    fn draw<'a>(&'a self, piece: Piece, _: &DrawCx<'a>) -> Option<Request<'a>> {
        let Piece::Anim(k) = piece else { return None };
        let (file, play, root) = (&*self.file, &self.plays[k], piney_data::vu0::to_mat4(&self.root()));
        let fog = draw::Fogging::None;
        Some(match k {
            // Water 0: the picture so far as its texture, at the UVs
            // waterUVModifi2 wrote.
            0 => {
                let edit = Some((self.zero.model.object, self.zero.edits()));
                Request::Anim { file, play, root, layer: OBJ_LAYER, rows: None, fog, edit }
            }
            k => {
                let rows = Some(water_rows(file, k, self.uv));
                Request::Anim { file, play, root, layer: self.def.layer, rows, fog, edit: None }
            }
        })
    }
}
