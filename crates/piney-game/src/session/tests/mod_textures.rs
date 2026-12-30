//! What is drawn in the textures' place (docs/port/textures.md), on frames
//! of the game: its own textures exported and brought back as a mod's make
//! its picture again, others are seen all over, and without them nothing is
//! left of them; and its own enlarged. The same for its letters.
//! `PINEY_SHOTS=DIR` keeps the pictures.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use piney_data::archive::Archive;
use piney_data::ccs::Ccs;
use piney_data::texture;
use piney_render::{Packs, Pictures, Renderer, enlarged};

use super::own_menus::{push, up};
use super::quick_slots::{down, plays, until};
use super::ride::new_game_in_field;
use super::smooth::frame_of;
use super::*;
use crate::extra::export;
use crate::render::Kind;

/// Two folders of pictures under the build's own, gone at the end.
struct Folders {
    dir: PathBuf,
    own: PathBuf,
    green: PathBuf,
}

impl Folders {
    fn new(of: &str) -> Folders {
        let dir = std::env::temp_dir().join(format!("piney-mod-{of}-{}", std::process::id()));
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

/// A mod's pictures, those of `dir`.
fn of(dir: &Path) -> Pictures {
    Pictures { packs: Arc::new(Packs::of([dir])), ..Pictures::default() }
}

/// `frame` with `pictures`, waited for, and how many are kept.
fn shot(gs: &mut dyn Renderer, frame: &piney_render::Frame, pictures: Pictures) -> (Vec<u8>, usize) {
    gs.set_pictures(Pictures { waits: true, ..pictures });
    // Nothing first: a frame may blend in the picture before it.
    gs.render(&piney_render::Frame::new());
    gs.render(frame);
    (gs.read_back(), gs.memory().pictures)
}

/// The pictures of `name` as files, if `PINEY_SHOTS` asks for them.
fn keep(gs: &dyn Renderer, name: &str, kind: Kind, shots: &[(&str, &Vec<u8>)]) {
    let Ok(out) = std::env::var("PINEY_SHOTS") else { return };
    let (w, h) = gs.target_size();
    for (what, rgba) in shots {
        let to = Path::new(&out).join(format!("{name}-{kind:?}-{what}.png"));
        std::fs::write(to, piney_data::png::encode(w, h, rgba)).unwrap();
    }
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
            let new = Folders::new("textures");
            let done = export::archive(&archive, &new.own).unwrap();
            assert!(done.written > 4000 && done.kept == 0, "{done}");
            new.paint();
            new
        });
        for kind in [Kind::Classic, Kind::Modern] {
            let Ok(mut gs) = kind.headless(archive.clone()) else { return };
            gs.set_overlay(overlay.clone());
            let gs = gs.as_mut();
            let (game, none) = shot(gs, &frame, Pictures::default());
            let (own, n) = shot(gs, &frame, of(&folders.own));
            let (green, of_green) = shot(gs, &frame, of(&folders.green));
            assert!(none == 0 && n > 30 && of_green == n, "{name}, {kind:?}: {none}, {n}, {of_green} pictures");
            let mean = apart(&game, &own);
            assert!(mean < off, "{name}, {kind:?}: its own pictures are {mean} off");
            let left = green.chunks(4).filter(|p| p[0] > p[1] / 4 || p[2] > p[1] / 4).count();
            let left = left as f64 / (green.len() / 4) as f64;
            assert!(left < others, "{name}, {kind:?}: {left} of it is not green");
            println!("{name}, {kind:?}: {n} pictures, the game's own {mean:.2} off, {left:.4} not green");

            // Read beside the game: its own textures until they are there.
            gs.set_pictures(of(&folders.green));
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
            assert!(
                shot(gs, &frame, Pictures::default()) == (game.clone(), 0),
                "{name}, {kind:?}: something is left of them"
            );

            keep(gs, name, kind, &[("game", &game), ("own", &own), ("green", &green)]);
        }
    }
}

