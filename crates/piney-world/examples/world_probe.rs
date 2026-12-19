//! Answers `tools/test_world_rs.py` (`world_probe ISO < requests`): the
//! field's logic tasks - `cameraMain`, then the battle's tasks with Kite's
//! `ccPlayer::Main`, as every area runs them - on the pads it is sent, and the town's pieces around them, one JSON line a request, as
//! the game's code does in eemu. Requests: `start`, `pad`, `caminit`, `libm`, `avoid`,
//! `land`, `weapon`, `lights`, `tagpos`, `party`, the town's (`town`,
//! `gate`), the merchants' (`merch`), the walking PCs' (`pc*`) and `gho`;
//! numbers hex, floats their bits, the fields the harness's.

use piney_world::camera::CamId;
use std::io::BufRead;
use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_desktop::assets::SceneFile;
use piney_world::camera::{Cam, Camera, CameraHits, CameraStatics, Scheme, avoid_obstacle};
use piney_world::ee::V4;
use piney_world::hit::{self, HitModel, Hits};
use piney_world::{Rand, ee};

#[path = "common/kite_run.rs"]
mod kite_run;
use kite_run::{KiteRun, Start};

fn hex(s: &str) -> u32 {
    u32::from_str_radix(s.trim_start_matches("0x"), 16).unwrap()
}

