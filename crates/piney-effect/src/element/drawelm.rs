//! GCMN.PRG's drawn elements (effect2.cpp): `ccDrawElement` (`Main`
//! 0x004ea670) and the models the spell elements move about - the fire ball
//! `ccFireElement`, the rock `ccRockElement`, the dark ball `ccDarkElement`,
//! the ice `ccIceElement`, the lightning `ccThunderElement` and the rest -
//! and the explosion `ccExplodeElement` that `effExplode3` puts in the
//! element manager. Their constructors and draws are in
//! docs/engine/effects.md ("The element manager and the elements").

use piney_data::names;
use piney_data::volume::Volume;
use piney_data::vu0;
use piney_world::chara::pose::Play;

use crate::draw::DrawRec;
use crate::ee::{self, F, HALF_PI, NEG_HALF_PI, ONE, PI, V4, VF0};
use crate::eff::Eff;
use crate::effect::EFFECT_LAYER;
use crate::element::{Base, Element};
use crate::files::ObjRef;
use crate::particle::{FfParam, GenParam, GenRef};
use crate::spell::attr;
use crate::{Cx, space, spell::pfx};

/// The drawn elements' tables (gcmn), names read from the executable.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DrawTables {
    /// `ccRockElement`'s clumps (0x005ed6b0), `ccIceElement`'s
    /// (0x005ed6c0).
    pub rock: [String; 4],
    pub ice: [String; 9],
    /// `ccBlantchElement`'s branches (0x005ed710).
    pub blantch: [String; 4],
    /// `ccExplodeElement`'s objects (0x005ed720), their palettes
    /// (0x005ed730), the palettes' suffixes by element (0x006ac540, 8
    /// apart: fire, water, thunder, wind, dark, soil).
    pub subst: [String; 4],
    pub clut: [String; 4],
    pub suffix: [String; 6],
    /// `effExplode3`'s kinds (0x005ed7c0): the element of each.
    pub kinds: [i32; 6],
    /// The trails of Vol. 1 of Japan's fires (`effElementGeneratorTbl` row 1,
    /// `effElementFFTbl` row 6) and plasma balls (3, 10).
    pub fire_trail: (GenParam, FfParam),
    pub plasma_trail: (GenParam, FfParam),
}

impl DrawTables {
    /// The volume's (`tables::effect`).
    pub fn read(volume: Volume) -> DrawTables {
        let t = piney_data::tables::effect::of(volume);
        use crate::spell::{first, strings};
        let trail = |row, ff| {
            let param = GenParam::other(t.element_generators, t.element_generators_va, row);
            (param, FfParam::row(t.element_ffs, t.element_ffs_va, ff))
        };
        DrawTables {
            rock: strings(t.draw_rock),
            ice: strings(t.draw_ice),
            blantch: strings(t.draw_blantch),
            subst: strings(t.draw_subst),
            clut: strings(t.draw_clut),
            suffix: strings(t.draw_suffix),
            kinds: first(t.draw_kinds),
            fire_trail: trail(1, 6),
            plasma_trail: trail(3, 10),
        }
    }
}

/// A `ccAnm` an element owns: its object and playback.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AnmObj {
    pub obj: ObjRef,
    pub play: Play,
    /// Its objects' CLUT swaps (from, to), as [`AnmObj::change_clut`]
    /// made them.
    pub clut: Vec<(u32, u32)>,
    /// Its objects' fog bit: on from `ccObj::Init`, off after
    /// [`AnmObj::fog_off`].
    pub fog: bool,
}

impl AnmObj {
    /// `new ccAnm`, `SetAnm(GetCCSAdrs(file), name, 0)`.
    pub fn new(cx: &Cx, file: &str, name: &str) -> Option<AnmObj> {
        let obj = cx.assets.find(file, name)?;
        let play = Play::new(&cx.assets.files[obj.file], name)?;
        Some(AnmObj { obj, play, clut: Vec::new(), fog: true })
    }

    /// `ccAnm::SetFogSw(0)`.
    pub fn fog_off(mut self, cx: &Cx) -> AnmObj {
        self.fog = cx.first();
        self
    }

    /// For each (object, CLUT) pair: `GetSubstAdrsF(object)`,
    /// `Duplicate`, `ChangeClut(GetChunkAdrsF(CLUT), 0)`. The object's
    /// own palette is the one named as the CLUT is less its suffix
    /// (`CLT_x048` for `CLT_x048c1`, the object `OBJ_x048`'s).
    pub fn change_clut(&mut self, cx: &Cx, subst: &[(String, String)]) {
        let ccs = &cx.assets.files[self.obj.file].ccs;
        for (object, to) in subst {
            let from = format!("CLT_{}", object.trim_start_matches("OBJ_"));
            if let (Some(f), Some(t)) = (ccs.find_object(&from), ccs.find_object(to)) {
                self.clut.push((f, t));
            }
        }
    }

    /// `_AnimateForward(frameSpd)` when it plays: true at its end.
    pub(crate) fn forward(&mut self, cx: &Cx) -> bool {
        self.play.forward(&cx.assets.files[self.obj.file])
    }