/// Enlarged textures leave a frame at the PS2's size as it is, but for the
/// smooth reading; the same number of them in both renderers. The pictures
/// kept are at four times the size, where they show.
#[test]
fn enlarged_textures_make_the_games_picture() {
    for (name, off) in [("dungeon", 1.5), ("carmina-gadelica", 3.5)] {
        let Some((archive, overlay, frame)) = frame_of(name, 10) else { return };
        for kind in [Kind::Classic, Kind::Modern] {
            let Ok(mut gs) = kind.headless(archive.clone()) else { return };
            gs.set_overlay(overlay.clone());
            let gs = gs.as_mut();
            let twice = Pictures { doublings: 1, ..Pictures::default() };
            let (game, _) = shot(gs, &frame, Pictures::default());
            let (large, n) = shot(gs, &frame, twice.clone());
            let mean = apart(&game, &large);
            println!("{name}, {kind:?}: {n} enlarged, {mean:.2} off");
            assert!(n > 30 && mean < off, "{name}, {kind:?}: {n} enlarged, {mean} off");
            if std::env::var("PINEY_SHOTS").is_ok() {
                gs.set_scale(4);
                for (doublings, what) in [(0, "large-0"), (1, "large-1"), (2, "large-2")] {
                    let (rgba, _) = shot(gs, &frame, Pictures { doublings, ..twice.clone() });
                    println!("{what}: {}", gs.memory());
                    keep(gs, name, kind, &[(what, &rgba)]);
                }
                gs.set_scale(1);
            }
            assert!(shot(gs, &frame, Pictures::default()) == (game, 0), "{name}, {kind:?}: something is left of them");
        }
    }
}

/// The game's own textures at four times their size, as a mod's: the same
/// picture as with the enlarging on, which nothing shows of a sheet's
/// neighbours. A pack that was enlarged has as much of them in its texels.
#[test]
fn an_enlarged_pack_is_read_as_the_games_enlarged() {
    for name in ["dungeon", "carmina-gadelica"] {
        let Some((archive, overlay, frame)) = frame_of(name, 10) else { return };
        let folders = Folders::new(&format!("enlarged-{name}"));
        // The windows' sheets and the map's, which are all parts.
        let wanted =
            |p: &piney_render::Shown| ["TEX_xwin", "TEX_xmap", "TEX_map"].iter().any(|n| p.name.starts_with(n));
        let larger = |p: piney_render::Shown| {
            let to = folders.own.join(p.file_name());
            let rgba = enlarged(&p.rgba, p.width as usize, 2);
            let large = piney_render::Shown { width: p.width << 2, height: p.height << 2, rgba, ..p };
            std::fs::write(to, large.png()).map_err(|e| e.to_string())
        };
        export::each_of(&archive, &Default::default(), &|p| if wanted(&p) { larger(p) } else { Ok(()) }).unwrap();
        for kind in [Kind::Classic, Kind::Modern] {
            let Ok(mut gs) = kind.headless(archive.clone()) else { return };
            gs.set_overlay(overlay.clone());
            let gs = gs.as_mut();
            gs.set_scale(4);
            let ours = Pictures { doublings: 2, ..Pictures::default() };
            let (game, _) = shot(gs, &frame, ours.clone());
            let (pack, _) = shot(gs, &frame, Pictures { packs: of(&folders.own).packs, ..ours });
            keep(gs, name, kind, &[("enlarged", &game), ("enlarged-pack", &pack)]);
            let off = game.chunks(4).zip(pack.chunks(4)).filter(|(a, b)| a != b).count();
            println!("{name}, {kind:?}: {off} pixels are others");
            assert_eq!(off, 0, "{name}, {kind:?}: a pack of the game's own enlarged makes another picture");
        }
    }
}

/// How far `a` is from `b`, in decibels: the more the closer.
fn closeness(a: &[u8], b: &[u8]) -> f64 {
    let sum: f64 = a.iter().zip(b).map(|(a, b)| f64::from(a.abs_diff(*b)).powi(2)).sum();
    10.0 * (255.0 * 255.0 * a.len() as f64 / sum.max(1.0)).log10()
}

/// `rgba`, `w` texels a row, at half the size: the mean of each four.
fn halved(rgba: &[u8], w: usize) -> Vec<u8> {
    let at = |x: usize, y: usize, c: usize| u32::from(rgba[(y * w + x) * 4 + c]);
    let mean =
        |x: usize, y: usize, c: usize| (at(x, y, c) + at(x + 1, y, c) + at(x, y + 1, c) + at(x + 1, y + 1, c) + 2) / 4;
    let places = (0..rgba.len() / w / 8).flat_map(|y| (0..w / 2).map(move |x| (2 * x, 2 * y)));
    places.flat_map(|(x, y)| [0, 1, 2, 3].map(|c| mean(x, y, c) as u8)).collect()
}