fn list(v: &[u32]) -> String {
    format!("[{}]", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

fn mat(m: &[[u32; 4]; 4]) -> String {
    list(&m.iter().flatten().copied().collect::<Vec<_>>())
}

struct Run {
    hits: Hits,
    kite: KiteRun,
}

fn main() {
    let iso_path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
    let mut iso = Iso::open(&iso_path).unwrap();
    let volume = iso.volume().unwrap();
    let archive = Arc::new(Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let (data, body) = (kite_run::data(&mut iso), kite_run::body(&archive));
    let mut towns: Vec<Option<Vec<HitModel>>> = vec![None, None];
    let mut run: Option<Run> = None;
    let mut props = Props::default();
    let mut merchants = Merchants::default();
    let mut pcs = Pcs::default();
    // `weapon`: Kite as the field draws him, read on first use.
    let mut kite_draw: Option<piney_world::chara::kite::Kite> = None;
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        let w: Vec<&str> = line.split_whitespace().collect();
        let n = |i: usize| hex(w[i]);
        match w.first().copied() {
            Some("caminit") => {
                // `caminit` tcam's 26 words (+0x50 ignored), memDircZ,
                // game.area, dungeon, dungeonPrev, floor, floorPrev, the
                // start's x y z, its facing and saveData.cameraMode.
                let v = |k: usize| [n(k), n(k + 1), n(k + 2), n(k + 3)];
                let deg = n(23);
                let tcam = Cam {
                    pos: v(1),
                    view: v(5),
                    rot: v(9),
                    rot2: v(13),
                    rot3: v(17),
                    dist: n(22),
                    deg: [deg as u16 as i16, (deg >> 16) as u16 as i16],
                    kind: n(24) as i32,
                    reset_flag: n(25) != 0,
                    reset_dirc: n(26),
                };
                let kept = CameraStatics { tcam, mem_dirc_z: n(27) as u16 as i16 };
                let mut sc = piney_world::area::Scene::init(volume);
                (sc.area, sc.dungeon, sc.dungeon_prev, sc.floor, sc.floor_prev) =
                    (n(28) as i32, n(29) as i32, n(30) as i32, n(31) as i32, n(32) as i32);
                let start = [n(33), n(34), n(35), ee::ONE];
                let c = Camera::set_up(
                    volume,
                    &kept,
                    sc.same_floor(),
                    start,
                    [0, 0, n(36), 0],
                    n(37) as i8,
                    Scheme::new(0),
                );
                let k = c.statics();
                let t = &k.tcam;
                let mut out: Vec<u32> = [t.pos, t.view, t.rot, t.rot2, t.rot3].concat();
                let deg = u32::from(t.deg[0] as u16) | u32::from(t.deg[1] as u16) << 16;
                out.extend([t.dist, deg, t.kind as u32, u32::from(t.reset_flag), t.reset_dirc]);
                out.push(u32::from(k.mem_dirc_z as u16));
                println!("{}", list(&out));
            }
            Some("libm") => {
                let v = match w[1] {
                    "sinf" => piney_data::libm::sinf(n(2)),
                    "cosf" => piney_data::libm::cosf(n(2)),
                    "tanf" => piney_data::libm::tanf(n(2)),
                    "fmodf" => piney_data::libm::fmodf(n(2), n(3)),
                    _ => piney_data::libm::atan2f(n(2), n(3)),
                };
                println!("{v}");
            }
            Some("avoid") => {
                struct Plane([u32; 3]);
                impl CameraHits for Plane {
                    fn line(&mut self, _: V4, _: V4) -> Option<(V4, u32)> {
                        None
                    }
                    fn sphere(&mut self, _: V4) -> Option<V4> {
                        None
                    }
                    fn ground(&mut self, p: V4) -> u32 {
                        let [a, b, c] = self.0;
                        ee::add(ee::add(ee::mul(p[0], a), ee::mul(p[1], b)), c)
                    }
                }
                let cam = Cam { deg: [n(7) as i16, 0], rot: [n(8), 0, 0, 0], ..Cam::default() };
                let tp = [n(1), n(2), n(3), ee::ONE];
                let cp = [n(4), n(5), n(6), ee::ONE];
                let out = avoid_obstacle(volume, tp, cp, &cam, &mut Plane([n(9), n(10), n(11)]));
                println!("{}", list(&out));
            }
            Some("start") => {
                let t = n(1) as usize;
                let models = towns[t].get_or_insert_with(|| {
                    let stem = if t == 0 { "town01" } else { "town01d" };
                    HitModel::read(volume, &piney_desktop::assets::SceneFile::read(&archive, stem).unwrap()).unwrap()
                });
                let mut hits = Hits::new(volume, models.clone());
                let start = Start {
                    pos: [n(2), n(3), n(4), ee::ONE],
                    dirc_z: n(5),
                    scheme: n(6) as i32,
                    mode: n(7) as i8,
                    seed: n(8),
                    area: 0,
                    arriving: true,
                };
                let kite = KiteRun::new(&data, &body, &mut hits, &start);
                run = Some(Run { hits, kite });
                println!("{{}}");
            }
            Some("sphere") => {
                // ccModelHitCheckQZ(off, pos, r, mask, maskType): the push
                // and the result count.
                let r = run.as_mut().unwrap();
                let mut off = [0, 0, 0, ee::ONE];
                r.hits.sphere(&mut off, [n(1), n(2), n(3), ee::ONE], n(4), n(5), n(6) as i32, true);
                println!("[{}, {}]", list(&off), r.hits.num);
            }
            Some("land") => {
                let r = run.as_mut().unwrap();
                let z = r.hits.land([n(1), n(2), n(3), ee::ONE], hit::LAND_MASK);
                println!("[{z}, {}]", r.hits.num);
            }
            Some("pad") => {
                let r = run.as_mut().unwrap();
                r.kite.frame(kite_run::pad_at(&w, 1), &mut r.hits);
                println!("{}", r.kite.json(&[]));
            }
            // `weapon`: the weapons' matrices, for test_weapon.
            Some("weapon") => {
                let k = kite_draw.get_or_insert_with(|| piney_world::chara::kite::Kite::read(&archive).unwrap());
                let (pos, dirc) = ([n(3), n(4), n(5), ee::ONE], [n(6), n(7), n(8), 0]);
                let worlds = k.worlds(n(1) as i16, n(2), pos, dirc);
                let (body, weapon) = (&k.file.ccs, &k.weapon.as_ref().unwrap().ccs);
                let hands: Vec<String> = k
                    .hands()
                    .iter()
                    .map(|&(h, m)| {
                        format!("[{:?}, {:?}]", body.object_name(h).unwrap(), weapon.object_name(m).unwrap())
                    })
                    .collect();
                let mats: Vec<String> = k
                    .weapons(&worlds, piney_world::chara::kite::root(pos, dirc))
                    .iter()
                    .map(|(_, w)| list(&w.to_cols_array().map(f32::to_bits)))
                    .collect();
                println!("{{\"hands\": [{}], \"worlds\": [{}]}}", hands.join(", "), mats.join(", "));
            }
            Some(cmd) if props_command(cmd, &w, &archive, volume, &mut props) => {}
            Some(cmd) if merchant_command(cmd, &w, &archive, &iso_path, &mut merchants) => {}
            Some(cmd) if pcs_command(cmd, &w, &archive, &mut iso, &mut pcs) => {}
            // --- talking: ccSortCmnd, ccCheckTargetRange, ccSelectTarget ---
            // `target LX LY LZ DIRCZ LWIDTH EYE MODE PRI N (FLAGS WIDTH X Y Z)*N`:
            // the candidates' [dist, dirc], the sorted order, each one's
            // range, the target index (-1 none) and cmndTargetPriNum after.
            Some("target") => {
                use piney_world::event::talk::{Cmnd, Leader, check_range, select, sort};
                use piney_world::world::CharId;
                let leader = Leader { volume, pos_p: [n(1), n(2), n(3), ee::ONE], dirc: [0, 0, n(4), 0], width: n(5) };
                let (eye, mode, mut pri) = (n(6) != 0, n(7) as i32, n(8) as i32);
                let count = n(9) as usize;
                let mut cands: Vec<Cmnd> = (0..count)
                    .map(|k| {
                        let b = 10 + 5 * k;
                        Cmnd::new(CharId::Npc(k as i32), n(b), n(b + 1), [n(b + 2), n(b + 3), n(b + 4), ee::ONE])
                    })
                    .collect();
                let sorted = sort(&leader, &mut cands);
                let ranges: Vec<u32> = cands.iter().map(|c| u32::from(check_range(&leader, c, eye, false))).collect();
                let t = select(&leader, &cands, &sorted, mode, &mut pri, eye, false);
                let dd: Vec<String> = cands.iter().map(|c| format!("[{}, {}]", c.dist, c.dirc)).collect();
                println!(
                    "{{\"dd\": [{}], \"sorted\": {}, \"range\": {}, \"target\": {}, \"pri\": {}}}",
                    dd.join(", "),
                    list(&sorted.iter().map(|&i| i as u32).collect::<Vec<_>>()),
                    list(&ranges),
                    t.map_or(-1, |i| i as i64),
                    pri
                );
            }
            // `animlights STEM ANIM TIME`: every light record of the file's
            // animation as SetAnmCtrlWork leaves it at TIME (1/256 frames)
            // under a unit anm: [name, kind, priority, colour[3],
            // intensity, payload..., ambient[3]] (a distant light's
            // direction; an omni light's place and fall-off; a direct or
            // spot light's lwMatrix, fall-off, radii or tangents).
            Some("animlights") => {
                use piney_data::light::Kind;
                let file = SceneFile::read(&archive, w[1]).unwrap();
                let ai = file.anim(w[2]).unwrap();
                let (ambient, records) = piney_world::town::anim_lights(&file, ai).unwrap();
                let a = ambient.unwrap_or([0; 4]);
                let rows: Vec<String> = records
                    .iter()
                    .map(|r| {
                        let l = r.at(w[3].parse().unwrap(), &piney_data::vu0::UNIT);
                        let mut v = vec![u32::from(l.kind.number() as u16), l.priority as u8 as u32];
                        v.extend(&l.colour[..3]);
                        v.push(l.intensity);
                        match l.kind {
                            Kind::Distant { dir } => v.extend(&dir[..3]),
                            Kind::Omni { pos, far } => v.extend([pos[0], pos[1], pos[2], far.start, far.end, far.end2]),
                            Kind::Direct { matrix, far, radius } => {
                                v.extend(matrix.as_flattened());
                                v.extend([far.start, far.end, radius.start, radius.end, radius.end2]);
                            }
                            Kind::Spot { matrix, far, cone } => {
                                v.extend(matrix.as_flattened());
                                v.extend([far.start, far.end, cone[0], cone[1]]);
                            }
                        }
                        format!("[\"{}\", {}]", file.ccs.object_name(r.object).unwrap_or("?"), list(&v))
                    })
                    .collect();
                println!("{{\"lights\": [{}], \"ambient\": {}}}", rows.join(", "), list(&a[..3]));
            }
            // `lights COUNT (KIND PRIORITY MATRIX[16] COLOUR[4] INTENSITY
            // START END END2 R0 R1 R1SQ TAN0 TAN1)* AMBIENT[4] WORLD[16]`:
            // each light as its ccLight holds it (the matrix its lwMatrix;
            // a distant light's direction lightVector through it, an omni
            // light's place its translation), then the registers VU1 has
            // after mc_SetMatrix for a lit model with lwMatrix WORLD.
            Some("lights") => {
                use piney_data::light::{Falloff, Kind, Light};
                let count = n(1) as usize;
                let v4 = |at: usize| [n(at), n(at + 1), n(at + 2), n(at + 3)];
                let m4 = |at: usize| [v4(at), v4(at + 4), v4(at + 8), v4(at + 12)];
                const WORDS: usize = 31;
                let lights: Vec<Light> = (0..count)
                    .map(|k| {
                        let b = 2 + WORDS * k;
                        let matrix = m4(b + 2);
                        let (colour, intensity) = (v4(b + 18), n(b + 22));
                        let far = Falloff { start: n(b + 23), end: n(b + 24), end2: n(b + 25) };
                        let radius = Falloff { start: n(b + 26), end: n(b + 27), end2: n(b + 28) };
                        let kind = match n(b) {
                            1 => Light::distant(&matrix, colour, intensity).kind,
                            2 => Kind::Direct { matrix, far, radius },
                            3 => Kind::Spot { matrix, far, cone: [n(b + 29), n(b + 30)] },
                            _ => Kind::Omni { pos: matrix[3], far },
                        };
                        Light { kind, colour, intensity, priority: n(b + 1) as i32 as i8 }
                    })
                    .collect();
                let at = 2 + WORDS * count;
                let group =
                    piney_world::town::TownLights { ambient: v4(at), lights, fog: None, volume, objects: Vec::new() };
                let world: [u32; 16] = std::array::from_fn(|i| n(at + 4 + i));
                let world = glam::Mat4::from_cols_array(&world.map(f32::from_bits));
                let l = piney_world::chara::kite::light_matrix(&group, world, false);
                let flat = |v: &[[f32; 3]]| list(&v.iter().flatten().map(|x| x.to_bits()).collect::<Vec<_>>());
                println!(
                    "{{\"dirs\": {}, \"colours\": {}, \"ambient\": {}}}",
                    flat(&l.dirs),
                    flat(&l.colours),
                    list(&l.ambient.map(f32::to_bits))
                );
            }
            // `dirc AX AY BX BY`: ccGetDirc's heading from A to B as RAD2DEG.
            Some("dirc") => {
                let d = piney_world::event::dirc_to([n(1), n(2), 0, ee::ONE], [n(3), n(4), 0, ee::ONE]);
                println!("{d}");
            }
            // `tagpos M.. P.. O.. MODE`: ccCalcTagPosChar with world_screen M, the
            // character at P and offset O (x and y 0x7fffffff when ccCalcTagPos left
            // them). `party ...`: the party manager and the registry, then N calls (1
            // `AddMember`, 2 `DelMember`, 3 `expulsionSpc`) on chara/party.rs's `Spcs`.
            Some("party") => println!("{}", party_probe(&w[1..])),
            // `gcmnload LOGIN`: gcmn's bss as a load of GCMN.PRG leaves it
            // (the carry's `GcmnBss::loaded`), then with log in's
            // `Initialise` and `InitParty` when LOGIN is 1.
            Some("gcmnload") => println!("{}", gcmn_load_probe(n(1) != 0)),
            // `gtclear AREA AREAPREV DTYPE`: ccClearGtHack's rule;
            // `ghoid AREA AREAPREV FIELDTYPE DUNGEON FIELD GT`:
            // ccAddRequestFileListSpc's gateHackingOutID (null: not looked
            // at), the camera file it lists, and ccAI::ccAI's
            // arrivalChatCnt.
            Some("gtclear") => {
                let keep = piney_world::combat::gate_out::keeps_gt_hack(n(1) as i32, n(2) as i32, n(3) as i32);
                println!("{{\"keep\": {keep}}}");
            }
            Some("ghoid") => {
                use piney_world::combat::gate_out::{arrival_chat, ccs_name, hack_out_id};
                let (a, p, ft, d, f, g) = (n(1) as i32, n(2) as i32, n(3), n(4) as i32, n(5) as i32, n(6) != 0);
                let ft = piney_world::field::def::FieldDef::of(ft).is_some_and(|d| !d.field);
                let id = hack_out_id(volume, a, p, ft, d, f, g);
                let file = id.and_then(|i| ccs_name(volume, i)).map_or("null".to_string(), |s| format!("\"{s}\""));
                let id = id.map_or("null".to_string(), |i| i.to_string());
                println!("{{\"id\": {id}, \"file\": {file}, \"chat\": {}}}", arrival_chat(a, p, ft, d, g));
            }
            // `gho STATE CAMERA SET N (ENDED ACT MARKERS)xN`: GateHackingOut
            // frame by frame on a scripted ghoCam (gate_probe below).
            Some("gho") => println!("{}", gate_probe(&w[1..], volume)),
            Some("tagpos") => {
                let m: [[u32; 4]; 4] = std::array::from_fn(|c| std::array::from_fn(|r| n(1 + 4 * c + r)));
                let got = piney_world::chara::char::calc_tag_pos(
                    &m,
                    [n(17), n(18), n(19), ee::ONE],
                    [n(20), n(21), n(22), 0],
                    n(23) as i32,
                );
                let (r, x, y) = got.map_or((0, 0x7fff_ffff, 0x7fff_ffff), |(x, y, r)| (r, x, y));
                println!("[{r}, {x}, {y}]");
            }
            _ => println!("null"),
        }
    }
}

// --- Mac Anu's props: ROOTTOWN01::Draw's choices ----------------------------
//
// `town CRISIS X Y Z`: `Town::select` for a camera eye there (the town kept
// per CRISIS and stepped by every call); `townobj CRISIS`: each static
// object's root matrix; `townreset`. `gate PX PY PZ CX CY CZ DEG1 EYE
// [CMND]`: one frame of the Chaos Gate after `chaosGateInfluence` of CMND;
// `gatereset`.

#[derive(Default)]
struct Props {
    towns: [Option<piney_world::town::Town>; 2],
    /// What each town's steps carry (its water's scroll), from power-on.
    kept: [Option<Box<piney_desktop::SaveState>>; 2],
    gate: Option<piney_world::event::gate::Gate>,
}

fn props_command(
    cmd: &str,
    w: &[&str],
    archive: &Arc<Archive>,
    volume: piney_data::volume::Volume,
    props: &mut Props,
) -> bool {
    use piney_data::volume::Volume;
    use piney_world::systems::scrolls::Scrolls;
    use piney_world::systems::sky::Sky;
    use piney_world::systems::statics::{StaticModels, StaticObjects};
    use piney_world::systems::water::Water;
    use piney_world::systems::{Drawn, Kind, Piece};
    use piney_world::town::Town;
    use piney_world::town::mac_anu::Clip;
    let n = |i: usize| hex(w[i]);
    // Mac Anu as the disc has it (its town01, its tables).
    fn town<'a>(props: &'a mut Props, archive: &Arc<Archive>, volume: Volume, k: u32) -> &'a mut Town {
        props.towns[k as usize].get_or_insert_with(|| Town::open(archive, volume, 0, k == 1).unwrap())
    }
    match cmd {
        "town" => {
            let mut kept =
                props.kept[n(1) as usize].take().unwrap_or_else(|| Box::new(piney_desktop::SaveState::fresh()));
            let t = town(props, archive, volume, n(1));
            let eye = piney_world::camera::Cam { pos: [n(2), n(3), n(4), ee::ONE], ..Default::default() };
            let cams = piney_world::camera::CamList::new(volume, eye);
            // Mac Anu draws nothing from fieldrand.
            let carried = &mut piney_world::systems::Carried::of(&mut kept);
            t.step(&piney_world::systems::MapView::new(&cams, &piney_world::systems::NO_SCREEN), carried);
            let s = t.systems();
            let (sky, water) = (s.get::<Sky>().unwrap(), s.get::<Water>().unwrap());
            let (models, objects) = (s.get::<StaticModels>().unwrap(), s.get::<StaticObjects>().unwrap());
            let out: Vec<String> = t
                .frame()
                .iter()
                .map(|d| match *d {
                    Drawn::Piece(Kind::Objects, Piece::Object(row)) => {
                        format!("[\"obj\", {row}, {}]", objects.object(row).unwrap().0)
                    }
                    Drawn::Piece(Kind::Sky, Piece::Clump(k)) => match sky.crisis(k) {
                        Some(c) => format!("[\"crisis\", {c}]"),
                        None => "[\"sky\"]".into(),
                    },
                    Drawn::Piece(Kind::Models, Piece::Model(row)) => {
                        let m = models.model(row).unwrap();
                        format!("[\"model\", {row}, {}]", list(&m.pos[..3]))
                    }
                    Drawn::Piece(Kind::Water, Piece::Anim(k)) => format!("[\"water\", {k}, {}]", water.time(k)),
                    Drawn::Map => "[\"map\"]".into(),
                    d => panic!("Mac Anu draws no {d:?}"),
                })
                .collect();
            // DrawBG writes the crisis materials' offset only in crisis.
            let bg = if sky.made(1) { s.get::<Scrolls>().unwrap().uv(1) } else { 0 };
            println!(
                "{{\"clip\": {}, \"uv\": {}, \"bg\": {}, \"pieces\": [{}]}}",
                list(&s.get::<Clip>().unwrap().clip.map(|c| c as u32)),
                water.uv,
                bg,
                out.join(", ")
            );
            props.kept[n(1) as usize] = Some(kept);
        }
        "townobj" => {
            let t = town(props, archive, volume, n(1));
            let objects = t.systems().get::<StaticObjects>().unwrap();
            let rows: Vec<String> =
                (0..11).filter_map(|r| objects.object(r).map(|(_, m)| format!("[{r}, {}]", mat(&m)))).collect();
            println!("[{}]", rows.join(", "));
        }
        "townreset" => {
            props.towns = [None, None];
            props.kept = [None, None];
            println!("{{}}");
        }
        "gate" => {
            if props.gate.is_none() {
                let file = town(props, archive, volume, 0).core.file.clone();
                props.gate = Some(piney_world::event::gate::Gate::new(archive, &file).unwrap());
            }
            let g = props.gate.as_mut().unwrap();
            if w.len() > 9 {
                g.influence(n(9) as i16);
            }
            let f = g.step(volume, [n(1), n(2), n(3), ee::ONE], [n(4), n(5), n(6), ee::ONE], n(7) as i16, n(8) != 0);
            let (bt, rt) = g.times();
            println!(
                concat!(
                    "{{\"near\": {}, \"drawn\": {}, \"ring\": {}, \"t\": {}, \"times\": [{}, {}], ",
                    "\"state\": {}, \"count\": {}, \"ended\": {}, \"sound\": {}, \"root\": {}}}"
                ),
                u8::from(f.near),
                u8::from(f.drawn),
                u8::from(f.ring),
                g.transparency,
                bt,
                rt,
                g.state,
                g.count,
                u8::from(g.ended),
                f.sound.unwrap_or(-1),
                mat(&g.root)
            );
        }
        "gatereset" => {
            props.gate = None;
            println!("{{}}");
        }
        _ => return false,
    }
    true
}

