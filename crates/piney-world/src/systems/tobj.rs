//! `TOBJ` (gcmn 0x005d04c0-0x005d13c0): the server's traveller that now and
//! then crosses a field (`fieldrand(100) >= 86` in `Generate`): Δ's airship
//! (`ANM_sft1s1a` of `t1`), Θ's balloon (`sft2bas1a`, its cloth
//! scrolling), Λ's whale (`se3_5wh1a`), Σ's (`sft4s1a`, standing), Ω's
//! sleigh (`sft5sle0` and two runners, `ANM_sft5run0`). Its cloth scrolls
//! are `Move`'s statics, which outlive every field. The Japanese Vol. 1
//! (0x00572b20) has the first three alone, so Σ and Ω roll for none.

use piney_data::keyed::Keyed;
use std::borrow::Cow;

use piney_data::Result;
use piney_data::ccs::ObjId;
use piney_data::names;
use piney_data::volume::Volume;
use piney_desktop::ClothStatics;
use piney_desktop::assets::SceneFile;

use super::{BuildCx, DrawCx, Hook, Kind, MapEvent, MapSystem, Others, Piece, Request, StepCx};
use crate::chara::pose::Play;
use crate::ee::{self, F, ONE, V4};
use crate::field::ambient::{Env, uint_float};

/// `tobjCCS[server]` and `tobjAnm[server]` (gcmn 0x006576a0, 0x006576c0),
/// and Ω's runners' animation and dummies.
const TOBJ: [(&str, &str); 5] = [
    ("t1", names::ANM_SFT1S1A),
    ("t2", names::ANM_SFT2BAS1A),
    ("se3_5wh1", names::ANM_SE3_5WH1A),
    ("t4", names::ANM_SFT4S1A),
    ("t5", names::ANM_SFT5SLE0),
];
const RUNNER: &str = names::ANM_SFT5RUN0;
const RUNNER_DUMMIES: [&str; 2] = [names::OBJ_DUMMY_REI0, names::OBJ_DUMMY_REI1];
/// The balloon's cloth materials, whose V the scrolls set.
const CLOTHS: [&str; 2] = [names::MAT_SFT2CLO1, names::MAT_SFT2CLO2];

/// 57.29578: radians from degrees.
const DEG: F = 0x4265_2ee0;
const K10: F = 0x4120_0000;
const K2400: F = 0x4516_0000;

/// One `TOBJ`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Traveller {
    /// +0: the server, 0-4.
    pub server: u32,
    /// +4 frames of this crossing, +8 beyond 19200 of the player (not
    /// drawn), +0xc frames asleep between crossings.
    pub timer: i32,
    pub far: bool,
    pub sleep: i32,
    /// +0x10 place, +0x20 turn, +0x30 heading, +0x34 speed (10), +0x38
    /// transparency.
    pub pos: V4,
    pub rot: V4,
    pub angle: F,
    pub speed: F,
    pub alpha: F,
}

impl Traveller {
    /// `TOBJ::Init(stream, tobjAnm[server], server)` (0x005d0560).
    pub fn new(server: u32, rng: &mut piney_data::dungeon::Rng) -> Traveller {
        let angle = ee::div(ee::from_int(rng.below(360) as i32 - 180), DEG);
        let timer = rng.below(600) as i32 + 630;
        let mut pos = [0, 0, 0, 0];
        if server != 3 {
            pos[0] = uint_float(rng.below(12000));
            pos[1] = uint_float(rng.below(12000));
        } else {
            pos[0] = ee::sub(uint_float(rng.below(5000)), 0x451c_4000);
            pos[1] = ee::sub(uint_float(rng.below(5000)), 0x451c_4000);
        }
        let mut t = Traveller {
            server,
            timer,
            far: false,
            sleep: 0,
            pos,
            rot: [0, 0, angle, ONE],
            angle,
            speed: K10,
            alpha: 0,
        };
        if server == 3 {
            t.rot = [0x3f86_0a92, 0, 0, ONE];
            t.timer = 1;
        }
        t
    }

