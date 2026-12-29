//! The modern renderer's pictures against the classic one's: the same
//! frames drawn by both, the pixels that differ counted. One place is a test;
//! the timing test's scenes are a diagnostic, on a release build:
//! `cargo test --release -p piney-game --lib two_renderers -- --ignored
//! --nocapture`, with `PINEY_SCENE=NAME,..`, `PINEY_FRAMES=N` (200),
//! `PINEY_SCALE=N` and `PINEY_SHOTS=DIR` for the worst picture of each.

use super::frame_times::{CASES, Case, begun, play};
use super::*;
use crate::render::Kind;

/// The most a channel may be off and still be the GPU's rounding.
const ROUNDING: u8 = 2;

/// How two pictures of a frame differ.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Difference {
    /// Pixels with a channel off by more than [`ROUNDING`].
    pixels: usize,
    /// The most any channel is off.
    most: u8,
}

impl Difference {
    fn between(a: &[u8], b: &[u8]) -> Difference {
        let off = |(p, q): (&[u8; 4], &[u8; 4])| p.iter().zip(q).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
        assert_eq!(a.len(), b.len(), "the pictures are one size");
        a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0).map(off).fold(Difference::default(), |d, off| {
            Difference { pixels: d.pixels + usize::from(off > ROUNDING), most: d.most.max(off) }
        })
    }
}

/// The scene's worst picture: its frame, the two and how they differ.
#[derive(Default)]
struct Worst {
    frame: u32,
    difference: Difference,
    pictures: [Vec<u8>; 2],
    size: (u32, u32),
}

/// `frame` with every model the game's own: Modern draws the full ones for
/// Mac Anu's light copies.
fn as_the_game_drew(mut frame: Frame) -> Frame {
    for c in &mut frame.cmds {
        if let piney_render::Cmd::Model(m) = c {
            m.finer = None;
        }
    }
    frame
}

/// `frames` frames of `c` drawn by both, one in `every` compared; None with
/// no disc or no GPU.
fn compare(c: &Case, frames: u32, every: u32, scale: u32) -> Option<(Vec<Difference>, Worst)> {
    let mut s = (c.make)()?;
    let mut both = [Kind::Classic, Kind::Modern].map(|k| k.headless(s.env.archive.clone()).ok());
    let mut pad = Pad::default();
    let (mut found, mut worst, mut from) = (Vec::new(), Worst::default(), None);
    for f in 0..frames + 16_000 {
        pad.read(&play(&mut s, c.player, f));
        let frame = as_the_game_drew(s.step(&pad));
        s.take_events();
        if from.is_none() && begun(&s, c.since) {
            from = Some(f);
        }
        let Some(at) = from.map(|n| f - n) else { continue };
        if at >= frames {
            break;
        }
        let mut pictures = [Vec::new(), Vec::new()];
        let mut size = (0, 0);
        for (g, picture) in both.iter_mut().zip(&mut pictures) {
            let g = g.as_mut()?;
            if at == 0 {
                g.set_scale(scale);
            }
            g.set_overlay(Mode::archive(&s));
            g.render(&frame);
            let _ = g.gpu().device.poll(wgpu::PollType::wait_indefinitely());
            if at.is_multiple_of(every) {
                *picture = g.read_back();
                size = g.target_size();
            }
        }
        if at.is_multiple_of(every) {
            let difference = Difference::between(&pictures[0], &pictures[1]);
            found.push(difference);
            if difference >= worst.difference {
                worst = Worst { frame: at, difference, pictures, size };
            }
        }
    }
    Some((found, worst))
}

