//! The effect tasks that are lists: what each does as it starts, at set
//! scene frames and on its cues. The game writes every one out as a
//! function of its own (`StreamDemoFuncTbl`); all share the same loop, so
//! here the function is a row ([`Script`], the rows in [`SCRIPTS`]) and the
//! loop is [`Scripted`]. The few with parts flying about are in
//! [`crate::ending`], [`crate::opening`] and [`crate::circling`].

use piney_desktop::draw::fade::ScFade;
use piney_desktop::draw::view::Frame;
use piney_render::DepthFog;
use piney_world::ee;

use crate::effect::{
    BANNER_LAYER, Banner, Ctrl, Cue, Draws, EFFECT_LAYER, HitMark, Now, Rand, Shade, Tables, Transfer, banner,
    find_entry, hit_mark, set_fog,
};
use crate::opening::{TextDraw, TextLines};
use crate::scene::Scene;

mod table;
pub use table::SCRIPTS;

/// `SetFog`'s arguments: the depths the fog starts and ends at, how much of
/// it there is from `far` on, in percent, and its colour. Without the percent
/// the game's other `SetFog`: all of it.
#[derive(Clone, Copy, Debug)]
pub struct Fog {
    pub near: f32,
    pub far: f32,
    pub percent: Option<f32>,
    pub colour: u32,
}

impl Fog {
    const fn new(near: f32, far: f32, percent: f32, colour: u32) -> Fog {
        Fog { near, far, percent: Some(percent), colour }
    }

    const fn whole(near: f32, far: f32, colour: u32) -> Fog {
        Fog { near, far, percent: None, colour }
    }

    pub fn by_depth(self) -> DepthFog {
        let [r, g, b, _] = self.colour.to_le_bytes();
        match self.percent {
            Some(percent) => DepthFog::set_fog(self.near, self.far, 0.0, percent, [r, g, b]),
            None => DepthFog::whole(self.near, self.far, [r, g, b]),
        }
    }
}

/// `SetFog(0, 0, 0, 0, 0)`: no fog.
const NO_FOG: Fog = Fog::new(0.0, 0.0, 0.0, 0);

/// A colour a fade starts from and the one it goes to.
pub type Ramp = (u32, u32);

/// One thing a task does. The feedback's colour is 0x808080 in every one,
/// so only its alpha is given.
#[derive(Clone, Copy, Debug)]
pub enum Do {
    /// The raster noise on, every band anew, or off.
    Noise(bool),
    /// The inversion on or off.
    Invert(bool),
    /// `SetReflex(scale, 0, colour)`: the feedback on.
    Reflex(f32, u8),
    /// The feedback on, turned by so many radians.
    Turned(f32, f32, u8),
    /// The feedback on with a fade ready: after `on` frames (0: when told,
    /// [`Do::Fading`]) its alpha goes to `to` over `fade` frames.
    Timed {
        scale: f32,
        alpha: u8,
        on: i32,
        to: i16,
        fade: i32,
    },
    /// `Timed`, fading when told, over so many frames. Japan's Vol. 1
    /// gives its colour, 0x808080, for the frames (InfJp
    /// SLPS_251.21:0x00181c5c), so there it is simply gone.
    TimedOrGone(f32, u8, i32),
    /// The feedback into the fade made ready; with none it draws at
    /// alpha 0 from then on.
    Fading,
    /// The feedback, as it is, fading out over so many frames.
    FadeAway(i32),
    ReflexOff,
    /// The task's own fade over so many frames.
    Fade(u32, Ramp),
    /// The task's own fade over the scene's frames left, 1 at its end.
    FadeToEnd(Ramp),
    /// The same as Infection's tasks have it: all the scene's at its end.
    FadeToEndOrWhole(Ramp),
    /// The task's own fade not drawn any more.
    FadeOff,
    Shades(Shade),
    ShadesOff,
    /// The shades' alpha from one to another over so many frames.
    ShadesFade {
        frames: i16,
        from: i16,
        to: i16,
    },
    /// `effTransferStr` at the note's object, `charHeightTbl`'s row high.
    Transfer(usize),
    /// `effHitMarkStr` at the note's object, turned by the next row of the
    /// scene's table; a task may keep two counts.
    Mark(usize),
    /// The same by the scene's one rotation.
    MarkFirst,
    /// The scene's text of that number into the free block.
    Text(usize),
    /// Its next text.
    TextNext,
    /// The text up fading out.
    TextOut,
    SetFog(Fog),
    /// The scene view's `divZ`, where VU1 clips.
    DivZ(f32),
    /// The feedback breathing, or no more.
    Pulse(bool),
    /// White flicker at random, the first after 25 frames, or no more.
    Flicker(bool),
    /// `scFadeDef`, the game's own screen fader, emptied.
    ScreenInit,
    /// A fade on it over so many frames.
    Screen(i16, Ramp),
    /// A fade on it over the scene's frames left, 1 at its end.
    ScreenToEnd(Ramp),
}