    fn height_at(env: &Env, pos: V4, above: F) -> F {
        let h = env.height(pos[0], pos[1]);
        if ee::le(h, 0) { above } else { ee::add(above, h) }
    }

    /// `TOBJ::Move` (0x005d0db0). `cloth` holds the balloon's scrolls.
    pub fn step(&mut self, env: &Env, cloth: &mut ClothStatics, rng: &mut piney_data::dungeon::Rng) {
        if self.sleep != 0 {
            self.sleep -= 1;
            return;
        }
        let d;
        match self.server {
            0 | 2 | 4 => {
                let sx = ee::mul(self.speed, ee::sinf(self.angle));
                let sy = ee::mul(ee::neg(self.speed), ee::cosf(self.angle));
                self.pos = ee::vadd(self.pos, [sx, sy, 0, ONE]);
                d = env.w2p(self.pos);
                self.pos = env.p2w(d);
                self.far = false;
                let s = ee::add(ee::mul(d[0], d[0]), ee::mul(d[1], d[1]));
                if f64::from(ee::f(s)).sqrt() > 19200.0 {
                    self.far = true;
                }
                self.pos[2] = Traveller::height_at(env, self.pos, K2400);
            }
            1 => {
                self.far = false;
                let q = |x: F| ee::to_int(ee::mul(x, 0x4580_0000));
                cloth.shown = [q(cloth.u), q(cloth.v)];
                cloth.u = ee::add(cloth.u, 0x3b44_9ba6);
                if !ee::le(cloth.u, ONE) {
                    cloth.u = ee::sub(cloth.u, ONE);
                }
                cloth.v = ee::add(cloth.v, 0x3ac4_9ba6);
                if !ee::le(cloth.v, ONE) {
                    cloth.v = ee::sub(cloth.v, ONE);
                }
                d = env.w2p(self.pos);
                self.pos = env.p2w(d);
                self.pos[2] = Traveller::height_at(env, self.pos, 0x457a_0000);
            }
            3 => {
                self.far = false;
                d = env.w2p(self.pos);
                self.pos = env.p2w(d);
                self.pos[2] = Traveller::height_at(env, self.pos, 0x45bb_8000);
            }
            _ => d = [0; 4],
        }
        self.timer -= 1;
        if self.timer != 0 {
            return;
        }
        self.angle = ee::div(ee::from_int(rng.below(360) as i32 - 180), DEG);
        self.rot[2] = self.angle;
        self.timer = rng.below(500) as i32 + 230;
        self.alpha = 0;
        self.pos = env.player;
        self.pos[0] = ee::add(self.pos[0], ee::from_int(rng.below(15000) as i32 - 7500));
        self.pos[1] = ee::add(self.pos[1], ee::from_int(rng.below(15000) as i32 - 7500));
        self.pos[2] = Traveller::height_at(env, self.pos, K2400);
        if self.server == 1 {
            self.pos[2] = ee::add(self.pos[2], 0x44c8_0000);
            self.rot[2] = 0;
            let r = piney_battle::geom::get_dirc([self.pos[0], self.pos[1], 0, 0], d);
            self.rot[0] = ee::div(r, 0x4080_0000);
        }
        if self.server == 3 {
            self.pos = env.player;
            self.pos[0] = ee::add(self.pos[0], ee::sub(uint_float(rng.below(4000)), 0x44fa_0000));
            self.pos[1] = ee::add(self.pos[1], ee::sub(uint_float(rng.below(4000)), 0x44fa_0000));
        }
        self.sleep = rng.below(100) as i32 + 30;
    }
}

/// One of the frame's draws: TOBJ's animation (0) or a runner's (1, 2), its
/// matrix, transparency and shadow (`ccShadowModel::Draw`'s length, three
/// times its height, twice on the Japanese Vol. 1, and transparency,
/// `(256 alpha + 1) / 2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TobjDraw {
    pub play: usize,
    pub matrix: [V4; 4],
    pub alpha: F,
    pub shadow: (F, u8),
}

