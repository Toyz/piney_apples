//! Answers `tools/test_race_rs.py`: runs `piney_world::grunty::race` (the Flag
//! Race, from Mutation on) on the states it is sent and prints one JSON line
//! per request (`race_probe ISO < requests`). The commands: `split T`,
//! `enter SERVER TIME ROW T0 R0 T1 R1 T2 R2` (main 0x0017a860 on the
//! town's three records), `hud RACE` (0x005fee10), `count TICK COUNT
//! RUNNING PHASE` (0x005fdd10's count), `cam ROT EYE DIST HEIGHT`
//! (0x005ff880) and `flag FLAG T` (0x005fce60 with the camera's fade `T`).

use std::io::{BufRead, Write};

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_data::save::SaveData;
use piney_probe::{Arg, Command};
use piney_world::ee::V4;
use piney_world::grunty::race::{self, Flag, FlagState, Race, RaceEvent, RaceFiles};

#[derive(Command)]
enum Req {
    Split(i16),
    /// `enter SERVER TIME ROW` and the town's three records, each a time
    /// and a row.
    Enter {
        server: i32,
        time: i16,
        row: i16,
        recs: [i16; 6],
    },
    Hud(Hud),
    Count {
        tick: i16,
        count: i16,
        running: bool,
        phase: i32,
    },
    Cam {
        rot: V4,
        eye: V4,
        dist: u32,
        height: u32,
    },
    Flag(Box<FlagReq>),
}

/// The race as `hud` is sent it.
#[derive(Arg)]
struct Hud {
    time: i16,
    splits: [i16; 3],
    digits: [i8; 4],
    taken: i8,
    order: [i8; 3],
    state: i8,
    running: bool,
}

/// A flag (its state 0 out, 1 taken, else hidden), the camera's fade, and
/// the race's taken count and order.
#[derive(Arg)]
struct FlagReq {
    n: usize,
    pos: V4,
    height: u32,
    state: i32,
    cnt: i32,
    alpha: u32,
    taken: bool,
    pl_dist: u32,
    set_transparency: u32,
    fade_flag: i16,
    fade_cnt: i16,
    fade: u32,
    race_taken: i8,
    order: [i8; 3],
}

fn list<T: std::fmt::Display>(v: impl IntoIterator<Item = T>) -> String {
    let v: Vec<String> = v.into_iter().map(|x| x.to_string()).collect();
    format!("[{}]", v.join(","))
}