    /// `SetAnm` of the same animation again: from its start.
    pub(crate) fn restart(&mut self) {
        self.play.time = 0;
        self.play.posed = 0;
        self.play.frame_spd = 256;
    }

    pub(crate) fn draw(&self, cx: &mut Cx, matrix: vu0::M4, alpha: F) {
        let clut = self.clut.clone();
        cx.draws.push(DrawRec::Anm {
            obj: self.obj,
            play: self.play.clone(),
            matrix,
            alpha,
            layer: EFFECT_LAYER,
            clut,
            fog: self.fog,
        });
    }
}

/// The clump `name` of particle.ccs (`GetChunkAdrsF`, `ccClump::Init`).
pub fn particle_clump(cx: &Cx, name: &str) -> Option<ObjRef> {
    cx.assets.find("particle", name)
}

/// A clump's `Draw`; `fog` its objects' fog bit (`ccObj::Init`'s on, or
/// as the owner's `SetFogSw` left it).
pub(crate) fn draw_clump(cx: &mut Cx, obj: Option<ObjRef>, matrix: vu0::M4, alpha: F, fog: bool) {
    draw_clump_clut(cx, obj, matrix, alpha, None, fog);
}

/// A clump with its palette swapped (from, to).
pub(crate) fn draw_clump_clut(
    cx: &mut Cx,
    obj: Option<ObjRef>,
    matrix: vu0::M4,
    alpha: F,
    clut: Option<(u32, u32)>,
    fog: bool,
) {
    if let Some(obj) = obj {
        cx.draws.push(DrawRec::Clump { obj, matrix, alpha, layer: EFFECT_LAYER, clut, fog });
    }
}

/// `new ccEff`, `Init(GetChunkAdrsF("particle", name), 1)`.
fn new_eff(cx: &Cx, name: &str) -> Option<Box<Eff>> {
    let o = cx.assets.find("particle", name)?;
    let (j, c) = cx.assets.eff_chunk(o)?;
    Some(Box::new(Eff::init(o.file, j, c, true, &cx.assets.alpha_blend)))
}

/// [`new_eff`], then PRIM's fog bit (0x20) off, as the summons' sprites set
/// theirs up.
pub(crate) fn particle_eff(cx: &Cx, name: &str) -> Option<Box<Eff>> {
    let mut e = new_eff(cx, name)?;
    e.prim &= !0x20;
    Some(e)
}

/// [`particle_eff`] of a summons' bubble, star or rising spark, which Vol. 1
/// of Japan leaves in the fog.
pub(crate) fn summons_eff(cx: &Cx, name: &str) -> Option<Box<Eff>> {
    if cx.first() { new_eff(cx, name) } else { particle_eff(cx, name) }
}

/// A generator of Vol. 1 of Japan's elements that trails its owner.
fn trail(cx: &mut Cx, (param, ff): (GenParam, FfParam), tex: Option<i16>) -> Option<GenRef> {
    Some(pfx::start_param(cx, param, [Some(ff), None, None, None], |g| {
        g.sync_pos_type = false;
        if let Some(tex) = tex {
            g.p_tex_mod = tex;
        }
    }))
}

/// A fire's two trails there, the second of texture 31.
fn fire_trails(cx: &mut Cx) -> [Option<GenRef>; 2] {
    if !cx.first() {
        return [None; 2];
    }
    let row = cx.spells.data.draw.fire_trail;
    [trail(cx, row, None), trail(cx, row, Some(31))]
}

/// `ccEff::Draw(pos, pat)` (main 0x0013bcb0's caller): `pos` into the
/// sprite, then drawn.
pub(crate) fn draw_eff_at(cx: &mut Cx, eff: &mut Eff, pos: V4, pat: u16) {
    eff.pos[0] = pos[0];
    eff.pos[1] = pos[1];
    eff.pos[2] = pos[2];
    cx.draws.push(DrawRec::Eff { eff: Box::new(eff.clone()), pat, layer: EFFECT_LAYER });
}

/// The unit matrix with `s` on its diagonal.
fn scale_matrix(s: V4) -> vu0::M4 {
    let mut m = vu0::UNIT;
    m[0][0] = s[0];
    m[1][1] = s[1];
    m[2][2] = s[2];
    m
}

/// An angle on by `d`, wrapped to (-pi, pi] once past pi.
fn turn(a: F, d: F) -> F {
    ee::wrap_hi(ee::add(a, d))
}

