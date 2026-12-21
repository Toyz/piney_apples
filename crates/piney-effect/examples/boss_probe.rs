//! Answers `tools/test_boss_effect_rs.py`: makes the boss's effects
//! (`piney_effect::boss`) on the test's requests, runs the manager's pass
//! frame by frame and prints each answer as one JSON line (numbers hex,
//! floats as bits), for the test to run the same through the game's own
//! `ccBossEff*Create` and `Draw` in eemu (`boss_probe ISO < requests`). The
//! requests are [`Req`]: the Creates (Skeith's, Fidchell's,
//! Innis's `missile` and `sring`), `frame`, the lattice's. `genrand` is the
//! test's stand-in sequence ([`next_genrand`]).

use std::cell::Cell;
use std::io::BufRead;

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_effect::boss::{BossEff, ForceGen, Make};
use piney_effect::draw::{Camera, DrawRec};
use piney_effect::particle::Generator;
use piney_effect::{CharRef, Effects, Event, Host, ONE, V4, VecRef, ee};
use piney_probe::Command;
use piney_world::Rand;
use piney_world::sky::lattice::Lattice;

fn list(v: &[u32]) -> String {
    format!("[{}]", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

struct Probe {
    rand: Rand,
    /// `genrand` drawn so far, and the last word.
    genrand: Cell<u32>,
    word: Cell<u32>,
    player: V4,
    eye: V4,
    view: V4,
    /// `game` +0x24.
    field: i32,
}

/// The test's stand-in for `genrand()`: a 32-bit LCG from 0x12345678.
fn next_genrand(w: u32) -> u32 {
    w.wrapping_mul(1_664_525).wrapping_add(1_013_904_223)
}

impl Host for Probe {
    fn rand(&mut self) -> i32 {
        self.rand.rand()
    }
    fn genrand(&mut self) -> u32 {
        let n = self.genrand.get();
        self.genrand.set(n + 1);
        let w = next_genrand(self.word.get());
        self.word.set(w);
        w
    }
    fn game_field(&self) -> i32 {
        self.field
    }
    fn player_pos(&self) -> V4 {
        self.player
    }
    fn camera(&self) -> Camera {
        Camera { eye: self.eye, cam_pos: self.eye, cam_view: self.view, ..Camera::default() }
    }
    fn char_pos(&self, _c: CharRef) -> V4 {
        [0, 0, 0, ONE]
    }
    fn char_dirc(&self, _c: CharRef) -> V4 {
        [0; 4]
    }
    fn char_height(&self, _c: CharRef) -> u32 {
        0
    }
    fn char_width(&self, _c: CharRef) -> u32 {
        0
    }
    /// `cameraGetRot(out, 0)`: x the pitch, z the heading of camera 0.
    fn camera_rot(&self, out: V4) -> V4 {
        let mut d = ee::vsub(self.view, self.eye);
        d[2] = 0;
        let across = ee::sqrtf(ee::dot(d, d));
        let mut r = out;
        r[0] = ee::atan2f(ee::sub(self.eye[2], self.view[2]), across);
        r[2] = ee::atan2f(ee::sub(self.view[0], self.eye[0]), ee::mul(0xbf80_0000, ee::sub(self.view[1], self.eye[1])));
        r
    }
}

fn lattice_state(l: &Lattice) -> String {
    let rows: Vec<String> = l.rows.iter().map(|r| list(&r[..l.cols].concat())).collect();
    let life: Vec<String> = l.life.iter().map(|x| x.to_string()).collect();
    format!(
        "{{\"head\": {}, \"tail\": {}, \"life\": [{}], \"rows\": [{}], \"made\": {}, \"full\": {}, \"first\": {}, \"clear\": {}, \"ty\": {}}}",
        l.head,
        l.tail,
        life.join(", "),
        rows.join(", "),
        l.made,
        u8::from(l.full),
        u8::from(l.first),
        u8::from(l.clear),
        l.ty
    )
}

fn vref(r: Option<VecRef>) -> String {
    match r {
        // Innis's missiles' anchors: the high bit, the slot, which.
        Some(VecRef::Anchor(k)) if k & 0x8000_0000 != 0 => format!("[\"missile\", {}]", (k & 0x7fff_ffff) >> 1),
        // Kyvia's meteors': the slot and the meteor.
        Some(VecRef::Anchor(k)) if k & 0xf000_0000 == 0x2000_0000 => {
            format!("[\"meteor\", {}, {}]", (k & 0x0fff_ffff) >> 4, k & 15)
        }
        Some(VecRef::Anchor(k)) => format!("[\"anchor\", {}, {}]", k >> 8, k & 0xff),
        Some(VecRef::EffectPos(k)) => format!("[\"effpos\", {k}]"),
        None => "null".into(),
        Some(other) => format!("\"{other:?}\""),
    }
}

fn generator(g: &Generator) -> String {
    let ff: Vec<u32> = g.ff.iter().map(|f| f.map_or(0, |f| f.va)).collect();
    format!(
        "[{}, {}, {}, {}, {}, {}, {}, {}]",
        g.param.map_or(0, |p| p.va),
        list(&ff),
        u8::from(g.dist_sw),
        u8::from(g.sync_pos_type),
        g.p_tex_mod,
        list(&g.pos),
        list(&g.offset),
        vref(g.sync_pos)
    )
}

fn draw(fx: &Effects, d: &DrawRec) -> String {
    match d {
        DrawRec::Clump { obj, matrix, alpha, layer, clut, .. } => {
            let f = obj.file;
            let clut = clut.map_or("null".to_string(), |(a, b)| {
                let n = |o: u32| fx.assets.files[f].ccs.object_name(o).unwrap_or("?").to_string();
                format!("[\"{}\", \"{}\"]", n(a), n(b))
            });
            format!(
                "[\"clump\", \"{}\", {}, {}, {}, {clut}]",
                fx.assets.name(*obj),
                list(&matrix.concat()),
                alpha,
                layer
            )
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
            "[\"eff\", {}, {}, {}, {}, {}, {}, {}, {}, \"{}\", {}]",
            eff.chunk,
            pat,
            list(&eff.pos),
            eff.scale_x,
            eff.scale_y,
            eff.rotate,
            eff.color,
            eff.transparency,
            eff.clut.map_or(String::new(), |c| fx.assets.name(c).to_string()),
            layer
        ),
    }
}

fn event(e: &Event) -> String {
    match e {
        Event::Sound3d { se, pos } => format!("[\"se3d\", {se}, {}]", list(pos)),
        Event::Sound { se } => format!("[\"se\", {se}]"),
        Event::Sound3dNote { se, pos, note } => format!("[\"se3dnote\", {se}, {}, {note}]", list(pos)),
        Event::SoundNote { se, note } => format!("[\"senote\", {se}, {note}]"),
        Event::Flash { time, color, rect } => format!("[\"flash\", {time}, {color}, {}]", list(rect)),
        other => format!("[\"?\", \"{other:?}\"]"),
    }
}

/// The events and the generators started since the last answer.
fn news(fx: &mut Effects) -> (String, String) {
    let events: Vec<String> = fx.take_events().iter().map(event).collect();
    let gens: Vec<String> = std::mem::take(&mut fx.particles.started).iter().map(generator).collect();
    (events.join(", "), gens.join(", "))
}

/// The answer to a frame: the boss effects' draws, the events, the
/// generators started and every one's kill flag, the lights, the slots'
/// enabled bits, the effect slots, `rand()` and `genrand()`; `extra` more
/// keys.
fn frame_json(fx: &mut Effects, host: &Probe, started: &mut Vec<u32>, extra: &str) -> String {
    let draws: Vec<String> = fx.boss_draws().iter().map(|d| draw(fx, d)).collect();
    started.extend(fx.particles.started.iter().map(|g| g.sn));
    let (events, gens) = news(fx);
    let kills: Vec<u32> = started.iter().map(|&sn| fx.particles.get(sn).map_or(0, |g| g.kill_flag as u32)).collect();
    let mut lights = Vec::new();
    let mut enabled = Vec::new();
    for (k, s) in fx.boss.slots.iter().enumerate() {
        let Some(s) = s else { continue };
        enabled.push(format!("[{k}, {}]", u8::from(s.enabled)));
        // sceVu0TransMatrix of the unit matrix: 0 + x.
        let at = |p: V4| list(&[ee::add(0, p[0]), ee::add(0, p[1]), ee::add(0, p[2])]);
        if let BossEff::Light(l) = &s.eff {
            lights.push(format!("[{}, {}, {}]", u8::from(l.in_group), at(l.light_pos), list(&l.colour)));
        }
        // A meteor swarm's light: in the group, its intensity,
        // fall-off's start and end.
        if let BossEff::Spell(x) = &s.eff
            && let Some((p, c, far)) = x.light()
        {
            lights.push(format!("[\"meteo\", 1, {}, {}, {ONE}, 0, {far}]", at(p), list(&c)));
        }
    }
    let slots: Vec<String> = fx
        .ctrl
        .effects
        .iter()
        .enumerate()
        .filter(|(_, e)| e.status != 0)
        .map(|(i, e)| {
            format!(
                "[{i}, {}, {}, {}, {}, {}, {}, {}, {}]",
                e.id,
                e.life_time,
                list(&e.pos),
                list(&e.scale),
                list(&e.speed),
                e.velocity,
                list(&e.rot_speed.map(u32::from)),
                e.sn
            )
        })
        .collect();
    format!(
        "{{\"draws\": [{}], \"events\": [{events}], \"gens\": [{gens}], \"kills\": {}, \"lights\": [{}], \"enabled\": [{}], \"slots\": [{}], \"rand\": {}, \"ccrand\": {}{extra}}}",
        draws.join(", "),
        list(&kills),
        lights.join(", "),
        enabled.join(", "),
        slots.join(", "),
        host.rand.0,
        host.genrand.get()
    )
}

/// `ccRand` for the probe's shocks: the host's `genrand`.
struct CcRand<'a>(&'a mut Probe);

impl piney_battle::rand::Rng for CcRand<'_> {
    fn rand(&mut self) -> i32 {
        self.0.genrand() as i32
    }
}