// --- Mac Anu's merchants: ccSetMerchant(0), routine and ccMerchan::main ------
//
// `merchstart PX PY PZ [TOWN [TYPE CODE MARKER]...]`: `ccEntryEventMng` in
// town TOWN (0 unless given) with Kite at P: the event entries' merchants
// (`event_merchant`), then `ccSetMerchant(0)`. `merch ...`: one frame of
// `ccThEntryCtrl` for the merchants, after the OPs on merchant K (`inf`,
// `breed`, `grot`, `fade`); each merchant's state. `merchreset`.
// `merchstatus V`: `eventStatus[52]` (from Mutation on, the Event NPC).

#[derive(Default)]
struct Merchants {
    town: Option<piney_world::town::Town>,
    list: Vec<piney_world::town::merchant::Merchant>,
    /// `eventStatus[52]` (`merchstatus V`): the Event NPC's.
    status: bool,
    /// Kite's body (radius 45, kind 7) on the character list after theirs
    /// while KITEHIT.
    kite: piney_world::hit::Body,
}

fn merchant_command(cmd: &str, w: &[&str], archive: &Arc<Archive>, iso_path: &str, ms: &mut Merchants) -> bool {
    use piney_world::camera::CamList;
    use piney_world::camera::kind;
    use piney_world::systems::npcs::NpcCtx;
    use piney_world::town::merchant;
    let n = |i: usize| hex(w[i]);
    let v3 = |i: usize| [n(i), n(i + 1), n(i + 2), ee::ONE];
    match cmd {
        "merchstart" => {
            let volume = Iso::open(iso_path).unwrap().volume().unwrap();
            let no = if w.len() > 4 { n(4) as i32 } else { 0 };
            let mut town = piney_world::town::Town::open(archive, volume, no, false).unwrap();
            let t = &mut town;
            ms.list.clear();
            let mut slot = piney_battle::marker::Slot::default();
            for e in w.get(5..).unwrap_or_default().chunks(3) {
                let [ty, code, marker] = [0, 1, 2].map(|k| hex(e[k]) as i16);
                let row = piney_world::chara::npc::NpcRow::of(volume, code as usize).unwrap();
                if row.event_class(ty) == Some(piney_world::chara::npc::EventClass::Merchant) {
                    let town = |m: i16| piney_world::event::marker_dummy_in(&t.core.file, volume, m);
                    let markers = piney_battle::marker::Markers {
                        area: 0,
                        positions: &[],
                        kite: ee::VF0,
                        town: &town,
                        stand_from_99: false,
                    };
                    let at = match markers.npc(&mut slot, marker) {
                        piney_battle::marker::At::Slot(s) => Some((s.pos, s.dirc)),
                        piney_battle::marker::At::Stands => None,
                    };
                    let m = merchant::event_merchant(archive, &row, &mut t.core.hits, no, v3(1), at);
                    ms.list.push(m.unwrap());
                }
            }
            let (file, written, hits) = (&t.core.file, &mut t.core.written, &mut t.core.hits);
            let made = merchant::set_merchants(archive, volume, file, written, hits, no, v3(1), ms.status).unwrap();
            ms.list.extend(made);
            ms.town = Some(town);
            let out: Vec<String> = ms
                .list
                .iter()
                .map(|m| {
                    format!(
                        concat!(
                            "{{\"id\": {}, \"name\": {:?}, \"pos\": {}, \"pos_p\": {}, \"dirc\": {}, ",
                            "\"default_dirc\": {}, \"anim\": {:?}, \"hit_sw\": {}}}"
                        ),
                        m.core.code(),
                        m.core.row.name,
                        list(&m.core.ch.pos),
                        list(&m.core.ch.pos_p),
                        list(&m.core.ch.dirc),
                        list(&m.default_dirc),
                        m.core.ch.anim_name().unwrap_or(""),
                        u8::from(m.core.ch.hit.sw)
                    )
                })
                .collect();
            println!("[{}]", out.join(", "));
        }
        "merch" => {
            let (player, cam_pos, view_at) = (v3(1), v3(4), v3(7));
            let (deg1, eye, kite_hit) = (n(10) as i16, n(11) != 0, n(12) != 0);
            let mut k = 13;
            while k < w.len() {
                let m = &mut ms.list[n(k + 1) as usize];
                match w[k] {
                    "inf" => m.influence(n(k + 2) as i16),
                    "breed" => m.breeder_influence(n(k + 2) as i16),
                    "grot" => {
                        (m.core.entry.grot_deg, m.core.entry.grot_spd) = (n(k + 2) as i16, n(k + 3) as i16);
                        k += 1;
                    }
                    "fade" => {
                        (m.core.entry.fade_flag, m.core.entry.fade_cnt) = (n(k + 2) as i16, n(k + 3) as i16);
                        k += 1;
                    }
                    // The event's `npc_act` on him: actNum N, actProcess 0.
                    "act" => (m.core.acts.num, m.core.acts.process) = (n(k + 2) as i32, 0),
                    op => panic!("merch: {op}?"),
                }
                k += 3;
            }
            let cam = Cam {
                pos: cam_pos,
                view: view_at,
                deg: [0, deg1],
                kind: if eye { kind::EYE } else { kind::FOLLOW },
                ..Cam::default()
            };
            let volume = ms.town.as_ref().unwrap().core.hits.volume;
            let mut cams = CamList::new(volume, cam);
            let mut rand = Rand(1);
            let hits = &mut ms.town.as_mut().unwrap().core.hits;
            ms.kite.pos = player;
            ms.kite.radius = 0x4234_0000;
            hits.set_hit_sw(&mut ms.kite, kite_hit);
            hits.sync(&ms.kite);
            let mut cc = piney_battle::rand::Genrand::default();
            let mut save = piney_data::save::SaveData::default();
            let mut ctx = NpcCtx {
                player,
                player_dirc: [0; 4],
                cams: &mut cams,
                hits,
                rand: &mut rand,
                cc: &mut cc,
                save: &mut save,
                race: None,
            };
            for m in &mut ms.list {
                m.status_on = ms.status;
            }
            for m in &mut ms.list {
                m.step(&mut ctx);
            }
            // A merchant whose main returned 1 is deleted from the list.
            ms.list.retain(|m| !m.gone);
            let out: Vec<String> = ms
                .list
                .iter()
                .map(|m| {
                    let (e, c, f) = (&m.core.entry, &m.core.ch, &m.frame);
                    format!(
                        concat!(
                            "{{\"pos\": {}, \"pos_p\": {}, \"dirc\": {}, \"pl_dist\": {}, \"pl_dirc\": {}, ",
                            "\"disp\": {}, \"freeze\": {}, \"cmnd\": {}, \"affect\": {}, \"listed\": {}, ",
                            "\"fade_flag\": {}, \"grot_spd\": {}, \"t\": {}, \"set_t\": {}, \"in_view\": {}, ",
                            "\"stepped\": {}, \"drawn\": {}, \"anim\": {:?}, \"time\": {}, \"act\": [{}, {}, {}], ",
                            "\"hit\": [{}, {}], \"offset\": {}, \"root\": {}}}"
                        ),
                        list(&c.pos),
                        list(&c.pos_p),
                        list(&c.dirc),
                        e.pl_dist,
                        e.pl_dirc,
                        u8::from(e.disp_sw),
                        u8::from(e.freeze),
                        u8::from(e.cmnd_flag),
                        u8::from(e.affect),
                        u8::from(e.listed),
                        e.fade_flag,
                        e.grot_spd,
                        c.transparency,
                        c.set_transparency,
                        u8::from(f.in_view),
                        u8::from(f.stepped),
                        u8::from(f.drawn),
                        c.anim_name().unwrap_or(""),
                        c.play.time,
                        m.core.acts.num,
                        m.core.acts.process,
                        m.anm_old,
                        m.core.touch.flag,
                        m.core.touch.cnt,
                        list(&c.hit.offset),
                        if f.stepped { mat(&m.root()) } else { "null".into() }
                    )
                })
                .collect();
            println!("[{}]", out.join(", "));
        }
        "merchreset" => {
            *ms = Merchants::default();
            println!("{{}}");
        }
        "merchstatus" => {
            ms.status = n(1) != 0;
            println!("{{}}");
        }
        _ => return false,
    }
    true
}

