//! Smooth far textures (docs/port/renderers.md): how close the picture
//! comes to the same frame drawn 8 times as large and averaged down, which
//! is what a pixel of a far texture ought to show. The measure over any of
//! the timing test's scenes: `cargo test --release -p piney-game --lib
//! smooth_far_measured -- --ignored --nocapture`, with
//! `PINEY_SCENE=NAME,..` and `PINEY_SHOTS=DIR` for the three pictures.

use std::sync::Arc;

use piney_data::archive::Archive;

use super::frame_times::{CASES, begun, play};
use super::*;

const SIDE: u32 = 8;

/// One frame drawn three ways, RGBA.
struct Pictures {
    game: Vec<u8>,
    smooth: Vec<u8>,
    averaged: Vec<u8>,
    size: (u32, u32),
}

/// The last of `frames` frames of `name`, the archive its files are in and
/// the one looked in before it; None with no disc.
pub(super) fn frame_of(name: &str, frames: u32) -> Option<(Arc<Archive>, Option<Arc<Archive>>, piney_render::Frame)> {
    let c = CASES.iter().find(|c| c.name == name).expect("a scene");
    let mut s = (c.make)()?;
    let (mut pad, mut from) = (Pad::default(), None);
    for f in 0..frames + 16_000 {
        pad.read(&play(&mut s, c.player, f));
        let frame = s.step(&pad);
        s.take_events();
        if from.is_none() && begun(&s, c.since) {
            from = Some(f);
        }
        if from.is_some_and(|n| f - n + 1 >= frames) {
            return Some((s.env.archive.clone(), Mode::archive(&s), frame));
        }
    }
    panic!("{name}: never begun");
}

/// That frame drawn three ways; None with no disc or GPU.
fn pictures(name: &str, frames: u32) -> Option<Pictures> {
    let (archive, overlay, frame) = frame_of(name, frames)?;
    let mut gs = crate::render::headless(archive).ok()?;
    gs.set_overlay(overlay);
    let mut shot = |smooth: bool, scale: u32| {
        gs.set_smooth_far(smooth);
        gs.set_scale(scale);
        // Nothing first: a boss's frame blends in the picture before it.
        gs.render(&piney_render::Frame::new());
        gs.render(&frame);
        gs.read_back()
    };
    let (game, smooth, large) = (shot(false, 1), shot(true, 1), shot(false, SIDE));
    let again = shot(false, 1);
    assert!(again == game, "{name}: the game's own picture came back another");
    let size = gs.target_size();
    Some(Pictures { game, smooth, averaged: averaged(&large, size), size })
}

/// `large`, [`SIDE`] times `w` by `h`, averaged down to it.
fn averaged(large: &[u8], (w, h): (u32, u32)) -> Vec<u8> {
    let (w, h, k) = (w as usize, h as usize, SIDE as usize);
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            for c in 0..4 {
                let row = |j: usize| (0..k).map(move |i| ((y * k + j) * w * k + x * k + i) * 4 + c);
                let sum: usize = (0..k).flat_map(row).map(|at| usize::from(large[at])).sum();
                out.push((sum / (k * k)) as u8);
            }
        }
    }
    out
}

/// Over the pixels the setting changes: how many, and how far the game's
/// and the smooth one are from the averaged one, the mean of a channel.
fn told(p: &Pictures) -> (usize, f64, f64) {
    let off = |a: &[u8], b: &[u8]| a.iter().zip(b).take(3).map(|(a, b)| f64::from(a.abs_diff(*b))).sum::<f64>() / 3.0;
    let (mut n, mut was, mut is) = (0, 0.0, 0.0);
    for ((g, s), a) in p.game.chunks(4).zip(p.smooth.chunks(4)).zip(p.averaged.chunks(4)).filter(|((g, s), _)| g != s) {
        (n, was, is) = (n + 1, was + off(g, a), is + off(s, a));
    }
    (n, was / n.max(1) as f64, is / n.max(1) as f64)
}

/// A dungeon's floor and a town's: what the setting changes comes closer to
/// the averaged picture, the town's by levels its files do not have, and
/// off, the picture is the game's again to the byte (`pictures`).
#[test]
fn smooth_far_textures_come_closer_to_the_averaged_picture() {
    for name in ["dungeon", "carmina-gadelica"] {
        let Some(p) = pictures(name, 10) else { return };
        let (n, was, is) = told(&p);
        assert!(n > 50_000 && is < was * 0.95, "{name}: {n} pixels, {was:.2} away and now {is:.2}");
    }
}

#[test]
#[ignore = "how much smooth far textures help in the measured scenes, for a release build"]
fn smooth_far_measured() {
    let wanted = std::env::var("PINEY_SCENE").unwrap_or_default();
    for c in CASES.iter().filter(|c| wanted.is_empty() || wanted.split(',').any(|w| w == c.name)) {
        let Some(p) = pictures(c.name, 60) else { continue };
        let (n, was, is) = told(&p);
        println!("{:16} {n:6} pixels: {was:.2} from the averaged, smooth {is:.2}", c.name);
        let Ok(out) = std::env::var("PINEY_SHOTS") else { continue };
        std::fs::create_dir_all(&out).unwrap();
        for (rgba, what) in [(&p.game, "game"), (&p.smooth, "smooth"), (&p.averaged, "averaged")] {
            let path = std::path::Path::new(&out).join(format!("{}-{what}.png", c.name));
            std::fs::write(path, piney_data::png::encode(p.size.0, p.size.1, rgba)).unwrap();
        }
    }
}