type V3 = [u32; 3];

/// One request line (numbers hex). The Creates carry their `Make`'s fields
/// in its order; [`Req::make`] turns them into it.
#[derive(Command)]
#[command(hex)]
enum Req {
    Lattice {
        n: usize,
        ty: i32,
    },
    /// ClearArmsEffect's +0x72c = 1, then ClearCnt.
    Lclear,
    Lcnt,
    /// _SetArmsEffectColor's +4.
    Ltype(i32),
    Lnext,
    Lpos {
        pos: V4,
        k: usize,
    },
    Ldisp,
    Reset(u32),
    Player(V3),
    Field(i32),
    Camera {
        eye: V3,
        view: V3,
    },
    Frame,
    /// Magus's: a leaf's burst made at its place and turn, then its Draws
    /// until it ends; a laser shock on stand-in objects (its own's place,
    /// its leaf's local matrix, Magus's turn, its index, whether its beam
    /// meets the ground and where), 90 Draws.
    Leafexp {
        pos: V4,
        dirc: V4,
    },
    Lshock {
        a: V4,
        local: [V4; 4],
        dirc: V4,
        index: i32,
        hit: bool,
        at: V3,
    },
    Wave {
        pos: V4,
        dirc: V4,
        scale: u32,
    },
    Square {
        pos: V4,
        n: i32,
    },
    Force {
        p: V4,
        rot: V4,
        speed: u32,
        r0: u32,
        r1: u32,
        num: i32,
        life: i32,
        clt: i32,
    },
    Ring {
        pos: V4,
        rot: V4,
        param: V4,
        n: i32,
    },
    Ice {
        pos: V4,
        scale: u32,
    },
    Dead(V4),
    Photon(V4),
    Meteo {
        sp: V4,
        ep: V4,
        n: i32,
        radius: u32,
        v: u32,
    },
    Storm {
        pos: V4,
        radius: u32,
        n: i32,
    },
    Tower {
        pos: V4,
        n: i32,
    },
    /// Innis's: a missile alone (its element 0-2, NO, the four control
    /// points) and a ring (pos, rot, scale, model, its burst's scale step
    /// and fade).
    Missile {
        element: usize,
        no: i32,
        ctrl: [V4; 4],
    },
    Needles {
        pos: V4,
        scale: u32,
        speed: u32,
        alpha: u32,
        n: i32,
        t0: i32,
        t1: i32,
    },
    Sring {
        pos: V4,
        rot: V4,
        scale: V4,
        model: i32,
        spoint: V4,
        tpoint: u32,
    },
    /// Kyvia's: the meteors alone (pos, range, n) and a bolt alone (pos,
    /// time, range, num, its ThunderData's angles, scales, mode, effect
    /// switch and point spread, then the offset).
    Meteorite {
        pos: V4,
        range: u32,
        n: i32,
    },
    Bolt {
        pos: V4,
        time: i32,
        range: i32,
        num: i16,
        default_angle: u32,
        rand_angle: u32,
        default_scale: i32,
        rand_scale: i32,
        mode: i32,
        eff_sw: u8,
        rnd_point: V4,
        offset: V4,
    },
    /// Kyvia's third fight's ball alone (pos, ran): no blur, no callback.
    Ball {
        pos: V4,
        ran: u32,
    },
    /// Kyvia's fourth fight's hell's express alone (pos, the camera's
    /// turn, KyviaLV): no callback, its own blur.
    Hell {
        pos: V4,
        rot: V4,
        kyvia_lv: i32,
    },
}

