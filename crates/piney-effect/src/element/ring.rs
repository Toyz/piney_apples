//! `ccRingElement` (gcmn effect2.cpp, ctor 0x004fbbe0, Draw 0x004fbf00): a
//! ring clump of particle.ccs, re-coloured by mode, that grows by `Spoint`
//! and fades by `Tpoint` each frame; `effSummonRingElement` (gcmn 0x004ffe20)
//! starts one in the element manager. Every spell family's shock rings are
//! these. See docs/engine/effects.md ("The element manager and the
//! elements").

use piney_data::names;
use piney_data::vu0;

use crate::Cx;
use crate::draw::DrawRec;
use crate::ee::{self, F, ONE, V4};
use crate::effect::EFFECT_LAYER;
use crate::element::{Base, Element};
use crate::files::ObjRef;

/// `ccRingElement` (0x200 bytes).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RingElement {
    pub base: Base,
    /// +0x190 `Pos`, +0x1a0 `Rot`, +0x1b0 `Scale`, +0x1c0 `Spoint`.
    pub pos: V4,
    pub rot: V4,
    pub scale: V4,
    pub spoint: V4,
    /// +0x1d0 `CMPSTR`, +0x1d4 `CLUTSTR`, +0x1d8 `CLUT`: `SetModel`'s names.
    #[serde(with = "piney_data::keyed::name_opt")]
    pub cmp_str: Option<piney_data::keyed::Name>,
    #[serde(with = "piney_data::keyed::name_opt")]
    pub clut_str: Option<piney_data::keyed::Name>,
    #[serde(with = "piney_data::keyed::name_opt")]
    pub clut_name: Option<piney_data::keyed::Name>,
    /// +0x1dc `EnyFlg`, +0x1e0 `Flg`, +0x1e8 `Transparency`, +0x1ec
    /// `Tpoint`.
    pub eny_flg: u8,
    pub flg: i32,
    pub transparency: F,
    pub tpoint: F,
    /// +0x1f4 `EffCmp`, with its CLUT swap (from, to: the objects of
    /// particle.ccs).
    pub eff_cmp: Option<ObjRef>,
    pub clut: Option<(u32, u32)>,
    /// The clump's transparency as last set (`ccClump::Init` leaves 1).
    pub drawn_alpha: F,
}

/// `SetModel(Mode)` (gcmn 0x004fb3f0): the clump, the CLUT it becomes, the
/// CLUT it replaces.
pub fn set_model(mode: i32) -> (Option<&'static str>, Option<&'static str>, Option<&'static str>) {
    const C30: [&str; 7] = [
        names::CLT_X030,
        names::CLT_X030C1,
        names::CLT_X030C2,
        names::CLT_X030C3,
        names::CLT_X030C4,
        names::CLT_X030C5,
        names::CLT_X030C6,
    ];
    const C31: [&str; 7] = [
        names::CLT_X031,
        names::CLT_X031C1,
        names::CLT_X031C2,
        names::CLT_X031C3,
        names::CLT_X031C4,
        names::CLT_X031C5,
        names::CLT_X031C6,
    ];
    const C33: [&str; 7] = [
        names::CLT_X033,
        names::CLT_X033C1,
        names::CLT_X033C2,
        names::CLT_X033C3,
        names::CLT_X033C4,
        names::CLT_X033C5,
        names::CLT_X033C6,
    ];
    const C37: [&str; 7] = [
        names::CLT_X037,
        names::CLT_X037C1,
        names::CLT_X037C2,
        names::CLT_X037C3,
        names::CLT_X037C4,
        names::CLT_X037C5,
        names::CLT_X037C6,
    ];
    const C03: [&str; 7] = [
        names::CLT_X003,
        names::CLT_X003C1,
        names::CLT_X003C2,
        names::CLT_X003C3,
        names::CLT_X003C4,
        names::CLT_X003C5,
        names::CLT_X003C6,
    ];
    let (cmp, tbl, k): (&'static str, &[&'static str; 7], i32) = match mode {
        32 => (names::CMP_X030, &C30, 0),
        33 => (names::CMP_X031, &C31, 0),
        34 => return (Some(names::CMP_X032), None, None),
        35 => (names::CMP_X033, &C33, 0),
        42 => (names::CMP_X037, &C37, 0),
        43 => (names::CMP_X038, &C03, 0),
        161..=167 => (names::CMP_X030, &C30, mode - 161),
        168..=174 => (names::CMP_X031, &C31, mode - 168),
        175..=181 => (names::CMP_X033, &C33, mode - 175),
        190..=196 => (names::CMP_X037, &C37, mode - 190),
        197..=203 => (names::CMP_X038, &C03, mode - 197),
        _ => return (None, None, None),
    };
    (Some(cmp), Some(tbl[k as usize]), Some(tbl[0]))
}

impl RingElement {
    /// `new ccRingElement(VP, VR, VS, Mode)` (gcmn 0x004fbbe0).
    pub fn new(cx: &Cx, vp: V4, vr: V4, vs: V4, mode: i32) -> RingElement {
        let (cmp_str, clut_str, clut_name) = set_model(mode);
        let find = |n: Option<&str>| n.and_then(|n| cx.assets.find("particle", n));
        let eff_cmp = find(cmp_str);
        let clut = if clut_str.is_some() {
            find(clut_name).zip(find(clut_str)).map(|(f, t)| (f.object, t.object))
        } else {
            None
        };
        RingElement {
            base: Base::default(),
            pos: vp,
            rot: vr,
            scale: vs,
            spoint: [0x3f00_0000; 4],
            cmp_str,
            clut_str,
            clut_name,
            eny_flg: 0,
            flg: 0,
            transparency: ONE,
            tpoint: 0x3d4c_cccd,
            eff_cmp,
            clut,
            drawn_alpha: ONE,
        }
    }

    /// `ccDrawElement::Main` (gcmn 0x004ea670), then `Draw` (0x004fbf00).
    pub fn main(&mut self, cx: &mut Cx) {
        let life = self.base.life;
        if life >= 0 {
            self.base.life = life - 1;
            if life == 0 {
                self.base.del_flag = 1;
            }
        }
        if self.eny_flg != 0 {
            let t = self.transparency;
            self.scale = ee::vadd(self.scale, self.spoint);
            self.drawn_alpha = t;
            let t = ee::sub(t, self.tpoint);
            if ee::lt(t, 0) {
                self.base.del_flag = 1;
            }
            self.transparency = t;
        }
        let matrix = vu0::pos_rot_xyz_scale(self.pos, self.rot, self.scale);
        if let Some(obj) = self.eff_cmp {
            cx.draws.push(DrawRec::Clump {
                obj,
                matrix,
                alpha: self.drawn_alpha,
                layer: EFFECT_LAYER,
                clut: self.clut,
                fog: cx.first(),
            });
        }
    }
}

/// `effSummonRingElement(pos, dirc, type)` (gcmn 0x004ffe20).
pub fn eff_summon_ring_element(cx: &mut Cx, pos: V4, dirc: V4, ty: i32) -> Option<usize> {
    let mut r = RingElement::new(cx, pos, dirc, [ONE; 4], ty);
    r.eny_flg = 1;
    cx.spells.elements.add(Element::Ring(Box::new(r)))
}
