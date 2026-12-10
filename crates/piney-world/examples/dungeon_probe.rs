//! Answers `tools/test_dungeon_rt.py` (`dungeon_probe ISO < requests`):
//! builds a dungeon as `WORLD_MAN::GO(2)` does (`piney_world::dungeon`),
//! sets its rooms up, queries their collision, walks its doors and stairs,
//! and prints one JSON line a request, as the game's code does in eemu.
//! Requests: `new`, `room`, `roomc`, `select`, `land`, `height`, `goto`,
//! `enter`, `back`, `drawn`, `movedoor`, `opendoor`, `closedoor`, `closedoor2`,
//! `info`, `draweff`, `drawbg`, `rng`, `ban`, `bans`, `fog`, `eventdata`,
//! `slots`, `start`, `pad`, `leaves`, `leafeff`, `gims`; the fields are
//! the harness's.

use std::io::BufRead;
use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_world::area::Exit;
use piney_world::area::{Scene, WorldMan};
use piney_world::camera::CamList;
use piney_world::dungeon::DungeonArea;
use piney_world::ee::{self, V4};
use piney_world::hit::LAND_MASK;
use piney_world::systems::fireflies::Fireflies;
use piney_world::systems::lake_sky::LakeSky;
use piney_world::systems::leaves::Leaves;
use piney_world::systems::pieces::Pieces;
use piney_world::systems::room_lights::RoomLights;
use piney_world::systems::room_water::RoomWater;
use piney_world::systems::sparks::Sparks;
use piney_world::systems::{Carried, Hook, Kind, MapView, NO_SCREEN, Request, Step};

#[path = "common/kite_run.rs"]
mod kite_run;
use kite_run::{KiteRun, Start};

/// `DrawEff`'s steps: the sparks, the room lights, a lake's fireflies.
const DRAW_EFF: &[Step] = &[
    Step::Run(Kind::Sparks, Hook::Draw),
    Step::Run(Kind::RoomLights, Hook::Draw),
    Step::Run(Kind::Fireflies, Hook::Draw),
];
/// `DrawEff` with type 32's leaves at its end.
const LEAF_EFF: &[Step] = &[
    Step::Run(Kind::Sparks, Hook::Draw),
    Step::Run(Kind::RoomLights, Hook::Draw),
    Step::Run(Kind::Leaves, Hook::Draw),
];
/// A lake's `DrawBG`.
const DRAW_BG: &[Step] = &[Step::Run(Kind::LakeSky, Hook::Draw)];

fn hex(s: &str) -> u32 {
    u32::from_str_radix(s.trim_start_matches("0x"), 16).unwrap()
}

