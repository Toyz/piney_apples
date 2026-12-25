//! Stream 2's effect task against the game's: `str0001_fixture.txt`, written
//! by `python3 tools/test_stream_rs.py effects` from `Func_str0001` run in
//! `tools/eemu.py` over the whole stream, every layer's DMA list decoded to GS
//! primitives. Checked step by step: the cues and their steps, every primitive
//! the task sends (layer, order, texture, filter, blend, tests, scissor, each
//! vertex in GS units) and `rand`'s state after each pass. Skipped without the
//! disc image (PINEY_ISO points elsewhere).

use std::path::PathBuf;

use piney_data::iso::Iso;
use piney_input::Pad;
use piney_stream::{Request, Stream};

mod canon;
use canon::lines;

fn iso_path() -> Option<PathBuf> {
    let p = std::env::var_os("PINEY_ISO")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/infection/infection.iso"));
    p.exists().then_some(p)
}

/// One step of the fixture: its `rand` state and primitive lines.
struct Step {
    rand: u64,
    lines: Vec<String>,
}

struct Fixture {
    cues: Vec<(u32, u32)>,
    steps: Vec<Step>,
}

fn fixture() -> Fixture {
    let mut f = Fixture { cues: Vec::new(), steps: Vec::new() };
    for line in include_str!("str0001_fixture.txt").lines() {
        let w: Vec<&str> = line.split_whitespace().collect();
        match w.first() {
            Some(&"cue") => f.cues.push((w[1].parse().unwrap(), w[2].parse().unwrap())),
            Some(&"step") => {
                assert_eq!(w[1].parse::<usize>().unwrap(), f.steps.len());
                let lines = if w.get(4) == Some(&"same") { f.steps.last().unwrap().lines.clone() } else { Vec::new() };
                f.steps.push(Step { rand: w[3].parse().unwrap(), lines });
            }
            Some(l) if l.starts_with('L') => f.steps.last_mut().unwrap().lines.push(line.to_string()),
            _ => {}
        }
    }
    f
}

#[test]
fn str0001_effects_match_the_game() {
    let Some(p) = iso_path() else {
        eprintln!("infection.iso not present; skipped");
        return;
    };
    let fx = fixture();
    let mut iso = Iso::open(p).unwrap();
    let mut rand = piney_data::rand::Rand::default();
    let mut s = Stream::new(&mut iso, 2, &mut rand).unwrap();
    let pad = Pad::default();
    let mut cues = Vec::new();
    let (mut drawn, mut noise_steps) = (0, 0);
    for (k, want) in fx.steps.iter().enumerate() {
        if k > 0 {
            assert!(!s.done(), "the stream ended before step {k}");
            s.step(&pad, &mut rand);
            for r in s.take_requests() {
                if let Request::Effect { param, .. } = r {
                    cues.push((k as u32, param));
                }
            }
        }
        let got = lines(s.effect_draws());
        if got != want.lines {
            for (i, (g, w)) in got.iter().zip(&want.lines).enumerate() {
                if g != w {
                    panic!("step {k} primitive {i}:\n port {g}\n game {w}");
                }
            }
            panic!("step {k}: {} primitives, the game {}", got.len(), want.lines.len());
        }
        assert_eq!(rand.0, want.rand, "step {k}: rand");
        drawn += got.len();
        noise_steps += usize::from(got.iter().any(|l| l.starts_with("L100")));
    }
    assert_eq!(cues, fx.cues);
    assert!(s.done(), "the stream goes on past the game's task");
    eprintln!("{} steps, {drawn} primitives, {noise_steps} steps of raster noise", fx.steps.len());
    assert_eq!(noise_steps, 10);
}