/// The colour of a feedback of that alpha.
const fn grey(alpha: u8) -> u32 {
    (alpha as u32) << 24 | 0x0080_8080
}

/// What some cues do.
pub type On = (&'static [u32], &'static [Do]);

/// Where a task's feedback draws.
#[derive(Clone, Copy, Debug)]
pub enum FeedbackLayer {
    /// The task's own layer.
    Own,
    /// The scene's layer of that name.
    Named(&'static str),
}

/// An effect task.
#[derive(Clone, Copy, Debug)]
pub struct Script {
    /// The scenes `StreamDemoFuncTbl` names it for; the first also names
    /// its rows in the volume's tables.
    pub scenes: &'static [&'static str],
    /// `SetFrame` on the scene's view: a letterbox.
    pub frame: Frame,
    pub fog: Option<Fog>,
    /// The objects taken out of the fog.
    pub fog_off: &'static [&'static str],
    /// Objects whose models write no Z (`ccObj::SetRenderState`).
    pub no_z_write: &'static [&'static str],
    pub feedback: FeedbackLayer,
    /// `bossSkillNameTbl`'s row on the banner.
    pub banner: Option<usize>,
    pub start: &'static [Do],
    /// At a scene frame, before that pass's cues.
    pub frames: &'static [(u32, &'static [Do])],
    pub cues: &'static [&'static [On]],
    /// A cue `cues` has not, by its last digit.
    pub digits: &'static [&'static [On]],
    /// What a text's alpha gains a frame as it fades in.
    pub text_step: f32,
    /// It outlives its scene: once the next scene has started it goes on
    /// passing, with no cues, until the one after that has.
    pub outlives: bool,
}

/// A task that does nothing: what the rows leave unsaid.
const PLAIN: Script = Script {
    scenes: &[],
    frame: Frame::DEFAULT,
    fog: None,
    fog_off: &[],
    no_z_write: &[],
    feedback: FeedbackLayer::Own,
    banner: None,
    start: &[],
    frames: &[],
    cues: &[],
    digits: &[],
    text_step: 0.05,
    outlives: false,
};

impl Script {
    /// The task `StreamDemoFuncTbl` names for `scene` (as
    /// [`crate::effect::task_name`] gives it).
    pub fn of(scene: &str) -> Option<&'static Script> {
        SCRIPTS.iter().find(|s| s.scenes.contains(&scene))
    }

    /// Its name in the volume's tables.
    pub fn name(&self) -> &'static str {
        self.scenes[0]
    }

    fn on_cue(&self, cue: u32) -> &'static [Do] {
        let find = |of: &'static [&'static [On]], n: u32| of.iter().copied().flatten().find(|on| on.0.contains(&n));
        find(self.cues, cue).or_else(|| find(self.digits, cue % 10)).map_or(&[], |on| on.1)
    }
}