// --- Mac Anu's walking PCs (town/pc.rs, chara/navi.rs, mt.rs) and character collision
//
// `pcsel` (`ccInitRand`, `ccRegisterRandomNpc`), `pcroute`
// (`RouteSearchByMap`, `GetDestination`), `pcstart` (Kite and the town's
// walking PCs), `pchit` (`HitCheck` against scripted bodies), `pcpad` (one
// frame, then each PC's `routine` and `main`), `pcinfl` (`rTownNPCInfluence`),
// `pcadd` (`ccSetRtownPC`), `pcev` (an event instruction), `pcpos`. From
// Mutation on: `pcsel C R SERVER DONE` and `pcstart ... MANUAL SERVER DONE`
// (DONE's bits events 300, 358, 315), `pcsearch ROW STAGE` (a SEARCH PC),
// `pcrace V` (`ccSnd +0x13a`), `pcstatus I V` (`eventStatus[I]`).

struct PcRun {
    hits: Hits,
    kite: KiteRun,
    /// The one `ccRand`.
    cc: piney_battle::rand::Genrand,
    town: piney_world::town::pc::TownPcs,
    pcs: Vec<piney_world::town::pc::RtownPc>,
    kite_char: u32,
    /// `saveData` (the walking PCs read none of it).
    save: piney_data::save::SaveData,
}

