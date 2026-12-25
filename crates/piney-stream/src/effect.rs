//! A stream's own effect task: `ccSetStreamDemoThread` (0x001979c0) starts the
//! task `StreamDemoFuncTbl` (0x0034f420) names for the scene, priority 96, and
//! the scene's 0x8010 notes cue it. Each [`Task`] keeps a `ccStrEffectCtrl`
//! ([`Ctrl`]: raster-noise bands, a fade, a feedback, an inversion, shades).
//! Most only say what happens as they start, at a scene frame and on a cue:
//! those are the rows of [`crate::script`]. The task runs once a game frame
//! after the scene's task (24) and stops when `DelSceneObject` clears state
//! 0x40 (docs/engine/stream.md, "The effect tasks").

use crate::file;
use crate::scene::{Loaded, Scene};
use crate::script::Scripted;
use piney_data::cc::PI;
use piney_data::field::ee;
use piney_data::volume::Volume;
use piney_desktop::draw::fade::{self, ScFade};
use piney_desktop::draw::layers::FONT_LAYER;
use piney_desktop::draw::noiz::{Band, EffView, Sampling, reverse_prim};
use piney_desktop::draw::view::Frame;
use piney_render::{Cmd, DepthFog, Prim};

/// The C library's `rand` (newlib, 0x00133a38), the whole game's one
/// generator in main's memory (`piney_data::rand`).
pub use piney_data::rand::Rand;

/// A cue as `ccSetStreamDemoNote` queues it: the note's param, and its
/// object (the index its first word names; the game keeps the object's
/// pointer, `ccAnmNote` +0x10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Cue {
    pub param: u32,
    pub obj: u32,
}

/// What a task's pass is given: its cues as `ccSetStreamDemoNote` queued them
/// this frame, the scene's frame (it has read its next one by then) and its
/// last, and `ctrl` bit 0, the scene held.
#[derive(Clone, Copy, Debug)]
pub struct Now<'a> {
    pub cues: &'a [Cue],
    pub frame: u32,
    pub end: u32,
    pub paused: bool,
}

impl<'a> Now<'a> {
    /// The cues as every task takes them: the last queued first.
    pub fn last_first(&self) -> impl Iterator<Item = &'a Cue> + use<'a> {
        self.cues[..self.cues.len().min(MAX_CUES)].iter().rev()
    }

    /// The scene's frames left, None at its end.
    pub fn left(&self) -> Option<u32> {
        Some(self.end.wrapping_sub(self.frame)).filter(|&n| n != 0)
    }
}

/// What the tasks read from the executable.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Tables {
    /// The disc's, whose `tables::stream` the scripted tasks read.
    pub volume: Volume,
    /// The skill's name the drain movie puts on its banner; None: no banner
    /// (the game makes none while `game` is missing or its status is 2 or
    /// 7). Its texture is not the executable's: the player of the stream
    /// gives it ([`crate::Options::skill_names`]).
    pub banner: Option<Banner>,
    /// Stream 15's event tables and rock scales.
    pub ending: crate::ending::Tables,
    /// `Func_str1070`'s creators, models and chunks.
    pub parts_1070: crate::circling::Tables1070,
    /// Stream 24's (Mutation's opening) event table and texts.
    pub opening: crate::opening::Tables,
    /// `saveData.parodyFlag`: Parody Mode's texts.
    pub parody: bool,
}

impl Tables {
    /// The volume's (`tables::stream`).
    pub fn read(volume: Volume) -> Tables {
        Tables {
            volume,
            banner: None,
            ending: crate::ending::Tables::read(volume),
            parts_1070: crate::circling::Tables1070::read(volume),
            opening: crate::opening::Tables::read(volume),
            parody: false,
        }
    }

