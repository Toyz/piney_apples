//! Answers `tools/test_effect_rs.py`: runs the port's effects on the requests
//! it is sent and prints each answer as one JSON line, so the test can run the
//! same frames through the game's own code in eemu (`effect_probe ISO <
//! requests`). Numbers are hex; floats travel as their bit patterns. The
//! requests are `reset TOWN SEED`, `player`, `camera`, `char`, `transfer`,
//! `warp`, `spawn`, `set SLOT KEY V...` (a slot's field, as the game's code
//! would set it), `patch` (an `effectTbl` row naming another object) and
//! `frame` (one `ccEffectCtrl::Main`), with the arguments the test sends.

use std::collections::HashMap;
use std::io::BufRead;

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_effect::draw::{Camera, DrawRec};
use piney_effect::effect::{Effect, Obj};
use piney_effect::{CharRef, Effects, Event, Host, ONE, V4, VecRef};
use piney_probe::Command;
use piney_world::Rand;

mod args;
use args::{Quad, V3};

/// The harness's requests, numbers in hex.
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
    /// A character: its handle, place, height and width, and its direction
    /// where given.
    Char {
        handle: u32,
        pos: V3,
        height: u32,
        width: u32,
        dirc: Option<[u32; 3]>,
    },
    Transfer(u32),
    Warp(u32),
    Spawn(i16),
    /// A slot's field, as the game's code would set it.
    Set {
        slot: usize,
        field: Field,
    },
    /// An `effectTbl` row naming another object.
    Patch {
        row: usize,
        ccs: String,
        name: String,
        kind: u32,
    },
    Frame,
}

/// A slot's field and its value. A pointer is a kind (0 a character's
/// place, 1 its direction, 2 an effect's place, 3 its turn) and an index;
/// all ones for none.
#[derive(Command)]
#[command(hex)]
enum Field {
    Pos(Quad),
    Offset(Quad),
    Rot(Quad),
    Speed(Quad),
    Scale(Quad),
    Temp(Quad),
    /// dist, disp, pause, end, zyx, then the 4-bit level.
    Bits(u32),
    Life(i16),
    Age(i16),
    Cnt(i16),
    Pat(u16),
    Transparency(u32),
    Target(u32),
    Posptr(u32, Option<u32>),
    Rotptr(u32, Option<u32>),
    Link(u32),
    Layer(u32),
}