/// One picture to both, the camera turning: Mac Anu with its canal's water,
/// skinned and lit people, blended signs, shadows and the panels, Carmina
/// Gadelica's fog and a field's. What may differ is an edge's pixels and two
/// surfaces at one depth. Mesa's CPU driver once blackened the triangles of a
/// floor in one of them, a seventh of a field's picture.
#[test]
fn towns_and_fields_are_the_same_picture() {
    for name in ["mac-anu", "carmina-gadelica", "field"] {
        let c = CASES.iter().find(|c| c.name == name).unwrap();
        let Some((found, worst)) = compare(c, 61, 20, 1) else { return };
        assert_eq!(found.len(), 4);
        let pixels = (worst.size.0 * worst.size.1) as usize;
        assert!(worst.difference.pixels * 500 < pixels, "{name}, frame {}: {:?}", worst.frame, worst.difference);
    }
}

/// Seen from Mac Anu's gate, where one arrives, two districts are light
/// copies: Classic draws those, as the game did, Modern the full models.
#[test]
fn modern_draws_the_full_models() {
    let c = CASES.iter().find(|c| c.name == "mac-anu").unwrap();
    let Some(mut s) = (c.make)() else { return };
    let mut pad = Pad::default();
    let frame = (0..16_000).find_map(|f| {
        pad.read(&play(&mut s, c.player, f));
        let frame = s.step(&pad);
        s.take_events();
        begun(&s, c.since).then_some(frame)
    });
    let frame = frame.expect("the town begins");
    let light = |c: &&piney_render::Cmd| matches!(c, piney_render::Cmd::Model(m) if m.finer.is_some());
    assert_eq!(frame.cmds.iter().filter(light).count(), 2);
    let plain = as_the_game_drew(frame.clone());
    let vertices = |kind: Kind, frame: &Frame| {
        let mut g = kind.headless(s.env.archive.clone()).ok()?;
        g.render(frame);
        Some(g.vertices())
    };
    let (Some(full), Some(copies)) = (vertices(Kind::Modern, &frame), vertices(Kind::Modern, &plain)) else { return };
    // MDL_obj_02 and _05 for their `lod`s, all of it alpha-tested with
    // FB_ONLY: two passes.
    assert_eq!(full - copies, 2 * 3 * (6777 - 3879 + 3676 - 1062));
    assert_eq!(vertices(Kind::Classic, &frame), vertices(Kind::Classic, &plain));
}

#[test]
#[ignore = "a comparison of every scene, for a release build"]
fn every_scene_is_the_same_picture() {
    let number = |name: &str, or: u32| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let wanted = std::env::var("PINEY_SCENE").unwrap_or_default();
    let shots = std::env::var_os("PINEY_SHOTS").map(std::path::PathBuf::from);
    println!("| scene | pictures | the same | pixels off: median, most | a channel off by at most | worst frame |");
    println!("| --- | --- | --- | --- | --- | --- |");
    for c in CASES.iter().filter(|c| wanted.is_empty() || wanted.split(',').any(|w| w == c.name)) {
        let Some((mut found, worst)) = compare(c, number("PINEY_FRAMES", 200), 10, number("PINEY_SCALE", 1)) else {
            continue;
        };
        found.sort();
        let same = found.iter().filter(|d| d.pixels == 0).count();
        let most = found.iter().map(|d| d.most).max().unwrap_or(0);
        let median = found.get(found.len() / 2).map_or(0, |d| d.pixels);
        println!(
            "| {} | {} | {same} | {median}, {} | {most} | {} |",
            c.name,
            found.len(),
            worst.difference.pixels,
            worst.frame
        );
        if let Some(dir) = shots.as_ref().filter(|_| worst.difference.pixels > 0) {
            std::fs::create_dir_all(dir).unwrap();
            let [a, b] = &worst.pictures;
            // Where they differ, white; the rest the picture, dimmed.
            let apart = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0).flat_map(|(p, q)| {
                let off = Difference::between(p, q).pixels > 0;
                if off { [255; 4] } else { [p[0] / 4, p[1] / 4, p[2] / 4, 255] }
            });
            let apart: Vec<u8> = apart.collect();
            for (name, picture) in [("classic", a), ("modern", b), ("apart", &apart)] {
                let png = piney_data::png::encode(worst.size.0, worst.size.1, picture);
                std::fs::write(dir.join(format!("{}-{name}.png", c.name)), png).unwrap();
            }
        }
    }
}