/// A running task keeps its script; a saved state keeps the script's name.
mod by_name {
    use super::Script;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(script: &&'static Script, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(script.name())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<&'static Script, D::Error> {
        let name = String::deserialize(d)?;
        Script::of(&name).ok_or_else(|| D::Error::custom(format!("no effect task {name}")))
    }
}

/// The feedback's angle a frame, and what it adds to the alpha 0x60.
const PULSE_TURN: u32 = 0x3d8e_fa35;
const PULSE_ALPHA: u32 = 0x4180_0000;
const PULSE_SCALE: f32 = 1.005;
/// The flicker's flash, and the frames before its first.
const FLICKER: Ramp = (0x40ff_ffff, 0);
const FLICKER_FIRST: i32 = 25;

/// An effect task running.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Scripted {
    #[serde(with = "by_name")]
    pub script: &'static Script,
    pub ctrl: Ctrl,
    /// The scene's hit mark rotations, and the marks placed by each count.
    rot: Vec<[u32; 3]>,
    marks_n: [usize; 2],
    heights: Vec<u32>,
    /// The scene's texts, the next one, the two blocks they show in and
    /// the block the next goes to.
    texts: Vec<Vec<Vec<u8>>>,
    text_n: usize,
    blocks: [TextLines; 2],
    block: usize,
    /// The feedback's angle while it breathes.
    pulse: bool,
    angle: u32,
    /// The frames to the next flash while it flickers.
    flicker: Option<i32>,
    banner: Option<Banner>,
    out: Out,
}

/// What a pass did besides its packets.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
struct Out {
    marks: Vec<HitMark>,
    transfers: Vec<Transfer>,
    texts: Vec<TextDraw>,
    fog: Option<DepthFog>,
    div_z: Option<u32>,
}

impl Scripted {
    /// The task started on `scene`: its fog, its letterbox, its objects.
    pub fn start(
        script: &'static Script,
        loaded: &crate::scene::Loaded,
        scene: &mut Scene,
        tables: &Tables,
        screen: &mut ScFade,
        rand: &mut Rand,
    ) -> Scripted {
        let f = scene.file;
        for name in script.no_z_write {
            if let Some(o) = find_entry(loaded, f, name)
                && let Some(&i) = scene.by_obj.get(&o)
                && let Some(model) = scene.nodes[i].model
            {
                scene.z_write_off.insert(model);
            }
        }
        if let Some(fog) = tables.fog(script) {
            set_fog(loaded, scene, fog.by_depth(), script.fog_off);
        }
        let layer = match script.feedback {
            FeedbackLayer::Own => Some(EFFECT_LAYER),
            FeedbackLayer::Named(name) => {
                find_entry(loaded, f, name).and_then(|o| loaded.files[f].setup.layers.as_ref()?.layers.get(&o).copied())
            }
        };
        let t = Scripted::on_layer(script, layer, tables, scene.frame_end, screen, rand);
        scene.frame = t.ctrl.frame;
        t
    }

    /// The task alone, with no scene to set up.
    pub fn alone(
        script: &'static Script,
        tables: &Tables,
        frame_end: u32,
        screen: &mut ScFade,
        rand: &mut Rand,
    ) -> Scripted {
        Scripted::on_layer(script, Some(EFFECT_LAYER), tables, frame_end, screen, rand)
    }

