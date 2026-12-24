//! Answers `tools/test_evarea_rs.py` (`story_map_probe ISO < requests`): area
//! 15's story map as `EVENTAREA02` builds and draws it (`piney_world::story_map::holy_ground`),
//! its collision, the door, the lens flare, and Kite and the camera walking
//! it; and the boss arena (`EVENTAREAB0`, `piney_world::story_map::boss_arena`). One JSON
//! line a request. Requests: `new`, `block`, `enter`, `revroot`, `charpos`,
//! `draw`, `land`, `start`, `pad`, `arena`, `arenadraw`, `arenaswitch`;
//! numbers hex, floats their bits, the fields the harness's.

use std::io::BufRead;
use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::dungeon::Rng;
use piney_data::iso::Iso;
use piney_data::statics::DrawPass;
use piney_world::camera::{Cam, CamList};
use piney_world::draw::Fogging;
use piney_world::ee::{self, V4};
use piney_world::hit;
use piney_world::story_map::boss_arena::FIREFLIES;
use piney_world::story_map::holy_ground::{self, HOLY_GROUND};
use piney_world::story_map::{Enter, MapEnv, StoryArea, StoryMapDef};
use piney_world::systems::anim::Anim;
use piney_world::systems::fireflies::Fireflies2;
use piney_world::systems::scrolls::Scrolls;
use piney_world::systems::sky::Sky;
use piney_world::systems::statics::{StaticModels, StaticObjects};
use piney_world::systems::{Carried, MapView, NO_SCREEN};
use piney_world::systems::{Drawn, Kind, Piece, Request};

#[path = "common/kite_run.rs"]
mod kite_run;
#[path = "common/pad.rs"]
mod pad;
use kite_run::{Begin, KiteRun};
use pad::Pad;
use piney_probe::Command;

#[derive(Command)]
#[command(hex)]
enum Req {
    New,
    Block(i32),
    Enter(i32),
    /// `arena AREA SEED`.
    Arena(i32, u32),
    /// The player's x y z.
    Arenadraw([u32; 3]),
    Arenaswitch,
    Revroot,
    Charpos,
    Draw {
        eye: V4,
        player: [u32; 3],
        puppet: bool,
        view: V4,
        rot: V4,
    },
    Land([u32; 3]),
    Start(Begin),
    Pad(Pad),
}

