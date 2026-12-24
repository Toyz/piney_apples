//! Answers `tools/test_dust_ctrl_rs.py`: `piney_world::combat::dust::ctrl`
//! (`ccEnemyDustCtrl::ctrl`) over rows the harness sends. One request a line
//! (numbers in hex), one JSON line back: `rows HEX` (the controller's
//! `ccEnemyDustInfo` rows, 0x20 bytes each), `ctrl FLAG ANM FRAME` (the
//! rings as [row, n, life, s, r]) and `generate ANM FRAME` (the same of
//! Japan's Vol. 1's `ccEnemyGenerateDust`, `dust::generate`).

use std::io::BufRead;

use piney_battle::enemy::motion::DustAt;
use piney_probe::{Command, HexBytes};
use piney_world::combat::dust::{self, Ring};

#[derive(Command)]
#[command(hex)]
enum Req {
    Rows(Option<HexBytes>),
    Ctrl { flag: i32, anm: i16, frame: i16 },
    Generate { anm: i16, frame: i16 },
}

/// The enemy in frame `frame` of clip `anm`.
fn at(n: usize, anm: i16, frame: i16) -> DustAt {
    DustAt {
        info: None,
        n: n as i32,
        disp_sw: true,
        smoke: 0,
        anm_num: anm,
        frame_num: frame,
        pos: [0; 4],
        dirc: [0; 4],
    }
}

fn answer(rings: &[Ring]) {
    let out: Vec<String> =
        rings.iter().map(|r| format!("[{}, {}, {}, {}, {}]", r.row, r.n, r.life, r.s, r.r)).collect();
    println!("[{}]", out.join(", "));
}

fn main() {
    let mut rows: Vec<[u8; 32]> = Vec::new();
    let mut last: Vec<i16> = Vec::new();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        match Req::parse(&line).unwrap_or_else(|e| panic!("bad request {line}: {e}")) {
            Req::Rows(b) => {
                rows = b.unwrap_or_default().0.chunks(32).map(|c| c.try_into().unwrap()).collect();
                last = vec![0; rows.len()];
                println!("{{}}");
            }
            Req::Ctrl { flag, anm, frame } => {
                answer(&dust::ctrl(&rows, &mut last, flag, &at(rows.len(), anm, frame)));
            }
            Req::Generate { anm, frame } => answer(&dust::generate(&rows, &at(rows.len(), anm, frame))),
        }
    }
}
