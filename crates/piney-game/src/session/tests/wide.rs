//! The wide picture (docs/port/widescreen.md): the game the same under it,
//! and, for a release build, pictures of the timing test's scenes with a list
//! of what lies over each from edge to edge: `cargo test --release -p
//! piney-game --lib wide_pictures -- --ignored --nocapture`, with
//! `PINEY_SCENE=NAME,..`, `PINEY_FRAMES=N` (300), `PINEY_EVERY=N` (100),
//! `PINEY_MARGIN=N` (85), `PINEY_REACH=N` (the draw distance in percent,
//! 100), `PINEY_SCALE=N` and `PINEY_SHOTS=DIR`.

use std::collections::BTreeMap;

use piney_render::{Cmd, Depth, Prim, TexRef};

use super::frame_times::{CASES, begun, play};
use super::*;

/// What is laid over the picture edge to edge or nearly, by texture and
/// place, with the frames it was seen on.
fn wide_ones(f: &Frame, seen: &mut BTreeMap<String, u32>) {
    let mut run: Vec<(&Prim, [f32; 4])> = Vec::new();
    let mut flush = |run: &mut Vec<(&Prim, [f32; 4])>| {
        let all = run.iter().fold([f32::MAX, f32::MIN, f32::MAX, f32::MIN], |a, (_, b)| {
            [a[0].min(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].max(b[3])]
        });
        if let Some((p, _)) = run.first()
            && all[1] - all[0] >= 440.0
        {
            let tex = match p.state.texture.as_ref().map(|t| &t.tex) {
                None => "plain".to_string(),
                Some(TexRef::Ccs { file, .. }) => file.clone(),
                Some(t) => format!("{t:?}"),
            };
            let depth = p.state.depth != Depth::NONE;
            let at = all.map(|v| (v / 8.0).round() * 8.0);
            let line = format!("{:?} x{} z{depth} {tex:.70} {at:?}", p.kind, run.len().min(9));
            *seen.entry(line).or_default() += 1;
        }
        run.clear();
    };
    for c in &f.cmds {
        let Cmd::Prim(p) = c else {
            flush(&mut run);
            continue;
        };
        let b = p.verts.iter().fold([f32::MAX, f32::MIN, f32::MAX, f32::MIN], |a, v| {
            [a[0].min(v.x), a[1].max(v.x), a[2].min(v.y), a[3].max(v.y)]
        });
        if run.first().is_some_and(|(q, _)| q.state != p.state || q.kind != p.kind) {
            flush(&mut run);
        }
        run.push((p, b));
    }
    flush(&mut run);
}

/// `frames` frames of the scene `name` with the picture `margin` columns
/// wider at each side: each frame's events, and The World at the end (all
/// but the marks on the picture, which stand elsewhere on a wider one), in
/// bytes; None with no disc.
fn played(name: &str, margin: u16, frames: u32) -> Option<(Vec<String>, Vec<u8>)> {
    let c = CASES.iter().find(|c| c.name == name)?;
    let mut s = (c.make)()?;
    s.set_hud(crate::mode::Hud { margin, ..Default::default() });
    let (mut pad, mut from, mut told) = (Pad::default(), None, Vec::new());
    for f in 0..frames + 16_000 {
        pad.read(&play(&mut s, c.player, f));
        let frame = s.step(&pad);
        told.push(format!("{:?}", s.take_events()));
        if from.is_none() && begun(&s, c.since) {
            from = Some(f);
            assert_eq!(frame.width, 512 + 2 * margin, "{name}: the picture's width");
        }
        if from.is_some_and(|n| f - n >= frames) {
            break;
        }
    }
    let Stage::Area(a) = &s.stage else { panic!("{name}: not in The World") };
    // Its maps are written in no order: its bytes are compared sorted.
    let mut world = postcard::to_allocvec(&(a.world(), &s.carry)).unwrap();
    world.sort_unstable();
    Some((told, world))
}

/// Not the game's, and nothing the game knows of: fights in a field and a
/// walk through a dungeon are the same to The World's last byte on a
/// picture 85 columns wider at each side, sounds and all.
#[test]
fn the_game_is_the_same_on_a_wider_picture() {
    for (name, frames) in [("field", 600), ("dungeon", 300)] {
        let (Some(game), Some(wide)) = (played(name, 0, frames), played(name, 85, frames)) else { return };
        let first = game.0.iter().zip(&wide.0).position(|(a, b)| a != b);
        assert_eq!(first, None, "{name}: the first frame with other events");
        assert!(game.1 == wide.1, "{name}: another World: {} bytes and {}", game.1.len(), wide.1.len());
    }
}

#[test]
#[ignore = "pictures of the measured scenes in the wide shape, for a release build"]
fn wide_pictures() {
    let wanted = std::env::var("PINEY_SCENE").unwrap_or_default();
    let number = |k: &str, or: u32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let (frames, margin) = (number("PINEY_FRAMES", 300), number("PINEY_MARGIN", 85) as u16);
    let every = number("PINEY_EVERY", 100);
    let out = std::path::PathBuf::from(std::env::var("PINEY_SHOTS").unwrap_or("shots".into()));
    std::fs::create_dir_all(&out).unwrap();
    for c in CASES.iter().filter(|c| wanted.is_empty() || wanted.split(',').any(|w| w == c.name)) {
        let Some(mut s) = (c.make)() else { continue };
        let Ok(mut gs) = crate::render::headless(s.env.archive.clone()) else { continue };
        gs.set_scale(number("PINEY_SCALE", 1));
        let draw_distance = number("PINEY_REACH", 100) as f32 / 100.0;
        s.set_hud(crate::mode::Hud { margin, draw_distance, ..Default::default() });
        let (mut pad, mut from, mut seen) = (Pad::default(), None, BTreeMap::new());
        for f in 0..frames + 16_000 {
            pad.read(&play(&mut s, c.player, f));
            let frame = s.step(&pad);
            s.take_events();
            if from.is_none() && begun(&s, c.since) {
                from = Some(f);
            }
            let Some(at) = from.map(|n| f - n) else { continue };
            if at >= frames {
                break;
            }
            wide_ones(&frame, &mut seen);
            if at % every == every - 1 || at % every == every - 2 {
                gs.set_overlay(Mode::archive(&s));
                gs.render(&frame);
            }
            if at % every == every - 1 {
                let (w, h) = gs.target_size();
                let path = out.join(format!("{}-{at:04}-m{margin}.png", c.name));
                std::fs::write(path, piney_data::png::encode(w, h, &gs.read_back())).unwrap();
            }
        }
        for (line, n) in seen {
            println!("{} | {n} | {line}", c.name);
        }
    }
}