fn list<T: std::fmt::Display>(v: impl IntoIterator<Item = T>) -> String {
    format!("[{}]", v.into_iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

fn mat(m: &[[u32; 4]; 4]) -> String {
    list(m.iter().flatten().copied())
}

fn pass(p: DrawPass) -> u32 {
    match p {
        DrawPass::Other => 0,
        DrawPass::Floor => 1,
        DrawPass::Obj => 2,
        DrawPass::Obj2 => 3,
    }
}

/// `EVENTAREA02`'s `bg[0..4]` by block: the slots the harness numbers.
const SLOTS: [[&str; 5]; 2] =
    [["CMP_se1_2cl2_1", "CMP_se1_2cl1_1", "CMP_se1_2wa1_1", "CMP_se1_2bg1_1", ""], ["CMP_se1_2bg1_2", "", "", "", ""]];

/// The map `GO(1)` makes for `field`, `fieldrand` seeded `seed`, and
/// `fieldrand` as its build left it.
fn make(archive: &Arc<Archive>, volume: piney_data::volume::Volume, field: i32, seed: u32) -> (StoryArea, Rng) {
    let def = StoryMapDef::of(field, volume).unwrap();
    let save = piney_data::save::SaveData::default();
    let mut cc = piney_battle::rand::Genrand::default();
    let mut rng = Rng::new(seed);
    let mut env = MapEnv {
        archive,
        volume,
        field,
        area_prev: 1,
        field_prev: -1,
        server: 0,
        save: &save,
        event_start: [0, 0, 0, ee::ONE],
        field_rand: &mut rng,
        def_se: 0,
        kept: &mut None,
        cc: &mut cc,
    };
    let a = StoryArea::new(def, &mut env).unwrap();
    (a, rng)
}

/// The block's light group's objects, by name, those the file has.
fn lights(a: &StoryArea) -> String {
    let block = &a.def.blocks[a.block.max(0) as usize];
    let file = &a.core.file;
    let names = block.lights.map_or(&[][..], |l| l.table).iter().map(|n| match a.def.stage {
        Some(from) => n.replace(from, &file.stem),
        None => n.to_string(),
    });
    list(names.filter(|n| file.ccs.find_object(n).is_some()).map(|n| format!("\"{n}\"")))
}

fn fog_of(a: &StoryArea) -> String {
    let f = a.def.blocks[a.block.max(0) as usize].fog.unwrap();
    format!(
        "[{}, {}, {}, {}, {}]",
        f.near.to_bits(),
        f.far.to_bits(),
        f.near_rate.to_bits(),
        f.far_rate.to_bits(),
        u32::from(f.colour[0]) | u32::from(f.colour[1]) << 8 | u32::from(f.colour[2]) << 16
    )
}

fn models_of(a: &StoryArea) -> String {
    let Some(models) = a.systems().get::<StaticModels>() else { return list(Vec::<String>::new()) };
    let name = |o: u32| format!("\"{}\"", models.file().ccs.object_name(o).unwrap_or("?"));
    list(models.iter().map(|m| format!("[{}, {}, {}, {}]", m.row, pass(m.pass), name(m.model), list(m.pos))))
}

fn tex(a: &StoryArea) -> String {
    let s = a.systems().get::<Scrolls>().unwrap();
    list((0..s.v.len() / 2).map(|k| list([s.uv(2 * k), s.uv(2 * k + 1)])))
}

/// The map's state as the test compares it.
fn state(a: &StoryArea) -> String {
    let name = |o: u32| format!("\"{}\"", a.core.file.ccs.object_name(o).unwrap_or("?"));
    let objects = list(a.systems().get::<StaticObjects>().into_iter().flat_map(|o| o.iter()).map(|o| {
        format!(
            "[{}, {}, {}, {}, {}, {}]",
            o.row,
            name(a.core.file.anims[o.play.anim].object),
            mat(&o.root),
            list(o.pos),
            o.clip,
            o.play.time
        )
    }));
    let sky = a.systems().get::<Sky>();
    let drawn = |n: &str| sky.is_some_and(|s| (0..8).any(|k| s.made(k) && s.name(k) == n));
    let bg = list(
        SLOTS[usize::from(a.block != 0)]
            .iter()
            .map(|&n| if !n.is_empty() && drawn(n) { format!("\"{n}\"") } else { "null".to_string() }),
    );
    let hits = list(a.core.hits.models.iter().map(|h| name(h.object)));
    let rev = a.systems().get::<Anim>().map_or(-1, |r| r.play.time as i64);
    format!(
        "{{\"block\": {}, \"models\": {}, \"objects\": {objects}, \"bg\": {bg}, \"lights\": {}, \"fog\": {}, \"start\": {}, \"hits\": {hits}, \"rev\": {rev}, \"tex\": {}}}",
        a.block,
        models_of(a),
        lights(a),
        fog_of(a),
        list(a.core.start),
        tex(a),
    )
}

/// The arena's state as the test compares it.
fn arena_state(a: &StoryArea) -> String {
    let name = |o: u32| format!("\"{}\"", a.core.file.ccs.object_name(o).unwrap_or("?"));
    let sky = a.systems().get::<Sky>().unwrap();
    let stem = &a.core.file.stem;
    let bg = list((0..3).map(|k| format!("\"{}\"", sky.name(k).replace("se1_5", stem))));
    let hits = list(a.core.hits.models.iter().map(|h| name(h.object)));
    format!(
        "{{\"models\": {}, \"bg\": {bg}, \"lights\": {}, \"fog\": {}, \"start\": {}, \"hits\": {hits}}}",
        models_of(a),
        lights(a),
        fog_of(a),
        list(a.core.start)
    )
}

/// The last step's pieces with their draws.
fn pieces(a: &StoryArea) -> Vec<(Kind, Piece, Option<i16>, bool)> {
    let rows = a.rows();
    let mut reqs = a.requests(&rows).into_iter();
    let mut out = Vec::new();
    for d in a.frame() {
        let Drawn::Piece(kind, piece) = *d else { continue };
        let (layer, fog) = match reqs.next() {
            Some(Request::Models { layer, fog, .. }) => (Some(layer), !matches!(fog, Fogging::None)),
            Some(Request::Anim { layer, fog, .. } | Request::Pieces { layer, fog, .. }) => {
                (Some(layer), !matches!(fog, Fogging::None))
            }
            Some(Request::Sprite(s)) => (Some(s.layer), s.state.fog),
            Some(Request::Posed { layer, .. } | Request::Masks { layer, .. }) => (Some(layer), false),
            None => (None, false),
        };
        out.push((kind, piece, layer, fog));
    }
    out
}

fn main() {
    let iso_path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
    let mut iso = Iso::open(&iso_path).unwrap();
    let volume = iso.volume().unwrap();
    let archive = Arc::new(Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let (data, body) = (kite_run::data(&mut iso), kite_run::body(&archive));
    // Each map with its own fieldrand, as each case seeds it.
    let mut area: Option<StoryArea> = None;
    let mut arena: Option<StoryArea> = None;
    let (mut area_rng, mut arena_rng) = (Rng::POWER_ON, Rng::POWER_ON);
    let (mut area_kept, mut arena_kept) = (piney_desktop::SaveState::fresh(), piney_desktop::SaveState::fresh());
    let mut run: Option<KiteRun> = None;
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        match Req::parse(&line).unwrap_or_else(|e| panic!("bad request {line}: {e}")) {
            Req::New => {
                let (a, rng) = make(&archive, volume, holy_ground::AREA, 0);
                area_rng = rng;
                area_kept = piney_desktop::SaveState::fresh();
                assert!(a.def == &HOLY_GROUND);
                println!("{}", state(&a));
                area = Some(a);
            }
            Req::Block(b) => {
                let a = area.as_mut().unwrap();
                a.change_block(b, 1, &mut area_rng).unwrap();
                println!("{}", state(a));
            }
            Req::Enter(door) => {
                let a = area.as_mut().unwrap();
                let Enter::Block(to) = a.enter(door, 1, &mut area_rng).unwrap() else { panic!("no door") };
                println!("{{\"to\": {to}, \"state\": {}}}", state(a));
            }
            Req::Arena(ar, seed) => {
                let (a, rng) = make(&archive, volume, ar, seed);
                arena_rng = rng;
                arena_kept = piney_desktop::SaveState::fresh();
                assert_eq!(a.systems().get::<Fireflies2>().unwrap().fireflies.len(), FIREFLIES);
                println!("{}", arena_state(&a));
                arena = Some(a);
            }
            Req::Arenadraw([x, y, z]) => {
                let a = arena.as_mut().unwrap();
                let cams = CamList::default();
                let v = MapView { player: [x, y, z, ee::ONE], ..MapView::new(&cams, &NO_SCREEN) };
                a.step(&v, true, None, &mut Carried::with_rng(&mut arena_rng, &mut arena_kept));
                let mut last = false;
                let mut out = Vec::new();
                for (kind, piece, layer, _) in pieces(a) {
                    let layer = layer.unwrap_or(0);
                    out.push(match (kind, piece) {
                        (Kind::Sky, Piece::Clump(k)) => format!("[\"bg\", {k}, {layer}]"),
                        (Kind::Models, Piece::Model(k) | Piece::ModelOn(k, _)) => format!("[\"model\", {k}, {layer}]"),
                        (Kind::Firefly2, Piece::Fly(d)) => {
                            let (pos, pattern, tr, scale) = (list(d.pos), d.pattern, d.transparency, d.scale);
                            format!("[\"eff\", {pos}, {pattern}, {tr}, {scale}, {layer}]")
                        }
                        // The clip is one ccAnm::Draw, whatever its pieces.
                        (Kind::LastStage, Piece::Item(_)) if last => continue,
                        (Kind::LastStage, Piece::Item(_)) => {
                            last = true;
                            format!("[\"last_anm\", {layer}]")
                        }
                        (Kind::LastStage, _) => format!("[\"last_clump\", {layer}]"),
                        (k, p) => format!("[\"{k:?} {p:?}\"]"),
                    });
                }
                let models = a.systems().get::<StaticModels>();
                let bob = list(models.into_iter().flat_map(|m| m.iter()).skip(6).take(3).map(|m| list(m.pos)));
                // 0 where the clouds stand still (the Japanese Vol. 1).
                let v = a.systems().get::<Scrolls>().map_or(0, |s| ee::vftoi12(s.before[0]));
                println!("{{\"pieces\": {}, \"bob\": {bob}, \"v\": {v}, \"seed\": {}}}", list(out), arena_rng.seed);
            }
            Req::Arenaswitch => {
                arena.as_mut().unwrap().signal(piney_world::systems::Signal::SwitchLayer, &mut arena_rng);
                println!("{{}}");
            }
            Req::Revroot => {
                println!("{}", mat(&piney_data::vu0::pos_rot_zyx(holy_ground::REV_POS, holy_ground::REV_ROT)))
            }
            Req::Charpos => {
                let a = area.as_ref().unwrap();
                let (p, dirc, m) = a.start_positions();
                let members = list(m.iter().map(|v| list([v[0], v[1], v[2], dirc])));
                println!("[{}, {}, {}, {dirc}, {members}]", p[0], p[1], p[2]);
            }
            Req::Draw { eye, player: [x, y, z], puppet, view, rot } => {
                let a = area.as_mut().unwrap();
                let player = [x, y, z, ee::ONE];
                let cams = CamList::new(volume, Cam { pos: eye, view, rot, ..Cam::default() });
                let v = MapView { player, puppet_show: puppet, ..MapView::new(&cams, &NO_SCREEN) };
                a.step(&v, true, None, &mut Carried::with_rng(&mut area_rng, &mut area_kept));
                let sky = a.systems().get::<Sky>();
                let objects = a.systems().get::<StaticObjects>();
                let anim = a.systems().get::<Anim>();
                let slot = |k: usize| {
                    let name = sky.map_or("", |s| s.name(k));
                    SLOTS[usize::from(a.block != 0)].iter().position(|&n| n == name).unwrap_or(k)
                };
                let out = list(pieces(a).into_iter().map(|(kind, piece, layer, fog)| {
                    let layer = layer.unwrap_or(0);
                    match (kind, piece) {
                        (Kind::Sky, Piece::Clump(k)) => format!("[\"bg\", {}, {layer}]", slot(k)),
                        (Kind::Models, Piece::Model(k) | Piece::ModelNoFog(k)) => {
                            format!("[\"model\", {k}, {layer}, {}]", u8::from(fog))
                        }
                        (Kind::Objects, Piece::Object(k)) => {
                            let time = objects.and_then(|o| o.object(k)).map_or(0, |o| o.0);
                            format!("[\"obj\", {k}, {layer}, {time}]")
                        }
                        (Kind::Anim, _) => format!("[\"rev\", {layer}, {}]", anim.map_or(0, |r| r.play.time)),
                        (Kind::LensFlare, Piece::Sprite { k, pos, .. }) => {
                            format!("[\"flare\", {k}, {layer}, {}]", list(pos))
                        }
                        (k, p) => format!("[\"{k:?} {p:?}\"]"),
                    }
                }));
                println!("{{\"pieces\": {out}, \"tex\": {}}}", tex(a));
            }
            Req::Land([x, y, z]) => {
                let a = area.as_mut().unwrap();
                let z = a.core.hits.land([x, y, z, ee::ONE], hit::LAND_MASK);
                let h = &a.core.hits;
                println!(
                    "{{\"z\": {z}, \"num\": {}, \"att\": {}, \"cp\": {}, \"attribute\": {}}}",
                    h.num,
                    h.nearest.att,
                    list(h.nearest.cp),
                    h.attribute()
                );
            }
            Req::Start(begin) => {
                let a = area.as_mut().unwrap();
                // A story map's Kite (game.area 1: GO(1)), arriving.
                let start = begin.start(1);
                let pos = start.pos;
                a.core.hits.center = [pos[0], pos[1]];
                a.core.hits.chars.clear();
                run = Some(KiteRun::new(&data, &body, &mut a.core.hits, &start));
                println!("{{}}");
            }
            Req::Pad(Pad(pad)) => {
                let a = area.as_mut().unwrap();
                let r = run.as_mut().unwrap();
                r.frame(pad, &mut a.core.hits);
                let extra = [
                    ("enter", kite_run::b(r.enter)),
                    ("center", list(a.core.hits.center)),
                    ("qualified", kite_run::b(r.qualified)),
                ];
                println!("{}", r.json(&extra));
            }
        }
    }
}