impl Req {
    /// The Create a request asks for, or the request back when it is not one.
    fn make(self) -> Result<Make, Self> {
        Ok(match self {
            Req::Wave { pos, dirc, scale } => Make::WaveShock { pos, dirc, scale },
            Req::Square { pos, n } => Make::MagicSquare { pos, n },
            Req::Force { p, rot, speed, r0, r1, num, life, clt } => {
                Make::ForceGenerator(ForceGen { p, rot, speed, r0, r1, num, life, clt })
            }
            Req::Ring { pos, rot, param, n } => Make::AutoSamonRing { pos, rot, param, n },
            Req::Ice { pos, scale } => Make::IceBreak { pos, scale },
            Req::Dead(pos) => Make::Dead { pos },
            Req::Photon(pos) => Make::FinalPhotonFlash { pos },
            Req::Meteo { sp, ep, n, radius, v } => Make::MeteoSworm { sp, ep, n, radius, v },
            Req::Storm { pos, radius, n } => Make::ThunderStorm { pos, radius, n },
            Req::Tower { pos, n } => Make::RockTower { pos, n },
            Req::Missile { element, no, ctrl } => {
                use piney_battle::boss::innis::Element;
                let element = [Element::Ice, Element::Lightning, Element::Blaze][element];
                Make::MissileAlone { element, no, ctrl }
            }
            Req::Needles { pos, scale, speed, alpha, n, t0, t1 } => {
                Make::NeedlesAlone { pos, scale, speed, alpha, n, t0, t1 }
            }
            Req::Sring { pos, rot, scale, model, spoint, tpoint } => {
                Make::SamonRing { pos, rot, scale, model, spoint, tpoint }
            }
            Req::Meteorite { pos, range, n } => Make::MeteoriteAlone { pos, range, n },
            Req::Bolt {
                pos,
                time,
                range,
                num,
                default_angle,
                rand_angle,
                default_scale,
                rand_scale,
                mode,
                eff_sw,
                rnd_point,
                offset,
            } => Make::BoltAlone {
                pos,
                time,
                range,
                num,
                dat: piney_battle::boss::kyvia::thunder::BoltData {
                    default_angle,
                    rand_angle,
                    default_scale,
                    rand_scale,
                    mode,
                    eff_sw,
                    rnd_point,
                    off_set: [0; 4],
                },
                offset,
            },
            Req::Ball { pos, ran } => Make::BallAlone { pos, ran },
            Req::Hell { pos, rot, kyvia_lv } => Make::HellAlone { pos, rot, kyvia_lv },
            other => return Err(other),
        })
    }
}