    /// The rotations of the hit marks `scene`'s task places, in degrees.
    pub(crate) fn hit_rots(&self, scene: &str) -> Vec<[u32; 3]> {
        let t = piney_data::tables::stream::of(self.volume);
        let rows = match scene {
            "str0250" => std::slice::from_ref(&t.hit_rot_0250),
            "str0301" => std::slice::from_ref(&t.hit_rot_0301),
            _ => t.hit_rots.iter().find(|r| r.scene == scene).map_or(&[][..], |r| r.rows),
        };
        rows.iter().map(|r| r.map(f32::to_bits)).collect()
    }

    /// The texts `scene`'s task puts up, each its four lines, as the save's
    /// Parody Mode has them.
    pub(crate) fn texts(&self, scene: &str) -> Vec<Vec<Vec<u8>>> {
        use piney_data::tables::{sjis, stream};
        let Some(t) = stream::of(self.volume).task_texts.iter().find(|t| t.scene == scene) else { return Vec::new() };
        let texts = if self.parody { t.parody } else { t.text };
        let lines = |t: &stream::TaskText| -> Vec<Vec<u8>> {
            let lines = t.lines.unwrap_or_default();
            (0..4).map(|i| lines.get(i).map_or_else(Vec::new, |s| sjis::encode(s))).collect()
        };
        texts.iter().map(lines).collect()
    }
}

/// A row of `bossSkillNameTbl` read: its texture, the texture's height, its
/// line in it, and the row.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Banner {
    pub skill: usize,
    pub tex: piney_render::TexRef,
    pub tex_h: i32,
    pub line: i32,
}

/// A task's `SetFog` on the scene's draw environment, and the objects it
/// takes out of it (`fogSW` bit 3 cleared) by name.
pub(crate) fn set_fog(loaded: &Loaded, scene: &mut Scene, fog: DepthFog, off: &[&str]) {
    scene.fog = Some(fog);
    for name in off {
        if let Some(o) = find_entry(loaded, scene.file, name)
            && let Some(&i) = scene.by_obj.get(&o)
        {
            scene.fog_off.insert(i);
        }
    }
}

/// A hit mark at `obj` turned by the `n`th row of `table` (degrees; a row
/// past it is 0): `pi * deg / 180` in the EE's float.
pub(crate) fn hit_mark(table: &[[u32; 3]], obj: u32, n: usize) -> HitMark {
    const HALF_TURN: u32 = 0x4334_0000;
    let deg = table.get(n).copied().unwrap_or_default();
    HitMark { obj, rot: deg.map(|d| ee::div(ee::mul(PI, d), HALF_TURN)) }
}

/// `effHitMarkStr(pos, rot, strEffLayer)` (0x001cc620): a hit mark the
/// task starts at the note's object - its `lwMatrix` translation - turned
/// by `rot` (radians, f32 bits, `pi * deg / 180` in the EE's float). The
/// mark is a `ccEffect` the stream's effect task (`ccThEffectStr`, priority
/// 80) draws on layer 20 from the next frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HitMark {
    pub obj: u32,
    pub rot: [u32; 3],
}

/// `effTransferStr(pos, height, strEffLayer)` (0x001ce220): the arrival's
/// rings (stream effect controller -2) the task starts at the note's
/// object for a character `height` high (f32 bits).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Transfer {
    pub obj: u32,
    pub height: u32,
}

/// `ccSetStreamDemoThread`'s key into `StreamDemoFuncTbl` for a scene file:
/// a parody file's trailing `p` dropped, then `str7Nxx` (N 0-4) read as
/// `str7N00`, `str88xx` as `str8800` and `str8Nxx` (N 1-3) as `str8000`.
pub fn task_name(stem: &str) -> String {
    let mut n: Vec<u8> = stem.strip_suffix('p').unwrap_or(stem).bytes().collect();
    if n.len() >= 7 {
        let tail: &[u8] = match (n[3], n[4]) {
            (b'7', b'0'..=b'4') | (b'8', b'8') => b"00",
            (b'8', b'1'..=b'3') => b"000",
            _ => b"",
        };
        let at = 7 - tail.len();
        n[at..7].copy_from_slice(tail);
    }
    String::from_utf8_lossy(&n).into_owned()
}