#[derive(Default)]
struct Pcs {
    town01: Option<piney_data::keyed::Keyed<SceneFile>>,
    models: Option<Vec<HitModel>>,
    /// The battle's tables and Kite's body, for his `ccPlayer`.
    data: Option<piney_data::keyed::Keyed<piney_world::combat::BattleData>>,
    body: Option<piney_data::keyed::Shared<piney_world::chara::body::Body>>,
    run: Option<PcRun>,
}

/// The pool `pcsel` and `pcstart` draw from: on `server`, the events
/// `done`'s bits name done (300, 358, 315).
fn pc_pool(volume: piney_data::volume::Volume, server: u32, done: u32) -> piney_world::town::pc::Pool {
    use piney_world::town::pc::{Pool, Tables};
    let bit = |n: usize| match n {
        300 => done & 1 != 0,
        358 => done & 2 != 0,
        _ => done & 4 != 0,
    };
    Pool::with(&Tables::of(volume), server as i32, bit)
}

fn pcs_json(
    town: &piney_world::town::pc::TownPcs,
    cc: &piney_battle::rand::Genrand,
    pcs: &[piney_world::town::pc::RtownPc],
) -> String {
    use piney_world::town::pc::PcEvent;
    let t = format!(
        "{{\"shown\": {}, \"chatnum\": {}, \"chatcnt\": {}, \"chatmes\": {}, \"talk\": {}, \"mti\": {}}}",
        town.shown,
        town.chat_num,
        list(&town.chat_cnt.map(|c| c as u32)),
        town.chat_mes,
        u8::from(town.talk_flag),
        cc.mti
    );
    let p: Vec<String> = pcs
        .iter()
        .map(|pc| {
            let c = &pc.core.ch;
            let route: Vec<u32> =
                pc.navi.route[..=(pc.navi.step.clamp(0, 47) as usize)].iter().map(|&b| u32::from(b)).collect();
            let events: Vec<String> = pc
                .events
                .iter()
                .filter_map(|e| match e {
                    PcEvent::Chat(t) => Some(format!("[\"chat\", {t:?}]")),
                    PcEvent::Transfer => Some("[\"transfer\"]".into()),
                    PcEvent::Vanish { crystal, .. } => Some(format!("[\"vanish\", {}]", u8::from(*crystal))),
                    PcEvent::Drained { .. } => Some("[\"drained\"]".into()),
                    // The steps' sounds and dust are presentation, which
                    // the probe's game side does not record.
                    PcEvent::Step { .. } => None,
                })
                .collect();
            format!(
                concat!(
                    "{{\"row\": {}, \"pos\": {}, \"posp\": {}, \"dirc\": {}, \"act\": {}, \"proc\": {}, \"cnt\": {}, ",
                    "\"poscnt\": {}, \"hitflag\": {}, \"hitcnt\": {}, \"chatcnt\": {}, \"target\": [{}, {}, {}], ",
                    "\"step\": {}, \"lm\": {}, \"route\": {}, \"next\": {}, \"old\": {}, \"trans\": {}, \"tp\": {}, ",
                    "\"stp\": {}, \"attr\": {}, \"pldist\": {}, \"pldirc\": {}, \"dist\": {}, \"disp\": {}, ",
                    "\"freeze\": {}, \"listed\": {}, \"drawn\": {}, \"anim\": {:?}, \"time\": {}, \"hitsw\": {}, ",
                    "\"hitpos\": {}, \"offset\": {}, \"mask2\": {}, \"shop\": {}, \"mdeg\": {}, \"crflag\": {}, ",
                    "\"events\": [{}]{}}}"
                ),
                pc.core.row.id,
                list(&c.pos),
                list(&c.pos_p),
                list(&c.dirc),
                pc.core.acts.num,
                pc.core.acts.process,
                pc.core.acts.cnt,
                pc.pos_cnt,
                pc.core.touch.flag,
                pc.core.touch.cnt,
                pc.chat_cnt,
                pc.target_num,
                pc.target_num_old,
                pc.target_num_start,
                pc.navi.step,
                pc.navi.landmark,
                list(&route),
                list(&pc.next_pos),
                list(&pc.old_pos),
                pc.transrate,
                c.transparency,
                c.set_transparency,
                c.hit_attribute,
                pc.core.entry.pl_dist,
                pc.core.entry.pl_dirc,
                pc.dist,
                u8::from(pc.core.entry.disp_sw),
                u8::from(pc.core.entry.freeze),
                u8::from(pc.core.entry.listed),
                u8::from(c.drawn),
                c.anim_name().unwrap_or(""),
                c.play.time,
                u8::from(c.hit.sw),
                list(&c.hit.pos),
                list(&c.hit.offset),
                c.hit.mask2,
                pc.shop_num,
                pc.merchan_deg,
                pc.change_route_flag,
                events.join(", "),
                later(pc)
            )
        })
        .collect();
    format!("\"town\": {t}, \"pcs\": [{}]", p.join(", "))
}