/// The traveller (none unless `Generate`'s roll made one), its file and
/// animations (none without the file), and this frame's draws with the
/// cloths' V offsets as the last `Move` left them. The cloth's scrolls are
/// TOBJ's function statics (the carry's [`ClothStatics`]): `u`, `v`
/// (main 0x00378da0, 0x00378da8) and what `Move` wrote into the balloon's
/// cloths before stepping them, `MAT_sft2clo1`'s V offset (+0x16)
/// `ftoi12(u)`, `MAT_sft2clo2`'s `ftoi12(v)`, each less the material's own.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Tobj {
    pub tobj: Option<Traveller>,
    made: Option<Made>,
    pub shown: [i32; 2],
    pub drawn: Vec<TobjDraw>,
}

/// The traveller's file, its animations, and the objects its steps and
/// draws name: Ω's runners' dummies and the balloon's cloths.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Made {
    file: Keyed<SceneFile>,
    plays: Vec<Play>,
    runners: [Option<ObjId>; 2],
    cloths: [Option<ObjId>; 2],
}

impl Tobj {
    /// `Generate`'s roll on the servers with one, `TOBJ::Init` (Δ's airship and
    /// Λ's whale start their hum, `tobjSeLoopStart`), and its file.
    pub fn new(_: &'static (), cx: &mut BuildCx) -> Result<Tobj> {
        let server = cx.field.expect("a field's TOBJ").server;
        let mut tobj = None;
        let last = if cx.volume.first() { 2 } else { 4 };
        if (0..=last).contains(&server) && cx.rng.below(100) >= 86 {
            tobj = Some(Traveller::new(server as u32, &mut *cx.rng));
            if matches!(server, 0 | 2) {
                cx.made.push(MapEvent::SeLoopStart);
            }
        }
        let made = tobj.as_ref().and_then(|t| {
            let (stem, anim) = TOBJ[t.server as usize];
            let f = SceneFile::read(cx.archive, stem).ok()?;
            let mut plays: Vec<Play> = Play::new(&f, anim).into_iter().collect();
            if t.server == 4 {
                for _ in 0..2 {
                    plays.extend(Play::new(&f, RUNNER));
                }
            }
            let (runners, cloths) = (RUNNER_DUMMIES.map(|n| f.ccs.obj(n)), CLOTHS.map(|n| f.ccs.obj(n)));
            Some(Made { file: f, plays, runners, cloths })
        });
        Ok(Tobj { tobj, made, shown: [0; 2], drawn: Vec::new() })
    }

    /// Where its animation puts Ω's runners under the matrix `m`.
    pub fn runner_places(&self, m: &[V4; 4]) -> [V4; 2] {
        let mut out = [[0, 0, 0, ONE]; 2];
        let Some(made) = &self.made else { return out };
        let Some(play) = made.plays.first() else { return out };
        let mut posed = play.under(&made.file, piney_data::vu0::to_mat4(m), &[]);
        for (k, o) in made.runners.into_iter().enumerate() {
            if let Some(place) = o.and_then(|o| posed.place(o.index())) {
                out[k] = place;
            }
        }
        out
    }

