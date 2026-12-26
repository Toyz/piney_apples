//! Rounder characters (docs/port/renderers.md): the bodies of a frame drawn
//! alone by Modern, flat as the game's and bent. The measure over any of the
//! timing test's scenes: `cargo test --release -p piney-game --lib
//! rounder_measured -- --ignored --nocapture`, with `PINEY_SCENE=NAME,..`,
//! `PINEY_SCALE=N` (4) and `PINEY_SHOTS=DIR` for both pictures, the bodies
//! alone and whole.

use piney_render::{Cmd, Rgba};
use piney_render_modern::round::Sides;

use super::smooth::frame_of;
use super::*;
use crate::render::Kind;

/// No body's colour.
const BEHIND: Rgba = Rgba([0xff, 0x00, 0xff, 0x80]);

struct Drawn {
    picture: Vec<u8>,
    size: (u32, u32),
    vertices: usize,
}

impl Drawn {
    fn behind(&self, x: u32, y: u32) -> bool {
        let at = ((y * self.size.0 + x) * 4) as usize;
        self.picture[at..at + 3] == BEHIND.0[..3]
    }

    /// Pixels a body covers.
    fn covered(&self) -> usize {
        let (w, h) = self.size;
        (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| !self.behind(x, y)).count()
    }

    /// Pixels what is behind shows through, a body on both sides of each: a
    /// gap between two triangles is a line of them.
    fn pinholes(&self) -> usize {
        let (w, h) = self.size;
        let inner = (1..h - 1).flat_map(|y| (1..w - 1).map(move |x| (x, y)));
        inner
            .filter(|&(x, y)| {
                let across = !self.behind(x - 1, y) && !self.behind(x + 1, y);
                let down = !self.behind(x, y - 1) && !self.behind(x, y + 1);
                self.behind(x, y) && (across || down)
            })
            .count()
    }
}

/// `frame_of` it drawn flat, rounder, then flat again; `alone` leaves only
/// the lit bodies, nothing behind them.
fn drawn(name: &str, frames: u32, scale: u32, alone: bool) -> Option<[Drawn; 3]> {
    let (archive, overlay, mut frame) = frame_of(name, frames)?;
    if alone {
        frame.cmds.retain(|c| matches!(c, Cmd::Model(m) if m.lights.is_some() && !m.nodes.is_empty()));
        for c in &mut frame.cmds {
            if let Cmd::Model(m) = c {
                (m.fog, m.depth_fog) = (None, None);
            }
        }
        frame.clear = BEHIND;
    }
    let mut modern = Kind::Modern.headless(archive).ok()?;
    modern.set_overlay(overlay);
    modern.set_scale(scale);
    Some([false, true, false].map(|on| {
        modern.set_rounder(on);
        // Nothing first: a boss's frame blends in the picture before it.
        modern.render(&piney_render::Frame::new());
        modern.render(&frame);
        Drawn { picture: modern.read_back(), size: modern.target_size(), vertices: modern.vertices() }
    }))
}

/// A town's people and a field's: their outlines fill out a little, no gap
/// opens between two triangles, and off, the picture is the game's again to
/// the byte.
#[test]
fn rounder_characters_have_no_gaps() {
    for name in ["mac-anu", "field"] {
        let Some([flat, round, again]) = drawn(name, 10, 2, true) else { return };
        assert!(again.picture == flat.picture, "{name}: the game's own picture came back another");
        assert_eq!(again.vertices, flat.vertices);
        let (was, is) = (flat.covered(), round.covered());
        assert!(round.vertices > flat.vertices, "{name}: {} vertices of {}", round.vertices, flat.vertices);
        assert!(is > was && is * 100 < was * 110, "{name}: {was} pixels, rounder {is}");
        let (was, is) = (flat.pinholes(), round.pinholes());
        assert!(is <= was + 4, "{name}: {was} pinholes, rounder {is}");
    }
}

#[test]
#[ignore = "how much rounder characters change the measured scenes, for a release build"]
fn rounder_measured() {
    let wanted = std::env::var("PINEY_SCENE").unwrap_or_default();
    let scale = std::env::var("PINEY_SCALE").ok().and_then(|n| n.parse().ok()).unwrap_or(4);
    for c in super::frame_times::CASES.iter().filter(|c| wanted.is_empty() || wanted.split(',').any(|w| w == c.name)) {
        let Some([flat, round, _]) = drawn(c.name, 60, scale, true) else { continue };
        println!(
            "{:16} {:7} vertices, rounder {:8}; {:7} pixels, {:7}; {:4} pinholes, {:4}",
            c.name,
            flat.vertices,
            round.vertices,
            flat.covered(),
            round.covered(),
            flat.pinholes(),
            round.pinholes(),
        );
        let Ok(out) = std::env::var("PINEY_SHOTS") else { continue };
        std::fs::create_dir_all(&out).unwrap();
        let Some([whole_flat, whole_round, _]) = drawn(c.name, 60, scale, false) else { continue };
        let pictures = [(&flat, "alone-flat"), (&round, "alone-round"), (&whole_flat, "flat"), (&whole_round, "round")];
        for (d, what) in pictures {
            let path = std::path::Path::new(&out).join(format!("{}-{what}.png", c.name));
            std::fs::write(path, piney_data::png::encode(d.size.0, d.size.1, &d.picture)).unwrap();
        }
    }
}

/// What the sides of the discs' bodies are like: how many may bend.
#[test]
#[ignore = "how many sides of every body may bend, disc by disc"]
fn sides_that_bend() {
    for volume in Volume::PLAYED {
        let iso = crate::check_image(volume.dir());
        if !iso.exists() {
            continue;
        }
        let archive = Archive::new(Iso::open(&iso).unwrap().read_path("DATA/DATA.BIN").unwrap()).unwrap();
        let archive = Arc::new(archive);
        let (mut models, mut all, mut bent, mut stiff) = (0, 0, 0, Vec::new());
        for stem in archive.members().iter().map(|m| m.stem()) {
            // A file at a time: all of them at once are gigabytes.
            let Some(file) = piney_render::Assets::new(archive.clone()).file(&stem) else { continue };
            for (object, model) in &file.models {
                let sides = Sides::of(model);
                let of = |on: Option<bool>| {
                    let sides = sides.bent.iter().flatten().flatten().flatten();
                    sides.filter(|&&b| on.is_none_or(|on| b == on)).count()
                };
                let (a, b) = (of(None), of(Some(true)));
                if a == 0 {
                    continue;
                }
                (models, all, bent) = (models + 1, all + a, bent + b);
                stiff.push((b * 100 / a, stem.clone(), *object, a / 3, sides.length));
            }
        }
        stiff.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!("{}: {models} bodies, {all} sides, {bent} may bend ({} %)", volume.dir(), bent * 100 / all.max(1));
        for (percent, stem, object, triangles, length) in stiff.iter().step_by((stiff.len() / 24).max(1)) {
            println!("  {percent:3} % {stem} {object}: {triangles} triangles, a side {length:.3}");
        }
    }
}