    fn on_layer(
        script: &'static Script,
        feedback: Option<i16>,
        tables: &Tables,
        frame_end: u32,
        screen: &mut ScFade,
        rand: &mut Rand,
    ) -> Scripted {
        let frame = tables.letterbox(script);
        let mut ctrl = Ctrl::framed(tables.volume, feedback, frame, rand);
        // Japan's Vols. 1 and 2 fade the whole screen, letterboxed or not.
        if tables.volume.early() {
            ctrl.fade_frame = Frame::DEFAULT;
        }
        let mut t = Scripted {
            script,
            ctrl,
            rot: tables.hit_rots(script.name()),
            marks_n: [0; 2],
            heights: piney_data::tables::stream::of(tables.volume).char_heights.iter().map(|h| h.to_bits()).collect(),
            texts: tables.texts(script.name()),
            text_n: 0,
            blocks: Default::default(),
            block: 0,
            pulse: false,
            angle: 0,
            flicker: None,
            banner: tables.banner.clone().filter(|b| script.banner == Some(b.skill)),
            out: Out::default(),
        };
        let now = Now { cues: &[], frame: 0, end: frame_end, paused: false };
        for &what in script.start {
            t.run(what, 0, &now, screen, rand);
        }
        t
    }

    /// One pass of the task's loop: the flicker, what the scene's frame
    /// asks for, the cues with the last queued first, the feedback's
    /// breath, [`Ctrl::pass`], then the banner and the texts.
    pub fn step(&mut self, now: &Now, screen: &mut ScFade, rand: &mut Rand) -> Draws {
        self.out = Out::default();
        if let Some(n) = &mut self.flicker {
            *n -= 1;
            if *n == 0 {
                *n = rand.rand() % 6 + 2;
                self.ctrl.fade.entry(40, FLICKER.0, FLICKER.1);
            }
        }
        for &(_, what) in self.script.frames.iter().filter(|f| f.0 == now.frame) {
            what.iter().for_each(|&w| self.run(w, 0, now, screen, rand));
        }
        for &Cue { param, obj } in now.last_first() {
            self.script.on_cue(param).iter().for_each(|&w| self.run(w, obj, now, screen, rand));
        }
        self.pass(now.paused, rand)
    }

    /// A pass once its scene is over ([`Script::outlives`]).
    pub fn linger(&mut self, paused: bool, rand: &mut Rand) -> Draws {
        self.out = Out::default();
        self.pass(paused, rand)
    }

    fn pass(&mut self, paused: bool, rand: &mut Rand) -> Draws {
        if self.pulse {
            self.angle = ee::rotate(self.angle, PULSE_TURN);
            let a = ee::to_int(ee::mul(PULSE_ALPHA, ee::sinf(self.angle))) + 0x60;
            self.ctrl.feedback.reflex(PULSE_SCALE.to_bits(), grey(a as u8));
        }
        let mut out = self.ctrl.pass(paused, rand);
        if let Some(b) = &self.banner {
            out.push((BANNER_LAYER, banner(&b.tex, b.tex_h, b.line)));
        }
        for t in &mut self.blocks {
            t.fade();
            self.out.texts.extend(t.shown().iter().map(TextDraw::of));
        }
        out
    }