/// What a drawn element draws.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum DrawKind {
    /// +0x190 `m_anmFire`, +0x194 `m_cmpKasa`, +0x198 `m_kasaRot`, +0x19c
    /// `m_syncSW` (1), +0x1a0 `m_count`; on Vol. 1 of Japan +0x1a4
    /// `m_gp[2]`, its trails.
    Fire {
        anm: Option<AnmObj>,
        kasa: Option<ObjRef>,
        kasa_rot: F,
        sync_sw: i32,
        count: i32,
        gp: [Option<GenRef>; 2],
    },
    /// +0x190 the clump.
    Rock {
        cmp: Option<ObjRef>,
    },
    Dark {
        cmp: Option<ObjRef>,
    },
    Ice {
        cmp: Option<ObjRef>,
    },
    /// +0x190 `m_bow`, +0x1a0 `m_connection[20]` (each the point and it
    /// in the player's frame), +0x420 `m_anmIndex`, +0x424 `m_bShock`. On
    /// Vol. 1 of Japan a sprite (`m_thunder`, EFF_x011) lies on every link too,
    /// and a point keeps a random pattern nothing reads (`index`).
    Thunder {
        bow: Option<ObjRef>,
        sprite: Option<Box<Eff>>,
        connection: Box<[[V4; 2]; 20]>,
        index: [i32; 20],
        anm_index: i32,
        b_shock: i32,
    },
    /// +0x190 `m_anm`, and its objects' palettes (object, CLUT).
    Explode {
        anm: Option<AnmObj>,
        subst: Vec<(String, String)>,
    },
    /// +0x190 `m_anmBall` (ANM_x300, looping), `m_gp[2]` as the fire's.
    FireBall {
        anm: Option<AnmObj>,
        gp: [Option<GenRef>; 2],
    },
    /// +0x190 `m_anmBall` (ANM_x502, once), +0x194 `m_orgScale` (never
    /// set); on Vol. 1 of Japan `m_gp`, its trail.
    PlasmaBall {
        anm: Option<AnmObj>,
        org_scale: F,
        gp: Option<GenRef>,
    },
    /// +0x190 `m_anmBat` (ANM_x603, looping).
    DarkBat {
        anm: Option<AnmObj>,
    },
    /// +0x190 `m_cmpTree`.
    Blantch {
        cmp: Option<ObjRef>,
    },
    /// `ccMagicCircleElement`: +0x190 `m_cmpCircle` (CMP_x031, its palette
    /// swapped by element: (from, to)), +0x194 `m_scaleSpd`, +0x198
    /// `m_scaleLimit`, +0x19c `m_fadeSpd`, +0x1a0 `m_fadeLimit`.
    MagicCircle {
        cmp: Option<ObjRef>,
        clut: Option<(u32, u32)>,
        scale_spd: F,
        scale_limit: F,
        fade_spd: F,
        fade_limit: F,
    },
    /// `ccBubbleElement`: +0x190 `m_bubble` (EFF_x006), +0x194 `m_pat`.
    Bubble {
        eff: Option<Box<Eff>>,
        pat: u32,
    },
    /// `ccNeedleElement`: +0x190 `m_needle`.
    Needle {
        cmp: Option<ObjRef>,
    },
    /// `ccStarElement`: +0x190 `m_star` (EFF_x018), +0x200 `m_gpSm`
    /// (never set), +0x204 `m_gpTail`, +0x208 `m_gpTail2` (never set).
    Star {
        eff: Option<Box<Eff>>,
        gp_sm: Option<GenRef>,
        gp_tail: Option<GenRef>,
        gp_tail2: Option<GenRef>,
    },
    /// `ccDarkBallElement`: +0x190 `m_gpStar` (three on Vol. 1 of Japan),
    /// +0x194 `m_gpConv`, +0x198 `m_effDark` (EFF_x000).
    DarkBall {
        gp_star: Vec<GenRef>,
        gp_conv: Option<GenRef>,
        eff: Option<Box<Eff>>,
    },
    /// `ccLightBallElement`: +0x190 `m_gpBall`, +0x194 `m_cmpBall` (never
    /// set).
    LightBall {
        gp_ball: Option<GenRef>,
        cmp_ball: Option<ObjRef>,
    },
}

/// The textures of the dark ball's stars on Vol. 1 of Japan (gcmn 0x0058a3a0),
/// as America numbers them.
const FIRST_DARK_STARS: [i16; 3] = [123, 120, 119];

/// A `ccDrawElement` (0x190 bytes and its class's own).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DrawElm {
    pub base: Base,
    pub kind: DrawKind,
}

impl DrawElm {
    /// `new ccFireElement` (gcmn 0x004f96f0).
    pub fn fire(cx: &mut Cx) -> DrawElm {
        let gp = fire_trails(cx);
        let kind = DrawKind::Fire {
            anm: AnmObj::new(cx, "particle", names::ANM_X300).map(|a| a.fog_off(cx)),
            kasa: particle_clump(cx, names::CMP_X100),
            kasa_rot: 0,
            sync_sw: 1,
            count: 0,
            gp,
        };
        DrawElm { base: Base::default(), kind }
    }

    /// `new ccRockElement` (0x004fa2c0): one ccRand() for the clump.
    pub fn rock(cx: &mut Cx) -> DrawElm {
        let r = cx.cc_rand() & 3;
        let name = cx.spells.data.draw.rock[r as usize].clone();
        DrawElm { base: Base::default(), kind: DrawKind::Rock { cmp: particle_clump(cx, &name) } }
    }

    /// `new ccDarkElement` (0x004fa5b0): its heading three ccRandF(pi).
    pub fn dark(cx: &mut Cx) -> DrawElm {
        let mut base = Base::default();
        for d in base.anim.dirc.iter_mut().take(3) {
            *d = cx.rand_f(PI);
        }
        DrawElm { base, kind: DrawKind::Dark { cmp: particle_clump(cx, names::CMP_X604) } }
    }