/// From Mutation on, a PC's fields of the later class.
fn later(pc: &piney_world::town::pc::RtownPc) -> String {
    if pc.volume == piney_data::volume::Volume::Inf {
        return String::new();
    }
    format!(
        ", \"search\": {}, \"stage\": {}, \"glimmer\": {}, \"racehide\": {}, \"evact\": [{}, {}], \"kind\": {}",
        u8::from(pc.search),
        pc.stage,
        pc.glimmer,
        u8::from(pc.race_hide),
        pc.ev_act_num,
        pc.ev_act_process,
        pc.core.ch.hit.kind
    )
}

fn kite_json(r: &PcRun) -> String {
    r.kite.json(&[("kitechar", r.kite_char.to_string())])
}

fn pcs_command(cmd: &str, w: &[&str], archive: &Arc<Archive>, iso: &mut Iso, pcs: &mut Pcs) -> bool {
    use piney_world::chara::navi::{Navi, NaviMap};
    use piney_world::town::pc;
    let n = |i: usize| hex(w[i]);
    let ours =
        ["pcsel", "pcreload", "pcreserve", "pcroute", "pcstart", "pcpad", "pchit", "pcinfl", "pcadd", "pcev", "pcpos"];
    if !ours.contains(&cmd) && !matches!(cmd, "pcsearch" | "pcrace" | "pcstatus" | "pcsearchat") {
        return false;
    }
    let volume = iso.volume().unwrap();
    if pcs.town01.is_none() {
        pcs.town01 = Some(SceneFile::read(archive, "town01").unwrap());
        pcs.models = Some(HitModel::read(volume, pcs.town01.as_ref().unwrap()).unwrap());
        pcs.data = Some(kite_run::data(iso));
        pcs.body = Some(kite_run::body(archive));
    }
    let town01 = pcs.town01.as_ref().unwrap();
    match cmd {
        "pcsel" => {
            let mut mt = piney_battle::rand::init_rand(n(1), &mut 0);
            let pool = if w.len() > 4 { pc_pool(volume, n(3), n(4)) } else { pc::Pool::default() };
            let rows = pc::register_random_npc(&mut mt, n(2) as i32, &pool);
            let next = piney_battle::rand::Rng::rand(&mut mt);
            println!("{{\"rows\": {}, \"next\": {}}}", list(&rows.map(|r| i32::from(r) as u32)), next as u32);
        }
        // `pcreload COUNT REGIST SERVER DONE NUM ID0..ID4 BOOT0..BOOT4 (TYPE
        // CODE PARAM)x16`: a Root Town's stream reload from ccInitRand(COUNT)
        // (`World::reload_file_list`'s NPC part): registNpcNum, the registry,
        // the walking PCs drawn and the next ccRand.
        "pcreload" => {
            let mut mt = piney_battle::rand::init_rand(n(1), &mut 0);
            let mut regist = n(2) as i32;
            let pool = pc_pool(volume, n(3), n(4));
            let mut spcs = piney_world::chara::party::Spcs::new_game();
            for (k, r) in spcs.registry.iter_mut().enumerate().take(5) {
                (r.id, r.boot_param) = (n(6 + k) as i32, n(11 + k) as i32);
            }
            spcs.registry_num = n(5) as i32;
            let mut entries = [[-1i16, -1, -1, 0]; 16];
            for (k, e) in entries.iter_mut().enumerate() {
                *e = [n(16 + 3 * k) as i16, n(17 + 3 * k) as i16, 0, n(18 + 3 * k) as i16];
            }
            regist += entries.iter().filter(|e| piney_event::vm::is_town_npc(e)).count() as i32;
            let rows =
                piney_world::world::register_event_npcs(&mut spcs, &mut regist, &entries, &mut mt, Some(pool)).unwrap();
            let next = piney_battle::rand::Rng::rand(&mut mt);
            let ids: Vec<u32> = spcs.registry.iter().map(|r| r.id as u32).collect();
            let boots: Vec<u32> = spcs.registry.iter().map(|r| r.boot_param as u32).collect();
            println!(
                "{{\"regist\": {}, \"num\": {}, \"ids\": {}, \"boots\": {}, \"rows\": {}, \"next\": {}}}",
                regist as u32,
                spcs.registry_num as u32,
                list(&ids),
                list(&boots),
                list(&rows.map(|r| i32::from(r) as u32)),
                next as u32
            );
        }
        // `pcreserve REGIST REGISTRY T0..T15`: what `ccRegisterEventMng`
        // hands `ccRegisterRandomNpc`, the entries' types (-1 free).
        "pcreserve" => {
            let mut mng = piney_event::vm::EventMng { regist_npc_num: n(1) as i32, ..Default::default() };
            for (e, k) in mng.entries.iter_mut().zip(3..) {
                e[0] = n(k) as i16;
            }
            let reserved = mng.register_npcs() + n(2) as i32;
            println!("{{\"reserved\": {}}}", reserved as u32);
        }
        "pcroute" => {
            let map = NaviMap::read(volume, 0, town01).unwrap();
            let mut hits = Hits::new(volume, pcs.models.clone().unwrap());
            let (s, g) = ([n(1), n(2), n(3), ee::ONE], [n(4), n(5), n(6), ee::ONE]);
            let mut navi = Navi::default();
            let ret = navi.route_search(&map, s, g, &mut hits);
            let mut dest = [0u32; 4];
            navi.destination(&map, &mut dest);
            let route: Vec<u32> =
                navi.route[..=(navi.step.clamp(0, 47) as usize)].iter().map(|&b| u32::from(b)).collect();
            println!(
                concat!(
                    "{{\"ret\": {}, \"route\": {}, \"step\": {}, \"landmark\": {}, \"name\": {}, \"dist\": {}, ",
                    "\"dirc\": {}, \"dest\": {}, \"near\": [{}, {}]}}"
                ),
                u8::from(ret),
                list(&route),
                navi.step,
                navi.landmark,
                navi.name,
                navi.dist,
                navi.dirc,
                list(&dest),
                map.search_near(s),
                map.search_near(g)
            );
        }
        "pcstart" => {
            let pos = [n(3), n(4), n(5), ee::ONE];
            let mode = n(8) as i8;
            let mut hits = Hits::new(volume, pcs.models.clone().unwrap());
            let start = Start { pos, dirc_z: n(6), scheme: n(7) as i32, mode, seed: n(9), area: 0, arriving: true };
            let mut kite = KiteRun::new(pcs.data.as_ref().unwrap(), pcs.body.as_ref().unwrap(), &mut hits, &start);
            kite.set_manual(w.len() > 10 && n(10) != 0);
            let pool = if w.len() > 12 { pc_pool(volume, n(11), n(12)) } else { pc::Pool::default() };
            let (count, reserved) = (n(1), n(2) as i32);
            let mut cc = piney_battle::rand::init_rand(count, &mut 0);
            let (town, list_) =
                pc::enter(archive, volume, town01, 0, &mut cc, reserved, &pool, pos, &mut hits).unwrap();
            let r = PcRun { hits, kite, cc, town, pcs: list_, kite_char: 0, save: Default::default() };
            println!("{{{}}}", pcs_json(&r.town, &r.cc, &r.pcs));
            pcs.run = Some(r);
        }
        "pchit" => {
            let mut hits = Hits::new(volume, pcs.models.clone().unwrap());
            let count = n(10) as usize;
            for k in 0..count {
                let a = 11 + 5 * k;
                let mut b = hit::Body {
                    pos: [n(a), n(a + 1), n(a + 2), ee::ONE],
                    radius: n(a + 3),
                    kind: n(a + 4),
                    id: 1 + k as u32,
                    ..hit::Body::default()
                };
                hits.hit_enable(&mut b);
            }
            let mut body = hit::Body { manual: n(1) != 0, ..hit::Body::default() };
            hits.hit_enable(&mut body);
            let pos = [n(2), n(3), n(4), ee::ONE];
            let mv = [n(5), n(6), 0, ee::ONE];
            let (r, mv) = hits.hit_check(&mut body, pos, mv, n(7), n(8), n(9) != 0);
            println!(
                "{{\"r\": {r}, \"move\": {}, \"hitpos\": {}, \"offset\": {}, \"chartype\": {}}}",
                list(&mv),
                list(&body.pos),
                list(&body.offset),
                hits.char_type
            );
        }
        "pcpos" => {
            let r = pcs.run.as_mut().unwrap();
            r.pcs[n(1) as usize].core.ch.pos = [n(2), n(3), n(4), n(5)];
            println!("{{}}");
        }
        "pcinfl" => {
            let r = pcs.run.as_mut().unwrap();
            r.pcs[n(1) as usize].influence(n(2) as i16, &mut r.town);
            println!("{{}}");
        }
        "pcadd" => {
            let r = pcs.run.as_mut().unwrap();
            let row = piney_world::chara::npc::NpcRow::of(volume, n(1) as usize).unwrap();
            let model = pc::load_model(archive, &mut pc::Files::new(), &r.town.tables, &row).unwrap();
            let pos = r.kite.pos();
            let pc = pc::RtownPc::place(&mut r.town, &row, &model, n(2) as i32, pos, &mut r.hits, &mut r.cc);
            r.pcs.push(pc);
            println!("{{{}}}", pcs_json(&r.town, &r.cc, &r.pcs));
        }
        "pcsearch" => {
            let r = pcs.run.as_mut().unwrap();
            let (code, stage) = (n(1) as i32, n(2) as i16);
            let row = piney_world::chara::npc::NpcRow::of(volume, code as usize).unwrap();
            let set_up = pc::Search::set_up(&r.town, town01, code, stage).unwrap();
            let model = pc::load_model(archive, &mut pc::Files::new(), &r.town.tables, &row).unwrap();
            let (pos, origin) = (r.kite.pos(), pc::Origin::Search(set_up));
            let pc = pc::RtownPc::place_as(&mut r.town, &row, &model, origin, pos, &mut r.hits, &mut r.cc);
            r.pcs.push(pc);
            println!("{{{}}}", pcs_json(&r.town, &r.cc, &r.pcs));
        }
        "pcsearchat" => {
            // The SEARCH set-up alone in town TOWN, Kite at (0, 0, 0, 0).
            let (no, code, stage) = (n(1) as i32, n(2) as i32, n(3) as i16);
            let mut town = piney_world::town::Town::open(archive, volume, no, false).unwrap();
            let mut t = pc::TownPcs::new(volume, no, &town.core.file).unwrap();
            let mut cc = piney_battle::rand::init_rand(0, &mut 0);
            let set_up = pc::Search::set_up(&t, &town.core.file, code, stage).unwrap();
            let row = piney_world::chara::npc::NpcRow::of(volume, code as usize).unwrap();
            let model = pc::load_model(archive, &mut pc::Files::new(), &t.tables, &row).unwrap();
            let origin = pc::Origin::Search(set_up);
            let pc = pc::RtownPc::place_as(&mut t, &row, &model, origin, [0; 4], &mut town.core.hits, &mut cc);
            println!("{{{}}}", pcs_json(&t, &cc, &[pc]));
        }
        "pcrace" => {
            pcs.run.as_mut().unwrap().town.race_hold = n(1) != 0;
            println!("{{}}");
        }
        "pcstatus" => {
            pcs.run.as_mut().unwrap().save.set_event_status(n(1) as usize, n(2) as u8);
            println!("{{}}");
        }
        "pcev" => {
            use piney_event::host::NpcCommand;
            let r = pcs.run.as_mut().unwrap();
            let pc = &mut r.pcs[n(1) as usize];
            let (a, b, c) = (n(3) as i16, n(4) as i16, n(5) as i16);
            let npc = pc.core.row.id;
            let cmd = match n(2) {
                0 => NpcCommand::Act { npc, param: a },
                1 => NpcCommand::WalkPos { npc, x: a, y: b, z: c },
                2 => NpcCommand::WalkDir { npc, rot: a, dist: b },
                _ => NpcCommand::Turn { npc, dirc: a, chg: b },
            };
            println!("{{\"ok\": {}}}", u8::from(pc.command(&cmd, None, None)));
        }
        "pcpad" => {
            use piney_world::systems::npcs::NpcCtx;
            let r = pcs.run.as_mut().unwrap();
            r.kite.frame(kite_run::pad_at(w, 1), &mut r.hits);
            r.kite_char = r.hits.char_type;
            let (kite_pos, kite_dirc) = (r.kite.pos(), r.kite.dirc());
            for pc in r.pcs.iter_mut() {
                let mut ctx = NpcCtx {
                    player: kite_pos,
                    player_dirc: kite_dirc,
                    cams: &mut r.kite.camera.list,
                    hits: &mut r.hits,
                    rand: &mut r.kite.gens.rand,
                    cc: &mut r.cc,
                    save: &mut r.save,
                    race: None,
                };
                pc.step(&mut ctx, &mut r.town);
            }
            println!("{{\"kite\": {}, {}}}", kite_json(r), pcs_json(&r.town, &r.cc, &r.pcs));
        }
        _ => return false,
    }
    true
}