/// `rgba` at twice the size as the graphics card reads it, straight between
/// the texels.
fn straight(rgba: &[u8], w: usize) -> Vec<u8> {
    let h = rgba.len() / w / 4;
    let at = |x: usize, y: usize, c: usize| f32::from(rgba[(y.min(h - 1) * w + x.min(w - 1)) * 4 + c]);
    // The texel beside a part's own on its own side.
    let beside = |i: usize| if i % 2 == 1 { i / 2 + 1 } else { (i / 2).saturating_sub(1) };
    let part = |x: usize, y: usize, c: usize| {
        let row = |y: usize| 0.75 * at(x / 2, y, c) + 0.25 * at(beside(x), y, c);
        (0.75 * row(y / 2) + 0.25 * row(beside(y)) + 0.5) as u8
    };
    let places = (0..2 * h).flat_map(|y| (0..2 * w).map(move |x| (x, y)));
    places.flat_map(|(x, y)| [0, 1, 2, 3].map(|c| part(x, y, c))).collect()
}

/// The first texture of some of the disc's files, 64 to 256 texels a side.
fn some_textures(archive: &Archive, every: usize) -> Vec<(Vec<u8>, usize)> {
    let one = |m| {
        let (textures, palettes) = texture::read(&Ccs::parse(archive.inflate(m).ok()?).ok()?).ok()?;
        let t = textures.iter().find(|t| [t.width(0), t.height(0)].iter().all(|n| (64..=256).contains(n)))?;
        Some((t.rgba(palettes.get(&t.clut)?, 0).ok()?, t.width(0) as usize))
    };
    archive.members().iter().step_by(every).filter_map(one).collect()
}

/// Textures at half their size and enlarged again come closer to what they
/// were than the graphics card's own reading does.
#[test]
fn an_enlarged_texture_is_close_to_the_real_one() {
    let Some((archive, ..)) = frame_of("dungeon", 1) else { return };
    let all = some_textures(&archive, 16);
    let [mut was, mut is] = [0.0, 0.0];
    for (rgba, w) in &all {
        let half = halved(rgba, *w);
        was += closeness(&straight(&half, w / 2), rgba) / all.len() as f64;
        is += closeness(&enlarged(&half, w / 2, 1), rgba) / all.len() as f64;
    }
    println!("{} textures: straight {was:.2} dB, enlarged {is:.2} dB", all.len());
    assert!(all.len() > 40 && is > was + 1.0, "{} textures: {was} dB, {is} dB", all.len());
}

/// A frame of `disc` with PERSONAL up, which has both sizes of letters: its
/// rows and the line that helps.
fn personal(disc: &str) -> Option<(Session, piney_render::Frame)> {
    let (mut s, _) = new_game_in_field(disc)?;
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    push(&mut s, &mut pad, Buttons::TRIANGLE);
    until(&mut s, &mut pad, "no PERSONAL", |s| up(s, piney_fieldui::ctrl::MENU_PERSONAL_FIELD));
    down(&mut s, &mut pad, Buttons::NONE, 30);
    let f = s.step(&pad);
    Some((s, f))
}

/// Where `frame` has a line of text, left, top, right and bottom, and how high
/// its letters' cells are.
fn lines(frame: &piney_render::Frame) -> Vec<([f32; 4], u16)> {
    let high = |id: u32| Some(frame.uploads.iter().find(|u| u.id == id)?.text.0.as_ref()?.cell.1);
    let lines = frame.cmds.iter().filter_map(|c| {
        let piney_render::Cmd::Prim(p) = c else { return None };
        let piney_render::TexRef::Upload(id) = p.state.texture.as_ref()?.tex else { return None };
        let [a, b] = p.verts[..] else { return None };
        Some(([a.x, a.y, b.x, b.y].map(|n| n.max(0.0)), high(id)?))
    });
    lines.collect()
}

