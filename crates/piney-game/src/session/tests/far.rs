//! The draw distance (docs/port/launcher.md): more is drawn, and the game is
//! the same. What `dispSW` runs within 7,000 draws from `ccRand`, so one roll
//! of a far fire or breath would be another game from there on.

use std::hash::{DefaultHasher, Hash, Hasher};

use super::frame_times::{CASES, begun, play};
use super::*;
use crate::mode::Hud;

/// A frame of the game: the events, the generators, everyone's place and HP,
/// and the hit list, which is told in short.
type Told = [String; 4];

/// The scene `name` for `frames` frames of play at the draw distance: each
/// frame's [`Told`], and all the commands they drew; None with no disc.
fn played(name: &str, draw_distance: f32, frames: u32) -> Option<(Vec<Told>, usize)> {
    let c = CASES.iter().find(|c| c.name == name)?;
    let mut s = (c.make)()?;
    s.set_hud(Hud { draw_distance, ..Default::default() });
    let (mut pad, mut from, mut told, mut drawn) = (Pad::default(), None, Vec::new(), 0);
    for f in 0..frames + 16_000 {
        pad.read(&play(&mut s, c.player, f));
        let frame = s.step(&pad);
        let events = format!("{:?}", s.take_events());
        if from.is_none() && begun(&s, c.since) {
            from = Some(f);
        }
        let Some(from) = from else { continue };
        let Stage::Area(a) = &s.stage else { panic!("{name}: not in The World") };
        let w = a.world();
        let main = &w.state().main;
        let stand: Vec<_> = w.combat().scene.chars.iter().map(|c| (c.pos, c.hp)).collect();
        let mut hits = DefaultHasher::new();
        postcard::to_allocvec(&w.place_hits().models).unwrap().hash(&mut hits);
        told.push([
            events,
            format!("{:?} {:?}", main.gens, main.field_rand),
            format!("{stand:?}"),
            hits.finish().to_string(),
        ]);
        drawn += frame.cmds.len();
        if f - from >= frames {
            return Some((told, drawn));
        }
    }
    panic!("{name}: never began");
}

/// Kite hunting through a field and walking a dungeon: the same frame by
/// frame at the game's own distance and at the longest, where the field
/// draws more. `PINEY_REACH=100` plays the game's own twice.
fn same_game(name: &str, frames: u32) {
    let reach = std::env::var("PINEY_REACH").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(150.0) / 100.0;
    let (Some(near), Some(far)) = (played(name, 1.0, frames), played(name, reach, frames)) else { return };
    for (k, what) in ["events", "generators", "places", "hits"].iter().enumerate() {
        let first = near.0.iter().zip(&far.0).enumerate().find(|(_, (a, b))| a[k] != b[k]);
        let told = first.map(|(f, (a, b))| format!("frame {f}\nnear {:.800}\nfar  {:.800}", a[k], b[k]));
        assert!(told.is_none(), "{name}: other {what} at a longer distance, first at {}", told.unwrap_or_default());
    }
    println!("{name}: {} commands near, {} far", near.1, far.1);
    assert!(reach == 1.0 || !name.starts_with("field") || far.1 > near.1, "{name}: nothing more drawn far");
}

#[test]
fn a_field_is_the_same_game_at_a_longer_draw_distance() {
    same_game("field", 900);
}

#[test]
fn a_harder_field_is_the_same_game_at_a_longer_draw_distance() {
    same_game("field-high", 900);
}

#[test]
fn a_dungeon_is_the_same_game_at_a_longer_draw_distance() {
    same_game("dungeon", 400);
}

/// The town with a dog that runs: its dust rolls dice while it is seen, by
/// the game's fade and not the port's.
#[test]
fn dun_loireag_is_the_same_game_at_a_longer_draw_distance() {
    same_game("dun-loireag", 300);
}

/// Every scene of the timing test, or those `PINEY_SCENE` names (some of the
/// bosses take minutes to begin).
#[test]
#[ignore = "every measured scene twice, for a release build"]
fn every_scene_is_the_same_game_at_a_longer_draw_distance() {
    let wanted = std::env::var("PINEY_SCENE").unwrap_or_default();
    for c in CASES.iter().filter(|c| wanted.is_empty() || wanted.split(',').any(|w| w == c.name)) {
        same_game(c.name, 900);
    }
}