    /// `new ccIceElement(n)` (0x004faf90).
    pub fn ice(cx: &mut Cx, n: i32) -> DrawElm {
        let n = if (0..9).contains(&n) { n } else { (cx.cc_rand()).wrapping_abs() & 7 };
        let name = cx.spells.data.draw.ice[n as usize].clone();
        DrawElm { base: Base::default(), kind: DrawKind::Ice { cmp: particle_clump(cx, &name) } }
    }

    /// `new ccThunderElement` (0x004fa940); on Vol. 1 of Japan (0x004b23b0)
    /// with a ccRand() for the pattern of each of the first 18 points.
    pub fn thunder(cx: &mut Cx) -> DrawElm {
        let sprite = if cx.first() { new_eff(cx, "EFF_x011") } else { None };
        let mut index = [0; 20];
        if let Some(e) = &sprite {
            index[..18].fill_with(|| cx.cc_rand() % i32::from(e.pat_num.max(1)));
        }
        let kind = DrawKind::Thunder {
            bow: particle_clump(cx, names::CMP_X012),
            sprite,
            index,
            connection: Box::new([[[0; 4]; 2]; 20]),
            anm_index: 0,
            b_shock: 0,
        };
        DrawElm { base: Base::default(), kind }
    }

    /// `new ccExplodeElement(attr)` (0x004fd8d0): scale 2, ANM_x305 with
    /// its objects' palettes by element.
    pub fn explode(cx: &Cx, atr: i32) -> DrawElm {
        let t = &cx.spells.data.draw;
        let suffix = match atr {
            attr::FIRE => Some(&t.suffix[0]),
            attr::WATER => Some(&t.suffix[1]),
            attr::THUNDER => Some(&t.suffix[2]),
            attr::WIND => Some(&t.suffix[3]),
            attr::DARK => Some(&t.suffix[4]),
            attr::SOIL => Some(&t.suffix[5]),
            // The suffix is a register the callers never leave unset.
            _ => None,
        };
        let subst: Vec<(String, String)> =
            (0..4).map(|k| (t.subst[k].clone(), format!("{}{}", t.clut[k], suffix.map_or("", |s| s)))).collect();
        let mut base = Base { attr: atr, ..Base::default() };
        base.anim.scale = [0x4000_0000, 0x4000_0000, 0x4000_0000, ONE];
        let anm = AnmObj::new(cx, "particle", names::ANM_X305).map(|mut a| {
            a.change_clut(cx, &subst);
            a
        });
        DrawElm { base, kind: DrawKind::Explode { anm, subst } }
    }

    /// `new ccFireBallElement` (gcmn 0x004fbfd0).
    pub fn fire_ball(cx: &mut Cx) -> DrawElm {
        let gp = fire_trails(cx);
        let anm = AnmObj::new(cx, "particle", names::ANM_X300).map(|a| a.fog_off(cx));
        DrawElm { base: Base::default(), kind: DrawKind::FireBall { anm, gp } }
    }

    /// `new ccPlasmaBallElement` (gcmn 0x004fc2d0).
    pub fn plasma_ball(cx: &mut Cx) -> DrawElm {
        let row = cx.spells.data.draw.plasma_trail;
        let gp = if cx.first() { trail(cx, row, Some(158)) } else { None };
        let kind = DrawKind::PlasmaBall {
            anm: AnmObj::new(cx, "particle", names::ANM_X502).map(|a| a.fog_off(cx)),
            org_scale: 0,
            gp,
        };
        DrawElm { base: Base::default(), kind }
    }

    /// `new ccDarkBatElement` (gcmn 0x004fd5e0).
    pub fn dark_bat(cx: &Cx) -> DrawElm {
        DrawElm { base: Base::default(), kind: DrawKind::DarkBat { anm: AnmObj::new(cx, "particle", names::ANM_X603) } }
    }

    /// `new ccBlantchElement` (gcmn 0x004fd2e0): one of four branches
    /// (abs(ccRand() & 3)).
    pub fn blantch(cx: &mut Cx) -> DrawElm {
        let r = (cx.cc_rand() & 3).wrapping_abs();
        let name = cx.spells.data.draw.blantch[r as usize].clone();
        DrawElm { base: Base::default(), kind: DrawKind::Blantch { cmp: particle_clump(cx, &name) } }
    }

    /// `new ccMagicCircleElement(attr)` (gcmn 0x004f8400): CMP_x031, its
    /// palette CLT_x031 made the element's (fire c1, thunder c2, wind c3,
    /// dark c4, soil c6, water none, any other c5).
    pub fn magic_circle(cx: &Cx, atr: i32) -> DrawElm {
        let atr = atr & 0xfc;
        let t = &cx.spells.data.summoned.circle_clut;
        let name = match atr {
            attr::FIRE => Some(&t[0]),
            attr::THUNDER => Some(&t[1]),
            attr::WIND => Some(&t[2]),
            attr::DARK => Some(&t[3]),
            attr::SOIL => Some(&t[5]),
            attr::WATER => None,
            _ => Some(&t[4]),
        };
        let clut = name.and_then(|n| {
            let to = cx.assets.find("particle", n)?;
            let from = cx.assets.find("particle", &t[6])?;
            Some((from.object, to.object))
        });
        let base = Base { attr: atr, ..Base::default() };
        let kind = DrawKind::MagicCircle {
            cmp: particle_clump(cx, names::CMP_X031),
            clut,
            scale_spd: 0,
            scale_limit: ONE,
            fade_spd: 0,
            fade_limit: ONE,
        };
        DrawElm { base, kind }
    }