fn main() {
    let iso_path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
    let mut iso = Iso::open(&iso_path).unwrap();
    let archive = Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap();
    let mut fx = Effects::new(&archive, iso.volume().unwrap()).unwrap();
    piney_effect::files::Assets::add_file(&mut fx.assets, &archive, "xeffect").unwrap();
    let fresh = |seed: u64| Probe {
        rand: Rand(seed),
        genrand: Cell::new(0),
        word: Cell::new(0x1234_5678),
        player: [0, 0, 0, ONE],
        eye: [0, 0, 0, ONE],
        view: [0, 0, 0, ONE],
        field: 0,
    };
    let mut host = fresh(0);
    let mut lattice = Lattice::new(2, 7);
    // Every generator started, in order: its serial number.
    let mut started: Vec<u32> = Vec::new();
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        if line.trim().is_empty() {
            continue;
        }
        let req = Req::parse(&line).unwrap_or_else(|e| panic!("{e}"));
        let make = match req.make() {
            Ok(make) => make,
            Err(req) => {
                answer(&req, &mut fx, &mut host, &fresh, &mut lattice, &mut started);
                continue;
            }
        };
        let id = fx.boss_create(&mut host, make);
        started.extend(fx.particles.started.iter().map(|g| g.sn));
        let (events, gens) = news(&mut fx);
        // The hell's burst's palette swap, as its Create made it.
        let clut = match usize::try_from(id).ok().and_then(|k| fx.boss.slots.get(k)).and_then(|s| s.as_ref()) {
            Some(piney_effect::boss::Slot { eff: piney_effect::boss::BossEff::Hell(h), .. }) => {
                let c: Vec<String> =
                    h.clut_names(&fx.assets).iter().map(|(a, b)| format!("[\"{a}\", \"{b}\"]")).collect();
                format!(", \"clut\": [{}]", c.join(", "))
            }
            _ => String::new(),
        };
        println!(
            "{{\"id\": {id}, \"events\": [{events}], \"gens\": [{gens}], \"ccrand\": {}{clut}}}",
            host.genrand.get()
        );
    }
}