/// Whether `volume`'s `StreamDemoFuncTbl` has a task of this name: a later
/// volume's scenes have none on an earlier disc.
pub fn listed(volume: Volume, name: &str) -> bool {
    piney_data::tables::stream::of(volume).effect_tasks.contains(&name)
}

/// `ccStream::GetSubstAdrsF(name, 0)` (0x00144630) over the scene file's
/// own index: an entry of that name, or an ExtObj whose final target has
/// it (`ccMatchIndex` 0x00101ad0); `#` entries are skipped.
pub fn find_entry(loaded: &Loaded, f: usize, name: &str) -> Option<u32> {
    let file = &loaded.files[f];
    (1..file.sf.ccs.objects.len() as u32).find(|&o| {
        if file.external(o) {
            return false;
        }
        if file.setup.kind.get(&o) == Some(&file::EXT_OBJ) {
            loaded.follow(f, o).and_then(|(g, t, _)| loaded.files[g].name(t)) == Some(name)
        } else {
            file.name(o) == Some(name)
        }
    })
}

/// The task's own layer (`new ccLayer`, `Init(100, sysLayer's view)`),
/// where the raster noise draws.
pub const EFFECT_LAYER: i16 = 100;
/// `strEffLayer`: the effect objects' layer (`RequestStrPlay`'s, priority
/// 20), where the tasks' hit marks and transfers draw.
pub const STR_EFF_LAYER: i16 = 20;

/// The skill banner's layer: `ccLayer::Init(101, 0)`, a view of its own.
pub const BANNER_LAYER: i16 = 101;

/// `SetNoize(20)` each frame.
const NOISE_AMP: i32 = 20;
const NOISE_BANDS: usize = 8;
/// `ccBufferSampling_sc`'s scale before any `SetReflex` (1.015).
const REFLEX_START: u32 = 0x3f81_eb85;

pub(crate) const FADE_WHITE: (u32, u32) = (0x00ff_ffff, 0x80ff_ffff);

/// The most cues `ccSetStreamDemoNote` queues in a frame (`eventExNoteTbl`).
pub const MAX_CUES: usize = 8;

/// One `ccRasterNoizeSD`: a `ccRasterNoize` band and its drift.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Noise {
    pub band: Band,
    pub move_y: i32,
    pub offs_y: i32,
    pub pos_y: i32,
    pub time: i32,
}

impl Noise {
    /// `ccRasterNoize::Init` (0x00106170), then `SetNoize(32)`.
    fn new(view: &EffView, rand: &mut Rand) -> Noise {
        Noise { band: Band::new(view, &mut || rand.rand()), move_y: 0, offs_y: 0, pos_y: 0, time: 0 }
    }

    /// Cue 11's, and a spent band's, new band `i`: `rand` for its row, its
    /// height, its drift and its life, in that order.
    fn restart(&mut self, i: usize, view: &EffView, rand: &mut Rand) {
        let y = rand.rand() % 50 + 48 * i as i32;
        let h = rand.rand() % 11 + 2;
        self.offs_y = 0;
        self.pos_y = y;
        self.move_y = rand.rand() % 32 - 16;
        self.time = rand.rand() % 15 + 5;
        self.band.set_yh(view, y, h);
    }
}

/// `ccBufferSampling_sc`: the feedback and its fade.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Feedback {
    /// `SetReflex`'s scale about the view's centre (f32 bits), both axes.
    pub scale: u32,
    /// Its turn (radians, f32 bits).
    pub roll: u32,
    /// `ccBufferSampling.color`: RGBA with R in the low byte; A is the
    /// blend's weight.
    pub colour: u32,
    /// 0 off, 1 on, 2 fading out.
    pub flag: u8,
    pub exec_time: i32,
    pub fade_time: i32,
    pub fade_alpha1: i32,
    pub fade_alpha0: i16,
    /// What stream 15's tasks set after `SetReflex`: the picture's offset
    /// in sixteenths of the view's height (+0x24) and the depth it is drawn
    /// at (+0x08), f32 bits.
    pub offset_y: u32,
    pub z: u32,
}