    /// `new ccBubbleElement` (gcmn 0x004fe960): fading in over 8 frames,
    /// growing to 10 over 8.
    pub fn bubble(cx: &Cx) -> DrawElm {
        let mut base = Base::default();
        let a = &mut base.anim;
        a.start_fade = 0;
        a.end_fade = ONE;
        a.fade_spd = 0x3e00_0000;
        a.transparency = 0;
        a.fade_flag = 1;
        let es = [0x4120_0000, 0x4120_0000, 0x4120_0000, ONE];
        a.start_scale = VF0;
        a.end_scale = es;
        for k in 0..3 {
            a.scale_spd[k] = ee::div(ee::sub(es[k], VF0[k]), 0x4100_0000);
        }
        a.scale = VF0;
        a.scale_flag = 1;
        a.scale_accel = VF0;
        DrawElm { base, kind: DrawKind::Bubble { eff: summons_eff(cx, "EFF_x006"), pat: 0 } }
    }

    /// `new ccNeedleElement` (gcmn 0x004f9be0): one of four (abs(ccRand() &
    /// 3)).
    pub fn needle(cx: &mut Cx) -> DrawElm {
        let r = (cx.cc_rand() & 3).wrapping_abs();
        let name = cx.spells.data.summoned.needles[r as usize].clone();
        DrawElm { base: Base::default(), kind: DrawKind::Needle { cmp: particle_clump(cx, &name) } }
    }

    /// `new ccStarElement` (gcmn 0x004f9ee0): EFF_x018 and its tail's
    /// generator at it, paused.
    pub fn star(cx: &mut Cx) -> DrawElm {
        let base = Base::default();
        let pos = base.anim.pos;
        let (param, ff) = (cx.spells.data.summoned.star_gen, cx.spells.data.summoned.star_ff);
        let g = pfx::start_param(cx, param, [Some(ff), None, None, None], |g| {
            g.pos = pos;
            g.sync_pos_type = false;
        });
        if let Some(g) = cx.particles.get_mut(g) {
            g.pause = true;
        }
        let kind = DrawKind::Star { eff: summons_eff(cx, "EFF_x018"), gp_sm: None, gp_tail: Some(g), gp_tail2: None };
        DrawElm { base, kind }
    }

    /// `new ccDarkBallElement` (gcmn 0x004f9160): EFF_x000 (blend 2,
    /// CLT_x000c7) and two generators following it (the gathering, then the
    /// stars; on Vol. 1 of Japan, 0x004b0a00, three of stars), paused.
    pub fn dark_ball(cx: &mut Cx) -> DrawElm {
        let base = Base::default();
        let pos = base.anim.pos;
        let mut eff = particle_eff(cx, "EFF_x000");
        if let Some(e) = eff.as_mut() {
            e.set_blend_type(2, &cx.assets.alpha_blend);
            e.clut = cx.assets.find("particle", names::CLT_X000C7);
        }
        let t = cx.spells.data.summoned.clone();
        let follow = |g: &mut crate::particle::Generator| {
            g.pos = pos;
            g.dist_sw = false;
            g.g_sync = true;
            g.sync_pos_type = false;
        };
        let conv = pfx::start_param(cx, t.conv_gen, [Some(t.conv_ff), Some(t.conv_ff), None, None], follow);
        if let Some(g) = cx.particles.get_mut(conv) {
            g.pause = true;
        }
        let textures: &[i16] = if cx.first() { &FIRST_DARK_STARS } else { &[t.dark_star_tex] };
        let gp_star = textures.iter().map(|&tex| {
            let star = pfx::start_param(cx, t.dark_star_gen, [None; 4], |g| {
                g.pos = pos;
                g.dist_sw = false;
                g.p_tex_mod = tex;
                g.g_sync = true;
                g.sync_pos_type = false;
            });
            if let Some(g) = cx.particles.get_mut(star) {
                g.pause = true;
            }
            star
        });
        let gp_star = gp_star.collect();
        DrawElm { base, kind: DrawKind::DarkBall { gp_star, gp_conv: Some(conv), eff } }
    }

    /// A `BALL_T`'s `ccLightBallElement`, made (0x004f3ab0) with no
    /// generator.
    pub fn light_ball() -> DrawElm {
        DrawElm { base: Base::default(), kind: DrawKind::LightBall { gp_ball: None, cmp_ball: None } }
    }