fn state(f: FlagState) -> i32 {
    match f {
        FlagState::Out => 0,
        FlagState::Taken => 1,
        FlagState::Hidden => 2,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).unwrap_or_else(|| "work/mutation/mutation.iso".into());
    let mut iso = Iso::open(&path)?;
    let volume = iso.volume()?;
    let archive = Archive::new(iso.read_path("DATA/DATA.BIN")?)?;
    let files = piney_data::keyed::Shared::new(RaceFiles::read(&archive)?);
    let cells = piney_data::tables::race::of(volume).timer_cells;
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        let req = match Req::parse(&line) {
            Ok(req) => req,
            Err(piney_probe::Error::Empty) => continue,
            Err(e) => panic!("bad request {line}: {e}"),
        };
        let answer = match req {
            Req::Split(t) => list(race::split(t)),
            Req::Enter { server, time, row, recs } => {
                let mut save = SaveData::new();
                let at = piney_data::save::offset::race_record(volume, server, 0);
                for (k, rec) in recs.into_iter().enumerate() {
                    save.set_i16(at + 2 * k, rec);
                }
                let ranks: [(i16, i16); 3] = piney_data::tables::fieldui::of(volume)
                    .race_ranks
                    .get((server - 1) as usize)
                    .map_or([(0, 0); 3], |r| r.map(|x| (x.time, x.row)));
                let rank = race::enter_time(&mut save, volume, &ranks, server, time, row);
                format!("{{\"rank\":{rank},\"recs\":{}}}", list((0..6).map(|k| save.i16(at + 2 * k))))
            }
            Req::Hud(h) => {
                let mut r = Race::new(files.clone(), 0, 1);
                r.time = h.time;
                r.splits = h.splits;
                r.digits = h.digits;
                r.taken = h.taken;
                r.order = h.order;
                r.state = h.state;
                r.running = h.running;
                r.hud(cells);
                let v = [vec![i32::from(r.time)], r.splits.iter().map(|&x| i32::from(x)).collect()].concat();
                let more: Vec<i32> = r
                    .digits
                    .iter()
                    .map(|&x| i32::from(x))
                    .chain([i32::from(r.taken)])
                    .chain(r.order.iter().map(|&x| i32::from(x)))
                    .chain([i32::from(r.state), i32::from(r.running)])
                    .collect();
                let cells: Vec<String> = r
                    .hud_cells()
                    .iter()
                    .map(|c| format!("[{},{},{},{},{},{},{},{}]", c.tex, c.code, c.dx, c.dy, c.sx, c.sy, c.su, c.sv))
                    .collect();
                format!("{{\"race\":{},\"cells\":[{}]}}", list(v.into_iter().chain(more)), cells.join(","))
            }
            Req::Count { tick, count, running, phase } => {
                let mut r = Race::new(files.clone(), 0, 1);
                r.tick = tick;
                r.count = count;
                r.running = running;
                r.phase = phase;
                let start = r.countdown();
                let ev: Vec<String> = r
                    .events
                    .iter()
                    .map(|e| match e {
                        RaceEvent::Se(n) => format!("[\"se\",{n}]"),
                        RaceEvent::Bgm(n) => format!("[\"bgm\",{n}]"),
                        RaceEvent::Map(n) => format!("[\"map\",{n}]"),
                        e => format!("[\"{e:?}\"]"),
                    })
                    .collect();
                format!(
                    "{{\"race\":{},\"start\":{},\"ev\":[{}]}}",
                    list([i32::from(r.tick), i32::from(r.count), i32::from(r.running), r.phase]),
                    u8::from(start),
                    ev.join(",")
                )
            }
            Req::Cam { rot, eye, dist, height } => {
                let (p, r) = race::before_camera_at(rot, eye, dist, height);
                format!("{{\"pos\":{},\"rot\":{}}}", list(p), list(r))
            }
            Req::Flag(q) => {
                let n = q.n;
                let mut f = Flag::bare(n, q.pos, q.height);
                f.state = match q.state {
                    0 => FlagState::Out,
                    1 => FlagState::Taken,
                    _ => FlagState::Hidden,
                };
                f.cnt = q.cnt;
                f.alpha = q.alpha;
                f.taken = q.taken;
                f.entry.pl_dist = q.pl_dist;
                f.set_transparency = q.set_transparency;
                f.entry.fade_flag = q.fade_flag;
                f.entry.fade_cnt = q.fade_cnt;
                let mut r = Race::new(files.clone(), 0, 1);
                r.taken = q.race_taken;
                r.order = q.order;
                let fr = f.main(|| q.fade);
                if fr.taken {
                    r.flag_taken(n);
                }
                // The draw environment the draw leaves: the shadow's alpha
                // and length (`char_shadow`), the clip's alpha.
                let drawn = f.drawn().map_or("null".to_string(), |a| {
                    let (al, len) = piney_world::draw::char_shadow_env(a, f.height);
                    format!("[{al},{len},{a}]")
                });
                format!(
                    "{{\"flag\":{},\"order\":{},\"taken\":{},\"drawn\":{drawn}}}",
                    list([
                        i64::from(state(f.state)),
                        i64::from(f.cnt),
                        i64::from(f.alpha),
                        i64::from(f.taken),
                        i64::from(f.entry.fade_flag),
                        i64::from(f.entry.fade_cnt)
                    ]),
                    list(r.order),
                    u8::from(fr.taken)
                )
            }
        };
        writeln!(out, "{answer}")?;
        out.flush()?;
    }
    Ok(())
}