/// The `gcmnload` request: the registry's (id, partyFlag, bootParam) rows,
/// `registryNum`, `memberChar` as registry slots (-1 null), `memberID`,
/// `num`, the stored conditions' count and whether `StartPos` is zero.
fn gcmn_load_probe(log_in: bool) -> String {
    let mut c = piney_world::carry::Carry::power_on(piney_data::volume::Volume::Inf);
    c.load_gcmn();
    if log_in {
        c.log_in();
    }
    let s = &c.gcmn.spcs;
    let reg: Vec<String> =
        s.registry.iter().map(|r| format!("[{}, {}, {}]", r.id, r.party_flag, r.boot_param)).collect();
    let mc =
        s.member_char.map(|m| m.and_then(|id| s.registry.iter().position(|r| r.id == id)).map_or(-1, |k| k as i32));
    format!(
        "{{\"reg\": [{}], \"reg_num\": {}, \"mc\": {:?}, \"mid\": {:?}, \"num\": {}, \"stored\": {}, \"start_zero\": {}}}",
        reg.join(", "),
        s.registry_num,
        mc,
        s.member_id,
        s.num,
        s.store.iter().filter(|r| **r != piney_world::chara::party::StoredCondition::ZERO).count(),
        c.gcmn.start_pos == Default::default(),
    )
}

