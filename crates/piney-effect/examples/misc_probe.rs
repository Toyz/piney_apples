//! Answers `tools/test_effect_misc_rs.py`: runs the port's level up, dying
//! blow, drains and magic portal on the requests it is sent and prints each
//! answer as one JSON line, for the test to compare with the game's own code
//! in eemu (`misc_probe ISO < requests`). Numbers are hex; floats travel as
//! their bit patterns. The requests are `effect_probe`'s, plus `bounds`,
//! `listed`, `dead`, `size`, the starters, `set`, `mt N` (`ccRand` draws
//! thrown away), `circle` and `cframe` (the portal), and `acosf`, `sin`, `cos`
//! (a double as two words).

use std::collections::HashMap;
use std::io::BufRead;

use piney_battle::rand::Genrand;
use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_effect::draw::{Camera, DrawRec};
use piney_effect::eff::Eff;
use piney_effect::effect::{Effect, Obj};
use piney_effect::portal::{CircleEvent, CircleInput, MagicCircle};
use piney_effect::{CharRef, Effects, Event, Host, ONE, V4, VecRef, dmath, effect::drain, space};
use piney_probe::{Arg, Command, Error, Radix, Words};

mod args;
use args::V3;
use piney_world::Rand;

/// Whose listing: `player`, or a character's handle.
enum Who {
    Player,
    Char(u32),
}

impl Arg for Who {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Who, Error> {
        if w.peek() == Some("player") {
            w.word("player")?;
            Ok(Who::Player)
        } else {
            w.arg(radix).map(Who::Char)
        }
    }
}

/// The harness's requests, numbers in hex.
#[derive(Command)]
#[command(hex)]
enum Req {
    Reset {
        town: bool,
        seed: u32,
    },
    Player(V3),
    Bounds([u32; 4]),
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
    Listed {
        who: Who,
        on: bool,
    },
    Dead {
        handle: u32,
        dead: i16,
    },
    Size {
        handle: u32,
        size: i32,
    },
    Levelup(u32),
    Dying(u32),
    Evolvepg(u32),
    Growpg(u32),
    Drainctrl {
        a: u32,
        b: u32,
        kind: i32,
        time: i32,
        num: i32,
    },
    Drain {
        a: u32,
        b: u32,
        kind: i32,
        num: i32,
    },
    Protect {
        ch: u32,
        broken: i32,
        kind: i32,
    },
    Afterdrain {
        ch: u32,
        size: i32,
    },
    Frame,
    /// A slot's field, as the game's code would set it.
    Set {
        slot: usize,
        field: Field,
    },
    /// ccRand draws thrown away.
    Mt(u32),
    /// The portal: its place and direction.
    Circle {
        pos: V3,
        dirc: [u32; 3],
    },
    Cframe {
        freeze: bool,
        disp: bool,
        pl_dist: u32,
        transparency: u32,
        player_listed: bool,
        ent_root: i32,
    },
    Acosf(u32),
    /// A double as two words, high first.
    Sin(u32, u32),
    Cos(u32, u32),
}

/// A slot's field and its value.
#[derive(Command)]
#[command(hex)]
enum Field {
    Pos([u32; 4]),
    Rot([u32; 4]),
    Speed([u32; 4]),
    Temp([u32; 4]),
    Cnt(i16),
    Age(i16),
}

