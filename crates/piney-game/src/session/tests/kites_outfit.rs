//! Not the game's: the `Picture` look (docs/port/rules.md) by the bundled
//! rule Kite's outfit, one frame of Mac Anu drawn with it one way and
//! another. `PINEY_SHOTS=DIR` keeps the pictures.

use piney_data::volume::{Game, Volume};
use piney_render::{Frame, Renderer};

use super::area15::start;
use super::*;
use crate::render::Kind;

/// `frame` under the rules' `lines`.
fn drawn(s: &mut Session, gs: &mut dyn Renderer, frame: &Frame, lines: &[&str]) -> Vec<[u8; 4]> {
    for l in ["off", "outfit green", "hue 0", "saturation 100", "light 100"].iter().chain(lines) {
        s.console(&format!("rule kites_outfit {l}"));
    }
    area15::wait(s, 1);
    gs.set_looks(Mode::looks(s));
    // Nothing first: a frame may blend in the picture before it.
    gs.render(&Frame::new());
    gs.render(frame);
    let (w, h) = gs.target_size();
    let rgba = gs.read_back();
    if let Ok(out) = std::env::var("PINEY_SHOTS") {
        let name = format!("outfit-{}-{}.png", s.env.volume.dir(), lines.join("-").replace(' ', "-"));
        std::fs::write(std::path::Path::new(&out).join(name), piney_data::png::encode(w, h, &rgba)).unwrap();
    }
    rgba.as_chunks().0.to_vec()
}

/// Where two pictures differ.
fn apart(a: &[[u8; 4]], b: &[[u8; 4]]) -> Vec<usize> {
    (0..a.len()).filter(|&i| a[i] != b[i]).collect()
}

/// On every disc he and his face in the HUD wear the outfit the story has him
/// in, the other by the rule, and it alone takes the colour asked for. (The
/// two faces, each drawn by hand, are a little apart all over: a mask that
/// took all of that would turn his hair too.)
#[test]
fn kite_wears_what_the_rule_says() {
    for volume in Volume::PLAYED {
        let iso = crate::check_image(volume.dir());
        if !iso.exists() {
            eprintln!("{}.iso not present; skipped", volume.dir());
            continue;
        }
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let mut s = start(&iso, &archive, None);
        let frame = area15::hold_frame(&mut s, 128, 128, 200);
        let Ok(mut gs) = Kind::Classic.headless(archive) else { return };
        let gs = gs.as_mut();

        let game = drawn(&mut s, gs, &frame, &[]);
        let green = drawn(&mut s, gs, &frame, &["on"]);
        let red = drawn(&mut s, gs, &frame, &["on", "outfit red"]);
        let (own, story) = if volume.game() == Game::Infection { (&green, "green") } else { (&red, "red") };
        assert!(game == *own, "{volume:?}: a new game's Kite is in {story}");
        assert!(drawn(&mut s, gs, &frame, &["on", "outfit story"]) == game, "{volume:?}");

        let outfit = apart(&green, &red);
        assert!(outfit.len() > 1000, "{volume:?}: {} pixels of an outfit", outfit.len());
        let blue = drawn(&mut s, gs, &frame, &["on", "outfit red", "hue 240"]);
        let turned = apart(&red, &blue);
        let outside = turned.iter().filter(|i| outfit.binary_search(i).is_err()).count();
        let bluer = turned.iter().filter(|&&i| blue[i][2] > red[i][2] && blue[i][0] < red[i][0]).count();
        println!(
            "{volume:?}: {} in the outfit, {} turned, {outside} outside, {bluer} bluer",
            outfit.len(),
            turned.len()
        );
        // Red and green may light to one colour at a pixel, and blue not.
        let (many, few) = (turned.len() > 1000, outside * 100 < turned.len());
        assert!(many && few, "{volume:?}: {} turned, {outside} outside", turned.len());
        assert!(bluer * 10 > turned.len() * 9, "{volume:?}: {bluer} bluer of {}", turned.len());
        assert!(drawn(&mut s, gs, &frame, &[]) == game, "{volume:?}: something is left of it");
    }
}
