//! Answers `tools/test_sound3d_rs.py`: the positioned sound effects and the
//! animation notes' sounds ([`piney_audio::se3d`]) on the cases the harness
//! runs through the game's own code, one request a line and one answer line
//! back. Floats are bit patterns in hex, other numbers decimal; a camera is
//! `-` or `CX,CY,CZ,VX,VY,VZ,KIND`. The requests name the function: `vel`,
//! `pan`, `on`, `note`, `reset`, `loop`, `off`, `spc`, `pc`, `enemy`, `inu`,
//! `treset`, `tstart`, `tloop`; the answers are the bytes that reach port 0,
//! the loop slots, and for the notes the call they end in. The one
//! argument is the disc's `volumeNum` (1-4): its tables and its code.

use std::io::{BufRead, Write};

use piney_audio::driver::Driver;
use piney_audio::se3d::{self, Listener, NoteSe, V4};
use piney_data::sound::{self, Tables};
use piney_data::volume::Volume;
use piney_probe::{Arg, Command, Error, Radix, Words};

fn hex(s: &str) -> Option<u32> {
    u32::from_str_radix(s, 16).ok()
}

/// A camera: `-` none, or `CX,CY,CZ,VX,VY,VZ,KIND` (floats in hex).
struct Cam(Option<Listener>);

impl Arg for Cam {
    fn take(w: &mut Words<'_>, _: Radix) -> Result<Cam, Error> {
        let word = w.word("a camera")?;
        if word == "-" {
            return Ok(Cam(None));
        }
        let bad = || Error::Bad { what: "a camera", word: word.into() };
        let v: Vec<&str> = word.split(',').collect();
        let [cx, cy, cz, vx, vy, vz, kind] = v[..] else { return Err(bad()) };
        let f = |s| hex(s).ok_or_else(bad);
        Ok(Cam(Some(Listener {
            pos: [f(cx)?, f(cy)?, f(cz)?, 0],
            view: [f(vx)?, f(vy)?, f(vz)?, 0],
            kind: kind.parse().map_err(|_| bad())?,
        })))
    }
}

/// A place: three floats in hex, w 0.
struct Pos(V4);

impl Arg for Pos {
    fn take(w: &mut Words<'_>, _: Radix) -> Result<Pos, Error> {
        let [x, y, z] = w.arg(Radix::Hex)?;
        Ok(Pos([x, y, z, 0]))
    }
}

/// The harness's requests: a sound by its row, numbers in decimal.
#[derive(Command)]
enum Req {
    Vel {
        se: usize,
        cam: Cam,
        pos: Pos,
    },
    Pan {
        cam: Cam,
        pos: Pos,
    },
    On {
        se: usize,
        cam: Cam,
        pos: Pos,
    },
    Note {
        se: usize,
        note: i8,
        cam: Cam,
        pos: Pos,
    },
    Reset,
    Loop {
        se: usize,
        cam: Cam,
        pos: Pos,
    },
    Off {
        se: usize,
        id: i32,
    },
    Treset,
    Tstart,
    Tloop {
        cam: Cam,
        pos: Pos,
        #[command(hex)]
        rate: u32,
    },
    Spc {
        param: u32,
        id: i16,
        hit: u32,
        cam: Cam,
        pos: Pos,
    },
    Pc {
        param: u32,
        ccstype: i32,
        hit: u32,
        cam: Cam,
        pos: Pos,
    },
    Enemy {
        param: u32,
        category: i32,
        cam: Cam,
        pos: Pos,
    },
    Inu {
        param: u32,
        hit: u32,
        cam: Cam,
        pos: Pos,
    },
}

fn bytes(m: &[u8]) -> String {
    if m.is_empty() { "-".into() } else { m.iter().map(|b| format!("{b:02x}")).collect() }
}

fn ids(d: &Driver) -> String {
    d.loop_id.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}

fn play(d: &Driver, tables: &Tables, s: Option<NoteSe>, c: Option<&Listener>, pos: &V4) -> String {
    let Some(s) = s else { return "- - -".into() };
    let m = tables.se.get(s.code).map(|se| d.se_3d(se, c, pos, s.note)).unwrap_or_default();
    let note = s.note.map_or("-".into(), |k| k.to_string());
    format!("{} {} {}", s.code, note, bytes(&m))
}

fn main() {
    let volume =
        std::env::args().nth(1).and_then(|n| Volume::from_number(n.parse().ok()?)).expect("the disc's volumeNum, 1-4");
    let tables = sound::tables_of(volume);
    let mut d = Driver::new();
    d.volume = volume;
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    for line in std::io::stdin().lock().lines() {
        let answer = match Req::parse(&line.unwrap()).expect("a request") {
            Req::Vel { se, cam, pos } => se3d::calc_vel(d.volume, &tables.se[se], cam.0.as_ref(), &pos.0).to_string(),
            Req::Pan { cam, pos } => {
                let (p, c) = se3d::calc_pan(cam.0.as_ref(), &pos.0);
                format!("{p} {c}")
            }
            Req::On { se, cam, pos } => bytes(&d.se_3d(&tables.se[se], cam.0.as_ref(), &pos.0, None)),
            Req::Note { se, note, cam, pos } => bytes(&d.se_3d(&tables.se[se], cam.0.as_ref(), &pos.0, Some(note))),
            Req::Reset => {
                d.loop_id = [-1; 8];
                ids(&d)
            }
            Req::Loop { se, cam, pos } => {
                let (id, m) = d.se_3d_loop(&tables.se[se], cam.0.as_ref(), &pos.0);
                format!("{id} {} {}", bytes(&m), ids(&d))
            }
            Req::Off { se, id } => {
                let m = d.se_off_loop(&tables.se[se], id);
                format!("{} {}", bytes(&m), ids(&d))
            }
            Req::Treset => {
                d.loop_id = [-1; 8];
                d.tobj_loop = false;
                d.looptest = 0;
                ids(&d)
            }
            Req::Tstart => {
                let m = d.tobj_se_loop_start(&tables.se[se3d::TOBJ_SE]);
                format!("{} {} {} {}", bytes(&m), ids(&d), u8::from(d.tobj_loop), d.looptest)
            }
            Req::Tloop { cam, pos, rate } => {
                let c = cam.0.expect("tloop's camera");
                bytes(&d.tobj_se_loop(&tables.se[se3d::TOBJ_SE], &c, &pos.0, rate))
            }
            Req::Spc { param, id, hit, cam, pos } => {
                play(&d, tables, se3d::spc_note(volume, param, id, hit), cam.0.as_ref(), &pos.0)
            }
            Req::Pc { param, ccstype, hit, cam, pos } => {
                play(&d, tables, se3d::pc_note(volume, param, ccstype, hit), cam.0.as_ref(), &pos.0)
            }
            Req::Enemy { param, category, cam, pos } => {
                play(&d, tables, se3d::enemy_note(volume, param, category), cam.0.as_ref(), &pos.0)
            }
            Req::Inu { param, hit, cam, pos } => {
                play(&d, tables, se3d::inu_note(volume, param, hit), cam.0.as_ref(), &pos.0)
            }
        };
        writeln!(out, "{answer}").unwrap();
    }
}