    /// `ccLightBallElement::Init(pos, n)` (gcmn 0x004f8a20): at `pos`, its
    /// generator started there (texture 109 + n, 31 from n 8).
    pub fn light_ball_init(&mut self, cx: &mut Cx, pos: V4, n: i16) {
        self.base.anim.pos = pos;
        self.base.anim.sp = pos;
        let tex = if n >= 8 { 31 } else { n.max(0) + 109 };
        let (param, ff) = (cx.spells.data.summoned.ball_gen, cx.spells.data.summoned.ball_ff);
        let g = pfx::start_param(cx, param, [Some(ff), None, None, None], |g| {
            g.sync_pos_type = false;
            g.dist_sw = false;
            g.p_tex_mod = tex;
        });
        if let DrawKind::LightBall { gp_ball, .. } = &mut self.kind {
            *gp_ball = Some(g);
        }
    }

    /// The generators it holds: a star's tail, a dark ball's, a light ball's,
    /// the trails of a fire or a plasma ball.
    pub fn generators(&self) -> Vec<GenRef> {
        match &self.kind {
            DrawKind::Star { gp_tail: gp, .. }
            | DrawKind::LightBall { gp_ball: gp, .. }
            | DrawKind::PlasmaBall { gp, .. } => gp.iter().copied().collect(),
            DrawKind::DarkBall { gp_star, gp_conv, .. } => gp_conv.iter().chain(gp_star).copied().collect(),
            DrawKind::Fire { gp, .. } | DrawKind::FireBall { gp, .. } => gp.iter().flatten().copied().collect(),
            _ => Vec::new(),
        }
    }

