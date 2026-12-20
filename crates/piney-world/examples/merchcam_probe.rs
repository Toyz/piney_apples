//! Answers `tools/test_merchcam_rs.py`: the shop's camera
//! (`Camera::set_merchant`, `SetMerchantCamera`) and `changeCamera(1)` over
//! the camera and the battle's tasks (Kite), as `world_probe` runs them. One
//! request a line (numbers in hex), one JSON line back: `merchants` (Mac
//! Anu's as `ccSetMerchant(0)` places them), `start`, `frame`, `merchant`
//! (`set_merchant` on that character), `change N` and `getrot N S0..S3`.

use piney_world::camera::CamId;
use std::io::BufRead;
use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_world::camera::{self, Cam, Camera, MerchantView};
use piney_world::ee;
use piney_world::hit::{HitModel, Hits};

#[path = "common/kite_run.rs"]
mod kite_run;
#[path = "common/pad.rs"]
mod pad;
use kite_run::{Begin, KiteRun};
use pad::{Pad, pad};
use piney_probe::Command;
use piney_world::ee::V4;

#[derive(Command)]
#[command(hex)]
enum Req {
    Merchants,
    /// `start AREA X Y Z DIRCZ SCHEME MODE SEED`: Kite and the camera (in a
    /// town whatever AREA says).
    Start {
        _area: u32,
        begin: Begin,
    },
    Frame(Option<Pad>),
    Merchant {
        breeder: bool,
        server: i32,
        pos: V4,
        dirc: V4,
    },
    Change(i32),
    Getrot(i32, V4),
}

fn list(v: &[u32]) -> String {
    format!("[{}]", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

fn cam(c: &Cam) -> String {
    format!("{{\"pos\": {}, \"view\": {}, \"rot\": {}}}", list(&c.pos), list(&c.view), list(&c.rot))
}

fn cameras(c: &Camera) -> String {
    let m = |m: &[[u32; 4]; 4]| list(&m.iter().flatten().copied().collect::<Vec<_>>());
    format!(
        "{{\"cam_id\": {}, \"tcam\": {}, \"ecam\": {}, \"world_view\": {}, \"world_screen\": {}}}",
        c.list.id().raw(),
        cam(c.list.cam(CamId::Field)),
        cam(c.list.cam(CamId::Event)),
        m(&c.world_view),
        m(&c.world_screen)
    )
}

struct Run {
    hits: Hits,
    kite: KiteRun,
}

fn main() {
    let iso_path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
    let mut iso = Iso::open(&iso_path).unwrap();
    let archive = Arc::new(Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let volume = iso.volume().unwrap();
    let (data, body) = (kite_run::data(&mut iso), kite_run::body(&archive));
    let models = HitModel::read(volume, &piney_desktop::assets::SceneFile::read(&archive, "town01").unwrap()).unwrap();
    let mut run: Option<Run> = None;
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        match Req::parse(&line).unwrap_or_else(|e| panic!("bad request {line}: {e}")) {
            Req::Merchants => {
                let mut town = piney_world::town::Town::open(&archive, volume, 0, false).unwrap();
                let player = [0, 0x45af_0000, 0x4416_0000, ee::ONE];
                let t = &mut town;
                let list_ = piney_world::town::merchant::set_merchants(
                    &archive,
                    volume,
                    &t.core.file,
                    &mut Vec::new(),
                    &mut t.core.hits,
                    0,
                    player,
                    false,
                )
                .unwrap();
                let out: Vec<String> = list_
                    .iter()
                    .map(|m| {
                        format!(
                            "{{\"id\": {}, \"flags\": {}, \"pos\": {}, \"dirc\": {}}}",
                            m.core.code(),
                            m.core.row.flags,
                            list(&m.core.ch.pos),
                            list(&m.core.ch.dirc)
                        )
                    })
                    .collect();
                println!("[{}]", out.join(", "));
            }
            Req::Start { begin, .. } => {
                let mut hits = Hits::new(volume, models.clone());
                let start = begin.start(0);
                let kite = KiteRun::new(&data, &body, &mut hits, &start);
                run = Some(Run { hits, kite });
                println!("{{}}");
            }
            Req::Frame(p) => {
                let r = run.as_mut().unwrap();
                r.kite.frame(pad(p), &mut r.hits);
                println!("{}", cameras(&r.kite.camera));
            }
            Req::Merchant { breeder, server, pos, dirc } => {
                let r = run.as_mut().unwrap();
                let target = if breeder {
                    camera::breeder_view(volume, server).unwrap()
                } else {
                    MerchantView::Char { pos, dirc }
                };
                r.kite.camera.set_merchant(target);
                println!("{}", cameras(&r.kite.camera));
            }
            Req::Change(id) => {
                let r = run.as_mut().unwrap();
                r.kite.camera.list.change(CamId::from_raw(id).expect("camID 0-3"));
                println!("{}", cameras(&r.kite.camera));
            }
            Req::Getrot(id, v) => {
                let r = run.as_mut().unwrap();
                println!("{}", list(&r.kite.camera.list.get_rot(CamId::from_raw(id).expect("camID 0-3"), v)));
            }
        }
    }
}