    /// `TOBJ::Draw` (0x005d08d0) on layer 5: nothing asleep; the fade in
    /// (to 0.8 for Δ and Λ, else 1) and out over its last 100 frames; the
    /// matrix at its place; `tobjSeLoop` while its transparency is not 0
    /// (Ω's sleigh calls too, but nothing started a hum for it); Ω's
    /// runners where its animation puts their dummies.
    fn draw_tobj(&mut self, volume: Volume, out: &mut Vec<MapEvent>) {
        self.drawn.clear();
        let Some(t) = &mut self.tobj else { return };
        if t.sleep != 0 {
            return;
        }
        let cap = if matches!(t.server, 0 | 2) { 0x3f4c_cccd } else { ONE };
        let mut shown = if t.server == 0 { 0x3f4c_cccd } else { ONE };
        if t.timer > 100 && ee::lt(t.alpha, ONE) {
            t.alpha = ee::add(t.alpha, 0x3c23_d70a);
            if !ee::le(t.alpha, cap) {
                t.alpha = cap;
            }
            shown = t.alpha;
        }
        if t.timer < 100 {
            t.alpha = ee::sub(t.alpha, 0x3c23_d70a);
            if ee::lt(t.alpha, 0) {
                t.alpha = 0;
            }
            shown = t.alpha;
        }
        if t.server == 3 {
            t.rot = [0x3f86_0a92, 0, 0, t.rot[3]];
        }
        let m = piney_data::vu0::pos_rot_zyx(t.pos, [t.rot[0], t.rot[1], t.rot[2], 0]);
        if matches!(t.server, 0 | 2 | 4) && t.alpha & 0x7fff_ffff != 0 {
            out.push(MapEvent::SeLoop(t.pos, t.alpha));
        }
        if t.far {
            return;
        }
        let length = if volume.first() { 0x4000_0000 } else { 0x4040_0000 };
        let shadow = (ee::mul(length, t.pos[2]), ((ee::to_int(ee::mul(0x4380_0000, t.alpha)) + 1) >> 1) as u8);
        let (rot, server) = (t.rot, t.server);
        self.drawn.push(TobjDraw { play: 0, matrix: m, alpha: shown, shadow });
        if server == 4 {
            for (k, p) in self.runner_places(&m).into_iter().enumerate() {
                let m = piney_data::vu0::pos_rot_zyx(p, [rot[0], 0, rot[2], 0]);
                self.drawn.push(TobjDraw { play: 1 + k, matrix: m, alpha: shown, shadow });
            }
        }
    }
}

impl MapSystem for Tobj {
    /// `Move`, then `Draw`; its animations on while it is awake.
    fn step(&mut self, hook: Hook, cx: &mut StepCx, _: &mut Others) {
        if hook != Hook::Draw || self.tobj.is_none() {
            return;
        }
        let rng = &mut *cx.carried.field_rand;
        if let Some(t) = &mut self.tobj {
            let cloth = &mut cx.carried.ambient.cloth;
            t.step(&Env::of(cx.core, cx.view), cloth, rng);
            self.shown = cloth.shown;
        }
        let mut out = Vec::new();
        self.draw_tobj(cx.core.hits.volume, &mut out);
        cx.events.extend(out);
        let awake = self.tobj.as_ref().is_some_and(|t| t.sleep == 0);
        if let Some(Made { file, plays, .. }) = &mut self.made
            && awake
        {
            plays.iter_mut().for_each(|p| {
                p.forward(file);
            });
        }
        (0..self.drawn.len()).for_each(|k| cx.put(Kind::Tobj, Piece::Anim(k)));
    }

    /// On charLayer with its shadow; the balloon's cloths' V as `Move`
    /// left them.
    fn draw<'a>(&'a self, piece: Piece, _: &DrawCx<'a>) -> Option<Request<'a>> {
        let Piece::Anim(k) = piece else { return None };
        let d = self.drawn.get(k)?;
        let made = self.made.as_ref()?;
        let (file, play) = (&made.file, made.plays.get(d.play)?);
        let mut rows = play.uv_rows(file);
        if self.tobj.as_ref().is_some_and(|t| t.server == 1) {
            for (o, set) in made.cloths.into_iter().zip(self.shown) {
                let Some(mat) = o.map(ObjId::index) else { continue };
                let Some(m) = file.scene.materials.get(&mat) else { continue };
                let v = ((set as u16).wrapping_sub(m.crop_v) >> 4) as u8;
                rows.entry(mat).or_insert([0, 0])[1] = v;
            }
        }
        Some(Request::Posed {
            file,
            play,
            root: piney_data::vu0::to_mat4(&d.matrix),
            layer: crate::field::area::ambient_layer(5),
            rows: Cow::Owned(rows),
            alpha: ee::f(d.alpha),
            edit: None,
            shadow: Some(d.shadow),
        })
    }
}