impl Feedback {
    /// `SetReflex(scale, 0, colour)`, on (the cues' form).
    pub(crate) fn reflex(&mut self, scale: u32, colour: u32) {
        self.reflex_turned(scale, 0, colour);
    }

    /// `SetReflex(scale, roll, colour)`, on.
    pub(crate) fn reflex_turned(&mut self, scale: u32, roll: u32, colour: u32) {
        *self = Feedback {
            scale,
            roll,
            colour,
            flag: 1,
            exec_time: 0,
            fade_time: 0,
            fade_alpha1: 0,
            fade_alpha0: 0,
            offset_y: 0,
            z: 0,
        };
    }

    /// A fade ready: the alpha to `to` over `frames` (`fadeAlpha0` `to`,
    /// `fadeAlpha1` the way there from the colour's alpha, a signed byte, in
    /// 1/4096, divided as C divides).
    pub(crate) fn ready(&mut self, to: i16, frames: i32) {
        let a = i32::from((self.colour >> 24) as u8 as i8);
        self.fade_alpha0 = to;
        self.fade_alpha1 = ((a - i32::from(to)) << 12) / frames;
        self.fade_time = frames;
    }

    /// `SetReflex(scale, 0, colour)` on for `exec` frames, then fading out
    /// over `fade` frames.
    pub(crate) fn reflex_timed(&mut self, scale: u32, colour: u32, exec: i32, fade: i32) {
        self.reflex(scale, colour);
        self.exec_time = exec;
        self.ready(0, fade);
    }

    /// Off: `flag`, `execTime` and `fadeTime` 0.
    pub(crate) fn off(&mut self) {
        self.flag = 0;
        self.exec_time = 0;
        self.fade_time = 0;
    }

    /// `ccBufferSampling::MakePacket` (0x00106dd0) at this scale and
    /// colour, on a layer with `view`.
    fn prim(&self, view: &EffView) -> Prim {
        let mut s = Sampling::reflex(self.scale, self.roll, self.colour);
        s.offset[1] = self.offset_y;
        s.z = self.z;
        s.prim(view)
    }
}

/// `ccScFade_sc` with its one element.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Fade {
    /// `flag`: `SendPacket` each frame.
    pub on: bool,
    pub cnt: u32,
    pub tcnt: u32,
    pub col0: u32,
    pub col1: u32,
}

impl Fade {
    /// `DeleteFade`, then `EntryFade(t, c0, c1, view rect)` into the freed
    /// element.
    pub(crate) fn entry(&mut self, t: u32, c0: u32, c1: u32) {
        *self = Fade { on: true, cnt: 0, tcnt: t, col0: c0, col1: c1 };
    }
}

/// A task's packets for one frame: (layer, commands), in the order sent;
/// each goes to the front of its layer, as `ccLayer`'s lists take them.
pub type Draws = Vec<(i16, Vec<Cmd>)>;

/// `ccStrEffectCtrl` (0x20): what every effect task keeps - the eight noise
/// bands on the task's own layer (`ccRasterNoizeSDM_sc`), the fade
/// (`ccScFade_sc`), the feedback (`ccBufferSampling_sc`), the inversion
/// (`ccBufferReverce_sc`) and the buffer shades (`ccBufferShade_sc`). Its
/// +0x1c, a `ccMask`, is the drain movies' banner ([`banner`]).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Ctrl {
    pub(crate) volume: Volume,
    /// The feedback's layer; None: the scene has none (the game would crash).
    pub feedback_layer: Option<i16>,
    pub noise: Vec<Noise>,
    /// `ccRasterNoizeSDM_sc.flag`.
    pub noise_on: bool,
    pub feedback: Feedback,
    pub fade: Fade,
    /// `ccBufferReverce_sc.flag`.
    pub reverse: bool,
    /// `ccBufferShade_sc`: its shades, the first `count` drawn (last
    /// first) on the task's layer, and their fade.
    pub shades: Shades,
    /// The frame of the view the task's layers share (the scene's): the
    /// bands, the feedback and the inversion are drawn in it.
    pub frame: Frame,
    /// The one whose rectangle the fade covers: the same, but on Japan's
    /// Vols. 1 and 2 the whole screen.
    pub fade_frame: Frame,
}