fn list(v: &[u32]) -> String {
    format!("[{}]", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

struct Probe {
    rand: Rand,
    player: V4,
    camera: Camera,
    chars: HashMap<CharRef, (V4, V4, u32, u32)>,
}

impl Probe {
    fn new(seed: u64) -> Probe {
        Probe { rand: Rand(seed), player: [0, 0, 0, ONE], camera: Camera::default(), chars: HashMap::new() }
    }
}

impl Host for Probe {
    fn rand(&mut self) -> i32 {
        self.rand.rand()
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
}

fn who(r: Option<CharRef>) -> i64 {
    r.map_or(-1, i64::from)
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

fn slot(fx: &Effects, i: usize, e: &Effect) -> String {
    let bits = u32::from(e.dist_sw)
        | u32::from(e.disp_sw) << 1
        | u32::from(e.pause_sw) << 2
        | u32::from(e.end_flag) << 3
        | u32::from(e.zyx_flag) << 4
        | (u32::from(e.level as u8) & 15) << 5;
    let obj = match &e.obj {
        Obj::None => "null".into(),
        Obj::Clump(o) => format!("[\"clump\", \"{}\"]", fx.assets.name(*o)),
        Obj::Anm { obj, play, .. } => format!("[\"anm\", \"{}\", {}]", fx.assets.name(*obj), play.time),
        Obj::Eff(f) => format!(
            "[\"eff\", {}, {}, {}, {}, {}, {}, {}]",
            f.scale_x,
            f.scale_y,
            f.rotate,
            f.color,
            f.transparency,
            f.flag,
            list(&f.pos)
        ),
    };
    format!(
        concat!(
            "{{\"i\": {}, \"id\": {}, \"status\": {}, \"life\": {}, \"age\": {}, \"cnt\": {}, \"pat\": {}, ",
            "\"bits\": {}, \"param\": {}, \"flags\": {}, \"pos\": {}, \"offset\": {}, \"rot\": {}, ",
            "\"speed\": {}, \"scale\": {}, \"posT\": {}, \"rotSpeed\": {}, \"velocity\": {}, ",
            "\"transparency\": {}, \"target\": {}, \"posPtr\": {}, \"rotPtr\": {}, \"link\": {}, ",
            "\"temp\": {}, \"sn\": {}, \"obj\": {}}}"
        ),
        i,
        e.id,
        e.status,
        e.life_time,
        e.age,
        e.cnt,
        e.tex_anm_pat,
        bits,
        e.param,
        e.flags,
        list(&e.pos),
        list(&e.offset),
        list(&e.rot),
        list(&e.speed),
        list(&e.scale),
        list(&e.pos_t),
        list(&e.rot_speed.map(u32::from)),
        e.velocity,
        e.transparency,
        who(e.target),
        vref(e.pos_ptr),
        vref(e.rot_ptr),
        e.link.map_or(-1, |l| l as i64),
        list(&e.temp),
        e.sn,
        obj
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
            "[\"eff\", {}, {}, {}, {}, {}, {}, {}, {}, {}]",
            eff.chunk,
            pat,
            list(&eff.pos),
            eff.scale_x,
            eff.scale_y,
            eff.rotate,
            eff.color,
            eff.transparency,
            layer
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

fn main() {
    let iso_path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
    let mut iso = Iso::open(&iso_path).unwrap();
    let archive = Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap();
    let mut fx = Effects::new(&archive, iso.volume().unwrap()).unwrap();
    let mut host = Probe::new(0);
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        if line.trim().is_empty() {
            continue;
        }
        match Req::parse(&line).expect("a request") {
            Req::Reset { town, seed } => {
                fx.ctrl = piney_effect::effect::EffectCtrl::new();
                fx.ctrl.town = town;
                fx.particles = Default::default();
                fx.take_events();
                host = Probe::new(u64::from(seed));
                println!("{{}}");
            }
            Req::Player(V3(p)) => {
                host.player = p;
                println!("{{}}");
            }
            Req::Camera { eye, pos, view } => {
                host.camera.eye = eye.0;
                host.camera.cam_pos = pos.0;
                host.camera.cam_view = view.0;
                println!("{{}}");
            }
            Req::Char { handle, pos, height, width, dirc } => {
                let dirc = dirc.map_or([0; 4], |[x, y, z]| [x, y, z, 0]);
                host.chars.insert(handle, (pos.0, dirc, height, width));
                println!("{{}}");
            }
            r @ (Req::Transfer(_) | Req::Warp(_)) => {
                let i = match r {
                    Req::Warp(key) => fx.warp_transfer(&mut host, key),
                    Req::Transfer(key) => fx.transfer(&mut host, key),
                    _ => unreachable!("transfer or warp"),
                };
                let events: Vec<String> = fx.take_events().iter().map(event).collect();
                println!("{{\"slot\": {}, \"events\": [{}]}}", i.map_or(-1, |i| i as i64), events.join(", "));
            }
            Req::Spawn(key) => {
                let (ctrl, cx) = fx.split(&mut host);
                let i = ctrl.new_effect(&cx, key);
                println!("{{\"slot\": {}}}", i.map_or(-1, |i| i as i64));
            }
            Req::Set { slot, field } => {
                let e = &mut fx.ctrl.effects[slot];
                let opt = |x: u32| (x != 0xffff_ffff).then_some(x);
                let vref = |k: u32, x: Option<u32>| match (k, x) {
                    (0, Some(x)) => Some(VecRef::CharPos(x)),
                    (1, Some(x)) => Some(VecRef::CharDirc(x)),
                    (2, Some(x)) => Some(VecRef::EffectPos(x as usize)),
                    (3, Some(x)) => Some(VecRef::EffectRot(x as usize)),
                    _ => None,
                };
                match field {
                    Field::Pos(v) => e.pos = v.0,
                    Field::Offset(v) => e.offset = v.0,
                    Field::Rot(v) => e.rot = v.0,
                    Field::Speed(v) => e.speed = v.0,
                    Field::Scale(v) => e.scale = v.0,
                    Field::Temp(v) => e.temp = v.0,
                    Field::Bits(b) => {
                        e.dist_sw = b & 1 != 0;
                        e.disp_sw = b & 2 != 0;
                        e.pause_sw = b & 4 != 0;
                        e.end_flag = b & 8 != 0;
                        e.zyx_flag = b & 16 != 0;
                        e.level = (((b >> 5) & 15) as i8) << 4 >> 4;
                    }
                    Field::Life(v) => e.life_time = v,
                    Field::Age(v) => e.age = v,
                    Field::Cnt(v) => e.cnt = v,
                    Field::Pat(v) => e.tex_anm_pat = v,
                    Field::Transparency(v) => e.transparency = v,
                    Field::Target(v) => e.target = opt(v),
                    Field::Posptr(k, x) => e.pos_ptr = opt(k).and_then(|k| vref(k, x)),
                    Field::Rotptr(k, x) => e.rot_ptr = opt(k).and_then(|k| vref(k, x)),
                    Field::Link(v) => e.link = opt(v).map(|l| l as usize),
                    Field::Layer(v) => e.layer = opt(v).map(|l| l as i16),
                }
                println!("{{}}");
            }
            Req::Patch { row, ccs, name, kind } => {
                // A probe's patch: the assets no longer what their key says.
                let mut a = piney_effect::files::Assets::clone(&fx.assets);
                let r = &mut a.tbl[row];
                r.ccs = ccs;
                r.name = name;
                r.kind = piney_effect::files::Kind::of(kind);
                fx.assets = piney_data::keyed::Keyed::with(fx.assets.key().clone(), a);
                println!("{{}}");
            }
            Req::Frame => {
                fx.step(&mut host);
                let slots: Vec<String> = fx
                    .ctrl
                    .effects
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.status != 0)
                    .map(|(i, e)| slot(&fx, i, e))
                    .collect();
                let draws: Vec<String> = fx.draws().iter().map(|d| draw(&fx, d)).collect();
                let events: Vec<String> = fx.take_events().iter().map(event).collect();
                let gens: Vec<String> = std::mem::take(&mut fx.particles.started)
                    .iter()
                    .map(|g| {
                        format!("[{}, {}, {}, {}]", g.row, vref(g.sync_pos), u8::from(g.sync_pos_type), list(&g.offset))
                    })
                    .collect();
                println!(
                    "{{\"slots\": [{}], \"draws\": [{}], \"events\": [{}], \"gens\": [{}], \"rand\": {}}}",
                    slots.join(", "),
                    draws.join(", "),
                    events.join(", "),
                    gens.join(", "),
                    host.rand.0
                );
            }
        }
    }
}