fn list(v: &[u32]) -> String {
    format!("[{}]", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

struct Probe {
    rand: Rand,
    player: V4,
    bounds: [u32; 4],
    camera: Camera,
    chars: HashMap<CharRef, (V4, V4, u32, u32)>,
    listed: HashMap<CharRef, bool>,
    dead: HashMap<CharRef, i16>,
    size: HashMap<CharRef, i32>,
    mt: Genrand,
}

impl Probe {
    fn new(seed: u64) -> Probe {
        Probe {
            rand: Rand(seed),
            player: [0, 0, 0, ONE],
            bounds: space::TOWN_BOUNDS,
            camera: Camera::default(),
            chars: HashMap::new(),
            listed: HashMap::new(),
            dead: HashMap::new(),
            size: HashMap::new(),
            mt: Genrand::default(),
        }
    }
}

impl Host for Probe {
    fn rand(&mut self) -> i32 {
        self.rand.rand()
    }
    fn player_pos(&self) -> V4 {
        self.player
    }
    fn bounds(&self) -> [u32; 4] {
        self.bounds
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
    fn check_target(&self, c: CharRef) -> bool {
        self.chars.contains_key(&c) && self.listed.get(&c).copied().unwrap_or(true)
    }
    fn char_dead(&self, c: CharRef) -> i16 {
        self.dead.get(&c).copied().unwrap_or(0)
    }
    fn object_size(&self, c: CharRef) -> i32 {
        self.size.get(&c).copied().unwrap_or(0)
    }
    fn genrand(&mut self) -> u32 {
        self.mt.next_u32()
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

fn eff_state(fx: &Effects, f: &Eff) -> String {
    let clut = f.clut.map_or("null".to_string(), |o| format!("\"{}\"", fx.assets.name(o)));
    format!(
        "[\"eff\", {}, {}, {}, {}, {}, {}, {}, {}, {}]",
        f.scale_x,
        f.scale_y,
        f.rotate,
        f.color,
        f.transparency,
        f.flag,
        list(&f.pos),
        clut,
        f.test
    )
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
        Obj::Eff(f) => eff_state(fx, f),
    };
    format!(
        concat!(
            "{{\"i\": {}, \"id\": {}, \"status\": {}, \"life\": {}, \"age\": {}, \"cnt\": {}, \"pat\": {}, ",
            "\"bits\": {}, \"param\": {}, \"flags\": {}, \"pos\": {}, \"offset\": {}, \"rot\": {}, ",
            "\"speed\": {}, \"scale\": {}, \"posT\": {}, \"rotSpeed\": {}, \"velocity\": {}, ",
            "\"transparency\": {}, \"target\": {}, \"posPtr\": {}, \"rotPtr\": {}, \"link\": {}, ",
            "\"temp\": {}, \"sn\": {}, \"layer\": {}, \"obj\": {}}}"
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
        e.layer.map_or("null".to_string(), |l| l.to_string()),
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

fn gens(fx: &mut Effects) -> String {
    let g: Vec<String> = std::mem::take(&mut fx.particles.started)
        .iter()
        .map(|g| {
            let sw = g.sync_sw.map_or("null".to_string(), |s| match s {
                piney_effect::IntRef::EffectTemp(s, k) => format!("[{s}, {k}]"),
                other => format!("\"{other:?}\""),
            });
            format!("[{}, {}, {}, {}, {}]", g.row, vref(g.sync_pos), u8::from(g.sync_pos_type), list(&g.offset), sw)
        })
        .collect();
    format!("[{}]", g.join(", "))
}

fn started(fx: &mut Effects, i: Option<usize>) {
    let events: Vec<String> = fx.take_events().iter().map(event).collect();
    let g = gens(fx);
    println!("{{\"slot\": {}, \"events\": [{}], \"gens\": {}}}", i.map_or(-1, |i| i as i64), events.join(", "), g);
}

fn circle_state(c: &MagicCircle) -> String {
    let parts: Vec<String> = c
        .parts
        .iter()
        .map(|p| {
            let eff = match (&p.eff, c.part_flag) {
                (Some(f), true) => format!(
                    "[{}, {}, {}, {}, {}, {}]",
                    list(&f.pos),
                    f.scale_x,
                    f.scale_y,
                    f.rotate,
                    f.color,
                    f.transparency
                ),
                _ => "null".into(),
            };
            format!(
                "[{}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}]",
                p.status,
                u8::from(p.anm_flag),
                list(&p.mat.concat()),
                p.speed,
                p.rad_cnt,
                p.mc_act_cnt,
                p.eff_anm_pat,
                p.cnt,
                p.life,
                p.transparency,
                p.rnd,
                eff
            )
        })
        .collect();
    format!(
        concat!(
            "{{\"act\": {}, \"actCnt\": {}, \"anmFlag\": {}, \"dest\": {}, \"disp\": {}, \"partFlag\": {}, ",
            "\"partTop\": {}, \"pos\": {}, \"posP\": {}, \"dirc\": {}, \"time\": {}, \"parts\": [{}]}}"
        ),
        c.act,
        c.act_cnt,
        u8::from(c.anm_flag),
        u8::from(c.dest_flag),
        u8::from(c.disp_sw),
        u8::from(c.part_flag),
        c.part_top,
        list(&c.pos),
        list(&c.pos_p),
        list(&c.dirc),
        c.play.time,
        parts.join(", ")
    )
}

fn main() {
    let iso_path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
    let mut iso = Iso::open(&iso_path).unwrap();
    let archive = Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap();
    let mut fx = Effects::new(&archive, iso.volume().unwrap()).unwrap();
    piney_effect::files::Assets::add_file(&mut fx.assets, &archive, piney_effect::portal::FILE).unwrap();
    let mut host = Probe::new(0);
    let mut player_listed = true;
    let mut circle: Option<MagicCircle> = None;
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
                player_listed = true;
                circle = None;
                println!("{{}}");
            }
            Req::Player(V3(p)) => {
                host.player = p;
                println!("{{}}");
            }
            Req::Bounds(b) => {
                host.bounds = b;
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
            Req::Listed { who, on } => {
                match who {
                    Who::Player => player_listed = on,
                    Who::Char(h) => {
                        host.listed.insert(h, on);
                    }
                }
                println!("{{}}");
            }
            Req::Dead { handle, dead } => {
                host.dead.insert(handle, dead);
                println!("{{}}");
            }
            Req::Size { handle, size } => {
                host.size.insert(handle, size);
                println!("{{}}");
            }
            Req::Levelup(c) => {
                let i = fx.level_up(&mut host, c);
                started(&mut fx, i);
            }
            Req::Dying(c) => {
                let i = fx.dying(&mut host, c);
                started(&mut fx, i);
            }
            Req::Evolvepg(c) => {
                let i = fx.evolve_pg(&mut host, c);
                started(&mut fx, i);
            }
            Req::Growpg(c) => {
                let (pos, height) = (host.char_pos(c), host.char_height(c));
                fx.grow_pg(&mut host, pos, height);
                started(&mut fx, None);
            }
            Req::Drainctrl { a, b, kind, time, num } => {
                let i = fx.drain_ctrl(&mut host, a, b, kind, time, num);
                started(&mut fx, i);
            }
            Req::Drain { a, b, kind, num } => {
                let (ctrl, mut cx) = fx.split(&mut host);
                let i = drain::eff_drain(ctrl, &mut cx, a, b, kind, num);
                started(&mut fx, i);
            }
            Req::Protect { ch, broken, kind } => {
                let i = fx.protect(&mut host, ch, broken, kind);
                started(&mut fx, i);
            }
            Req::Afterdrain { ch, size } => {
                let i = fx.after_drain(&mut host, ch, size);
                started(&mut fx, i);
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
                let g = gens(&mut fx);
                println!(
                    "{{\"slots\": [{}], \"draws\": [{}], \"events\": [{}], \"gens\": {}, \"rand\": {}}}",
                    slots.join(", "),
                    draws.join(", "),
                    events.join(", "),
                    g,
                    host.rand.0
                );
            }
            Req::Set { slot, field } => {
                let e = &mut fx.ctrl.effects[slot];
                match field {
                    Field::Pos(v) => e.pos = v,
                    Field::Rot(v) => e.rot = v,
                    Field::Speed(v) => e.speed = v,
                    Field::Temp(v) => e.temp = v,
                    Field::Cnt(v) => e.cnt = v,
                    Field::Age(v) => e.age = v,
                }
                println!("{{}}");
            }
            Req::Mt(n) => {
                for _ in 0..n {
                    host.mt.next_u32();
                }
                println!("{{}}");
            }
            Req::Circle { pos, dirc: [x, y, z] } => {
                circle = MagicCircle::new(&fx.assets, pos.0, [x, y, z, 0], host.player, host.bounds);
                println!("{{\"state\": {}}}", circle_state(circle.as_ref().unwrap()));
            }
            Req::Cframe { freeze, disp, pl_dist, transparency, player_listed: listed, ent_root } => {
                let input = CircleInput {
                    freeze,
                    disp_sw: disp,
                    pl_dist,
                    set_transparency: transparency,
                    player_listed: player_listed && listed,
                    ent_root,
                };
                let c = circle.as_mut().unwrap();
                let out = c.main(&fx.assets, &mut host, &input);
                let draws: Vec<String> = out.draws.iter().map(|d| draw(&fx, d)).collect();
                let events: Vec<String> = out
                    .events
                    .iter()
                    .map(|e| match e {
                        CircleEvent::Sound3d { se, pos } => format!("[\"se3d\", {se}, {}]", list(pos)),
                        CircleEvent::EntryObject => "[\"entry\"]".into(),
                        CircleEvent::Opened => "[\"opened\"]".into(),
                    })
                    .collect();
                println!(
                    "{{\"state\": {}, \"draws\": [{}], \"events\": [{}], \"delete\": {}, \"mti\": {}}}",
                    circle_state(c),
                    draws.join(", "),
                    events.join(", "),
                    u8::from(out.delete),
                    host.mt.mti
                );
            }
            Req::Acosf(x) => println!("{{\"v\": {}}}", dmath::acosf(x)),
            r @ (Req::Sin(..) | Req::Cos(..)) => {
                let (Req::Sin(hi, lo) | Req::Cos(hi, lo)) = r else { unreachable!() };
                let x = f64::from_bits(u64::from(hi) << 32 | u64::from(lo));
                let y = if matches!(r, Req::Sin(..)) { dmath::sin(x) } else { dmath::cos(x) };
                let b = y.to_bits();
                println!("{{\"v\": [{}, {}]}}", b >> 32, b & 0xffff_ffff);
            }
        }
    }
}