impl Ctrl {
    /// The task's objects made: the eight noise bands' `Init` (drawing their
    /// numbers from `rand`); everything off.
    pub fn new(volume: Volume, feedback_layer: Option<i16>, rand: &mut Rand) -> Ctrl {
        Ctrl::framed(volume, feedback_layer, Frame::DEFAULT, rand)
    }

    /// As [`Ctrl::new`] after the task's `SetFrame` gave the scene's view
    /// `frame`.
    pub fn framed(volume: Volume, feedback_layer: Option<i16>, frame: Frame, rand: &mut Rand) -> Ctrl {
        let view = EffView::of(volume, &frame);
        Ctrl {
            volume,
            feedback_layer,
            noise: (0..NOISE_BANDS).map(|_| Noise::new(&view, rand)).collect(),
            noise_on: false,
            feedback: Feedback {
                scale: REFLEX_START,
                roll: 0,
                colour: 0,
                flag: 0,
                exec_time: 0,
                fade_time: 0,
                fade_alpha1: 0,
                fade_alpha0: 0,
                offset_y: 0,
                z: 0,
            },
            fade: Fade { on: false, cnt: 0, tcnt: 0, col0: 0, col1: 0 },
            reverse: false,
            shades: Shades::default(),
            frame,
            fade_frame: frame,
        }
    }

    /// The raster noise on: each band at a random row, height, drift and
    /// life.
    pub(crate) fn noise_start(&mut self, rand: &mut Rand) {
        let view = EffView::of(self.volume, &self.frame);
        for (i, n) in self.noise.iter_mut().enumerate() {
            n.restart(i, &view, rand);
        }
        self.noise_on = true;
    }

    /// The pass after the cues: the feedback, the fade, the noise (moved
    /// on unless the scene is held, `paused`), the inversion; the packets
    /// sent, in order.
    pub fn pass(&mut self, paused: bool, rand: &mut Rand) -> Draws {
        let view = EffView::of(self.volume, &self.frame);
        let mut out: Draws = Vec::new();
        let fb = &mut self.feedback;
        match fb.flag {
            1 => {
                if let Some(l) = self.feedback_layer {
                    out.push((l, vec![Cmd::Prim(fb.prim(&view))]));
                }
                if !paused && fb.exec_time != 0 {
                    fb.exec_time -= 1;
                    if fb.exec_time == 0 {
                        fb.flag = 2;
                    }
                }
            }
            2 => {
                if !paused {
                    fb.fade_time -= 1;
                    if fb.fade_time == 0 {
                        fb.flag = 0;
                        fb.exec_time = 0;
                        fb.fade_time = 0;
                        if fb.fade_alpha0 != 0 {
                            fb.flag = 1;
                        }
                    }
                }
                let a = (i32::from(fb.fade_alpha0) + (fb.fade_time.wrapping_mul(fb.fade_alpha1) >> 12)).clamp(0, 255);
                fb.colour = fb.colour & 0x00ff_ffff | (a as u32) << 24;
                if let Some(l) = self.feedback_layer {
                    out.push((l, vec![Cmd::Prim(fb.prim(&view))]));
                }
            }
            _ => {}
        }
        if self.fade.on {
            // ccScFade::SendPacket: the element at its count, then one on,
            // held at the end.
            let fd = &mut self.fade;
            let mut ctx = piney_desktop::draw::anm::Ctx::new(piney_desktop::draw::view::View::default());
            let f = &self.fade_frame;
            fade::draw_rect(&mut ctx, FONT_LAYER, [f.x, f.y, f.w, f.h], fd.col0, fd.col1, fd.cnt, fd.tcnt);
            out.push((FONT_LAYER, ctx.layers.flatten()));
            fd.cnt = (fd.cnt + 1).min(fd.tcnt);
        }
        if self.noise_on {
            if !paused {
                for (i, n) in self.noise.iter_mut().enumerate() {
                    n.band.set_noize(&view, NOISE_AMP, &mut || rand.rand());
                    n.offs_y += n.move_y;
                    n.band.set_y(&view, n.pos_y + (n.offs_y >> 4));
                    n.time -= 1;
                    if n.time <= 0 {
                        n.restart(i, &view, rand);
                    }
                }
            }
            for n in &self.noise {
                out.push((EFFECT_LAYER, vec![Cmd::Prim(n.band.prim(&view))]));
            }
        }
        if self.reverse {
            out.push((EFFECT_LAYER, vec![Cmd::Prim(reverse_prim(&view))]));
        }
        let sh = &mut self.shades;
        let n = sh.count.min(sh.list.len());
        if sh.fade_cnt != 0 {
            let a = sh.fade_base.wrapping_add(((sh.fade_rate.wrapping_mul(i32::from(sh.fade_cnt))) >> 16) as i16);
            for s in sh.list[..n].iter_mut().rev() {
                s.colour = (a as u32) << 24 | s.colour & 0x00ff_ffff;
            }
            sh.fade_cnt -= 1;
        }
        for s in sh.list[..n].iter().rev() {
            out.push((EFFECT_LAYER, vec![Cmd::Prim(s.prim(&view))]));
        }
        out
    }
}