/// Answers a request that is not a Create: the lattice's, the host's,
/// `frame`, and Magus's two runs.
fn answer(
    req: &Req,
    fx: &mut Effects,
    host: &mut Probe,
    fresh: &impl Fn(u64) -> Probe,
    lattice: &mut Lattice,
    started: &mut Vec<u32>,
) {
    let state = |lattice: &Lattice| println!("{{\"state\": {}}}", lattice_state(lattice));
    match *req {
        Req::Lattice { n, ty } => {
            *lattice = Lattice::new(n, ty);
            state(lattice);
        }
        Req::Lclear => {
            lattice.clear = true;
            state(lattice);
        }
        Req::Lcnt => {
            lattice.clear_cnt();
            state(lattice);
        }
        Req::Ltype(ty) => {
            lattice.ty = ty;
            state(lattice);
        }
        Req::Lnext => {
            lattice.next_vertex();
            state(lattice);
        }
        Req::Lpos { pos, k } => {
            lattice.set_pos(pos, k);
            state(lattice);
        }
        Req::Ldisp => {
            let (strip, key) = lattice.disp();
            let verts: Vec<String> = strip
                .iter()
                .map(|v| {
                    format!("[{}, {}, {}, {}, {}]", v.rgba[0], v.rgba[1], v.rgba[2], v.rgba[3], u8::from(v.restart))
                })
                .collect();
            println!("{{\"strip\": [{}], \"key\": {key}, \"state\": {}}}", verts.join(", "), lattice_state(lattice));
        }
        Req::Reset(seed) => {
            fx.boss = Default::default();
            fx.ctrl = piney_effect::effect::EffectCtrl::new();
            fx.ctrl.town = false;
            fx.particles = Default::default();
            fx.particles.install_statics(&fx.assets);
            // The test builds no ccParticleCtrl: a particle is never
            // free (effSmoke's puff is made on neither side).
            fx.particles.slots.clear();
            let _ = fx.take_events();
            *host = fresh(u64::from(seed));
            started.clear();
            println!("{{}}");
        }
        Req::Player([x, y, z]) => {
            host.player = [x, y, z, ONE];
            println!("{{}}");
        }
        Req::Field(field) => {
            host.field = field;
            println!("{{}}");
        }
        Req::Camera { eye: [ex, ey, ez], view: [vx, vy, vz] } => {
            host.eye = [ex, ey, ez, ONE];
            host.view = [vx, vy, vz, ONE];
            println!("{{}}");
        }
        Req::Frame => {
            fx.boss_step(host);
            println!("{}", frame_json(fx, host, started, ""));
        }
        Req::Leafexp { pos, dirc } => {
            let mut ex = piney_battle::boss::magus::leaf::Explode { pos, dirc, ..Default::default() };
            ex.init();
            println!("{{\"made\": 1}}");
            for _ in 0..400 {
                let done = ex.draw();
                fx.boss_step(host);
                fx.boss_sync(host, &piney_effect::boss::Source { explodes: &[ex], ..Default::default() });
                let draws: Vec<String> = fx.boss_draws().iter().map(|d| draw(fx, d)).collect();
                println!("{{\"draws\": [{}], \"done\": {}}}", draws.join(", "), u8::from(done));
                if done {
                    break;
                }
            }
        }
        Req::Lshock { a, local, dirc, index, hit, at: [x, y, z] } => {
            use piney_battle::boss::magus::{Pic, Shock, shock_beam};
            let mut sh = Shock { index, transparency: ONE, ..Shock::default() };
            let at = [x, y, z, ONE];
            println!("{{\"made\": 1}}");
            for _ in 0..90 {
                fx.boss_step(host);
                let end = shock_beam(a, &local, dirc);
                let burst = sh.draw(hit, &mut CcRand(host));
                let call = |p| piney_battle::boss::FxCall::Magus(p);
                if hit {
                    let shocks = vec![(at, sh.transparency)];
                    fx.boss_call(host, 0, &|c| c as CharRef, &call(Pic::Shocks { shocks }));
                }
                if let Some(turn) = burst {
                    fx.boss_call(host, 0, &|c| c as CharRef, &call(Pic::ShockBurst { at, turn }));
                }
                let extra = format!(", \"hits\": [{}], \"done\": {}", list(&end[..3]), ee::from_int(sh.draw));
                println!("{}", frame_json(fx, host, started, &extra));
            }
        }
        _ => unreachable!("a Create is answered by its make"),
    }
}
