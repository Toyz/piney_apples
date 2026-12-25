//! Answers `tools/test_field_rt.py` (`field_probe ISO < requests`): a field as
//! `WORLD_MAN::GO(1)` builds it (`piney_world::field::area`), its collision,
//! its object passes and Kite and the camera walking it, one JSON line a
//! request. Requests: `new`, `charpos`, `dgpos`, `place`, `clear`, `land`,
//! `hitcheck`, `step`, `start`, `pad`; numbers hex, floats their bits, the
//! fields the harness's.

use std::io::BufRead;
use std::sync::Arc;

use piney_battle::party::collide::Mover;
use piney_battle::world::CharHit;
use piney_data::archive::Archive;
use piney_data::field;
use piney_data::iso::Iso;
use piney_world::area::Corruption;
use piney_world::ee::{self, V4};
use piney_world::field::area::FieldArea;
use piney_world::hit;

#[path = "common/kite_run.rs"]
mod kite_run;
#[path = "common/pad.rs"]
mod pad;
use kite_run::{Begin, KiteRun, kite_body, standing};
use pad::Pad;
use piney_probe::Command;

#[derive(Command)]
#[command(hex)]
enum Req {
    New {
        seed: u32,
        field_type: u32,
        weather: u32,
        ground: u32,
        object: u32,
        event: i32,
    },
    /// `charpos EVENTAREA TYPE START[3] DUNGEON[3]`.
    Charpos {
        event_area: i32,
        field_type: u32,
        start: [u32; 3],
        dungeon: [u32; 3],
    },
    Dgpos([u32; 3], u32),
    Place(usize),
    Clear,
    Land([u32; 3]),
    /// `hitcheck POS[3] MOVE[2] MASK ON`.
    Hitcheck {
        pos: [u32; 3],
        mv: [u32; 2],
        mask: u32,
        on: bool,
    },
    Step([u32; 3]),
    Start(Begin),
    Pad(Pad),
}

