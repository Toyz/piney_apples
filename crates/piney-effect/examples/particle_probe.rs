//! Answers `tools/test_effect_particle_rs.py`: runs the port's particle system
//! on the requests it is sent and prints each answer, the whole state, as one
//! JSON line, so the test can run the same frames through the game's own code
//! in eemu (`particle_probe ISO < requests`). Numbers are hex; floats travel
//! as their bit patterns. The requests are the test's: the scene (`reset`,
//! `player`, `camera`, `char`, `charvec`, `charint`, `spawn`), a generator
//! (`gen`, `gset`, `gstart`, `pkill`, `pdelete`), table patches to reach code
//! no row reaches, the starters, and `frame` (one `ccParticleCtrl::Main`).

use std::collections::HashMap;
use std::io::BufRead;

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_probe::{Arg, Command, Error, Radix, Words};

mod args;
use args::V3;
use piney_effect::draw::{Camera, DrawRec};
use piney_effect::effect::Obj as EObj;
use piney_effect::effect::dust::{Dust, Puff};
use piney_effect::particle::{self, ConditionEffect, Generator, Obj, Particle};
use piney_effect::{CharRef, Effects, Event, Host, IntRef, ONE, V4, VecRef};
use piney_world::Rand;

/// A vector a generator follows: a kind (0 a character's place, 1 its
/// direction, 4 a member of it, 5 an effect's place), then what it names;
/// any other kind none.
struct VRef(Option<VecRef>);

impl Arg for VRef {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<VRef, Error> {
        Ok(VRef(match w.arg::<u32>(radix)? {
            0 => Some(VecRef::CharPos(w.arg(radix)?)),
            1 => Some(VecRef::CharDirc(w.arg(radix)?)),
            4 => Some(VecRef::CharAt(w.arg(radix)?, w.arg(radix)?)),
            5 => Some(VecRef::EffectPosT(w.arg(radix)?)),
            _ => None,
        }))
    }
}

/// A switch a generator reads: a character (all ones for none) and the
/// member's offset.
struct Sw(Option<IntRef>);

impl Arg for Sw {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Sw, Error> {
        let c: u32 = w.arg(radix)?;
        let at: Option<u16> = w.arg(radix)?;
        Ok(Sw((c != 0xffff_ffff).then(|| IntRef::CharAt(c, at.unwrap_or(0)))))
    }
}

/// The harness's requests, numbers in hex; all ones is none.
#[derive(Command)]
#[command(hex)]
enum Req {
    Reset {
        town: bool,
        seed: u32,
    },
    Player(V3),
    Camera {
        eye: V3,
        pos: V3,
        view: V3,
    },
    Char {
        handle: u32,
        pos: V3,
        height: u32,
        width: u32,
    },
    /// A character's vector member (0x60 its heading).
    Charvec {
        handle: u32,
        at: u16,
        v: [u32; 4],
    },
    Smoke {
        pos: V3,
        v: V3,
        s: u32,
        life: i32,
        t: i32,
        fade_in: i16,
        fade_out: i16,
    },
    Pawsmoke {
        feet: [V3; 2],
        dirc_z: u32,
        speed: u32,
        attr: u32,
    },
    Enemydust {
        p: V3,
        n: i32,
        s: u32,
        life: i32,
        t: i32,
    },
    Dustring {
        p: V3,
        s: u32,
        r: u32,
        n: i32,
        life: i32,
        t: i32,
    },
    /// A dust ring at a character's place and heading.
    Dustringch {
        handle: u32,
        ofs: V3,
        s: u32,
        r: u32,
        n: i32,
        life: i32,
        t: i32,
    },
    Charint {
        handle: u32,
        at: u16,
        v: i32,
    },
    Spawn(i16),
    /// A generator from its row, to set up before `gstart`.
    Gen(usize),
    Patchgen {
        row: usize,
        field: GenField,
    },
    Patchff {
        row: usize,
        field: FfField,
    },
    Gset(GenSet),
    Gstart,
    Gpause {
        sn: u32,
        on: bool,
    },
    Pkill(u32),
    Pdelete(u32),
    Hitmark(V3),
    Heal(u32),
    Explode {
        pos: V3,
        speed: [u32; 3],
        scale: u32,
        kind: i32,
    },
    Psetup {
        t: i32,
        pos: V3,
        life: i16,
        pat: i32,
        gene: u32,
    },
    Pgene {
        slot: usize,
        gene: u32,
    },
    Peffect {
        ch: u32,
        num: usize,
    },
    Peffect2 {
        s: VRef,
        e: VRef,
        num: usize,
        sw: Sw,
    },
    /// SetConditionEffect; the slot the ability's effect takes.
    Cond {
        ch: u32,
        num: i32,
        slot: u32,
    },
    Condkill(usize),
    Conddel(usize),
    Frame,
}