/// `ccBufferShade_sc` (0xf8): four `ccBufferSampling`s, the number drawn
/// (+0xe8), and a fade of their alpha (+0xea it, +0xec frames left, +0xee
/// its base, +0xf0 its step in 1/65536).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Shades {
    pub list: Vec<Sampling>,
    pub count: usize,
    pub fade_cnt: i16,
    pub fade_base: i16,
    pub fade_rate: i32,
}

/// The shades a task sets: `SetShade(0, 896, 0, size - i, size - i, z_i,
/// colour)` for `n` of them, the depth `z` then `z * k`.
#[derive(Clone, Copy, Debug)]
pub struct Shade {
    pub z: f32,
    pub k: f32,
    pub n: u8,
    pub size: u8,
    pub colour: u32,
}

/// `n` shades, the first of 256 texels.
pub(crate) const fn shade(z: f32, k: f32, n: u8) -> Shade {
    Shade { z, k, n, size: 8, colour: 0x4080_8080 }
}

impl Shade {
    /// At another alpha.
    pub(crate) const fn alpha(self, alpha: u8) -> Shade {
        Shade { colour: (alpha as u32) << 24 | 0x0080_8080, ..self }
    }

    /// The first of 128 texels.
    pub(crate) const fn small(self) -> Shade {
        Shade { size: 7, ..self }
    }
}

impl Shades {
    /// These drawn from now on; a fade under way goes on.
    pub(crate) fn set(&mut self, s: Shade) {
        let mut z = s.z.to_bits();
        self.list.clear();
        for i in 0..s.n {
            self.list.push(Sampling::shade_own(s.size - i, s.size - i, z, s.colour));
            z = ee::mul(z, s.k.to_bits());
        }
        self.count = usize::from(s.n);
    }
}