fn list<T: std::fmt::Display>(v: impl IntoIterator<Item = T>) -> String {
    format!("[{}]", v.into_iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

/// The hit list: each hit's index and its matrix's translation.
fn hit_list(f: &FieldArea) -> String {
    list(f.list.iter().map(|&h| {
        let t = f.model_hits[h].rm[3];
        format!("[{h}, {}]", list(t))
    }))
}

fn main() {
    let iso_path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
    let mut iso = Iso::open(&iso_path).unwrap();
    let archive = Arc::new(Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    // The disc's own code: Outbreak's and Quarantine's square roots are
    // `sqrt.s` (worklog 474 found the same in story_map_probe).
    let volume = iso.volume().unwrap();
    let (data, body) = (kite_run::data(&mut iso), kite_run::body(&archive));
    let mut area: Option<FieldArea> = None;
    let mut run: Option<KiteRun> = None;
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        match Req::parse(&line).unwrap_or_else(|e| panic!("bad request {line}: {e}")) {
            Req::New { seed, field_type, weather, ground, object, event } => {
                let params = field::Params {
                    seed,
                    field_type,
                    weather,
                    ground,
                    object,
                    event,
                    protect: false,
                    skip_init: false,
                };
                let mut rng = piney_data::dungeon::Rng::POWER_ON;
                let f = FieldArea::with_world(&archive, volume, params, Corruption::NONE, 0, None, &mut rng).unwrap();
                let objects = list(f.objects.iter().map(|o| {
                    format!(
                        "[{}, {}, {}, {}, {}, {}, {}]",
                        o.kind.number(),
                        u8::from(o.two),
                        o.chip[0],
                        o.chip[1],
                        list(o.wp),
                        u8::from(o.play.is_some()),
                        list(o.hits.iter().copied())
                    )
                }));
                let hits = list(f.model_hits.iter().map(|h| format!("[{}, {}]", h.object, h.parent)));
                println!(
                    "{{\"objects\": {objects}, \"hits\": {hits}, \"map\": {}, \"check3\": {}, \"def_se\": {}, \"list\": {}}}",
                    list(f.field.map.iter().copied()),
                    list(f.field.check3.iter().copied()),
                    f.core.hits.def_se,
                    hit_list(&f)
                );
                area = Some(f);
            }
            Req::Charpos { event_area, field_type, start: [sx, sy, sz], dungeon: [dx, dy, dz] } => {
                let start = [sx, sy, sz, ee::ONE];
                let dungeon = [dx, dy, dz, ee::ONE];
                let back = piney_world::field::def::FieldDef::of(field_type).expect("a field type").back;
                let (p, rot) = piney_world::field::area::field_start(event_area, &back, start, Some(dungeon));
                let m = piney_world::area::map::party_starts(1, p, rot);
                let members = list(m.iter().map(|v| list([v[0], v[1], v[2], rot])));
                println!("[{}, {}, {}, {rot}, {members}]", p[0], p[1], p[2]);
            }
            Req::Dgpos([x, y, z], dirc) => {
                let m = piney_world::area::map::party_starts(2, [x, y, z, ee::ONE], dirc);
                println!("{}", list(m.iter().map(|v| list([v[0], v[1], v[2], dirc]))));
            }
            Req::Place(k) => {
                let f = area.as_mut().unwrap();
                f.place(k);
                println!("{{\"list\": {}}}", hit_list(f));
            }
            Req::Clear => {
                let f = area.as_mut().unwrap();
                f.list.clear();
                f.core.hits.models.clear();
                println!("{{}}");
            }
            Req::Land([x, y, z]) => {
                let f = area.as_mut().unwrap();
                let z = f.core.hits.land([x, y, z, ee::ONE], hit::LAND_MASK);
                let h = &f.core.hits;
                println!(
                    "{{\"z\": {z}, \"num\": {}, \"att\": {}, \"cp\": {}, \"attribute\": {}}}",
                    h.num,
                    h.nearest.att,
                    list(h.nearest.cp),
                    h.attribute()
                );
            }
            Req::Hitcheck { pos: [x, y, z], mv: [mx, my], mask, on } => {
                let f = area.as_mut().unwrap();
                let pos: V4 = [x, y, z, ee::ONE];
                let mut out: V4 = [mx, my, 0, ee::ONE];
                let mut body = CharHit { pos, radius: 0x4234_0000, ..kite_body() };
                let kite = Mover { now_speed: mask, run: on, ..standing(pos) };
                let r = kite.check(&mut f.core.hits, volume, &mut body, &mut out);
                println!("{{\"r\": {r}, \"move\": {}}}", list(out));
            }
            Req::Step([x, y, z]) => {
                let f = area.as_mut().unwrap();
                let player: V4 = [x, y, z, ee::ONE];
                f.ofs = [player[0], player[1]];
                let drawn = f.step_objects(player);
                let objs = list(f.objects.iter().map(|o| {
                    format!(
                        "[{}, {}, {}, {}, {}]",
                        list(o.pos),
                        o.dist,
                        o.alpha,
                        u8::from(o.disp),
                        o.play.as_ref().map_or(0, |p| p.time)
                    )
                }));
                println!(
                    "{{\"objects\": {objs}, \"drawn\": {}, \"list\": {}}}",
                    list(drawn.iter().map(|d| d.0)),
                    hit_list(f)
                );
            }
            Req::Start(begin) => {
                let f = area.as_mut().unwrap();
                // A field's Kite (game.area 1), arriving.
                let start = begin.start(1);
                let pos = start.pos;
                f.set_center(pos[0], pos[1]);
                f.core.hits.center = [pos[0], pos[1]];
                run = Some(KiteRun::new(&data, &body, &mut f.core.hits, &start));
                println!("{{}}");
            }
            Req::Pad(Pad(pad)) => {
                let f = area.as_mut().unwrap();
                let r = run.as_mut().unwrap();
                r.frame(pad, &mut f.core.hits);
                f.ofs = f.core.hits.center;
                f.step_objects(r.pos());
                let extra = [
                    ("enter", kite_run::b(r.enter)),
                    ("center", list(f.core.hits.center)),
                    ("list", hit_list(f)),
                    ("qualified", kite_run::b(r.qualified)),
                ];
                println!("{}", r.json(&extra));
            }
        }
    }
}
