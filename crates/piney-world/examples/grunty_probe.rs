//! Answers `tools/test_grunty_rs.py` (`grunty_probe ISO < requests`): Dun
//! Loireag's Grunties (`piney_world::grunty`: `ccSetChibiGuso`, `ccPGuso`),
//! one JSON line a request. Requests: `set` (the growth record and what
//! `ccSetChibiGuso` places), `new` (a row built by `setDog` and the
//! constructor), `poke growth|foodmode` (the menus' writes), `poke race KIND
//! SERVER STEP|norace` (the Flag Race, from Mutation on) and `frame` (Kite,
//! the camera and a menu's affect, then the frame's state, events (each 3D
//! sound with the active camera at its call), notes, draws, the race's step
//! and camID with tcam's and ecam's eye and target). Numbers hex, floats
//! their bits.

use std::io::BufRead;
use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_data::volume::Volume;
use piney_desktop::save::SaveState;
use piney_probe::Command;
use piney_world::camera::{Cam, CamList, kind};
use piney_world::ee::{ONE, V4};
use piney_world::grunty::{self, Bodies, Growth, Grunty, GruntyEvent, Tables};
use piney_world::systems::npcs::NpcCtx;
use piney_world::town::Town;

#[derive(Command)]
#[command(hex)]
enum Req {
    /// `set TOWN LEVEL SIZE SMELL CROOKED CRUEL IQ PURE TYPE[3] FOODNUM
    /// B49`: the growth record, then `ccSetChibiGuso`.
    Set {
        town: i32,
        stats: [i16; 7],
        ty: [i16; 3],
        food_num: i32,
        b49: u8,
    },
    New {
        id: i32,
        town: i32,
        seed: u32,
    },
    Poke(Poke),
    /// `frame PLAYER[3] DIRCZ EYE[3] PITCH EYEVIEW [AFFECT[3]]`.
    Frame {
        player: [u32; 3],
        dirc_z: u32,
        eye: [u32; 3],
        pitch: i16,
        eye_view: bool,
        affect: Option<[i16; 3]>,
    },
}

/// The menus' writes and the Flag Race.
#[derive(Command)]
#[command(hex)]
enum Poke {
    /// growthNum (BreedingMenu).
    Growth(i8),
    /// foodMode (InuMenu).
    Foodmode(u8),
    Race {
        kind: i32,
        server: i32,
        step: i16,
    },
    Norace,
}

fn list<T: std::fmt::Display>(v: impl IntoIterator<Item = T>) -> String {
    format!("[{}]", v.into_iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","))
}

fn growth(g: &Growth) -> String {
    list([g.level, g.size, g.smell, g.crooked, g.cruel, g.iq, g.pure, g.ty[0], g.ty[1], g.ty[2]].map(i32::from))
        .trim_end_matches(']')
        .to_string()
        + &format!(",{}]", g.food_num)
}

fn anm_name(body: &piney_world::chara::body::Body, p: Option<&piney_world::chara::pose::Play>) -> String {
    match p {
        Some(p) => {
            let a = &body.file.anims[p.anim];
            format!("[\"{}\",{}]", body.file.ccs.object_name(a.object).unwrap_or("?"), p.time)
        }
        None => "null".into(),
    }
}