/// The skill name's banner (`ccMask` +0x1c of `ccStrEffectCtrl`), each
/// pass: row `n` of the texture, 256 x 20 texels, at (128, 10) on a layer
/// of the default view, colour 0x80 at transparency 1.
pub(crate) fn banner(tex: &piney_render::TexRef, tex_h: i32, n: i32) -> Vec<Cmd> {
    use piney_desktop::draw::sprite::Sprite;
    let mut sp = Sprite::mask(BANNER_LAYER, tex.clone(), tex_h, 128);
    sp.transp = 1.0;
    sp.wu = 0;
    sp.wv = n * 5 * 64;
    sp.wi = 1;
    sp.sx = 256.0;
    sp.sy = 20.0;
    sp.su = 256;
    sp.sv = 20;
    sp.dx = 128.0;
    sp.dy = 10.0;
    sp.make_packet(0, &piney_desktop::draw::view::LayerView::default_layer());
    let mut ctx = piney_desktop::draw::anm::Ctx::new(piney_desktop::draw::view::View::default());
    sp.send(&mut ctx.layers);
    ctx.layers.flatten()
}

/// The effect task a scene runs.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Task {
    /// The tasks that are lists of what happens when.
    Scripted(Box<Scripted>),
    Str0580(Box<crate::ending::Str0580>),
    Str0581(Box<crate::ending::Str0581>),
    Str0710(Box<crate::opening::Str0710>),
    Str1070(Box<crate::circling::Str1070>),
}

/// The scene a task reads objects from: `GetSubstAdrsF` over the scene
/// file ([`find_entry`]) and the node's `lwMatrix` translation now.
#[derive(Clone)]
pub struct SceneWorld<'a> {
    pub loaded: &'a Loaded,
    pub scene: &'a Scene,
}

impl crate::ending::World for SceneWorld<'_> {
    fn find(&self, name: &str) -> Option<u32> {
        find_entry(self.loaded, self.scene.file, name)
    }

    fn position(&self, obj: u32) -> [u32; 4] {
        let w = self.scene.by_obj.get(&obj).map_or([[0; 4]; 4], |&i| self.scene.world(i));
        [w[3][0], w[3][1], w[3][2], w[3][3]]
    }
}

impl Task {
    /// `ccSetStreamDemoThread`'s task for the scene file `stem`
    /// ([`task_name`]), started on `scene`; None when it has none.
    /// `screen` is `scFadeDef`.
    pub fn start(
        stem: &str,
        loaded: &Loaded,
        scene: &mut Scene,
        tables: &Tables,
        screen: &mut ScFade,
        rand: &mut Rand,
    ) -> Option<Task> {
        let name = task_name(stem);
        if !listed(tables.volume, &name) {
            return None;
        }
        if let Some(script) = crate::script::Script::of(&name) {
            return Some(Task::Scripted(Box::new(Scripted::start(script, loaded, scene, tables, screen, rand))));
        }
        Some(match name.as_str() {
            crate::ending::STR0580 => {
                let world = SceneWorld { loaded, scene };
                Task::Str0580(Box::new(crate::ending::Str0580::new(&tables.ending, &world, rand)))
            }
            crate::ending::STR0581 => {
                set_fog(loaded, scene, crate::ending::fog_0581(), &crate::ending::FOG_OFF_0581);
                let world = SceneWorld { loaded, scene };
                Task::Str0581(Box::new(crate::ending::Str0581::new(&tables.ending, &world, rand)))
            }
            crate::circling::STR1070 => {
                Task::Str1070(Box::new(crate::circling::Str1070::new(&tables.parts_1070, rand)))
            }
            crate::opening::STR0710 => {
                let world = SceneWorld { loaded, scene };
                Task::Str0710(Box::new(crate::opening::Str0710::new(&tables.opening, &world, tables.parody, rand)))
            }
            _ => return None,
        })
    }

    /// One pass of the task's loop over `world`, the scene's objects; the
    /// packets sent, in order.
    pub fn step(&mut self, world: &dyn crate::ending::World, now: &Now, screen: &mut ScFade, rand: &mut Rand) -> Draws {
        match self {
            Task::Scripted(t) => t.step(now, screen, rand),
            Task::Str0580(t) => t.step(world, now.cues, now.frame, now.paused, rand),
            Task::Str0581(t) => t.step(world, now.cues, now.frame, now.paused, rand),
            Task::Str0710(t) => t.step(world, now.cues, now.frame, now.paused, rand),
            Task::Str1070(t) => t.step(now, rand),
        }
    }

