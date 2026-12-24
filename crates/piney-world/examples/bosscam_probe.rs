//! Answers `tools/test_bosscam_rs.py`: the boss camera (`piney_battle::boss::cam`,
//! `ccBossCam`) over the camera and the battle's tasks (Kite), as `merchcam_probe`
//! runs them. One request a line (numbers in hex), one JSON line back:
//! `start` (Kite and the camera), `frame` (one frame of the tasks), `boss`
//! (`BossCam::new`), `quake` (`QuakeCam`), `main` (`CamMain` toward the boss),
//! `sway` (`ZrotControlFlg` set), `mode` (`SetMode(mode, range)`), `note` (a
//! sound of Kite's) and `off` (`OffBossCamera`), each followed by the
//! cameras; `main` with the frame's sounds and their listeners.

use std::io::BufRead;
use std::sync::Arc;

use piney_battle::boss::cam::{BossCam, off_boss_camera};
use piney_battle::party::kite;
use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_world::camera::{Cam, Camera};
use piney_world::chara::char;
use piney_world::combat::Show;
use piney_world::hit::{HitModel, Hits};

#[path = "common/kite_run.rs"]
mod kite_run;
#[path = "common/pad.rs"]
mod pad;
use kite_run::{Begin, KiteRun};
use pad::{Pad, pad};
use piney_probe::Command;
use piney_world::ee::V4;

fn list(v: &[u32]) -> String {
    format!("[{}]", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

fn cam(c: &Cam) -> String {
    format!("{{\"pos\": {}, \"view\": {}, \"rot\": {}}}", list(&c.pos), list(&c.view), list(&c.rot))
}

fn cameras(c: &Camera) -> String {
    let m = |m: &[[u32; 4]; 4]| list(&m.iter().flatten().copied().collect::<Vec<_>>());
    format!(
        "{{\"cam_id\": {}, \"tcam\": {}, \"bcam\": {}, \"world_view\": {}, \"world_screen\": {}}}",
        c.list.id().raw(),
        cam(c.list.cam(piney_world::camera::CamId::Field)),
        cam(c.list.cam(piney_world::camera::CamId::Battle)),
        m(&c.world_view),
        m(&c.world_screen)
    )
}

/// Kite's sounds of the last frame as the show stream hands them on
/// (`piney_world::combat::heard`, the camera as it stands now before any
/// mark): param, his place, the listener's eye, view and type.
fn sounds(k: &KiteRun) -> String {
    let end = k.camera.list.ear();
    let v: Vec<String> = piney_world::combat::heard(&k.combat.shows, end)
        .filter_map(|(s, e)| match s {
            Show::Kite(i, kite::Out::Sound { param }) => Some(format!(
                "[{param}, {}, [{}, {}, {}]]",
                list(&k.combat.scene.chars[*i].pos),
                list(&e.pos),
                list(&e.view),
                e.kind
            )),
            _ => None,
        })
        .collect();
    format!("[{}]", v.join(", "))
}

fn boss_cam(b: &BossCam) -> String {
    format!(
        "{{\"init_lock\": {}, \"reset\": {}, \"view\": {}, \"pos\": {}, \"rot\": {}, \"move_transfer\": {}, \
         \"deg\": {}, \"mem_dirc_z\": {}, \"remit_rot_max\": {}, \"count\": {}, \"camera_type\": {}, \
         \"quake_flg\": {}, \"quake\": {}, \"zrot_cont\": {}, \"ex_lock\": {}}}",
        u8::from(b.init_lock),
        b.reset,
        list(&b.view),
        list(&b.pos),
        list(&b.rot),
        list(&b.move_transfer),
        b.deg,
        b.mem_dirc_z,
        b.remit_rot_max,
        b.count,
        b.camera_type,
        u8::from(b.quake_flg),
        list(&b.quake),
        b.zrot_cont,
        b.ex_lock
    )
}

#[derive(Command)]
#[command(hex)]
enum Req {
    /// `start AREA X Y Z DIRCZ SCHEME MODE SEED`: Kite and the camera (in a
    /// town whatever AREA says).
    Start {
        _area: u32,
        begin: Begin,
    },
    Frame(Option<Pad>),
    Boss(V4),
    Sway,
    Mode(i32, u32),
    Quake([u32; 3]),
    Main(V4, Option<Pad>),
    Note(u32),
    Off,
}

struct Run {
    hits: Hits,
    kite: KiteRun,
    boss: Option<BossCam>,
}

fn main() {
    let iso_path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
    let mut iso = Iso::open(&iso_path).unwrap();
    let volume = iso.volume().unwrap();
    let archive = Arc::new(Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let (data, body) = (kite_run::data(&mut iso), kite_run::body(&archive));
    let models = HitModel::read(volume, &piney_desktop::assets::SceneFile::read(&archive, "town01").unwrap()).unwrap();
    let mut run: Option<Run> = None;
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        match Req::parse(&line).unwrap_or_else(|e| panic!("bad request {line}: {e}")) {
            Req::Start { begin, .. } => {
                let mut hits = Hits::new(volume, models.clone());
                let start = begin.start(0);
                let kite = KiteRun::new(&data, &body, &mut hits, &start);
                run = Some(Run { hits, kite, boss: None });
                println!("{{}}");
            }
            Req::Frame(p) => {
                let r = run.as_mut().unwrap();
                r.kite.frame(pad(p), &mut r.hits);
                println!("{}", cameras(&r.kite.camera));
            }
            Req::Boss(transfer) => {
                let r = run.as_mut().unwrap();
                let at = r.kite.pos();
                let c = &mut r.kite.camera;
                let b = BossCam::new(&mut c.list, c.scheme, transfer, at);
                println!("{{\"boss\": {}, \"cameras\": {}}}", boss_cam(&b), cameras(&r.kite.camera));
                r.boss = Some(b);
            }
            Req::Sway => {
                run.as_mut().unwrap().boss.as_mut().unwrap().zrot_control = true;
                println!("{{}}");
            }
            Req::Mode(mode, range) => {
                let r = run.as_mut().unwrap();
                let b = r.boss.as_mut().unwrap();
                b.set_mode_range(mode, range, &mut r.kite.camera.list);
                println!("{{\"boss\": {}}}", boss_cam(b));
            }
            Req::Quake(v) => {
                let r = run.as_mut().unwrap();
                r.boss.as_mut().unwrap().quake(v);
                println!("{{}}");
            }
            Req::Main(boss, p) => {
                let r = run.as_mut().unwrap();
                let pad = pad(p);
                let at = r.kite.pos();
                let b = r.boss.as_mut().unwrap();
                let c = &mut r.kite.camera;
                let heading = b.heading(at, boss, |p| char::w2p(p, at));
                b.cam_main(&mut c.list, c.scheme, &pad, at, boss, heading);
                let (b, s) = (boss_cam(b), sounds(&r.kite));
                println!("{{\"boss\": {b}, \"cameras\": {}, \"sounds\": {s}}}", cameras(&r.kite.camera));
            }
            // A note's sound at Kite's Draw (ccPlayer::Main's, after its
            // CameraPosSet): `ccSeSetParamSPC(param, Kite)` in the frame's
            // show stream.
            Req::Note(param) => {
                let r = run.as_mut().unwrap();
                let k = r.kite.kite();
                r.kite.combat.shows.push(Show::Kite(k, kite::Out::Sound { param }));
                println!("{{}}");
            }
            Req::Off => {
                let r = run.as_mut().unwrap();
                off_boss_camera(&mut r.kite.camera.list);
                println!("{}", cameras(&r.kite.camera));
            }
        }
    }
}