    /// The class `ccEffectElementManager` and the checks know it by.
    pub fn class(&self) -> &'static str {
        match self.kind {
            DrawKind::Fire { .. } => "ccFireElement",
            DrawKind::Rock { .. } => "ccRockElement",
            DrawKind::Dark { .. } => "ccDarkElement",
            DrawKind::Ice { .. } => "ccIceElement",
            DrawKind::Thunder { .. } => "ccThunderElement",
            DrawKind::Explode { .. } => "ccExplodeElement",
            DrawKind::FireBall { .. } => "ccFireBallElement",
            DrawKind::PlasmaBall { .. } => "ccPlasmaBallElement",
            DrawKind::DarkBat { .. } => "ccDarkBatElement",
            DrawKind::Blantch { .. } => "ccBlantchElement",
            DrawKind::MagicCircle { .. } => "ccMagicCircleElement",
            DrawKind::Bubble { .. } => "ccBubbleElement",
            DrawKind::Needle { .. } => "ccNeedleElement",
            DrawKind::Star { .. } => "ccStarElement",
            DrawKind::DarkBall { .. } => "ccDarkBallElement",
            DrawKind::LightBall { .. } => "ccLightBallElement",
        }
    }

    /// `ccDrawElement::Main` (gcmn 0x004ea670), then the class's `Draw`.
    pub fn main(&mut self, cx: &mut Cx) {
        let life = self.base.life;
        if life >= 0 {
            self.base.life = life - 1;
            if life == 0 {
                self.base.del_flag = 1;
            }
        }
        self.draw(cx);
    }

    fn draw(&mut self, cx: &mut Cx) {
        let a = self.base.anim.clone();
        match &mut self.kind {
            DrawKind::Fire { anm, kasa, kasa_rot, .. } => {
                let mut m = scale_matrix(a.scale);
                m = vu0::rot_matrix_y(&m, *kasa_rot);
                m = vu0::rot_matrix_z(&m, HALF_PI);
                m = vu0::rot_matrix_x(&m, a.dirc[0]);
                m = vu0::rot_matrix_y(&m, a.dirc[1]);
                m = vu0::rot_matrix_z(&m, a.dirc[2]);
                m = vu0::rot_matrix_z(&m, NEG_HALF_PI);
                m = vu0::trans_matrix(&m, a.pos);
                if let Some(anm) = anm {
                    let ended = anm.forward(cx);
                    anm.draw(cx, m, a.transparency);
                    if ended {
                        anm.restart();
                    }
                }
                draw_clump(cx, *kasa, m, a.transparency, cx.first());
                *kasa_rot = turn(*kasa_rot, 0x3dd6_7750);
            }
            DrawKind::Rock { cmp } => {
                draw_clump(cx, *cmp, vu0::pos_rot_zyx_scale(a.pos, a.dirc, a.scale), a.transparency, true);
            }
            DrawKind::Dark { cmp } => {
                draw_clump(cx, *cmp, vu0::pos_rot_zyx_scale(a.pos, a.dirc, a.scale), a.transparency, true);
                for d in self.base.anim.dirc.iter_mut().take(3).skip(1) {
                    *d = turn(*d, 0x3e56_7750);
                }
            }
            DrawKind::Ice { cmp } => {
                let mut m = scale_matrix(a.scale);
                m = vu0::rot_matrix_x(&m, a.dirc[0]);
                m = vu0::rot_matrix_y(&m, a.dirc[1]);
                m = vu0::rot_matrix_z(&m, a.dirc[2]);
                m = vu0::rot_matrix_z(&m, NEG_HALF_PI);
                // m_pos into the matrix's translation row, w and all.
                m[3] = a.pos;
                draw_clump(cx, *cmp, m, a.transparency, true);
            }
            DrawKind::Thunder { bow, sprite, connection, anm_index, b_shock, .. } => {
                let (bow, idx) = (*bow, *anm_index);
                thunder_draw(cx, &a, bow, sprite.as_deref_mut(), connection, idx);
                let mut idx = idx;
                if idx != 19 {
                    idx += 1;
                    if idx == 19 {
                        *b_shock = 1;
                    }
                }
                if *b_shock == 1 {
                    self.base.end_flag = 1;
                    self.base.status[0] = 1;
                    *b_shock = 2;
                }
                if *b_shock == 2 {
                    let mut t = ee::sub(self.base.anim.transparency, 0x3d88_8889);
                    if ee::lt(t, 0) {
                        t = 0;
                        self.base.del_flag = 1;
                    }
                    self.base.anim.transparency = t;
                }
                *anm_index = idx;
            }
            DrawKind::FireBall { anm, .. } | DrawKind::DarkBat { anm } => {
                if let Some(anm) = anm {
                    let ended = anm.forward(cx);
                    anm.draw(cx, vu0::pos_rot_zyx_scale(a.pos, a.dirc, a.scale), a.transparency);
                    if ended {
                        anm.restart();
                    }
                }
            }
            DrawKind::PlasmaBall { anm, .. } => {
                if let Some(anm) = anm {
                    anm.forward(cx);
                    anm.draw(cx, vu0::pos_rot_zyx_scale(a.pos, a.dirc, a.scale), a.transparency);
                }
            }
            DrawKind::Blantch { cmp } | DrawKind::Needle { cmp } => {
                draw_clump(cx, *cmp, vu0::pos_rot_zyx_scale(a.pos, a.dirc, a.scale), a.transparency, true);
            }
            DrawKind::MagicCircle { cmp, clut, scale_spd, scale_limit, fade_spd, fade_limit } => {
                // Vol. 1 of Japan takes it out of the fog as it swaps the
                // palette, so not water's.
                let fog = cx.first() && clut.is_none();
                draw_clump_clut(cx, *cmp, vu0::pos_rot_zyx_scale(a.pos, a.dirc, a.scale), a.transparency, *clut, fog);
                let b = &mut self.base;
                if !ee::eq(0, *scale_spd) {
                    let mut v = ee::add(b.anim.scale[0], *scale_spd);
                    let there = if ee::le(*scale_spd, 0) { ee::le(v, *scale_limit) } else { !ee::lt(v, *scale_limit) };
                    if there {
                        v = *scale_limit;
                        *scale_spd = 0;
                        b.status[1] += 1;
                    }
                    b.anim.scale[..3].fill(v);
                }
                if !ee::eq(0, *fade_spd) {
                    let mut t = ee::add(b.anim.transparency, *fade_spd);
                    let there = if ee::le(*fade_spd, 0) { ee::le(t, *fade_limit) } else { !ee::lt(t, *fade_limit) };
                    if there {
                        t = *fade_limit;
                        *fade_spd = 0;
                        b.status[0] += 1;
                    }
                    b.anim.transparency = t;
                }
            }
            DrawKind::Bubble { eff, pat } => {
                if let Some(e) = eff.as_mut() {
                    e.transparency = a.transparency;
                    e.scale_x = a.scale[0];
                    e.scale_y = a.scale[1];
                    draw_eff_at(cx, e, a.pos, *pat as u16);
                    *pat += 1;
                    if *pat >= u32::from(e.pat_num) {
                        *pat = 0;
                    }
                }
                let an = &mut self.base.anim;
                let faded = an.animate_fade();
                let scaled = an.animate_scale();
                match self.base.proccess {
                    0 if faded && scaled => {
                        let an = &mut self.base.anim;
                        an.start_fade = ONE;
                        an.end_fade = 0;
                        an.fade_spd = 0xbe00_0000;
                        an.transparency = ONE;
                        an.fade_flag = 1;
                        let s = an.scale[0];
                        let ss = [s, s, s, ONE];
                        an.start_scale = ss;
                        an.end_scale = VF0;
                        for k in 0..3 {
                            an.scale_spd[k] = ee::div(ee::sub(VF0[k], ss[k]), 0x4100_0000);
                        }
                        an.scale = ss;
                        an.scale_flag = 1;
                        an.scale_accel = VF0;
                        self.base.proccess += 1;
                    }
                    1 if faded && scaled => self.base.del_flag = 1,
                    _ => {}
                }
            }
            DrawKind::Star { eff, .. } => {
                if let Some(e) = eff.as_mut() {
                    e.scale_x = a.scale[0];
                    e.scale_y = a.scale[0];
                    e.transparency = a.transparency;
                    e.rotate = a.dirc[1];
                    draw_eff_at(cx, e, a.pos, 0);
                }
                self.base.anim.dirc[1] = turn(self.base.anim.dirc[1], 0x3e56_7750);
            }
            DrawKind::DarkBall { gp_star, gp_conv, eff } => {
                if let Some(e) = eff.as_mut() {
                    e.scale_y = a.scale[0];
                    e.scale_x = a.scale[0];
                    draw_eff_at(cx, e, a.pos, 0);
                }
                let c = self.base.proccess;
                self.base.proccess = c + 1;
                if c == 0 {
                    // Vol. 1 of Japan's (0x004b0f90) lets the gathering go too.
                    let conv = gp_conv.filter(|_| cx.first());
                    for &g in conv.iter().chain(gp_star.iter()) {
                        if let Some(g) = cx.particles.get_mut(g) {
                            g.pause = false;
                        }
                    }
                }
            }
            // Never drawn: its owner (the dark summons' BALL_T) never runs
            // it.
            DrawKind::LightBall { .. } => {}
            DrawKind::Explode { anm, .. } => {
                let mut ended = false;
                if let Some(anm) = anm {
                    ended = anm.forward(cx);
                    anm.draw(cx, vu0::pos_rot_zyx_scale(a.pos, a.dirc, a.scale), a.transparency);
                }
                // Vol. 1 of Japan's (0x004b59d0) neither fades nor grows.
                if !cx.first() {
                    self.base.anim.animate_fade();
                    self.base.anim.animate_scale();
                }
                let (player, bounds) = (cx.host.player_pos(), cx.host.bounds());
                let an = &mut self.base.anim;
                an.pos = space::p2w(ee::vadd(space::w2p(an.pos, player, bounds), an.speed), player, bounds);
                if ended {
                    self.base.del_flag = 1;
                }
            }
        }
    }
}