    /// The hit marks the last pass started.
    pub fn take_marks(&mut self) -> Vec<HitMark> {
        if let Task::Scripted(t) = self { t.take_marks() } else { Vec::new() }
    }

    /// The transfers the last pass started.
    pub fn take_transfers(&mut self) -> Vec<Transfer> {
        match self {
            Task::Scripted(t) => t.take_transfers(),
            Task::Str0581(t) => t.take_transfers(),
            _ => Vec::new(),
        }
    }

    /// The parts drawn in the last pass (streams 15, 24 and 34).
    pub fn part_draws(&self) -> &[crate::ending::PartDraw] {
        match self {
            Task::Scripted(_) => &[],
            Task::Str0580(t) => t.part_draws(),
            Task::Str0581(t) => t.part_draws(),
            Task::Str0710(t) => t.part_draws(),
            Task::Str1070(t) => t.part_draws(),
        }
    }

    /// The fog the last pass set on the scene (`SetFog` mid-scene).
    pub fn take_fog(&mut self) -> Option<DepthFog> {
        if let Task::Scripted(t) = self { t.take_fog() } else { None }
    }

    /// The scene view's `divZ` the task's start or its last pass set.
    pub fn take_div_z(&mut self) -> Option<u32> {
        if let Task::Scripted(t) = self { t.take_div_z() } else { None }
    }

    /// The effect file whose `EFF_x001` the parts' puffs draw.
    pub fn puff_file(&self) -> &'static str {
        match self {
            Task::Str0710(_) => crate::opening::EFF_FILE,
            Task::Str1070(_) => crate::circling::EFF_FILE,
            _ => crate::ending::EFF_FILE,
        }
    }

    /// The text lines drawn in the last pass.
    pub fn text_draws(&self) -> &[crate::opening::TextDraw] {
        match self {
            Task::Str0710(t) => t.text_draws(),
            Task::Scripted(t) => t.text_draws(),
            _ => &[],
        }
    }

    pub fn ctrl(&self) -> &Ctrl {
        match self {
            Task::Scripted(t) => &t.ctrl,
            Task::Str0580(t) => &t.ctrl,
            Task::Str0581(t) => &t.ctrl,
            Task::Str0710(t) => &t.ctrl,
            Task::Str1070(t) => &t.ctrl,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// newlib's generator from its seed: the first numbers.
    #[test]
    fn rand_is_newlibs() {
        let mut r = Rand::default();
        let v: Vec<i32> = (0..3).map(|_| r.rand()).collect();
        assert_eq!(v, [1_481_765_933, 1_085_377_743, 1_270_216_262]);
    }

    #[test]
    fn task_names_fold() {
        assert_eq!(task_name("str0001"), "str0001");
        assert_eq!(task_name("str0001p"), "str0001");
        assert_eq!(task_name("str7123"), "str7100");
        assert_eq!(task_name("str8812"), "str8800");
        assert_eq!(task_name("str8234"), "str8000");
        assert_eq!(task_name("str6100"), "str6100");
    }

    /// `ccRasterNoize::Init` makes 27-row bands (24 lines of 384 truncated
    /// on the EE) and draws 8 x 27 numbers.
    #[test]
    fn start_draws_216_numbers() {
        let mut r = Rand::default();
        let c = Ctrl::new(Volume::Inf, Some(EFFECT_LAYER), &mut r);
        assert!(c.noise.iter().all(|n| n.band.h == 27));
        let mut check = Rand::default();
        for _ in 0..216 {
            check.rand();
        }
        assert_eq!(r, check);
        assert_eq!(check.0, 5_194_877_864_407_658_025);
    }

    #[test]
    fn shades_double() {
        let mut s = Shades::default();
        s.set(shade(310.0, 2.0, 2));
        assert_eq!(s.list.iter().map(|s| f32::from_bits(s.z)).collect::<Vec<_>>(), [310.0, 620.0]);
    }
}