/// The `party` request ([`piney_world::chara::party::Spcs`] against `ccParty` and
/// `ccSPC`).
fn party_probe(w: &[&str]) -> String {
    use piney_world::chara::party::{Registry, SpcChars, Spcs};
    use piney_world::combat::spc::SpcRec;
    let mut at = 0usize;
    let mut next = || {
        let v = hex(w[at]) as i32;
        at += 1;
        v
    };
    let mut s = Spcs::new_game();
    for r in s.registry.iter_mut() {
        *r = Registry { id: next(), party_flag: next(), boot_param: 0 };
    }
    let mc: [i32; 3] = std::array::from_fn(|_| next());
    s.member_id = std::array::from_fn(|_| next());
    s.num = next();
    s.member_char = std::array::from_fn(|k| (mc[k] >= 0).then(|| s.registry[mc[k] as usize].id));
    struct Chars {
        ids: [i32; 5],
        recs: Vec<Option<SpcRec>>,
    }
    impl SpcChars for Chars {
        fn spc(&mut self, id: i32) -> Option<piney_world::chara::ai::SpcRef<'_>> {
            let k = self.ids.iter().position(|&x| x == id)?;
            self.recs[k].as_mut().map(|r| r.spc_ref())
        }
        fn pos(&self, _: i32) -> Option<ee::V4> {
            None
        }
    }
    let rec = |pf: i32, recall: bool| SpcRec {
        who: 0,
        ai: None,
        pos: [0; 4],
        dirc: [0; 4],
        dead: 0,
        skill_id: 0,
        skill_status: 0,
        transparency: 0,
        set_transparency: 0,
        trans_dist: false,
        disp: false,
        restraint: false,
        move_flag: false,
        stop_flag: false,
        run_flag: false,
        ghost: false,
        no_death: false,
        recall,
        party_flag: pf as i8,
        act: 0,
        act_old: 0,
        anm_flag: 0,
        act_cnt: 0,
        transfer_lag: 0,
        cloak: 0,
        hit: hit::Body::default(),
        listed: false,
    };
    let mut recs = Vec::new();
    for _ in 0..5 {
        let (built, pf, recall) = (next(), next(), next());
        recs.push((built != 0).then(|| rec(pf, recall != 0)));
    }
    let mut chars = Chars { ids: std::array::from_fn(|k| s.registry[k].id), recs };
    let n = next();
    let mut ret = Vec::new();
    for _ in 0..n {
        let (op, arg) = (next(), next());
        match op {
            1 => ret.push(s.add_member(arg, &mut chars)),
            2 => {
                s.del_member(arg, &mut chars);
                ret.push(0);
            }
            _ => {
                // expulsionSpc alone (the fellow task's delete, which may
                // free the registry slot, is not the function).
                s.expulsion(arg as usize, 1, &mut chars);
                ret.push(0);
            }
        }
    }
    let mc: Vec<String> = s
        .member_char
        .iter()
        .map(|c| c.and_then(|id| s.registry.iter().position(|r| r.id == id)).map_or(-1, |k| k as i32).to_string())
        .collect();
    let reg: Vec<String> = s.registry.iter().map(|r| format!("[{}, {}]", r.id, r.party_flag)).collect();
    let cs: Vec<String> = chars
        .recs
        .iter()
        .map(|r| r.as_ref().map_or("null".to_string(), |r| format!("[{}, {}]", r.party_flag, u8::from(r.recall))))
        .collect();
    let ints = |v: &[i32]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ");
    format!(
        "{{\"ret\": [{}], \"reg\": [{}], \"mc\": [{}], \"mid\": [{}], \"num\": {}, \"chars\": [{}]}}",
        ints(&ret),
        reg.join(", "),
        mc.join(", "),
        ints(&s.member_id),
        s.num,
        cs.join(", ")
    )
}

/// The `gho` request: `ccPlayer::GateHackingOut` over a scripted `ghoCam`.
/// In: the player's state (prog, counters, flags, act, positions, camID), then
/// `tcam` and `ecam` (pos, view, rot, dist, deg0, deg1), the animation set,
/// N, and per frame: ended, act (ffffffff as it is) and the three markers'
/// x y z. Out, per frame: the same state after the call.
fn gate_probe(w: &[&str], volume: piney_data::volume::Volume) -> String {
    use piney_world::combat::gate_out::{GateState, GhoCam, Kite, Marker, gate_hacking_out};
    let mut at = 0usize;
    let mut next = || {
        let v = hex(w[at]);
        at += 1;
        v
    };
    struct Scripted {
        set: bool,
        ended: bool,
        markers: [V4; 3],
    }
    impl GhoCam for Scripted {
        fn start(&mut self) -> bool {
            self.set
        }
        fn forward(&mut self) -> bool {
            self.set && self.ended
        }
        fn marker(&self, m: Marker) -> Option<V4> {
            Some(self.markers[m as usize])
        }
        fn stop(&mut self) {}
    }
    let mut g = GateState::default();
    let mut prog = next() as i32;
    g.cnt = next() as i32;
    g.k224 = next();
    let mut speed_rate = next();
    g.arms_t = next();
    g.arms_disp = next() != 0;
    g.flag = next() != 0;
    let mut camera_flag = next() != 0;
    let mut flags = next();
    let mut act = next() as i32 as i16;
    let v4 = |next: &mut dyn FnMut() -> u32| -> V4 { [next(), next(), next(), next()] };
    let mut pos = v4(&mut next);
    let mut pos_cam = v4(&mut next);
    let mut pos_view = v4(&mut next);
    let mut camera = Camera::new(volume, [0; 4], [0; 4], 3, Scheme::new(0));
    // The volume's sqrtf (OUT and QUA truncate).
    camera.list.change(CamId::from_raw(next() as i32).expect("camID 0-3"));
    for n in [CamId::Field, CamId::Event] {
        let (p, v, r) = (v4(&mut next), v4(&mut next), v4(&mut next));
        let dist = next();
        let d = [next() as i32 as i16, next() as i32 as i16];
        let c = camera.list.cam_mut(n);
        (c.pos, c.view, c.rot, c.dist, c.deg) = (p, v, r, dist, d);
    }
    let mut cam = Scripted { set: next() != 0, ended: false, markers: [[0; 4]; 3] };
    let frames = next();
    let mut out = Vec::new();
    let v = |v: V4| format!("[{}, {}, {}, {}]", v[0], v[1], v[2], v[3]);
    for _ in 0..frames {
        cam.ended = next() != 0;
        let a = next();
        if a != 0xffff_ffff {
            act = a as i32 as i16;
        }
        for mk in cam.markers.iter_mut().take(3) {
            *mk = [next(), next(), next(), ee::ONE];
        }
        let k = Kite {
            pos: &mut pos,
            flags: &mut flags,
            act: &mut act,
            speed_rate: &mut speed_rate,
            prog: &mut prog,
            camera_flag: &mut camera_flag,
            pos_cam: &mut pos_cam,
            pos_view: &mut pos_view,
        };
        gate_hacking_out(&mut g, &mut cam, &mut camera, k);
        let c = |n: CamId| {
            let c = camera.list.cam(n);
            format!("[{}, {}, {}, {}, {}, {}]", v(c.pos), v(c.view), v(c.rot), c.dist, c.deg[0], c.deg[1])
        };
        out.push(format!(
            "[{prog}, {}, {}, {speed_rate}, {}, {}, {}, {}, {flags}, {act}, {}, {}, {}, {}, {}, {}]",
            g.cnt,
            g.k224,
            g.arms_t,
            u8::from(g.arms_disp),
            u8::from(g.flag),
            u8::from(camera_flag),
            v(pos),
            v(pos_cam),
            v(pos_view),
            camera.list.id().raw(),
            c(CamId::Field),
            c(CamId::Event)
        ));
    }
    format!("[{}]", out.join(", "))
}