/// A generator row's field patched.
#[derive(Command)]
#[command(hex)]
enum GenField {
    Gtype(u8),
    Rtype(u8),
    Dtype(u8),
}

/// A force field row's field patched.
#[derive(Command)]
#[command(hex)]
enum FfField {
    Calc(u8),
    Field(u8),
    Force(u8),
}

/// The pending generator's field set.
#[derive(Command)]
#[command(hex)]
enum GenSet {
    Syncpos(VRef),
    Syncpos2(VRef),
    Syncrot(VRef),
    Syncsw(Sw),
    Pos([u32; 4]),
    Pos2([u32; 4]),
    Offset([u32; 4]),
    Offset2([u32; 4]),
    Rot([u32; 4]),
    Layer(u32),
    Tex(i16),
    Spt(bool),
    Spt2(bool),
    Pause(bool),
    Kill(i8),
    Rate(u32),
}

fn list(v: &[u32]) -> String {
    format!("[{}]", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

struct Probe {
    rand: Rand,
    /// `genrand()` (`ccRand`), seeded as the harness seeds its MT19937.
    mt: piney_battle::rand::Genrand,
    /// What `checkHitResultAttlibute` answers.
    attr: u32,
    player: V4,
    camera: Camera,
    chars: HashMap<CharRef, (V4, V4, u32, u32)>,
    vecs: HashMap<(CharRef, u16), V4>,
    ints: HashMap<(CharRef, u16), i32>,
}

impl Probe {
    fn new(seed: u64) -> Probe {
        Probe {
            rand: Rand(seed),
            mt: piney_battle::rand::Genrand::seeded(seed as u32),
            attr: 0,
            player: [0, 0, 0, ONE],
            camera: Camera::default(),
            chars: HashMap::new(),
            vecs: HashMap::new(),
            ints: HashMap::new(),
        }
    }
}

impl Host for Probe {
    fn rand(&mut self) -> i32 {
        self.rand.rand()
    }
    fn genrand(&mut self) -> u32 {
        self.mt.next_u32()
    }
    fn ground_attribute(&mut self, _pos: V4) -> u32 {
        self.attr
    }
    fn player_pos(&self) -> V4 {
        self.player
    }
    fn camera(&self) -> Camera {
        self.camera
    }
    fn char_pos(&self, c: CharRef) -> V4 {
        self.chars.get(&c).map_or([0, 0, 0, ONE], |c| c.0)
    }
    fn char_dirc(&self, c: CharRef) -> V4 {
        self.chars.get(&c).map_or([0; 4], |c| c.1)
    }
    fn char_height(&self, c: CharRef) -> u32 {
        self.chars.get(&c).map_or(0, |c| c.2)
    }
    fn char_width(&self, c: CharRef) -> u32 {
        self.chars.get(&c).map_or(0, |c| c.3)
    }
    fn char_vec(&self, c: CharRef, off: u16) -> V4 {
        match off {
            0x40 => self.char_pos(c),
            0x60 => self.char_dirc(c),
            _ => self.vecs.get(&(c, off)).copied().unwrap_or([0; 4]),
        }
    }
    fn char_int(&self, c: CharRef, off: u16) -> i32 {
        self.ints.get(&(c, off)).copied().unwrap_or(0)
    }
}

fn vref(r: Option<VecRef>) -> String {
    match r {
        None => "null".into(),
        Some(VecRef::CharPos(c)) => format!("[\"pos\", {c}]"),
        Some(VecRef::CharDirc(c)) => format!("[\"dirc\", {c}]"),
        Some(VecRef::EffectPos(k)) => format!("[\"effpos\", {k}]"),
        Some(VecRef::EffectRot(k)) => format!("[\"effrot\", {k}]"),
        Some(VecRef::EffectPosT(k)) => format!("[\"effposT\", {k}]"),
        Some(VecRef::CharAt(c, off)) => format!("[\"at\", {c}, {off}]"),
        Some(VecRef::Anchor(k)) => format!("[\"anchor\", {k}]"),
    }
}

fn iref(r: Option<IntRef>) -> String {
    match r {
        None => "null".into(),
        Some(IntRef::CharAt(c, off)) => format!("[\"at\", {c}, {off}]"),
        Some(IntRef::EffectTemp(s, k)) => format!("[\"efftemp\", {s}, {k}]"),
        Some(IntRef::EffectFlags(s)) => format!("[\"effflags\", {s}]"),
    }
}

fn opt<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map_or("null".into(), |v| v.to_string())
}

fn gen_json(g: &Generator) -> String {
    let bits = u32::from(g.dist_sw)
        | u32::from(g.g_sync) << 1
        | u32::from(g.p_sync) << 2
        | u32::from(g.p_stop) << 3
        | u32::from(g.sync_pos_type) << 4
        | u32::from(g.sync_pos_type2) << 5
        | (u32::from(g.str_flag as u8) & 3) << 6
        | u32::from(g.pause) << 8;
    let ff: Vec<String> = g.ff.iter().map(|f| opt(f.map(|f| f.va))).collect();
    format!(
        concat!(
            "{{\"sn\": {}, \"param\": {}, \"bits\": {}, \"pCnt\": {}, \"gAge\": {}, \"gLife\": {}, \"pLife\": {}, ",
            "\"pNum\": {}, \"regOfst\": {}, \"syncRot\": {}, \"syncPos\": {}, \"syncPos2\": {}, \"syncSW\": {}, ",
            "\"gRate\": {}, \"gRateCnt\": {}, \"pTexMod\": {}, \"ff\": [{}], \"layer\": {}, \"rot\": {}, ",
            "\"pos\": {}, \"pos2\": {}, \"offset\": {}, \"offset2\": {}, \"velocity\": {}, \"mat\": {}, ",
            "\"kill\": {}, \"end\": {}}}"
        ),
        g.sn,
        g.param.map_or(0, |p| p.va),
        bits,
        g.p_cnt,
        g.g_age,
        g.g_life,
        g.p_life,
        g.p_num,
        g.regularly_ofst,
        vref(g.sync_rot),
        vref(g.sync_pos),
        vref(g.sync_pos2),
        iref(g.sync_sw),
        g.g_rate,
        g.g_rate_cnt,
        g.p_tex_mod,
        ff.join(", "),
        opt(g.layer),
        list(&g.rot),
        list(&g.pos),
        list(&g.pos2),
        list(&g.offset),
        list(&g.offset2),
        list(&g.velocity),
        list(&g.mat.concat()),
        g.kill_flag,
        u8::from(g.end_flag)
    )
}

fn part_json(fx: &Effects, i: usize, p: &Particle) -> String {
    let bits = (u32::from(p.style as u8) & 7)
        | u32::from(p.dist_sw) << 3
        | u32::from(p.disp_sw) << 4
        | u32::from(p.end_flag) << 5
        | u32::from(p.kill_flag) << 6
        | u32::from(p.sync_flag) << 7
        | (u32::from(p.fade_flag as u8) & 15) << 8
        | (u32::from(p.anm_type as u8) & 15) << 12
        | (u32::from(p.str_flag) & 15) << 16;
    let name = |o| format!("\"{}\"", fx.assets.name(o));
    let obj = match &p.obj {
        Obj::None => "null".into(),
        Obj::Eff(e) => format!(
            "[\"eff\", {}, {}, {}, {}, {}, {}, {}, {}, {}, {}]",
            e.chunk,
            e.scale_x,
            e.scale_y,
            e.rotate,
            e.color,
            e.transparency,
            e.flag,
            e.prim,
            e.test,
            list(&e.pos)
        ),
        Obj::Clump { obj, matrix } => format!("[\"clump\", {}, {}]", name(*obj), list(&matrix.concat())),
        Obj::Anm { obj, play, matrix } => {
            format!("[\"anm\", {}, {}, {}]", name(*obj), play.time, list(&matrix.concat()))
        }
    };
    let clut = match p.clut {
        None => "null".into(),
        Some((a, b)) => format!("[{}, {}]", name(a), b.map_or("null".into(), name)),
    };
    format!(
        concat!(
            "{{\"i\": {}, \"bits\": {}, \"gene\": {}, \"obj\": {}, \"clut\": {}, \"layer\": {}, \"sn\": {}, ",
            "\"anmPat\": {}, \"texID\": {}, \"pos\": {}, \"rot\": {}, \"offset\": {}, \"dirc\": {}, ",
            "\"scale\": {}, \"velocity\": {}, \"transparency\": {}, \"speed\": {}, \"size\": {}, \"temp\": {}, ",
            "\"color\": {}, \"fadeIn\": {}, \"fadeOut\": {}, \"life\": {}, \"age\": {}, \"cnt\": {}, ",
            "\"rotate\": {}, \"ofstD\": {}, \"ofstR\": {}}}"
        ),
        i,
        bits,
        opt(p.gene),
        obj,
        clut,
        opt(p.layer),
        p.sn,
        p.anm_pat,
        p.tex_id,
        list(&p.pos),
        list(&p.rot),
        list(&p.offset),
        list(&p.dirc),
        list(&p.scale),
        list(&p.velocity),
        p.transparency,
        p.speed,
        p.size,
        p.temp,
        p.color,
        p.fade_in_d,
        p.fade_out_d,
        p.life_time,
        p.age,
        p.cnt,
        list(&p.rotate.map(u32::from)),
        p.ofst_d,
        p.ofst_r
    )
}

fn draw(fx: &Effects, d: &DrawRec) -> String {
    match d {
        DrawRec::Clump { obj, matrix, alpha, layer, .. } => {
            format!("[\"clump\", \"{}\", {}, {}, {}]", fx.assets.name(*obj), list(&matrix.concat()), alpha, layer)
        }
        DrawRec::Anm { obj, play, matrix, alpha, layer, .. } => format!(
            "[\"anm\", \"{}\", {}, {}, {}, {}]",
            fx.assets.name(*obj),
            play.time,
            list(&matrix.concat()),
            alpha,
            layer
        ),
        DrawRec::Eff { eff, pat, layer } => format!(
            "[\"eff\", {}, {}, {}, {}, {}, {}, {}, {}, {}, {}]",
            eff.chunk,
            pat,
            list(&eff.pos),
            eff.scale_x,
            eff.scale_y,
            eff.rotate,
            eff.color,
            eff.transparency,
            layer,
            eff.clut.map_or("null".into(), |c| format!("\"{}\"", fx.assets.name(c)))
        ),
    }
}

fn event(e: &Event) -> String {
    match e {
        Event::Sound3d { se, pos } => format!("[\"se3d\", {se}, {}]", list(pos)),
        Event::CameraShake(a) => format!("[\"shake\", {}, {}, {}, {}]", a[0], a[1], a[2], a[3]),
        other => format!("[\"?\", \"{other:?}\"]"),
    }
}

/// The live effect slots as the starters leave them: id, the +0x60 bits,
/// life, velocity,
/// offset, temp[0], layer, serial number, and the sprite's TEST.
fn effects_json(fx: &Effects) -> String {
    let v: Vec<String> = fx
        .ctrl
        .effects
        .iter()
        .enumerate()
        .filter(|(_, e)| e.status != 0)
        .map(|(i, e)| {
            let test = match &e.obj {
                EObj::Eff(f) => f.test.to_string(),
                _ => "null".into(),
            };
            let bits = u32::from(e.dist_sw)
                | u32::from(e.disp_sw) << 1
                | u32::from(e.pause_sw) << 2
                | u32::from(e.end_flag) << 3
                | u32::from(e.zyx_flag) << 4
                | (u32::from(e.level as u8) & 15) << 5;
            format!(
                "[{}, {}, {}, {}, {}, {}, {}, {}, {}, {}]",
                i,
                e.id,
                bits,
                e.life_time,
                e.velocity,
                list(&e.offset),
                e.temp[0],
                opt(e.layer),
                e.sn,
                test
            )
        })
        .collect();
    format!("[{}]", v.join(", "))
}

fn cond_json(c: &ConditionEffect) -> String {
    let g: Vec<String> = c.gene.iter().map(|g| opt(*g)).collect();
    format!("{{\"gene\": [{}], \"eff\": {}, \"effSN\": {}}}", g.join(", "), opt(c.eff), c.eff_sn)
}

fn state(fx: &mut Effects, host: &Probe, extra: &str, frame: bool) -> String {
    let gens: Vec<String> = fx.particles.gens.iter().map(gen_json).collect();
    let parts: Vec<String> = fx.particles.live().map(|(i, p)| part_json(fx, i, p)).collect();
    let draws: Vec<String> = if frame { fx.particle_draws().iter().map(|d| draw(fx, d)).collect() } else { Vec::new() };
    let events: Vec<String> = fx.take_events().iter().map(event).collect();
    let p = &fx.particles;
    format!(
        concat!(
            "{{{}\"gens\": [{}], \"parts\": [{}], \"draws\": [{}], \"effects\": {}, \"events\": [{}], ",
            "\"ctrl\": [{}, {}, {}, {}, {}, {}], \"rand\": {}}}"
        ),
        extra,
        gens.join(", "),
        parts.join(", "),
        draws.join(", "),
        effects_json(fx),
        events.join(", "),
        p.g_num,
        p.p_num,
        p.search,
        p.generator_serial,
        p.particle_serial,
        p.p2_num,
        host.rand.0
    )
}

/// A syncpos-style reference: KIND and its arguments from `w[i..]`, and
/// how many words it took.
/// A probe's patch of the effects' assets: they are no longer what their
/// key says.
fn patched(fx: &mut piney_effect::Effects, f: impl FnOnce(&mut piney_effect::files::Assets)) {
    let mut a = piney_effect::files::Assets::clone(&fx.assets);
    f(&mut a);
    fx.assets = piney_data::keyed::Keyed::with(fx.assets.key().clone(), a);
}

fn main() {
    let iso_path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
    let mut iso = Iso::open(&iso_path).unwrap();
    let archive = Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap();
    let mut fx = Effects::new(&archive, iso.volume().unwrap()).unwrap();
    let mut host = Probe::new(0);
    let mut pending: Option<Generator> = None;
    let mut conds: Vec<Option<ConditionEffect>> = Vec::new();
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        if line.trim().is_empty() {
            continue;
        }
        let req = Req::parse(&line).expect("a request");
        let frame = matches!(req, Req::Frame);
        let none = |x: u32| (x != 0xffff_ffff).then_some(x);
        let mut extra = String::new();
        match req {
            Req::Reset { town, seed } => {
                fx.ctrl = piney_effect::effect::EffectCtrl::new();
                fx.ctrl.town = town;
                fx.particles = Default::default();
                fx.particles.install_statics(&fx.assets);
                fx.take_events();
                host = Probe::new(u64::from(seed));
                pending = None;
                conds.clear();
            }
            Req::Player(V3(p)) => host.player = p,
            Req::Camera { eye, pos, view } => {
                host.camera.eye = eye.0;
                host.camera.cam_pos = pos.0;
                host.camera.cam_view = view.0;
            }
            Req::Char { handle, pos, height, width } => {
                // A character moved keeps its heading, as the machine's does.
                let dirc = host.chars.get(&handle).map_or([0; 4], |c| c.1);
                host.chars.insert(handle, (pos.0, dirc, height, width));
            }
            Req::Charvec { handle, at, v } => {
                host.vecs.insert((handle, at), v);
                if at == 0x60
                    && let Some(c) = host.chars.get_mut(&handle)
                {
                    c.1 = v;
                }
            }
            Req::Smoke { pos, v, s, life, t, fade_in, fade_out } => {
                let ok = fx.smoke(&mut host, Puff { pos: pos.0, v: v.0, s, life, t, fade: (fade_in, fade_out) });
                extra = format!("\"ret\": {}, ", u8::from(ok));
            }
            Req::Pawsmoke { feet: [a, b], dirc_z, speed, attr } => {
                host.attr = attr;
                let ok = fx.paw_smoke(&mut host, [a.0, b.0], dirc_z, speed);
                extra = format!("\"ret\": {}, ", u8::from(ok));
            }
            Req::Enemydust { p, n, s, life, t } => fx.enemy_dust(&mut host, p.0, Dust { n, s, life, t }),
            Req::Dustring { p, s, r, n, life, t } => fx.dust_ring(&mut host, p.0, r, Dust { n, s, life, t }),
            Req::Dustringch { handle, ofs, s, r, n, life, t } => {
                let (pos, dirc) = host.chars.get(&handle).map_or(([0, 0, 0, ONE], [0; 4]), |c| (c.0, c.1));
                fx.enemy_dust_ring(&mut host, pos, dirc, ofs.0, r, Dust { n, s, life, t });
            }
            Req::Charint { handle, at, v } => {
                host.ints.insert((handle, at), v);
            }
            Req::Spawn(key) => {
                let (ctrl, cx) = fx.split(&mut host);
                let i = ctrl.new_effect(&cx, key);
                extra = format!("\"slot\": {}, ", i.map_or(-1, |i| i as i64));
            }
            Req::Gen(row) => {
                let g = fx.particles.generator(&fx.assets, row);
                extra = format!("\"sn\": {}, ", g.sn);
                pending = Some(g);
            }
            Req::Patchgen { row, field } => patched(&mut fx, |a| {
                let g = &mut a.particle.generators[row];
                match field {
                    GenField::Gtype(v) => g.g_type = v,
                    GenField::Rtype(v) => g.r_type = v,
                    GenField::Dtype(v) => g.d_type = v,
                }
            }),
            Req::Patchff { row, field } => patched(&mut fx, |a| {
                let f = &mut a.particle.force_fields[row];
                match field {
                    FfField::Calc(v) => f.calc_type = v,
                    FfField::Field(v) => f.field_type = v,
                    FfField::Force(v) => f.force_type = v,
                }
            }),
            Req::Gset(set) => {
                let g = pending.as_mut().unwrap();
                match set {
                    GenSet::Syncpos(r) => g.sync_pos = r.0,
                    GenSet::Syncpos2(r) => g.sync_pos2 = r.0,
                    GenSet::Syncrot(r) => g.sync_rot = r.0,
                    GenSet::Syncsw(sw) => g.sync_sw = sw.0,
                    GenSet::Pos(v) => g.pos = v,
                    GenSet::Pos2(v) => g.pos2 = v,
                    GenSet::Offset(v) => g.offset = v,
                    GenSet::Offset2(v) => g.offset2 = v,
                    GenSet::Rot(v) => g.rot = v,
                    GenSet::Layer(l) => g.layer = none(l).map(|l| l as i16),
                    GenSet::Tex(t) => g.p_tex_mod = t,
                    GenSet::Spt(on) => g.sync_pos_type = on,
                    GenSet::Spt2(on) => g.sync_pos_type2 = on,
                    GenSet::Pause(on) => g.pause = on,
                    GenSet::Kill(k) => g.kill_flag = k,
                    GenSet::Rate(r) => g.g_rate_cnt = r,
                }
            }
            Req::Gstart => {
                let g = pending.take().unwrap();
                fx.particles.start(g);
            }
            Req::Gpause { sn, on } => {
                if let Some(g) = fx.particles.get_mut(sn) {
                    g.pause = on;
                }
            }
            Req::Pkill(sn) => fx.particles.particle_kill(sn),
            Req::Pdelete(sn) => fx.particles.particle_delete(sn),
            Req::Hitmark(p) => {
                let (_, mut cx) = fx.split(&mut host);
                particle::cc_particle_hit_mark(&mut cx, p.0);
            }
            Req::Heal(ch) => {
                let (_, mut cx) = fx.split(&mut host);
                particle::cc_particle_heal(&mut cx, ch, 0);
            }
            Req::Explode { pos, speed: [x, y, z], scale, kind } => {
                let (_, mut cx) = fx.split(&mut host);
                particle::cc_particle_explode(&mut cx, pos.0, [x, y, z, 0], scale, kind);
            }
            Req::Psetup { t, pos, life, pat, gene } => {
                let (_, mut cx) = fx.split(&mut host);
                let s = particle::cc_particle_setup(&mut cx, t, pos.0, life, pat, none(gene));
                extra = format!("\"ret\": {}, ", s.map_or(-1, |s| s as i64));
            }
            Req::Pgene { slot, gene } => fx.particles.slots[slot].gene = none(gene),
            Req::Peffect { ch, num } => {
                let (_, mut cx) = fx.split(&mut host);
                particle::start_particle_effect(&mut cx, ch, num);
            }
            Req::Peffect2 { s, e, num, sw } => {
                let (ctrl, mut cx) = fx.split(&mut host);
                particle::start_particle_effect2(ctrl, &mut cx, s.0.unwrap(), e.0.unwrap(), num, sw.0);
            }
            Req::Cond { ch, num, slot } => {
                let slot = none(slot).map(|s| s as usize);
                let (ctrl, mut cx) = fx.split(&mut host);
                let c = particle::set_condition_effect(ctrl, &mut cx, ch, num, |_, _, _, _, _| slot);
                extra = format!("\"cond\": {}, \"h\": {}, ", cond_json(&c), conds.len());
                conds.push(Some(c));
            }
            r @ (Req::Condkill(_) | Req::Conddel(_)) => {
                let (Req::Condkill(h) | Req::Conddel(h)) = r else { unreachable!() };
                let c = conds[h].take().unwrap();
                let (ctrl, mut cx) = fx.split(&mut host);
                if matches!(r, Req::Condkill(_)) {
                    particle::kill_condition_effect(ctrl, &mut cx, c);
                } else {
                    particle::delete_condition_effect(ctrl, &mut cx, c);
                }
            }
            Req::Frame => fx.step_particles(&mut host),
        }
        println!("{}", state(&mut fx, &host, &extra, frame));
    }
}