fn state(g: &Grunty, volume: Volume, save: &piney_data::save::SaveData) -> String {
    let a = if g.has_a { anm_name(&g.core.ch.body, Some(&g.core.ch.play)) } else { "null".into() };
    let b = anm_name(&g.body_b, g.play_b.as_ref());
    let c = match &g.body_c {
        Some(body) => anm_name(body, g.play_c.as_ref()),
        None => "null".into(),
    };
    let inu: Vec<i32> = (0..9).map(|k| i32::from(save.i16(grunty::SAVE_INU_COUNT + 2 * k))).collect();
    format!(
        concat!(
            "{{\"id\":{},\"local\":{},\"act\":[{},{},{},{},{}],\"pos\":{},\"posp\":{},\"dirc\":{},",
            "\"hit\":[{},{},{}],\"next\":{},\"old\":{},\"mark\":{},\"scale\":{},",
            "\"growth\":[{},{},{},{}],\"grow\":{},\"evo\":[{},{},{},{},{},{},{},{}],",
            "\"trans\":{},\"cam\":[{},{},{}],\"spdeg\":{},\"speed\":{},\"adult\":{},\"gpsub\":{},",
            "\"attr\":{},\"t\":{},\"a\":{},\"b\":{},\"c\":{},\"save\":{},\"inu\":{},\"fn\":{}}}"
        ),
        g.inu_id,
        g.local_id,
        g.core.acts.num,
        g.act_old,
        g.core.acts.process,
        g.core.acts.cnt,
        g.anm_num,
        list(g.core.ch.pos),
        list(g.core.ch.pos_p),
        list(g.core.ch.dirc),
        g.core.touch.flag,
        g.core.touch.cnt,
        g.stuck.cnt,
        list(g.next_pos),
        list(g.stuck.old),
        // From Japan's Vol. 3 on a grown one's +0x2c4 names its dummy.
        match g.home_dummy {
            Some(d) if volume.after_inf() => format!("\"{d}\""),
            _ => g.mark.to_string(),
        },
        list(g.scale),
        g.growth_num,
        g.msg_num,
        g.dmylevel,
        g.pg_scale,
        growth(&g.grow),
        g.evolevel,
        g.evonum,
        g.evocnt,
        g.evoflag,
        g.exist,
        g.chat_flag,
        g.food_mode,
        g.chatcnt,
        list(g.transrate),
        g.cam_flag,
        list(g.cam_pos),
        list(g.cam_view),
        g.spdeg,
        g.speed,
        g.adult_type,
        list(g.gp_sub),
        g.core.ch.hit_attribute,
        g.core.ch.transparency,
        a,
        b,
        c,
        growth(&Growth::read(save, g.town)),
        list(inu),
        match g.affect_fn {
            grunty::AffectFn::Young => 0,
            grunty::AffectFn::Grown => 1,
            grunty::AffectFn::NewGrown => 2,
        },
    )
}

/// The listener as calcPan reads it: the eye, the target, the type.
fn ear(e: &piney_battle::camera::Ear) -> String {
    list(e.pos.iter().chain(&e.view).copied().chain([e.kind as u32]))
}

/// The frame's events with each 3D sound's listener: the active camera as
/// the frame began, then as each camera write of the Grunty's left it.
fn events(evs: &[GruntyEvent], start: piney_battle::camera::Ear) -> Vec<String> {
    evs.iter()
        .scan(start, |at, e| {
            if let GruntyEvent::Ear(x) = e {
                *at = *x;
            }
            Some((e, *at))
        })
        .filter_map(|(e, at)| event(e, &at))
        .collect()
}

fn event(e: &GruntyEvent, at: &piney_battle::camera::Ear) -> Option<String> {
    Some(match e {
        GruntyEvent::Note { param, pos, attribute } => {
            format!("[\"note\",{param},{},{attribute},{}]", list(*pos), ear(at))
        }
        GruntyEvent::Se3d { n, pos } => format!("[\"se3d\",{n},{},{}]", list(*pos), ear(at)),
        GruntyEvent::Smoke { pos, v, scale, life, kind } => {
            format!("[\"smoke\",{},{},{scale},{life},{kind}]", list(*pos), list(*v))
        }
        GruntyEvent::Evolve { pos, height } => format!("[\"evolve\",{},{height}]", list(*pos)),
        GruntyEvent::Grow { pos, height } => format!("[\"grow\",{},{height}]", list(*pos)),
        GruntyEvent::Voice { grp, n } => format!("[\"voice\",{grp},{n}]"),
        GruntyEvent::VoiceStop => "[\"voicestop\"]".into(),
        GruntyEvent::Chat(k) => format!("[\"chat\",{k}]"),
        GruntyEvent::ChatClose => "[\"chatclose\"]".into(),
        GruntyEvent::Player { pos, dirc_z } => format!("[\"player\",{},{dirc_z}]", list(*pos)),
        GruntyEvent::Dropped => "[\"dropped\"]".into(),
        GruntyEvent::Debug(n) => format!("[\"debug\",{n}]"),
        GruntyEvent::Ear(_) | GruntyEvent::Fed(_) => return None,
    })
}

/// camID, then tcam's and ecam's eye and target.
fn cams_json(c: &CamList) -> String {
    let (t, e) = (c.cam(piney_world::camera::CamId::Field), c.cam(piney_world::camera::CamId::Event));
    format!("[{},{},{},{},{}]", c.id().raw(), list(t.pos), list(t.view), list(e.pos), list(e.view))
}