/// `ccThunderElement::Draw`'s chain: the points between redrawn at random,
/// then `idx` links drawn, on Vol. 1 of Japan (0x004b26d0) each with its
/// sprite in a random pattern.
fn thunder_draw(
    cx: &mut Cx,
    a: &crate::element::Animate,
    bow: Option<ObjRef>,
    mut sprite: Option<&mut Eff>,
    c: &mut [[V4; 2]; 20],
    idx: i32,
) {
    let (player, bounds) = (cx.host.player_pos(), cx.host.bounds());
    c[0][0] = a.sp;
    c[0][1] = space::w2p(c[0][0], player, bounds);
    c[19][0] = a.ep;
    c[19][1] = space::w2p(c[19][0], player, bounds);
    let sp = space::w2p(a.sp, player, bounds);
    for i in 0..18 {
        let x = cx.rand_f(0x42c8_0000);
        let z = ee::sub(ee::mul(0x42c8_0000, ee::from_int(-i)), 0x42c8_0000);
        let r = cx.rand_f(PI);
        let v = ee::apply(&vu0::rot_matrix_z(&vu0::UNIT, r), [x, 0, z, ONE]);
        let k = (i + 1) as usize;
        c[k][1] = ee::vadd(v, sp);
        c[k][0] = space::p2w(c[k][1], player, bounds);
        if cx.first() {
            // Only the point in the field is kept there.
            c[k][1] = space::w2p(c[k][0], player, bounds);
        }
    }
    for i in 0..idx.max(0) as usize {
        let (p, q) = (c[i][1], c[i + 1][1]);
        let dirc = get_dirc(p, q);
        let d = ee::get_dist(cx.assets.volume, p, q);
        let d3 = ee::get_dist3d(cx.assets.volume, p, q);
        let tilt = ee::atan2f(ee::sub(c[i][0][2], c[i + 1][0][2]), d);
        let mut m = vu0::UNIT;
        m[0][0] = 0x4040_0000;
        m[1][1] = ee::mul(0x3a91_a2b4, d3);
        m[2][2] = 0x4040_0000;
        m = vu0::rot_matrix_z(&m, NEG_HALF_PI);
        m = vu0::rot_matrix_y(&m, tilt);
        m = vu0::rot_matrix_z(&m, dirc);
        m = vu0::rot_matrix_z(&m, NEG_HALF_PI);
        m = vu0::trans_matrix(&m, c[i][0]);
        draw_clump(cx, bow, m, a.transparency, cx.first());
        if let Some(e) = sprite.as_deref_mut() {
            e.scale_x = 0x4040_0000;
            e.scale_y = ee::mul(0x3ccc_cccd, d3);
            e.rotate = pi_limit(ee::add(tilt, NEG_HALF_PI));
            e.transparency = a.transparency;
            let pat = cx.cc_rand() % i32::from(e.pat_num.max(1));
            draw_eff_at(cx, e, c[i][0], pat as u16);
        }
    }
}

use piney_battle::geom::get_dirc;
use piney_data::cc::pi_limit;

/// `effExplode3(pos, spd, scale, n)` (gcmn 0x005000b0): an explosion of
/// kind n (0-5, else a random one: abs(ccRand() % 6)) at `pos` moving by
/// `spd`, in the first empty slot of the manager (none: deleted, None).
pub fn eff_explode3(cx: &mut Cx, pos: V4, spd: V4, scale: F, n: i32) -> Option<usize> {
    let n = if (0..6).contains(&n) { n } else { (cx.cc_rand() % 6).wrapping_abs() };
    let atr = cx.spells.data.draw.kinds[n as usize] & 0xfc;
    let mut e = DrawElm::explode(cx, atr);
    e.base.anim.pos = pos;
    e.base.anim.speed = spd;
    e.base.anim.scale[0] = scale;
    e.base.anim.scale[1] = scale;
    e.base.anim.scale[2] = scale;
    cx.spells.elements.add(Element::Draw(Box::new(e)))
}
