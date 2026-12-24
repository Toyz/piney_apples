//! The enemies' fire breath ([`piney_battle::enemy::breath::Breath`]) driven line by
//! line for `tools/test_enemy_breath_rs.py`, which runs the game's own
//! `ccEnemyBreath` in eemu and compares: `new KIND SMOKE SEED MTI`
//! (`initBreath`), `set PARAMHEX DISP TRANS CNT M..` (`setBreath` with the
//! node's matrix), `ctrl NL L.. NW W..` (`ctrlBreath` with the ground's and
//! walls' answers in order). Each line answers the breath as JSON (and the
//! matrix after `set`, the outputs and ccRand's state after `ctrl`). W2P is
//! (x + 0.5, y - 0.25, z, w) and P2W its inverse, as the harness hooks them.

use std::collections::VecDeque;
use std::io::{BufRead, Write};

use piney_battle::enemy::breath::{BrInfo, BrParam, BrPart, Breath, BreathOut, BreathWorld};
use piney_battle::geom::{self, F, M4, V4};
use piney_battle::rand::Genrand;
use piney_data::volume::Volume;
use piney_probe::{Arg, Command, Error, HexBytes, Radix, Words};

struct World {
    land: VecDeque<F>,
    line: VecDeque<F>,
}

impl BreathWorld for World {
    fn line(&mut self, _a: V4, _b: V4, _mask: u32) -> F {
        self.line.pop_front().expect("a wall's answer")
    }

    fn land(&mut self, _p: V4, _mask: u32) -> F {
        self.land.pop_front().expect("a ground's answer")
    }

    fn w2p(&mut self, p: V4) -> V4 {
        [geom::add(p[0], 0x3f00_0000), geom::add(p[1], 0xbe80_0000), p[2], p[3]]
    }

    fn p2w(&mut self, p: V4) -> V4 {
        [geom::sub(p[0], 0x3f00_0000), geom::sub(p[1], 0xbe80_0000), p[2], p[3]]
    }
}

#[derive(Command)]
enum Req {
    New {
        kind: i32,
        smoke: i32,
        seed: u32,
        mti: i32,
    },
    Set {
        param: HexBytes,
        disp: bool,
        #[command(hex)]
        trans: u32,
        cnt: i16,
        #[command(hex)]
        node: M4,
    },
    Ctrl {
        land: HexWords,
        walls: HexWords,
    },
}

/// A count, then that many hex words: the answers in the order asked.
struct HexWords(VecDeque<F>);

impl Arg for HexWords {
    fn take(w: &mut Words<'_>, _: Radix) -> Result<HexWords, Error> {
        let n = w.arg::<usize>(Radix::Dec)?;
        (0..n).map(|_| w.arg(Radix::Hex)).collect::<Result<_, _>>().map(HexWords)
    }
}

fn list<T: ToString>(v: impl IntoIterator<Item = T>) -> String {
    let parts: Vec<String> = v.into_iter().map(|x| x.to_string()).collect();
    format!("[{}]", parts.join(","))
}

fn part_vec(p: &BrPart) -> Vec<i64> {
    let mut v = vec![
        i64::from(p.active),
        i64::from(p.landed),
        i64::from(p.wall),
        i64::from(p.life),
        i64::from(p.state),
        i64::from(p.count),
        i64::from(p.pattern),
        i64::from(p.alpha),
    ];
    v.extend(p.rot.map(i64::from));
    v.extend(p.vel.map(i64::from));
    v.push(i64::from(p.phase));
    v.extend(p.pos.map(i64::from));
    v.extend(p.scale.map(i64::from));
    v.extend([i64::from(p.rotate), i64::from(p.eff_alpha)]);
    v
}

fn breath_json(b: &Breath) -> String {
    let parts: Vec<String> = b.parts.iter().map(|p| list(part_vec(p))).collect();
    format!("[{},[{}]]", b.count, parts.join(","))
}

/// The harness's ccRand fingerprint: FNV-1a over the words' bytes.
fn cc_state(cc: &Genrand) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for w in cc.mt {
        for byte in w.to_le_bytes() {
            h = (h ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("[{},{}]", cc.mti, h)
}

fn out_json(o: &BreathOut) -> String {
    match *o {
        BreathOut::Draw { part, pos, scale, rotate, alpha, pattern } => {
            format!("[\"draw\",{part},{},{},{rotate},{alpha},{pattern}]", list(pos), list(scale))
        }
        BreathOut::Smoke { pos, vel, size, n, kind, fade_in, fade_out } => {
            format!("[\"smoke\",{},{},{size},{n},{kind},{fade_in},{fade_out}]", list(pos), list(vel))
        }
    }
}

fn main() {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    let disc = std::env::args().nth(1).expect("the disc's directory name");
    let volume = Volume::from_dir(&disc).expect("a disc");
    let mut breath = Breath::new(volume, BrInfo::default());
    let mut cc = Genrand::default();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        let req = Req::parse(&line).unwrap_or_else(|e| panic!("{e}: {line}"));
        let reply = match req {
            Req::New { kind, smoke, seed, mti } => {
                breath = Breath::new(volume, BrInfo { kind, smoke, ..BrInfo::default() });
                cc = Genrand::seeded(seed);
                cc.mti = mti;
                format!("{{\"b\":{}}}", breath_json(&breath))
            }
            Req::Set { param, disp, trans, cnt, mut node } => {
                breath.set(&BrParam::read(&param.0), disp, trans, cnt, &mut node);
                format!("{{\"b\":{},\"node\":{}}}", breath_json(&breath), list(node.iter().flatten()))
            }
            Req::Ctrl { land: HexWords(land), walls: HexWords(line) } => {
                let mut w = World { land, line };
                let mut outs = Vec::new();
                breath.ctrl(&mut w, &mut cc, &mut outs);
                let o: Vec<String> = outs.iter().map(out_json).collect();
                format!("{{\"b\":{},\"out\":[{}],\"cc\":{}}}", breath_json(&breath), o.join(","), cc_state(&cc))
            }
        };
        writeln!(out, "{reply}").unwrap();
        out.flush().unwrap();
    }
}