fn main() {
    let iso_path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
    let mut iso = Iso::open(&iso_path).unwrap();
    let volume = iso.volume().unwrap();
    let archive = Arc::new(Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let tables = piney_data::keyed::Keyed::made_by(iso.volume().unwrap(), |&v| Tables::of(v)).unwrap();
    let mut bodies = Bodies::load(&archive).unwrap();
    let mut town: Option<Town> = None;
    let mut save = SaveState::fresh().save;
    let mut g: Option<Grunty> = None;
    let mut rand = piney_world::Rand(1);
    let mut mt = piney_battle::rand::init_rand(0, &mut 0);
    let mut race: Option<(i32, i32, i16)> = None;
    // camera.cpp's list as the harness's memory holds it: zeroed cameras
    // on camera 1.
    let mut cams = CamList::new(volume, Cam::default());
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        match Req::parse(&line).unwrap_or_else(|e| panic!("bad request {line}: {e}")) {
            Req::Set { town: t, stats: [level, size, smell, crooked, cruel, iq, pure], ty, food_num, b49 } => {
                let rec = Growth { level, size, smell, crooked, cruel, iq, pure, ty, food_num };
                rec.write(&mut save, t);
                save.set_u8(0x0cfc + 49, b49);
                let rows = grunty::set_chibi_guso(&mut save, t);
                println!("{{\"rows\":{},\"grow\":{}}}", list(rows), growth(&Growth::read(&save, t)));
            }
            Req::New { id, town: t, seed } => {
                if town.as_ref().is_none_or(|x| x.def.no != t) {
                    town = Some(Town::open(&archive, volume, t, false).unwrap());
                }
                let tw = town.as_mut().unwrap();
                rand = piney_world::Rand(u64::from(seed));
                mt = piney_battle::rand::init_rand(0, &mut 0);
                let mut pen = grunty::Pen {
                    archive: &archive,
                    tables: &tables,
                    bodies: &mut bodies,
                    ground: grunty::Ground::Town(&tw.core.file),
                    grow: Growth::read(&save, t),
                    town: t,
                };
                g = grunty::set_dog(&mut pen, &mut tw.core.hits, id, 0).unwrap();
                match &g {
                    Some(x) => println!("{}", state(x, volume, &save)),
                    None => println!("null"),
                }
            }
            Req::Poke(p) => match p {
                Poke::Growth(v) => g.iter_mut().for_each(|x| x.growth_num = v),
                Poke::Foodmode(v) => g.iter_mut().for_each(|x| x.food_mode = v),
                Poke::Race { kind, server, step } => race = Some((kind, server, step)),
                Poke::Norace => race = None,
            },
            Req::Frame { player: [px, py, pz], dirc_z, eye: [ex, ey, ez], pitch, eye_view, affect } => {
                let (Some(x), Some(tw)) = (g.as_mut(), town.as_mut()) else {
                    println!("null");
                    continue;
                };
                let mut player: V4 = [px, py, pz, ONE];
                let mut player_dirc: V4 = [0, 0, dirc_z, 0];
                // tcam's eye, pitch and type as the frame finds them.
                let t = cams.cam_mut(piney_world::camera::CamId::Field);
                t.pos = [ex, ey, ez, ONE];
                t.deg[1] = pitch;
                t.kind = if eye_view { kind::EYE } else { kind::FOLLOW };
                x.events.clear();
                if let Some([a, b, c]) = affect {
                    x.affect(a, b, c, &mut mt, player_dirc, &mut cams);
                }
                // Kite put at his place (affect 11) before the frame.
                for e in &x.events {
                    if let GruntyEvent::Player { pos, dirc_z } = e {
                        player = *pos;
                        player_dirc[2] = *dirc_z;
                    }
                }
                let before = events(&x.events, cams.ear());
                x.events.clear();
                let start = cams.ear();
                let mut ctx = NpcCtx {
                    player,
                    player_dirc,
                    cams: &mut cams,
                    hits: &mut tw.core.hits,
                    rand: &mut rand,
                    cc: &mut mt,
                    save: &mut save,
                    race: race.as_mut().map(|(kind, server, step)| grunty::RaceLink {
                        kind: *kind,
                        server: *server,
                        step,
                    }),
                };
                x.step(&mut ctx);
                let notes = std::mem::take(&mut x.notes);
                grunty::inu_check_note(&notes, x, true, &mut rand);
                let ev: Vec<String> = before.into_iter().chain(events(&x.events, start)).collect();
                let drawn: Vec<String> =
                    x.drawn.iter().map(|(k, a, s)| format!("[{k},{a},{}]", i32::from(*s))).collect();
                println!(
                    "{{\"s\":{},\"ev\":[{}],\"notes\":{},\"drawn\":[{}],\"race\":{},\"cams\":{}}}",
                    state(x, volume, &save),
                    ev.join(","),
                    list(notes.iter().map(|n| format!("[{},{}]", n.event, n.param))),
                    drawn.join(","),
                    race.map_or("null".into(), |r| r.2.to_string()),
                    cams_json(&cams),
                );
            }
        }
    }
}