/// Both sizes of letters on both regions' discs: the game's own sheets brought
/// back write its text again, and painted green they write every line in green
/// and change nothing beside the lines. Enlarged it is the same text.
#[test]
fn the_text_is_written_with_a_mods_letters() {
    for disc in ["infection", "outbreak", "infection-jp", "quarantine-jp"] {
        let Some((s, frame)) = personal(disc) else { continue };
        let folders = Folders::new(&format!("letters-{disc}"));
        let fonts = piney_desktop::assets::read_fonts(volume_of(&s.env.iso), &s.env.archive).unwrap();
        let done = export::letters(&fonts, &folders.own).unwrap();
        assert!(done.written >= 4 && done.kept == 0, "{done}");
        folders.paint();
        // And sheets with nothing on them.
        let blank = folders.dir.join("blank");
        std::fs::create_dir_all(&blank).unwrap();
        for (name, sheet) in fonts.sheets() {
            let (w, h) = (u32::from(sheet.width), u32::from(sheet.height));
            let clear = piney_data::png::encode(w, h, &vec![0; (w * h * 4) as usize]);
            std::fs::write(blank.join(format!("{name}.png")), clear).unwrap();
        }
        let lines = lines(&frame);
        assert!([16, 20].iter().all(|high| lines.iter().any(|l| l.1 == *high)), "{disc}: {lines:?}");
        for kind in [Kind::Classic, Kind::Modern] {
            let Ok(mut gs) = kind.headless(s.env.archive.clone()) else { return };
            let gs = gs.as_mut();
            let name = format!("letters-{disc}");
            // At twice the size, as the font's lines are 448 / 384 as high here.
            gs.set_scale(2);
            let (game, _) = shot(gs, &frame, Pictures::default());
            let (own, _) = shot(gs, &frame, of(&folders.own));
            let (green, _) = shot(gs, &frame, of(&folders.green));
            let (none, _) = shot(gs, &frame, of(&blank));
            let doubled = Pictures { doublings: 1, ..Pictures::default() };
            let (large, _) = shot(gs, &frame, doubled.clone());
            keep(gs, &name, kind, &[("game", &game), ("own", &own), ("green", &green)]);
            let (w, h) = gs.target_size();
            let (w, h) = (w as usize, h as usize);
            let texel = |of: &[u8], x: usize, y: usize| {
                let at = (y * w + x) * 4;
                [of[at], of[at + 1], of[at + 2]]
            };
            let on = |at: &[f32; 4]| at.map(|n| (n * 2.0) as usize);
            for (at, _) in &lines {
                let [left, top, right, bottom] = on(at);
                let places = (top..bottom.min(h)).flat_map(|y| (left..right.min(w)).map(move |x| (x, y)));
                // The map's name lies under the shade of a menu.
                let is_green = |&(x, y): &(usize, usize)| {
                    let [r, g, b] = texel(&green, x, y);
                    g > r.max(b).saturating_add(15)
                };
                let n = places.clone().filter(is_green).count();
                assert!(n > 80, "{name}, {kind:?}: {n} green pixels in the line at {at:?}");
                let off = |of: &[u8]| {
                    let off = |(x, y)| {
                        let (a, b) = (texel(&game, x, y), texel(of, x, y));
                        a.iter().zip(b).map(|(a, b)| u32::from(a.abs_diff(b))).sum::<u32>()
                    };
                    f64::from(places.clone().map(off).sum::<u32>()) / (3 * places.clone().count()) as f64
                };
                let (own, large, none) = (off(&own), off(&large), off(&none));
                println!("{name}, {kind:?}, {at:?}: {own:.1}, {large:.1} and {none:.1} off");
                // The game draws a small line of n texels in n - 1 pixels. Read
                // unfiltered each is a texel and the last is left out; read
                // smoothly the line's end comes a pixel to the left.
                let near = none * 0.7;
                assert!(own < near && large < near, "{name}, {kind:?}: {own}, {large}, {none}");
            }
            let beside = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| {
                // The shadow is a pixel to the right and down.
                let covers = |at: &[f32; 4]| {
                    let [a, b, c, d] = on(at);
                    (a..=c + 2).contains(&x) && (b..=d + 2).contains(&y)
                };
                !lines.iter().any(|(at, _)| covers(at))
            });
            let other = beside.filter(|&(x, y)| texel(&game, x, y) != texel(&green, x, y)).count();
            assert_eq!(other, 0, "{name}, {kind:?}: something else is another");

            // Made beside the game: its own letters until the others are there.
            for (pictures, wanted) in [(of(&folders.green), &green), (doubled, &large)] {
                gs.set_pictures(pictures);
                gs.render(&piney_render::Frame::new());
                gs.render(&frame);
                assert!(gs.read_back() == game, "{name}, {kind:?}: a frame waited for its letters");
                let begun = Instant::now();
                while gs.read_back() != *wanted {
                    assert!(begun.elapsed() < Duration::from_secs(60), "{name}, {kind:?}: the letters never came");
                    std::thread::sleep(Duration::from_millis(5));
                    gs.render(&piney_render::Frame::new());
                    gs.render(&frame);
                }
                println!("{name}, {kind:?}: there after {:?}", begun.elapsed());
            }
            if std::env::var("PINEY_SHOTS").is_ok() {
                gs.set_scale(4);
                for (doublings, what) in [(0, "large-0"), (1, "large-1"), (2, "large-2")] {
                    let (rgba, _) = shot(gs, &frame, Pictures { doublings, ..Pictures::default() });
                    keep(gs, &name, kind, &[(what, &rgba)]);
                }
                gs.set_scale(2);
            }
            assert!(shot(gs, &frame, Pictures::default()) == (game, 0), "{name}, {kind:?}: something is left of them");
        }
    }
}