fn list(v: &[u32]) -> String {
    format!("[{}]", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

fn mat(m: &[V4; 4]) -> String {
    list(&m.iter().flatten().copied().collect::<Vec<_>>())
}

/// Type 32's leaves: each one's timer, spin, turns, place, step.
fn leaves(d: &DungeonArea) -> String {
    let Some(l) = d.systems().get::<Leaves>().filter(|l| l.tree.is_some()) else { return "null".into() };
    let one = |x: &piney_world::systems::leaves::Leaf| {
        format!(
            "[{}, {}, {}, {}, {}, {}, {}]",
            x.timer,
            x.spin,
            x.rot_z,
            x.rot_x.map_or(-1, i64::from),
            list(&x.centre),
            list(&x.off),
            list(&x.vel)
        )
    };
    format!("[{}]", l.leaves.iter().map(one).collect::<Vec<_>>().join(", "))
}

fn hit_list(d: &DungeonArea) -> String {
    let names = d.hit_names();
    let items: Vec<String> = d
        .core
        .hits
        .models
        .iter()
        .zip(names)
        .map(|(h, n)| format!("[\"{n}\", {}, {}, {}]", h.kind, mat(&h.rm), mat(&h.im)))
        .collect();
    format!("[{}]", items.join(", "))
}

/// What `SetRoom` stood in the room (the type's systems), and `fieldrand`
/// after it.
fn dress(d: &DungeonArea, rng: piney_data::dungeon::Rng) -> String {
    let s = d.systems();
    let file = &d.rooms.file;
    let anm_name = |a: &piney_world::dungeon::Anm| -> String {
        file.ccs.object_name(file.anims[a.play.anim].object).unwrap_or("?").to_string()
    };
    let water = match s.get::<RoomWater>().and_then(|w| w.water.as_ref()) {
        Some(w) => format!("[\"{}\", {}]", w.name, mat(&w.root)),
        None => "null".into(),
    };
    let sparks: Vec<String> = s
        .get::<Sparks>()
        .map_or(&[][..], |x| &x.sparks)
        .iter()
        .map(|s| {
            format!(
                "[{}, {}, {}, {}, {}, {}, {}]",
                list(&s.base),
                list(&s.pos),
                list(&s.dir),
                s.life,
                s.cnt,
                list(&s.eff_pos),
                s.transparency
            )
        })
        .collect();
    let lights: Vec<String> = s
        .get::<RoomLights>()
        .map_or(&[][..], |x| &x.lights)
        .iter()
        .map(|r| {
            let l = &d.core.lights.lights[r.light];
            let (e2, p2) = r.eff2.map_or(("", [0; 4]), |(e, p)| (e, p));
            format!(
                "[\"{}\", {}, {}, \"{e2}\", {}, {}, {}, {}, {}]",
                r.eff,
                list(&r.pos),
                r.pat,
                list(&p2),
                r.pat2,
                list(&match l.kind {
                    piney_data::light::Kind::Omni { pos, .. } => [pos[0], pos[1], pos[2]],
                    _ => [0; 3],
                }),
                list(&l.colour[..3]),
                l.intensity
            )
        })
        .collect();
    let pieces = s.get::<Pieces>();
    let objects: Vec<String> =
        pieces.map_or(&[][..], |p| &p.objects).iter().map(|c| format!("[\"{}\", {}]", c.name, mat(&c.m))).collect();
    let anms = |v: &[piney_world::dungeon::Anm]| -> String {
        let items: Vec<String> = v.iter().map(|a| format!("[\"{}\", {}]", anm_name(a), mat(&a.root))).collect();
        format!("[{}]", items.join(", "))
    };
    let clut = match s.get::<Sparks>().and_then(|x| x.clut) {
        Some(piney_world::sprite::Clut::Change { new, old }) => format!("[\"{new}\", \"{old}\"]"),
        _ => "null".into(),
    };
    let fireflies: Vec<String> = s
        .get::<Fireflies>()
        .map_or(&[][..], |x| &x.fireflies)
        .iter()
        .map(|f| format!("[{}, {}]", list(&f.base[..3]), f.pattern))
        .collect();
    format!(
        "{{\"water\": {water}, \"sparks\": [{}], \"lights\": [{}], \"objects\": [{}], \"anmobj\": {}, \
         \"anmobj2\": {}, \"clut\": {clut}, \"fireflies\": [{}], \"rng\": [{}, {}]}}",
        sparks.join(", "),
        lights.join(", "),
        objects.join(", "),
        anms(pieces.map_or(&[][..], |p| &p.walls)),
        anms(pieces.map_or(&[][..], |p| &p.anms)),
        fireflies.join(", "),
        rng.seed,
        rng.count
    )
}

fn doors(d: &DungeonArea) -> String {
    let s = &d.door;
    format!(
        "\"doors\": {}, \"state\": [{}, {}, {}, {}, {}, {}], \"hits\": {}",
        d.doors.len(),
        s.close_start,
        s.lock_num,
        s.lock_off,
        u8::from(s.door_anm),
        u8::from(s.door_flag),
        u8::from(s.still_open),
        hit_list(d)
    )
}

fn main() {
    let iso_path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
    let mut iso = Iso::open(&iso_path).unwrap();
    let archive = Arc::new(Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let volume = iso.volume().unwrap();
    let mut d: Option<DungeonArea> = None;
    let mut rng = piney_data::dungeon::Rng::POWER_ON;
    let mut kept = piney_desktop::SaveState::fresh();
    let mut scene = Scene::init(volume);
    let (data, body) = (kite_run::data(&mut iso), kite_run::body(&archive));
    // Kite and the camera in the dungeon.
    let mut run: Option<KiteRun> = None;
    // A new game's save: every area ban free (-1).
    let mut save = piney_data::save::SaveData::new();
    // WORLD_MAN's lastRoom (+0x100) and entryFlag, which a field type 4
    // area's stairs write.
    let mut held = WorldMan::default();
    for k in 0..32 * 4 {
        save.set_u8(piney_data::save::offset::AREA_BAN + k, 0xff);
    }
    let stdin = std::io::stdin();
    // The camera the dungeon's steps read: none of the probed ones reads it.
    let still = CamList::default();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        let w: Vec<&str> = line.split_whitespace().collect();
        let Some(&cmd) = w.first() else { continue };
        let n = |i: usize| -> i64 { w[i].parse().unwrap() };
        match cmd {
            "new" => {
                for k in 0..32 * 4 {
                    save.set_u8(piney_data::save::offset::AREA_BAN + k, 0xff);
                }
                let wm = WorldMan {
                    field_seed: 0,
                    dungeon_seed: [n(1) as u32, n(2) as u32, n(3) as u32],
                    field_type: n(4) as u32,
                    weather: n(5) as u32,
                    ground: 0,
                    object: 0,
                    event: n(9) as i32,
                    protect: false,
                    level_max: n(6) as u32,
                    room_max: n(7) as u32,
                    hack: n(8) as u32,
                    field_model: 0,
                    dungeon_type: [0; 3],
                    words: [0; 3],
                    ..WorldMan::default()
                };
                scene = Scene::init(volume);
                scene.area = 2;
                scene.field = n(9) as i32;
                scene.dungeon = n(10) as i32;
                scene.floor = 0;
                scene.block = 0;
                scene.server = n(11) as i32;
                kept = piney_desktop::SaveState::fresh();
                match DungeonArea::new_banned(&archive, volume, &wm, &scene, piney_world::dungeon::NO_BANS, &mut rng) {
                    Ok(a) => {
                        let floors: Vec<String> = a
                            .floors
                            .iter()
                            .map(|f| {
                                let rooms: Vec<String> = f
                                    .rooms
                                    .iter()
                                    .map(|s| {
                                        format!(
                                            "[{}, {}, {}, \"{}\", {}]",
                                            s.pos[0],
                                            s.pos[1],
                                            s.rotate,
                                            s.model.unwrap_or(""),
                                            u8::from(s.made)
                                        )
                                    })
                                    .collect();
                                format!(
                                    "{{\"up\": {}, \"down\": {}, \"start\": [{}, {}], \"rooms\": [{}]}}",
                                    f.up,
                                    f.down,
                                    list(&f.start[0]),
                                    list(&f.start[1]),
                                    rooms.join(", ")
                                )
                            })
                            .collect();
                        let fog = &a.fog;
                        println!(
                            "{{\"dtype\": {}, \"event\": {}, \"file\": \"{}\", \"spccs\": \"{}\", \"clut\": {}, \"tex\": {}, \
                             \"fog_va\": {}, \"fog_index\": {}, \"fog\": {}, \"near\": {}, \"far\": {}, \
                             \"max\": {}, \"ambient\": {}, \"position\": {}, \"floors\": [{}], \"hits\": {}, \
                             \"dress\": {}}}",
                            a.dtype,
                            a.event,
                            a.rooms.file.stem,
                            a.rooms.spccs.as_ref().map_or("", |r| r.file.stem.as_str()),
                            a.tex_clut.clut_type,
                            a.tex_clut.tex_type,
                            a.fog_table.0,
                            a.fog_table.1,
                            fog.packed_colour(),
                            fog.near.to_bits(),
                            fog.far.to_bits(),
                            fog.max.to_bits(),
                            list(&fog.ambient_bits()),
                            list(&a.position),
                            floors.join(", "),
                            hit_list(&a),
                            dress(&a, rng)
                        );
                        d = Some(a);
                    }
                    Err(e) => println!("{{\"error\": \"{e}\"}}"),
                }
            }
            "room" => {
                let a = d.as_mut().unwrap();
                a.set_room(n(1) as usize, n(2) as usize, &mut rng);
                println!("{{\"doors\": {}, \"hits\": {}, \"dress\": {}}}", a.doors.len(), hit_list(a), dress(a, rng));
            }
            "back" => {
                // GO(2)'s way back up to a field type 4 area's lake.
                let a = d.as_mut().unwrap();
                a.come_back(n(1) as i32, &mut rng);
                let r = rng;
                println!(
                    "{{\"position\": {}, \"hits\": {}, \"rng\": [{}, {}]}}",
                    list(&a.position),
                    hit_list(a),
                    r.seed,
                    r.count
                );
            }
            "leaves" => {
                // The owed ccRandF()s from sgenrand(seed)'s words.
                let a = d.as_mut().unwrap();
                let mut cc = piney_battle::rand::Genrand::seeded(n(1) as u32);
                a.settle(&mut cc);
                let r = rng;
                println!("{{\"leaves\": {}, \"rng\": [{}, {}]}}", leaves(a), r.seed, r.count);
            }
            "leafeff" => {
                let a = d.as_mut().unwrap();
                let frames: Vec<String> = (0..n(1))
                    .map(|_| {
                        a.run(
                            LEAF_EFF,
                            &MapView::new(&still, &NO_SCREEN),
                            None,
                            &mut Carried::with_rng(&mut rng, &mut kept),
                        );
                        let l = a.systems().get::<Leaves>();
                        let ms: Vec<String> = l.map_or(&[][..], |l| &l.matrices).iter().map(mat).collect();
                        let r = rng;
                        format!(
                            "{{\"leaves\": {}, \"matrices\": [{}], \"rng\": [{}, {}]}}",
                            leaves(a),
                            ms.join(", "),
                            r.seed,
                            r.count
                        )
                    })
                    .collect();
                println!("{{\"frames\": [{}]}}", frames.join(", "));
            }
            "gims" => {
                // SetAllGim's gimPos slots in their order.
                let a = d.as_mut().unwrap();
                let rows: Vec<String> = a
                    .gim_slots()
                    .iter()
                    .map(|g| format!("[{}, {}, {}, {}, {}]", list(&g.pos), list(&g.dirc), g.floor, g.block, g.kind))
                    .collect();
                println!("{{\"gims\": [{}]}}", rows.join(", "));
            }
            "draweff" => {
                let a = d.as_mut().unwrap();
                let mut frames = Vec::new();
                let player = (w.len() > 3).then(|| [hex(w[2]), hex(w[3]), 0, ee::ONE]);
                for _ in 0..n(1) {
                    match player {
                        Some(player) => a.run(
                            DRAW_EFF,
                            &MapView { player, ..MapView::new(&still, &NO_SCREEN) },
                            None,
                            &mut Carried::with_rng(&mut rng, &mut kept),
                        ),
                        None => a.run(
                            &DRAW_EFF[..2],
                            &MapView::new(&still, &NO_SCREEN),
                            None,
                            &mut Carried::with_rng(&mut rng, &mut kept),
                        ),
                    }
                    let rows = std::collections::HashMap::new();
                    let sprites: Vec<String> = a
                        .requests(&rows)
                        .iter()
                        .filter_map(|r| match r {
                            Request::Sprite(s) => {
                                Some(format!("[\"{}\", {}, {}, {}]", s.eff, list(&s.pos), s.pattern, s.transparency))
                            }
                            _ => None,
                        })
                        .collect();
                    let room_lights = a.systems().get::<RoomLights>().map_or(&[][..], |x| &x.lights);
                    let lights: Vec<u32> =
                        room_lights.iter().map(|r| a.core.lights.lights[r.light].intensity).collect();
                    let r = rng;
                    frames.push(format!(
                        "{{\"sprites\": [{}], \"lights\": {}, \"rng\": [{}, {}]}}",
                        sprites.join(", "),
                        list(&lights),
                        r.seed,
                        r.count
                    ));
                }
                println!("{{\"frames\": [{}]}}", frames.join(", "));
            }
            "drawbg" => {
                let a = d.as_mut().unwrap();
                let here = Some(n(1) as usize);
                let frames: Vec<String> = (0..n(2))
                    .map(|_| {
                        a.run(
                            DRAW_BG,
                            &MapView::new(&still, &NO_SCREEN),
                            here,
                            &mut Carried::with_rng(&mut rng, &mut kept),
                        );
                        let sky = a.systems().get::<LakeSky>();
                        let v = sky.filter(|s| s.material.is_some()).map_or(-1, |s| i64::from(s.shown));
                        let m = sky
                            .and_then(|s| s.world)
                            .map_or_else(Vec::new, |m| m.to_cols_array().map(f32::to_bits).to_vec());
                        format!("[{v}, {}]", list(&m))
                    })
                    .collect();
                let clumps = a.systems().get::<LakeSky>().map_or(0, |l| l.clumps.len());
                println!("{{\"clumps\": {clumps}, \"frames\": [{}]}}", frames.join(", "));
            }
            "rng" => {
                rng = piney_data::dungeon::Rng { seed: n(1) as u32, count: n(2) as u32 };
                let r = rng;
                println!("{{\"rng\": [{}, {}]}}", r.seed, r.count);
            }
            "select" => {
                let a = d.as_mut().unwrap();
                a.room_select(n(1) as usize, n(2) as usize, true, &mut rng);
                println!(
                    "{{\"position\": {}, \"level\": {}, \"enter\": {}, \"special\": {}, \"hits\": {}}}",
                    list(&a.position),
                    a.level,
                    u8::from(a.room_enter),
                    a.special_room,
                    hit_list(a)
                );
            }
            "roomc" => {
                let a = d.as_mut().unwrap();
                a.level = n(1) as usize;
                a.set_room_with(n(1) as usize, n(2) as usize, n(3) != 0, &mut rng);
                println!("{{{}}}", doors(a));
            }
            "movedoor" => {
                let a = d.as_mut().unwrap();
                a.level = n(1) as usize;
                let here = Some(n(2) as usize).filter(|&h| h != usize::from(piney_data::dungeon::NO_ROOM));
                let sounds = a.move_door(here, n(3) != 0, n(4) != 0);
                let sounds: Vec<String> =
                    sounds.iter().map(|(k, p)| format!("[{k}, {}, {}, {}]", p[0], p[1], p[2])).collect();
                println!("{{\"sounds\": [{}], {}}}", sounds.join(", "), doors(a));
            }
            "opendoor" => {
                let a = d.as_mut().unwrap();
                a.open_door(n(1) as usize, n(2) as usize);
                println!("{{{}}}", doors(a));
            }
            "closedoor" => {
                let a = d.as_mut().unwrap();
                a.close_door(n(1) as usize, n(2) as usize);
                println!("{{{}}}", doors(a));
            }
            "closedoor2" => {
                let a = d.as_mut().unwrap();
                a.close_door2();
                println!("{{{}}}", doors(a));
            }
            "warnrows" => {
                // The boss rooms' warnings' rows (type 3, kind 6): floor,
                // room, x, y.
                let a = d.as_ref().unwrap();
                let rows: Vec<String> = a
                    .edit
                    .map(|e| {
                        e.gimmicks
                            .iter()
                            .filter(|g| g.gim_type == 3 && g.kind == 6)
                            .map(|g| format!("[{}, {}, {}, {}]", g.floor, g.index, g.x, g.y))
                            .collect()
                    })
                    .unwrap_or_default();
                println!("{{\"rows\": [{}]}}", rows.join(", "));
            }
            "doormarks" => {
                let a = d.as_ref().unwrap();
                match a.door_marks(n(1) as usize, n(2) as usize) {
                    Some(v) => {
                        let v: Vec<String> = v.iter().map(|p| list(p)).collect();
                        println!("{{\"marks\": [{}]}}", v.join(", "));
                    }
                    None => println!("{{\"marks\": null}}"),
                }
            }
            "neardoor" => {
                let a = d.as_ref().unwrap();
                let at = [n(3) as u32, n(4) as u32, n(5) as u32, n(6) as u32];
                match a.near_door(n(1) as usize, n(2) as usize, at) {
                    Some(p) => println!("{{\"pos\": {}}}", list(&p)),
                    None => println!("{{\"pos\": null}}"),
                }
            }
            "info" => {
                let a = d.as_mut().unwrap();
                a.level = n(1) as usize;
                println!("{{\"info\": {:?}}}", a.map_2d_info(n(2) as i32));
            }
            "eventdata" => {
                let e = piney_world::dungeon::set_event_data(
                    piney_data::dungeon::tables_of(volume),
                    n(1) as i32,
                    n(2) as i32,
                    hex(w[3]),
                );
                let points: Vec<String> = e.points.iter().map(|p| format!("{p:?}")).collect();
                let pos: Vec<String> = e
                    .positions
                    .iter()
                    .map(|(k, dirc, p)| format!("[{}, {}, {}, {dirc}, {}, {}, {}]", k[0], k[1], k[2], p[0], p[1], p[2]))
                    .collect();
                let warps: Vec<String> =
                    e.warps.iter().map(|(i, p, r)| format!("[{i}, {}, {}, {}, {r}]", p[0], p[1], p[2])).collect();
                println!(
                    "{{\"points\": [{}], \"positions\": [{}], \"warps\": [{}]}}",
                    points.join(", "),
                    pos.join(", "),
                    warps.join(", ")
                );
            }
            "slots" => {
                let mut m = piney_event::vm::EventMng::default();
                for k in 0..16 {
                    m.points[k] = piney_event::vm::EvPoint { floor: -1, block: -1, num: n(1 + k) as i32 };
                    m.positions[k] = piney_event::vm::EvPos {
                        floor: -1,
                        block: -1,
                        num: n(17 + k) as i32,
                        dirc: 0.0,
                        pos: [0.0; 4],
                    };
                }
                for c in &w[33..] {
                    let v: Vec<&str> = c.split(':').collect();
                    let i = |k: usize| v[k].parse::<i32>().unwrap();
                    let fl = |k: usize| f32::from_bits(hex(v[k]));
                    match v[0] {
                        "p" => m.set_event_point(i(1), i(2), i(3)),
                        _ => m.set_event_pos(i(1), i(2), i(3), fl(4), [fl(5), fl(6), fl(7), 0.0]),
                    }
                }
                let points: Vec<String> =
                    m.points.iter().map(|p| format!("[{}, {}, {}]", p.floor, p.block, p.num)).collect();
                let pos: Vec<String> = m
                    .positions
                    .iter()
                    .map(|p| {
                        format!(
                            "[{}, {}, {}, {}, {}, {}, {}, {}]",
                            p.floor,
                            p.block,
                            p.num,
                            p.dirc.to_bits(),
                            p.pos[0].to_bits(),
                            p.pos[1].to_bits(),
                            p.pos[2].to_bits(),
                            p.pos[3].to_bits()
                        )
                    })
                    .collect();
                println!("{{\"points\": [{}], \"positions\": [{}]}}", points.join(", "), pos.join(", "));
            }
            "land" => {
                let a = d.as_mut().unwrap();
                let pos = [hex(w[1]), hex(w[2]), hex(w[3]), 0x3f80_0000];
                let z = a.core.hits.land(pos, LAND_MASK);
                let h = &a.core.hits;
                println!(
                    "{{\"z\": {z}, \"num\": {}, \"cp\": {}, \"dist\": {}, \"att\": {}, \"attribute\": {}}}",
                    h.num,
                    list(&h.nearest.cp),
                    h.nearest.dist,
                    h.nearest.att,
                    h.attribute()
                );
            }
            "height" => {
                let a = d.as_ref().unwrap();
                println!("{{\"h\": {}}}", a.core.hits.ground_height(hex(w[1]), hex(w[2])));
            }
            "goto" => {
                let a = d.as_mut().unwrap();
                let now = [hex(w[1]), hex(w[2]), hex(w[3]), 0x3f80_0000];
                a.level = n(4) as usize;
                scene.floor = n(5) as i32;
                scene.block = n(6) as i32;
                let r = a.goto_next_room(now, &scene, &mut save, &mut rng);
                let at = a.room_at.map_or("null".to_string(), |(f, i)| format!("[{f}, {i}]"));
                println!(
                    "{{\"ret\": {r}, \"position\": {}, \"room_at\": {at}, \"special\": {}, \"enter\": {},                      \"hits\": {}}}",
                    list(&a.position),
                    a.special_room,
                    u8::from(a.room_enter),
                    hit_list(a)
                );
            }
            "enter" => {
                let a = d.as_mut().unwrap();
                let now = [hex(w[1]), hex(w[2]), hex(w[3]), 0x3f80_0000];
                a.level = n(4) as usize;
                scene.floor = n(5) as i32;
                scene.block = n(6) as i32;
                let out = match a.enter(now, &scene, &|_, _| true, &mut save, &mut held, &mut rng) {
                    Some(Exit::Scene { area, town, field, dungeon, floor, block }) => {
                        format!("[\"scene\", {area}, {town}, {field}, {dungeon}, {floor}, {block}]")
                    }
                    Some(Exit::Area { area, n }) => format!("[\"area\", {area}, {n}]"),
                    None => "null".to_string(),
                };
                println!("{{\"exit\": {out}, \"level\": {}}}", a.level);
            }
            "ban" => {
                piney_world::dungeon::ban_area(&mut save, [n(1) as i32, n(2) as i32, n(3) as i32, n(4) as i32]);
                // The dungeon reads the save's bans when it builds a room.
                if let Some(a) = d.as_mut() {
                    a.bans = piney_world::dungeon::bans_of(&save);
                }
                println!("{{}}");
            }
            "bans" => {
                let at = piney_data::save::offset::AREA_BAN;
                let b: Vec<u32> = (0..128).map(|k| u32::from(save.u8(at + k))).collect();
                println!("{{\"bans\": {}}}", list(&b));
            }
            // The event room's light as the group holds it: its lwMatrix,
            // colour, intensity, the beam's start and end and radii.
            "evlight" => {
                let a = d.as_ref().unwrap();
                let words = a.core.lights.lights.iter().skip(1).find_map(|l| match l.kind {
                    piney_data::light::Kind::Direct { matrix, far, radius } => {
                        let mut v: Vec<u32> = matrix.as_flattened().to_vec();
                        v.extend(&l.colour[..3]);
                        v.extend([l.intensity, far.start, far.end, radius.start, radius.end, radius.end2]);
                        Some(v)
                    }
                    _ => None,
                });
                match words {
                    Some(v) => println!("{{\"light\": {}}}", list(&v)),
                    None => println!("{{\"light\": null}}"),
                }
            }
            "fog" => {
                let a = d.as_ref().unwrap();
                let f = &a.room_fog();
                let amb = a.core.lights.ambient;
                println!(
                    "{{\"fog\": [{}, {}, 0, {}, {}], \"ambient\": [{}, {}, {}]}}",
                    f.near.to_bits(),
                    f.far.to_bits(),
                    f.max.to_bits(),
                    f.packed_colour(),
                    amb[0],
                    amb[1],
                    amb[2]
                );
            }
            "drawn" => {
                let a = d.as_ref().unwrap();
                let (here, room, doors) = a.shown([hex(w[1]), hex(w[2]), 0, ee::ONE]);
                let here = here.map_or(-1, |h| h as i64);
                println!("{{\"here\": {here}, \"room\": {}, \"doors\": {doors}}}", u8::from(room));
            }
            "start" => {
                let a = d.as_mut().unwrap();
                let pos = [hex(w[1]), hex(w[2]), hex(w[3]), ee::ONE];
                a.core.hits.chars.clear();
                a.core.hits.center = [pos[0], pos[1]];
                // A dungeon's Kite (game.area 2), standing, his body on
                // the list.
                let start = Start {
                    pos,
                    dirc_z: hex(w[4]),
                    scheme: hex(w[5]) as i32,
                    mode: hex(w[6]) as i8,
                    seed: hex(w[7]),
                    area: 2,
                    arriving: false,
                };
                run = Some(KiteRun::new(&data, &body, &mut a.core.hits, &start));
                println!("{{}}");
            }
            "pad" => {
                let a = d.as_mut().unwrap();
                let r = run.as_mut().unwrap();
                r.frame(kite_run::pad_at(&w, 1), &mut a.core.hits);
                println!("{}", r.json(&[("enter", kite_run::b(r.enter))]));
            }
            _ => println!("{{\"error\": \"unknown request {cmd}\"}}"),
        }
    }
}