    fn run(&mut self, what: Do, obj: u32, now: &Now, screen: &mut ScFade, rand: &mut Rand) {
        let c = &mut self.ctrl;
        match what {
            Do::Noise(true) => c.noise_start(rand),
            Do::Noise(false) => c.noise_on = false,
            Do::Invert(on) => c.reverse = on,
            Do::Reflex(scale, alpha) => c.feedback.reflex(scale.to_bits(), grey(alpha)),
            Do::Turned(scale, roll, alpha) => c.feedback.reflex_turned(scale.to_bits(), roll.to_bits(), grey(alpha)),
            Do::Timed { scale, alpha, on, to, fade } => {
                c.feedback.reflex(scale.to_bits(), grey(alpha));
                c.feedback.exec_time = on;
                c.feedback.ready(to, fade);
            }
            Do::TimedOrGone(scale, alpha, fade) => {
                c.feedback.reflex(scale.to_bits(), grey(alpha));
                c.feedback.ready(0, if c.volume.first() { 0x0080_8080 } else { fade });
            }
            Do::Fading => c.feedback.flag = 2,
            Do::FadeAway(n) => {
                c.feedback.ready(0, n);
                c.feedback.flag = 2;
            }
            Do::ReflexOff => c.feedback.off(),
            Do::Fade(n, (c0, c1)) => c.fade.entry(n, c0, c1),
            Do::FadeToEnd((c0, c1)) => c.fade.entry(now.left().unwrap_or(1), c0, c1),
            Do::FadeToEndOrWhole((c0, c1)) => c.fade.entry(now.left().unwrap_or(now.end), c0, c1),
            Do::FadeOff => c.fade.on = false,
            Do::Shades(s) => c.shades.set(s),
            Do::ShadesOff => c.shades.count = 0,
            Do::ShadesFade { frames, from, to } => {
                c.shades.fade_cnt = frames;
                c.shades.fade_base = to;
                c.shades.fade_rate = (i32::from(from - to) << 16) / i32::from(frames);
            }
            Do::Transfer(row) => {
                let height = self.heights.get(row).copied().unwrap_or_default();
                self.out.transfers.push(Transfer { obj, height });
            }
            Do::Mark(count) => {
                self.out.marks.push(hit_mark(&self.rot, obj, self.marks_n[count]));
                self.marks_n[count] += 1;
            }
            Do::MarkFirst => self.out.marks.push(hit_mark(&self.rot, obj, 0)),
            Do::Text(n) => self.show_text(n),
            Do::TextNext => {
                self.show_text(self.text_n);
                self.text_n += 1;
            }
            Do::TextOut => {
                self.blocks[self.block].hide();
                self.block ^= 1;
            }
            Do::SetFog(fog) => self.out.fog = Some(fog.by_depth()),
            Do::DivZ(z) => self.out.div_z = Some(z.to_bits()),
            Do::Pulse(on) => self.pulse = on,
            Do::Flicker(on) => self.flicker = on.then_some(FLICKER_FIRST),
            Do::ScreenInit => screen.init(),
            Do::Screen(n, (c0, c1)) => {
                screen.entry(n, c0, c1);
            }
            Do::ScreenToEnd((c0, c1)) => {
                screen.entry(now.left().unwrap_or(1) as i16, c0, c1);
            }
        }
    }

    /// Text `n` into the free block. Past the last (a null in the game's
    /// table) the lines are empty.
    fn show_text(&mut self, n: usize) {
        let lines = self.texts.get(n).cloned().unwrap_or_else(|| vec![Vec::new(); 4]);
        self.blocks[self.block].set_lines(&lines);
        self.blocks[self.block].place(self.script.text_step.to_bits());
    }

    /// The hit marks the last pass started.
    pub fn take_marks(&mut self) -> Vec<HitMark> {
        std::mem::take(&mut self.out.marks)
    }

    /// The transfers it started.
    pub fn take_transfers(&mut self) -> Vec<Transfer> {
        std::mem::take(&mut self.out.transfers)
    }

    /// The fog it set on the scene.
    pub fn take_fog(&mut self) -> Option<DepthFog> {
        self.out.fog.take()
    }

    /// The `divZ` it set on the scene's view.
    pub fn take_div_z(&mut self) -> Option<u32> {
        self.out.div_z.take()
    }

    /// The text lines it drew.
    pub fn text_draws(&self) -> &[TextDraw] {
        &self.out.texts
    }
}

impl Tables {
    /// The fog `script` starts its scene in. Japan's Vol. 1 has none in its
    /// drain movie.
    fn fog(&self, script: &Script) -> Option<Fog> {
        let drain = script.frame == table::DRAIN_FRAME;
        script.fog.filter(|_| !(self.volume.first() && drain))
    }

    /// The frame `script` gives the scene's view. Japan's Vols. 1 and 2
    /// letterbox no drain movie.
    fn letterbox(&self, script: &Script) -> Frame {
        let drain = script.frame == table::DRAIN_FRAME;
        if self.volume.early() && drain { Frame::DEFAULT } else { script.frame }
    }
}
