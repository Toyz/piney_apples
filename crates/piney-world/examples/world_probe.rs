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

use piney_battle::party::collide::{Bodies, Mover};
use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_desktop::assets::SceneFile;
use piney_probe::{Arg, Command, Counted, Error};
use piney_world::camera::{Cam, Camera, CameraHits, CameraStatics, Scheme, avoid_obstacle};
use piney_world::ee::V4;
use piney_world::hit::{self, HitModel, Hits};
use piney_world::systems::npcs::NpcCast;
use piney_world::{Rand, ee};

#[path = "common/kite_run.rs"]
mod kite_run;
use kite_run::{Begin, KiteRun, kite_body, standing};
#[path = "common/pad.rs"]
mod pad;
use pad::{Pad, pad};

#[derive(Command)]
#[command(hex)]
enum Req {
    Caminit(Box<CamInit>),
    Libm(Libm),
    /// `avoid TP CP DEG1 ROTX A B C`: the camera kept off a plane
    /// z = a x + b y + c.
    Avoid {
        tp: [u32; 3],
        cp: [u32; 3],
        deg: i16,
        rot: u32,
        plane: [u32; 3],
    },
    /// `start TOWN X Y Z DIRCZ SCHEME MODE SEED`: TOWN 0 town01, else
    /// town01d.
    Start {
        town: usize,
        begin: Begin,
    },
    /// `ccModelHitCheckQZ(off, pos, r, mask, maskType)`.
    Sphere {
        pos: [u32; 3],
        r: u32,
        mask: u32,
        mask_type: i32,
    },
    Land([u32; 3]),
    Pad(Option<Pad>),
    /// `weapon ANIM TIME X Y Z DX DY DZ`: the weapons' matrices and the
    /// head bone's.
    Weapon {
        anim: i16,
        time: u32,
        pos: [u32; 3],
        dirc: [u32; 3],
    },
    #[command(flatten)]
    Props(PropsReq),
    #[command(flatten)]
    Merch(MerchReq),
    #[command(flatten)]
    Pcs(PcReq),
    Target(Box<Target>),
    /// `animlights STEM ANIM TIME`.
    Animlights(String, String, #[command(dec)] u32),
    Lights(Box<Lights>),
    /// `dirc AX AY BX BY`: ccGetDirc's heading from A to B as RAD2DEG.
    Dirc([u32; 2], [u32; 2]),
    Party(Box<Party>),
    Gcmnload(bool),
    Gtclear(i32, i32, i32),
    /// `ghoid AREA AREAPREV FIELDTYPE DUNGEON FIELD GT`.
    Ghoid(i32, i32, u32, i32, i32, bool),
    Gho(Box<Gho>),
    /// `tagpos M[16] P[3] O[3] MODE`.
    Tagpos([[u32; 4]; 4], [u32; 3], [u32; 3], i32),
}

/// `caminit`: tcam's 26 words (+0x50 ignored), memDircZ, game.area,
/// dungeon, dungeonPrev, floor, floorPrev, the start's x y z, its facing
/// and saveData.cameraMode.
#[derive(Arg)]
struct CamInit {
    pos: V4,
    view: V4,
    rot: V4,
    rot2: V4,
    rot3: V4,
    _unread: u32,
    dist: u32,
    deg: u32,
    kind: i32,
    reset_flag: bool,
    reset_dirc: u32,
    mem_dirc_z: i16,
    area: i32,
    dungeon: i32,
    dungeon_prev: i32,
    floor: i32,
    floor_prev: i32,
    start: [u32; 3],
    dirc_z: u32,
    mode: i8,
}

#[derive(Command)]
#[command(hex)]
enum Libm {
    Sinf(u32),
    Cosf(u32),
    Tanf(u32),
    Fmodf(u32, u32),
    Atan2f(u32, u32),
}

/// `target LX LY LZ DIRCZ LWIDTH EYE MODE PRI N (FLAGS WIDTH X Y Z)*N`.
#[derive(Arg)]
struct Target {
    pos: [u32; 3],
    dirc_z: u32,
    width: u32,
    eye: bool,
    mode: i32,
    pri: i32,
    cands: Counted<Cand>,
}

#[derive(Arg)]
struct Cand {
    flags: u32,
    width: u32,
    pos: [u32; 3],
}

/// `lights COUNT (KIND PRIORITY MATRIX[16] COLOUR[4] INTENSITY START END
/// END2 R0 R1 R1SQ TAN0 TAN1)* AMBIENT[4] WORLD[16]`.
#[derive(Arg)]
struct Lights {
    lights: Counted<LightRow>,
    ambient: V4,
    world: [u32; 16],
}

#[derive(Arg)]
struct LightRow {
    kind: u32,
    priority: i8,
    matrix: [V4; 4],
    colour: V4,
    intensity: u32,
    far: [u32; 3],
    radius: [u32; 3],
    cone: [u32; 2],
}

/// `party`: the registry's (id, partyFlag), memberChar as registry slots
/// (-1 none), memberID, num, each SPC's (built, partyFlag, recall), then
/// the calls (1 `AddMember`, 2 `DelMember`, 3 `expulsionSpc`) and their
/// arguments.
#[derive(Arg)]
struct Party {
    registry: [(i32, i32); 5],
    member_char: [i32; 3],
    member_id: [i32; 3],
    num: i32,
    recs: [(bool, i8, bool); 5],
    calls: Counted<(i32, i32)>,
}

/// `gho`: the player's state (prog, counters, flags, act, positions,
/// camID), then tcam and ecam, the animation set, and the frames.
#[derive(Arg)]
struct Gho {
    prog: i32,
    cnt: i32,
    k224: u32,
    speed_rate: u32,
    arms_t: u32,
    arms_disp: bool,
    flag: bool,
    camera_flag: bool,
    flags: u32,
    act: i16,
    pos: V4,
    pos_cam: V4,
    pos_view: V4,
    cam_id: i32,
    cams: [GhoCamRow; 2],
    set: bool,
    frames: Counted<GhoFrame>,
}

/// A camera as `gho` sends it: pos, view, rot, dist, deg0, deg1.
#[derive(Arg)]
struct GhoCamRow {
    pos: V4,
    view: V4,
    rot: V4,
    dist: u32,
    deg: [i16; 2],
}

/// A frame: ended, act (ffffffff as it is) and the three markers' x y z.
#[derive(Arg)]
struct GhoFrame {
    ended: bool,
    act: u32,
    markers: [[u32; 3]; 3],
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
        let req = match Req::parse(&line) {
            Ok(req) => req,
            Err(Error::Empty) => {
                println!("null");
                continue;
            }
            Err(e) => panic!("bad request {line}: {e}"),
        };
        match req {
            Req::Caminit(c) => {
                let deg = c.deg;
                let tcam = Cam {
                    pos: c.pos,
                    view: c.view,
                    rot: c.rot,
                    rot2: c.rot2,
                    rot3: c.rot3,
                    dist: c.dist,
                    deg: [deg as u16 as i16, (deg >> 16) as u16 as i16],
                    kind: c.kind,
                    reset_flag: c.reset_flag,
                    reset_dirc: c.reset_dirc,
                };
                let kept = CameraStatics { tcam, mem_dirc_z: c.mem_dirc_z };
                let mut sc = piney_world::area::Scene::init(volume);
                (sc.area, sc.dungeon, sc.dungeon_prev, sc.floor, sc.floor_prev) =
                    (c.area, c.dungeon, c.dungeon_prev, c.floor, c.floor_prev);
                let [x, y, z] = c.start;
                let c = Camera::set_up(
                    volume,
                    &kept,
                    sc.same_floor(),
                    [x, y, z, ee::ONE],
                    [0, 0, c.dirc_z, 0],
                    c.mode,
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
            Req::Libm(f) => {
                let v = match f {
                    Libm::Sinf(x) => piney_data::libm::sinf(x),
                    Libm::Cosf(x) => piney_data::libm::cosf(x),
                    Libm::Tanf(x) => piney_data::libm::tanf(x),
                    Libm::Fmodf(x, y) => piney_data::libm::fmodf(x, y),
                    Libm::Atan2f(y, x) => piney_data::libm::atan2f(y, x),
                };
                println!("{v}");
            }
            Req::Avoid { tp: [tx, ty, tz], cp: [cx, cy, cz], deg, rot, plane } => {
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
                let cam = Cam { deg: [deg, 0], rot: [rot, 0, 0, 0], ..Cam::default() };
                let tp = [tx, ty, tz, ee::ONE];
                let cp = [cx, cy, cz, ee::ONE];
                let out = avoid_obstacle(volume, tp, cp, &cam, &mut Plane(plane));
                println!("{}", list(&out));
            }
            Req::Start { town: t, begin } => {
                let models = towns[t].get_or_insert_with(|| {
                    let stem = if t == 0 { "town01" } else { "town01d" };
                    HitModel::read(volume, &piney_desktop::assets::SceneFile::read(&archive, stem).unwrap()).unwrap()
                });
                let mut hits = Hits::new(volume, models.clone());
                let kite = KiteRun::new(&data, &body, &mut hits, &begin.start(0));
                run = Some(Run { hits, kite });
                println!("{{}}");
            }
            Req::Sphere { pos: [x, y, z], r: radius, mask, mask_type } => {
                // The push and the result count.
                let r = run.as_mut().unwrap();
                let mut off = [0, 0, 0, ee::ONE];
                r.hits.sphere(&mut off, [x, y, z, ee::ONE], radius, mask, mask_type, true);
                println!("[{}, {}]", list(&off), r.hits.num);
            }
            Req::Land([x, y, z]) => {
                let r = run.as_mut().unwrap();
                let z = r.hits.land([x, y, z, ee::ONE], hit::LAND_MASK);
                println!("[{z}, {}]", r.hits.num);
            }
            Req::Pad(p) => {
                let r = run.as_mut().unwrap();
                r.kite.frame(pad(p), &mut r.hits);
                println!("{}", r.kite.json(&[]));
            }
            Req::Weapon { anim, time, pos: [x, y, z], dirc: [dx, dy, dz] } => {
                let k = kite_draw.get_or_insert_with(|| piney_world::chara::kite::Kite::read(&archive).unwrap());
                let (pos, dirc) = ([x, y, z, ee::ONE], [dx, dy, dz, 0]);
                let worlds = k.worlds(anim, time, pos, dirc);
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
                let head = k.node("OBJ_t0 head", anim, time, pos, dirc).unwrap();
                println!(
                    "{{\"hands\": [{}], \"worlds\": [{}], \"head\": {}}}",
                    hands.join(", "),
                    mats.join(", "),
                    mat(&head)
                );
            }
            Req::Props(q) => props_command(q, &archive, volume, &mut props),
            Req::Merch(q) => merchant_command(q, &archive, &iso_path, &mut merchants),
            Req::Pcs(q) => pcs_command(q, &archive, &mut iso, &mut pcs),
            // --- talking: ccSortCmnd, ccCheckTargetRange, ccSelectTarget ---
            // The candidates' [dist, dirc], the sorted order, each one's
            // range, the target index (-1 none) and cmndTargetPriNum after.
            Req::Target(q) => {
                use piney_world::event::talk::{Cmnd, Leader, check_range, select, sort};
                use piney_world::world::CharId;
                let [x, y, z] = q.pos;
                let leader = Leader { volume, pos_p: [x, y, z, ee::ONE], dirc: [0, 0, q.dirc_z, 0], width: q.width };
                let (eye, mode, mut pri) = (q.eye, q.mode, q.pri);
                let mut cands: Vec<Cmnd> = (q.cands.0.iter().enumerate())
                    .map(|(k, c)| {
                        let [x, y, z] = c.pos;
                        Cmnd::new(CharId::Npc(k as i32), c.flags, c.width, [x, y, z, ee::ONE])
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
            Req::Animlights(stem, anim, time) => {
                use piney_data::light::Kind;
                let file = SceneFile::read(&archive, &stem).unwrap();
                let ai = file.anim(&anim).unwrap();
                let (ambient, records) = piney_world::town::anim_lights(&file, ai).unwrap();
                let a = ambient.unwrap_or([0; 4]);
                let rows: Vec<String> = records
                    .iter()
                    .map(|r| {
                        let l = r.at(time, &piney_data::vu0::UNIT);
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
            // Each light as its ccLight holds it (the matrix its lwMatrix;
            // a distant light's direction lightVector through it, an omni
            // light's place its translation), then the registers VU1 has
            // after mc_SetMatrix for a lit model with lwMatrix WORLD.
            Req::Lights(q) => {
                use piney_data::light::{Falloff, Kind, Light};
                let falloff = |[start, end, end2]: [u32; 3]| Falloff { start, end, end2 };
                let lights: Vec<Light> = q
                    .lights
                    .0
                    .iter()
                    .map(|l| {
                        let (matrix, colour, intensity) = (l.matrix, l.colour, l.intensity);
                        let (far, radius) = (falloff(l.far), falloff(l.radius));
                        let kind = match l.kind {
                            1 => Light::distant(&matrix, colour, intensity).kind,
                            2 => Kind::Direct { matrix, far, radius },
                            3 => Kind::Spot { matrix, far, cone: l.cone },
                            _ => Kind::Omni { pos: matrix[3], far },
                        };
                        Light { kind, colour, intensity, priority: l.priority }
                    })
                    .collect();
                let group = piney_world::town::TownLights {
                    ambient: q.ambient,
                    lights,
                    fog: None,
                    volume,
                    objects: Vec::new(),
                    reach: 1.0,
                };
                let world = glam::Mat4::from_cols_array(&q.world.map(f32::from_bits));
                let l = piney_world::chara::kite::light_matrix(&group, world, false);
                let flat = |v: &[[f32; 3]]| list(&v.iter().flatten().map(|x| x.to_bits()).collect::<Vec<_>>());
                println!(
                    "{{\"dirs\": {}, \"colours\": {}, \"ambient\": {}}}",
                    flat(&l.dirs),
                    flat(&l.colours),
                    list(&l.ambient.map(f32::to_bits))
                );
            }
            Req::Dirc([ax, ay], [bx, by]) => {
                let d = piney_world::event::dirc_to([ax, ay, 0, ee::ONE], [bx, by, 0, ee::ONE]);
                println!("{d}");
            }
            // The party manager and the registry, then the calls on
            // chara/party.rs's `Spcs`.
            Req::Party(q) => println!("{}", party_probe(volume, &q)),
            // `gcmnload LOGIN`: gcmn's bss as a load of GCMN.PRG leaves it
            // (the carry's `GcmnBss::loaded`), then with log in's
            // `Initialise` and `InitParty` when LOGIN is 1.
            Req::Gcmnload(log_in) => println!("{}", gcmn_load_probe(log_in)),
            // `gtclear AREA AREAPREV DTYPE`: ccClearGtHack's rule;
            // `ghoid AREA AREAPREV FIELDTYPE DUNGEON FIELD GT`:
            // ccAddRequestFileListSpc's gateHackingOutID (null: not looked
            // at), the camera file it lists, and ccAI::ccAI's
            // arrivalChatCnt.
            Req::Gtclear(area, prev, dtype) => {
                let keep = piney_world::combat::gate_out::keeps_gt_hack(area, prev, dtype);
                println!("{{\"keep\": {keep}}}");
            }
            Req::Ghoid(a, p, ft, d, f, g) => {
                use piney_world::combat::gate_out::{arrival_chat, ccs_name, hack_out_id};
                let ft = piney_world::field::def::FieldDef::of(ft).is_some_and(|d| !d.field);
                let id = hack_out_id(volume, a, p, ft, d, f, g);
                let file = id.and_then(|i| ccs_name(volume, i)).map_or("null".to_string(), |s| format!("\"{s}\""));
                let id = id.map_or("null".to_string(), |i| i.to_string());
                println!("{{\"id\": {id}, \"file\": {file}, \"chat\": {}}}", arrival_chat(volume, a, p, ft, d, g));
            }
            // GateHackingOut frame by frame on a scripted ghoCam
            // (gate_probe below).
            Req::Gho(q) => println!("{}", gate_probe(&q, volume)),
            // ccCalcTagPosChar with world_screen M, the character at P and
            // offset O (x and y 0x7fffffff when ccCalcTagPos left them).
            Req::Tagpos(m, [px, py, pz], [ox, oy, oz], mode) => {
                let got = piney_world::chara::char::calc_tag_pos(
                    piney_world::camera::Sight::new(&m),
                    [px, py, pz, ee::ONE],
                    [ox, oy, oz, 0],
                    mode,
                );
                let (r, x, y) = got.map_or((0, 0x7fff_ffff, 0x7fff_ffff), |(x, y, r)| (r, x, y));
                println!("[{r}, {x}, {y}]");
            }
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

#[derive(Command, Clone, Copy)]
#[command(hex)]
enum PropsReq {
    Town {
        crisis: u32,
        eye: [u32; 3],
    },
    Townobj(u32),
    Townreset,
    /// `gate PX PY PZ CX CY CZ DEG1 EYE [CMND]`.
    Gate {
        player: [u32; 3],
        cam: [u32; 3],
        deg1: i16,
        eye: bool,
        cmnd: Option<i16>,
    },
    Gatereset,
}

#[derive(Default)]
struct Props {
    towns: [Option<piney_world::town::Town>; 2],
    /// What each town's steps carry (its water's scroll), from power-on.
    kept: [Option<Box<piney_desktop::SaveState>>; 2],
    gate: Option<piney_world::event::gate::Gate>,
}

fn props_command(req: PropsReq, archive: &Arc<Archive>, volume: piney_data::volume::Volume, props: &mut Props) {
    use piney_data::volume::Volume;
    use piney_world::systems::scrolls::Scrolls;
    use piney_world::systems::sky::Sky;
    use piney_world::systems::statics::{StaticModels, StaticObjects};
    use piney_world::systems::water::Water;
    use piney_world::systems::{Drawn, Kind, Piece};
    use piney_world::town::Town;
    use piney_world::town::mac_anu::Clip;
    // Mac Anu as the disc has it (its town01, its tables).
    fn town<'a>(props: &'a mut Props, archive: &Arc<Archive>, volume: Volume, k: u32) -> &'a mut Town {
        props.towns[k as usize].get_or_insert_with(|| Town::open(archive, volume, 0, k == 1).unwrap())
    }
    match req {
        PropsReq::Town { crisis, eye: [x, y, z] } => {
            let mut kept =
                props.kept[crisis as usize].take().unwrap_or_else(|| Box::new(piney_desktop::SaveState::fresh()));
            let t = town(props, archive, volume, crisis);
            let eye = piney_world::camera::Cam { pos: [x, y, z, ee::ONE], ..Default::default() };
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
            props.kept[crisis as usize] = Some(kept);
        }
        PropsReq::Townobj(crisis) => {
            let t = town(props, archive, volume, crisis);
            let objects = t.systems().get::<StaticObjects>().unwrap();
            let rows: Vec<String> =
                (0..11).filter_map(|r| objects.object(r).map(|(_, m)| format!("[{r}, {}]", mat(&m)))).collect();
            println!("[{}]", rows.join(", "));
        }
        PropsReq::Townreset => {
            props.towns = [None, None];
            props.kept = [None, None];
            println!("{{}}");
        }
        PropsReq::Gate { player: [px, py, pz], cam: [cx, cy, cz], deg1, eye, cmnd } => {
            if props.gate.is_none() {
                let file = town(props, archive, volume, 0).core.file.clone();
                props.gate = Some(piney_world::event::gate::Gate::new(archive, &file).unwrap());
            }
            let g = props.gate.as_mut().unwrap();
            if let Some(cmnd) = cmnd {
                g.influence(cmnd);
            }
            let f = g.step(volume, [px, py, pz, ee::ONE], [cx, cy, cz, ee::ONE], deg1, eye, 1.0);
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
        PropsReq::Gatereset => {
            props.gate = None;
            println!("{{}}");
        }
    }
}

// --- Mac Anu's merchants: ccSetMerchant(0), routine and ccMerchan::main ------
//
// `merchstart PX PY PZ [TOWN [TYPE CODE MARKER]...]`: `ccEntryEventMng` in
// town TOWN (0 unless given) with Kite at P: the event entries' merchants
// (`event_merchant`), then `ccSetMerchant(0)`. `merch ...`: one frame of
// `ccThEntryCtrl` for the merchants, after the OPs on merchant K (`inf`,
// `breed`, `grot`, `fade`); each merchant's state. `merchreset`.
// `merchstatus V`: `eventStatus[52]` (from Mutation on, the Event NPC).

#[derive(Command)]
#[command(hex)]
enum MerchReq {
    Merchstart {
        player: [u32; 3],
        town: Option<i32>,
        /// Each event entry's type, code and marker.
        entries: Vec<[i16; 3]>,
    },
    Merch {
        player: [u32; 3],
        cam: [u32; 3],
        view: [u32; 3],
        deg1: i16,
        eye: bool,
        kite_hit: bool,
        ops: Vec<MerchOp>,
    },
    Merchreset,
    Merchstatus(bool),
}

/// An op on merchant K before the frame.
#[derive(Command)]
#[command(hex)]
enum MerchOp {
    Inf(usize, i16),
    Breed(usize, i16),
    /// grotDeg, grotSpd.
    Grot(usize, i16, i16),
    /// fadeFlag, fadeCnt.
    Fade(usize, i16, i16),
    /// The event's `npc_act` on him: actNum N, actProcess 0.
    Act(usize, i32),
}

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

fn merchant_command(req: MerchReq, archive: &Arc<Archive>, iso_path: &str, ms: &mut Merchants) {
    use piney_world::camera::CamList;
    use piney_world::camera::kind;
    use piney_world::systems::npcs::NpcCtx;
    use piney_world::town::merchant;
    let v3 = |[x, y, z]: [u32; 3]| [x, y, z, ee::ONE];
    match req {
        MerchReq::Merchstart { player, town: no, entries } => {
            let volume = Iso::open(iso_path).unwrap().volume().unwrap();
            let no = no.unwrap_or(0);
            let mut town = piney_world::town::Town::open(archive, volume, no, false).unwrap();
            let t = &mut town;
            ms.list.clear();
            let mut slot = piney_battle::marker::Slot::default();
            for [ty, code, marker] in entries {
                let row = piney_world::chara::npc::NpcRow::of(volume, code as usize).unwrap();
                if row.event_class(ty, volume) == Some(piney_world::chara::npc::EventClass::Merchant) {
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
                    let m = merchant::event_merchant(archive, &row, &mut t.core.hits, no, v3(player), at);
                    ms.list.push(m.unwrap());
                }
            }
            let (file, written, hits) = (&t.core.file, &mut t.core.written, &mut t.core.hits);
            let mut cx = NpcCast { archive, hits, town: no, player: v3(player) };
            let made = merchant::set_merchants(&mut cx, volume, file, written, ms.status).unwrap();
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
        MerchReq::Merch { player, cam, view, deg1, eye, kite_hit, ops } => {
            let (player, cam_pos, view_at) = (v3(player), v3(cam), v3(view));
            for op in ops {
                match op {
                    MerchOp::Inf(k, v) => ms.list[k].influence(v),
                    MerchOp::Breed(k, v) => ms.list[k].breeder_influence(v),
                    MerchOp::Grot(k, deg, spd) => {
                        let e = &mut ms.list[k].core.entry;
                        (e.grot_deg, e.grot_spd) = (deg, spd);
                    }
                    MerchOp::Fade(k, flag, cnt) => {
                        let e = &mut ms.list[k].core.entry;
                        (e.fade_flag, e.fade_cnt) = (flag, cnt);
                    }
                    MerchOp::Act(k, num) => {
                        let a = &mut ms.list[k].core.acts;
                        (a.num, a.process) = (num, 0);
                    }
                }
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
        MerchReq::Merchreset => {
            *ms = Merchants::default();
            println!("{{}}");
        }
        MerchReq::Merchstatus(on) => {
            ms.status = on;
            println!("{{}}");
        }
    }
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

#[derive(Command)]
#[command(hex)]
enum PcReq {
    /// `pcsel COUNT REGIST [SERVER DONE]`.
    Pcsel {
        count: u32,
        regist: i32,
        pool: Option<[u32; 2]>,
    },
    Pcreload(Box<Reload>),
    /// `pcreserve REGIST REGISTRY T0..T15`.
    Pcreserve {
        regist: i32,
        registry: i32,
        types: [i16; 16],
    },
    Pcroute([u32; 3], [u32; 3]),
    /// `pcstart COUNT RESERVED X Y Z DIRCZ SCHEME MODE SEED [MANUAL
    /// [SERVER DONE]]`.
    Pcstart {
        count: u32,
        reserved: i32,
        begin: Begin,
        manual: Option<bool>,
        pool: Option<[u32; 2]>,
    },
    Pchit(Box<PcHit>),
    Pcpos(usize, V4),
    Pcinfl(usize, i16),
    Pcadd(usize, i32),
    /// `pcsearch ROW STAGE`.
    Pcsearch(i32, i16),
    /// `pcsearchat TOWN ROW STAGE`.
    Pcsearchat(i32, i32, i16),
    Pcrace(bool),
    Pcstatus(usize, u8),
    /// `pcev PC KIND A B C`: 0 act, 1 walk to a place, 2 walk a way, else
    /// turn.
    Pcev(usize, u32, i16, i16, i16),
    Pcpad(Option<Pad>),
}

/// `pcreload COUNT REGIST SERVER DONE NUM ID0..ID4 BOOT0..BOOT4 (TYPE CODE
/// PARAM)x16`.
#[derive(Arg)]
struct Reload {
    count: u32,
    regist: i32,
    server: u32,
    done: u32,
    num: i32,
    ids: [i32; 5],
    boots: [i32; 5],
    entries: [[i16; 3]; 16],
}

/// `pchit MANUAL X Y Z MX MY A B C N (X Y Z RADIUS KIND)*N`.
#[derive(Arg)]
struct PcHit {
    manual: bool,
    pos: [u32; 3],
    mv: [u32; 2],
    a: u32,
    b: u32,
    c: bool,
    bodies: Counted<PcBody>,
}

#[derive(Arg)]
struct PcBody {
    pos: [u32; 3],
    radius: u32,
    kind: u32,
}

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

/// From Japan's Vol. 3 on, a PC's fields of the later class.
fn later(pc: &piney_world::town::pc::RtownPc) -> String {
    if !pc.volume.after_inf() {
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

fn pcs_command(req: PcReq, archive: &Arc<Archive>, iso: &mut Iso, pcs: &mut Pcs) {
    use piney_world::chara::navi::{Navi, NaviMap};
    use piney_world::town::pc;
    let volume = iso.volume().unwrap();
    if pcs.town01.is_none() {
        pcs.town01 = Some(SceneFile::read(archive, "town01").unwrap());
        pcs.models = Some(HitModel::read(volume, pcs.town01.as_ref().unwrap()).unwrap());
        pcs.data = Some(kite_run::data(iso));
        pcs.body = Some(kite_run::body(archive));
    }
    let town01 = pcs.town01.as_ref().unwrap();
    let pool_of =
        |p: Option<[u32; 2]>| p.map_or_else(pc::Pool::default, |[server, done]| pc_pool(volume, server, done));
    match req {
        PcReq::Pcsel { count, regist, pool } => {
            let mut mt = piney_battle::rand::init_rand(count, &mut 0);
            let rows = pc::register_random_npc(&mut mt, regist, &pool_of(pool));
            let next = piney_battle::rand::Rng::rand(&mut mt);
            println!("{{\"rows\": {}, \"next\": {}}}", list(&rows.map(|r| i32::from(r) as u32)), next as u32);
        }
        // `pcreload COUNT REGIST SERVER DONE NUM ID0..ID4 BOOT0..BOOT4 (TYPE
        // CODE PARAM)x16`: a Root Town's stream reload from ccInitRand(COUNT)
        // (`World::reload_file_list`'s NPC part): registNpcNum, the registry,
        // the walking PCs drawn and the next ccRand.
        PcReq::Pcreload(q) => {
            let mut mt = piney_battle::rand::init_rand(q.count, &mut 0);
            let mut regist = q.regist;
            let pool = pc_pool(volume, q.server, q.done);
            let mut spcs = piney_world::chara::party::Spcs::new_game();
            for (k, r) in spcs.registry.iter_mut().enumerate().take(5) {
                (r.id, r.boot_param) = (q.ids[k], q.boots[k]);
            }
            spcs.registry_num = q.num;
            let entries = q.entries.map(|[ty, code, param]| [ty, code, 0, param]);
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
        PcReq::Pcreserve { regist, registry, types } => {
            let mut mng = piney_event::vm::EventMng { regist_npc_num: regist, ..Default::default() };
            for (e, ty) in mng.entries.iter_mut().zip(types) {
                e[0] = ty;
            }
            let reserved = mng.register_npcs() + registry;
            println!("{{\"reserved\": {}}}", reserved as u32);
        }
        PcReq::Pcroute([sx, sy, sz], [gx, gy, gz]) => {
            let map = NaviMap::read(volume, 0, town01).unwrap();
            let mut hits = Hits::new(volume, pcs.models.clone().unwrap());
            let (s, g) = ([sx, sy, sz, ee::ONE], [gx, gy, gz, ee::ONE]);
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
        PcReq::Pcstart { count, reserved, begin, manual, pool } => {
            let start = begin.start(0);
            let pos = start.pos;
            let mut hits = Hits::new(volume, pcs.models.clone().unwrap());
            let mut kite = KiteRun::new(pcs.data.as_ref().unwrap(), pcs.body.as_ref().unwrap(), &mut hits, &start);
            kite.set_manual(manual.unwrap_or(false));
            let pool = pool_of(pool);
            let mut cc = piney_battle::rand::init_rand(count, &mut 0);
            let mut cx = NpcCast { archive, hits: &mut hits, town: 0, player: pos };
            let (town, list_) = pc::enter(&mut cx, volume, town01, &mut cc, reserved, &pool).unwrap();
            let r = PcRun { hits, kite, cc, town, pcs: list_, kite_char: 0, save: Default::default() };
            println!("{{{}}}", pcs_json(&r.town, &r.cc, &r.pcs));
            pcs.run = Some(r);
        }
        PcReq::Pchit(q) => {
            let mut hits = Hits::new(volume, pcs.models.clone().unwrap());
            for (k, b) in q.bodies.0.iter().enumerate() {
                let [x, y, z] = b.pos;
                let mut b = hit::Body {
                    pos: [x, y, z, ee::ONE],
                    radius: b.radius,
                    kind: b.kind,
                    id: 1 + k as u32,
                    ..hit::Body::default()
                };
                hits.hit_enable(&mut b);
            }
            let mut body = kite_body();
            Bodies::hit_switch(&mut hits, 0, &mut body, true);
            let [x, y, z] = q.pos;
            let [mx, my] = q.mv;
            let mut mv = [mx, my, 0, ee::ONE];
            let kite = Mover { width: q.a, now_speed: q.b, run: q.c, manual: q.manual, ..standing([x, y, z, ee::ONE]) };
            let r = kite.check(&mut hits, volume, &mut body, &mut mv);
            println!(
                "{{\"r\": {r}, \"move\": {}, \"hitpos\": {}, \"offset\": {}, \"chartype\": {}}}",
                list(&mv),
                list(&body.pos),
                list(&body.offset),
                hits.char_type
            );
        }
        PcReq::Pcpos(k, pos) => {
            let r = pcs.run.as_mut().unwrap();
            r.pcs[k].core.ch.pos = pos;
            println!("{{}}");
        }
        PcReq::Pcinfl(k, v) => {
            let r = pcs.run.as_mut().unwrap();
            r.pcs[k].influence(v, &mut r.town);
            println!("{{}}");
        }
        PcReq::Pcadd(code, kind) => {
            let r = pcs.run.as_mut().unwrap();
            let row = piney_world::chara::npc::NpcRow::of(volume, code).unwrap();
            let model = pc::load_model(archive, &mut pc::Files::new(), &r.town.tables, &row).unwrap();
            let pos = r.kite.pos();
            let pc = pc::RtownPc::place(&mut r.town, &row, &model, kind, pos, &mut r.hits, &mut r.cc).unwrap();
            r.pcs.push(pc);
            println!("{{{}}}", pcs_json(&r.town, &r.cc, &r.pcs));
        }
        PcReq::Pcsearch(code, stage) => {
            let r = pcs.run.as_mut().unwrap();
            let row = piney_world::chara::npc::NpcRow::of(volume, code as usize).unwrap();
            let set_up = pc::Search::set_up(&r.town, town01, code, stage).unwrap();
            let model = pc::load_model(archive, &mut pc::Files::new(), &r.town.tables, &row).unwrap();
            let (pos, origin) = (r.kite.pos(), pc::Origin::Search(set_up));
            let pc = pc::RtownPc::place_as(&mut r.town, &row, &model, origin, pos, &mut r.hits, &mut r.cc).unwrap();
            r.pcs.push(pc);
            println!("{{{}}}", pcs_json(&r.town, &r.cc, &r.pcs));
        }
        PcReq::Pcsearchat(no, code, stage) => {
            // The SEARCH set-up alone in town TOWN, Kite at (0, 0, 0, 0).
            let mut town = piney_world::town::Town::open(archive, volume, no, false).unwrap();
            let mut t = pc::TownPcs::new(volume, no, &town.core.file).unwrap();
            let mut cc = piney_battle::rand::init_rand(0, &mut 0);
            let set_up = pc::Search::set_up(&t, &town.core.file, code, stage).unwrap();
            let row = piney_world::chara::npc::NpcRow::of(volume, code as usize).unwrap();
            let model = pc::load_model(archive, &mut pc::Files::new(), &t.tables, &row).unwrap();
            let origin = pc::Origin::Search(set_up);
            let pc = pc::RtownPc::place_as(&mut t, &row, &model, origin, [0; 4], &mut town.core.hits, &mut cc).unwrap();
            println!("{{{}}}", pcs_json(&t, &cc, &[pc]));
        }
        PcReq::Pcrace(hold) => {
            pcs.run.as_mut().unwrap().town.race_hold = hold;
            println!("{{}}");
        }
        PcReq::Pcstatus(i, v) => {
            pcs.run.as_mut().unwrap().save.set_event_status(i, v);
            println!("{{}}");
        }
        PcReq::Pcev(k, kind, a, b, c) => {
            use piney_event::host::NpcCommand;
            let r = pcs.run.as_mut().unwrap();
            let pc = &mut r.pcs[k];
            let npc = pc.core.row.id;
            let cmd = match kind {
                0 => NpcCommand::Act { npc, param: a },
                1 => NpcCommand::WalkPos { npc, x: a, y: b, z: c },
                2 => NpcCommand::WalkDir { npc, rot: a, dist: b },
                _ => NpcCommand::Turn { npc, dirc: a, chg: b },
            };
            println!("{{\"ok\": {}}}", u8::from(pc.command(&cmd, None, None)));
        }
        PcReq::Pcpad(p) => {
            use piney_world::systems::npcs::NpcCtx;
            let r = pcs.run.as_mut().unwrap();
            r.kite.frame(pad(p), &mut r.hits);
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
    }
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
fn party_probe(volume: piney_data::volume::Volume, q: &Party) -> String {
    use piney_world::chara::party::{Registry, SpcChars, Spcs};
    use piney_world::combat::spc::SpcRec;
    let mut s = Spcs::new_game();
    s.registry = q.registry.map(|(id, party_flag)| Registry { id, party_flag, boot_param: 0 });
    let mc = q.member_char;
    s.member_id = q.member_id;
    s.num = q.num;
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
    let rec = |pf: i8, recall: bool| SpcRec {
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
        party_flag: pf,
        act: 0,
        act_old: 0,
        anm_flag: 0,
        act_cnt: 0,
        transfer_lag: 0,
        cloak: 0,
        hit: hit::Body::default(),
        listed: false,
    };
    let recs = q.recs.iter().map(|&(built, pf, recall)| built.then(|| rec(pf, recall))).collect();
    let mut chars = Chars { ids: std::array::from_fn(|k| s.registry[k].id), recs };
    let mut ret = Vec::new();
    for &(op, arg) in &q.calls.0 {
        match op {
            1 => ret.push(s.add_member(volume, arg, &mut chars)),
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
fn gate_probe(q: &Gho, volume: piney_data::volume::Volume) -> String {
    use piney_world::combat::gate_out::{GateState, GhoCam, Kite, Marker, gate_hacking_out};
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
    let mut g = GateState { cnt: q.cnt, k224: q.k224, arms_t: q.arms_t, arms_disp: q.arms_disp, flag: q.flag };
    let (mut prog, mut speed_rate, mut camera_flag, mut flags, mut act) =
        (q.prog, q.speed_rate, q.camera_flag, q.flags, q.act);
    let (mut pos, mut pos_cam, mut pos_view) = (q.pos, q.pos_cam, q.pos_view);
    let mut camera = Camera::new(volume, [0; 4], [0; 4], 3, Scheme::new(0));
    // The volume's sqrtf (OUT and QUA truncate).
    camera.list.change(CamId::from_raw(q.cam_id).expect("camID 0-3"));
    for (n, row) in [CamId::Field, CamId::Event].into_iter().zip(&q.cams) {
        let c = camera.list.cam_mut(n);
        (c.pos, c.view, c.rot, c.dist, c.deg) = (row.pos, row.view, row.rot, row.dist, row.deg);
    }
    let mut cam = Scripted { set: q.set, ended: false, markers: [[0; 4]; 3] };
    let mut out = Vec::new();
    let v = |v: V4| format!("[{}, {}, {}, {}]", v[0], v[1], v[2], v[3]);
    for f in &q.frames.0 {
        cam.ended = f.ended;
        if f.act != 0xffff_ffff {
            act = f.act as i32 as i16;
        }
        cam.markers = f.markers.map(|[x, y, z]| [x, y, z, ee::ONE]);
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
