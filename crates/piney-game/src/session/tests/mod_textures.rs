//! A mod's pictures in the textures' place (docs/port/textures.md), on
//! frames of the game: its own textures exported and brought back make its
//! picture again, others are seen all over, and without them nothing is
//! left of them. `PINEY_SHOTS=DIR` keeps the pictures.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use piney_render::{Packs, Renderer};

use super::smooth::frame_of;
use crate::extra::export;
use crate::render::Kind;

/// Two folders of pictures under the build's own, gone at the end.
struct Folders {
    dir: PathBuf,
    own: PathBuf,
    green: PathBuf,
}

impl Folders {
    fn new() -> Folders {
        let dir = std::env::temp_dir().join(format!("piney-mod-textures-{}", std::process::id()));
        let (own, green) = (dir.join("own"), dir.join("green"));
        std::fs::create_dir_all(&own).unwrap();
        std::fs::create_dir_all(&green).unwrap();
        Folders { dir, own, green }
    }

    /// Every one of the `own` again at twice its size in `green`, all of it
    /// green but as clear as it was, and by its name alone: for all the
    /// textures that are called so.
    fn paint(&self) {
        let all: Vec<PathBuf> = std::fs::read_dir(&self.own).unwrap().map(|e| e.unwrap().path()).collect();
        std::thread::scope(|s| {
            for some in all.chunks(all.len().div_ceil(4).max(1)) {
                s.spawn(|| some.iter().for_each(|path| self.paint_one(path)));
            }
        });
    }

    fn paint_one(&self, path: &Path) {
        let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
        let mut png = png::Decoder::new(file).read_info().unwrap();
        let mut rgba = vec![0; png.output_buffer_size().unwrap()];
        png.next_frame(&mut rgba).unwrap();
        let (w, h) = (png.info().width, png.info().height);
        let green = |p: &[u8]| [0, 255, 0, p[3]].repeat(2);
        let twice = |row: &[u8]| row.chunks(4).flat_map(green).collect::<Vec<u8>>().repeat(2);
        let large: Vec<u8> = rgba.chunks(w as usize * 4).flat_map(twice).collect();
        let (name, _) = path.file_name().unwrap().to_str().unwrap().split_once('.').unwrap();
        let to = self.green.join(format!("{name}.png"));
        std::fs::write(to, piney_data::png::encode(2 * w, 2 * h, &large)).unwrap();
    }
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The mean difference of two pictures' channels.
fn apart(a: &[u8], b: &[u8]) -> f64 {
    a.iter().zip(b).map(|(a, b)| f64::from(a.abs_diff(*b))).sum::<f64>() / a.len() as f64
}

/// `frame` with the pictures of `dir`, or the game's own, and how many are
/// kept.
fn shot(gs: &mut dyn Renderer, frame: &piney_render::Frame, dir: Option<&Path>) -> (Vec<u8>, usize) {
    gs.set_packs(dir.map(|d| Arc::new(Packs::of([d]).at_once())));
    // Nothing first: a frame may blend in the picture before it.
    gs.render(&piney_render::Frame::new());
    gs.render(frame);
    (gs.read_back(), gs.memory().pictures)
}

/// In a dungeon and in a town with its map open, by both renderers.
#[test]
fn the_games_own_textures_brought_back_make_its_picture() {
    let mut folders = None;
    // The scene, how far its own pictures may be off (they are read
    // smoothly, the game's are not), and the share not of the files'
    // textures: the texts, the marks on the map and what the fog colours.
    for (name, off, others) in [("dungeon", 1.5, 0.15), ("carmina-gadelica", 3.5, 0.01)] {
        let Some((archive, overlay, frame)) = frame_of(name, 10) else { return };
        let folders = folders.get_or_insert_with(|| {
            let new = Folders::new();
            let done = export::archive(&archive, &new.own).unwrap();
            assert!(done.written > 4000 && done.kept == 0, "{done}");
            new.paint();
            new
        });
        for kind in [Kind::Classic, Kind::Modern] {
            let Ok(mut gs) = kind.headless(archive.clone()) else { return };
            gs.set_overlay(overlay.clone());
            let gs = gs.as_mut();
            let (game, none) = shot(gs, &frame, None);
            let (own, n) = shot(gs, &frame, Some(&folders.own));
            let (green, of_green) = shot(gs, &frame, Some(&folders.green));
            assert!(none == 0 && n > 30 && of_green == n, "{name}, {kind:?}: {none}, {n}, {of_green} pictures");
            let mean = apart(&game, &own);
            assert!(mean < off, "{name}, {kind:?}: its own pictures are {mean} off");
            let left = green.chunks(4).filter(|p| p[0] > p[1] / 4 || p[2] > p[1] / 4).count();
            let left = left as f64 / (green.len() / 4) as f64;
            assert!(left < others, "{name}, {kind:?}: {left} of it is not green");
            println!("{name}, {kind:?}: {n} pictures, the game's own {mean:.2} off, {left:.4} not green");

            // Read beside the game: its own textures until they are there.
            gs.set_packs(Some(Arc::new(Packs::of([&folders.green]))));
            gs.render(&piney_render::Frame::new());
            gs.render(&frame);
            assert!(gs.read_back() == game, "{name}, {kind:?}: a frame waited for its pictures");
            let begun = Instant::now();
            while gs.memory().pictures < n && begun.elapsed() < Duration::from_secs(60) {
                std::thread::sleep(Duration::from_millis(5));
                gs.render(&piney_render::Frame::new());
            }
            gs.render(&frame);
            assert!(gs.read_back() == green, "{name}, {kind:?}: read beside the game, they make another picture");
            assert!(shot(gs, &frame, None) == (game.clone(), 0), "{name}, {kind:?}: something is left of them");

            if let Ok(out) = std::env::var("PINEY_SHOTS") {
                let (w, h) = gs.target_size();
                for (p, what) in [(&game, "game"), (&own, "own"), (&green, "green")] {
                    let to = Path::new(&out).join(format!("{name}-{kind:?}-{what}.png"));
                    std::fs::write(to, piney_data::png::encode(w, h, p)).unwrap();
                }
            }
        }
    }
}
