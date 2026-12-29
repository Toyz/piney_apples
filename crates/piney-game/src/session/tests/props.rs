//! Not the game's: a thing of a mod's own that stands in the world
//! (docs/port/spots.md): seen, in the way or not, examined, put somewhere else
//! and gone; and the example mod of one.
//! `PINEY_SHOTS=DIR` keeps the pictures.

use std::path::Path;

use piney_event::host::PcCommand;
use piney_input::Buttons;
use piney_mods::{Models, Recipe, Shape};
use piney_render::{Cmd, Figures, Frame};
use piney_rules::Point;
use piney_rules::hook::Target;
use piney_rules::put::{Likeness, Person, Put, Site, Spot, Thing, What};

use super::foe_habits::{ask, drill};
use super::no_cheese as nc;
use super::own_menus::shot;
use super::own_models::looked_at;
use super::party_call::mac_anu_with;
use super::people::step_up;
use super::quick_slots::{down, menus, plays, until};
use super::ride::new_game_in_field;
use super::*;

/// The example's signpost, and as big a blade as nobody has.
const POST: &str = "signpost";
const BLADE: &str = "blade";
/// How wide Kite is as he runs: 45, and his step.
const KITE: f32 = 72.5;

fn models_of_mods(s: &Session) -> Figures {
    let post = Shape::Own(Path::new(crate::test_mods::EXAMPLES).join("signposts/models/signpost.glb"));
    let blade = Shape::Disc { file: "cwdhsw02".into(), models: vec!["MDL_cwdhsw02l".into()] };
    let of = |shape| Recipe { shape, pictures: [].into(), on: Vec::new() };
    let models: Models = [(POST.to_string(), of(post)), (BLADE.to_string(), of(blade))].into();
    crate::figures::of(models, true, &s.env.iso, &s.env.archive, s.env.volume)
}

fn stands(who: &str, name: &str, model: &str, solid: i32, [by, aside]: [i32; 2]) -> Put {
    let size = (model == BLADE).then_some(300);
    let thing = Some(Thing { model: model.into(), turn: None, size });
    let what = What::Spot(Site { who: who.into(), name: name.into(), solid, thing, ..Site::default() });
    Put { what, at: Spot::Ahead { by, aside } }
}

/// The things `frame` draws.
fn things(frame: &Frame) -> Vec<&str> {
    let mut all: Vec<_> =
        frame.cmds.iter().filter_map(|c| if let Cmd::Model(m) = c { m.alone() } else { None }).collect();
    all.sort_unstable();
    all
}

fn at(s: &Session, who: &str) -> Option<Point> {
    nc::world(s).state().rules.people.iter().find(|p| p.who == who).map(|p| p.at)
}

/// Whether the action button is on the post.
fn pointed_at(s: &Session) -> bool {
    let id = nc::world(s).command_target_id();
    id.is_some_and(|id| matches!(nc::world(s).rules_target(id), Target::Spot { who, .. } if who == "post"))
}

/// How far Kite is from `p`.
fn off(s: &Session, p: Point) -> f32 {
    let kite = nc::world(s).player().pos().map(f32::from_bits);
    (kite[0] - p.x as f32).hypot(kite[1] - p.y as f32)
}

/// How near Kite comes to `p`, who walks on for `n` frames.
fn nearest(s: &mut Session, p: Point, n: u32) -> f32 {
    (0..n).map(|_| (area15::hold_frame(s, 128, 0, 1), off(s, p)).1).fold(f32::MAX, f32::min)
}

fn seen_and_solid(mut s: Session, called: &str) {
    drill(&mut s);
    let mut pad = Pad::default();
    let figures = models_of_mods(&s);
    // The town's name has been over the picture.
    area15::wait(&mut s, 150);
    let solid = 90;
    ask(&mut s, &vec![stands("post", "Post", POST, solid, [330, 0]), stands("blade", "", BLADE, 0, [330, 220])]);
    until(&mut s, &mut pad, "nothing stands there", |s| at(s, "post").is_some() && at(s, "blade").is_some());
    let frame = area15::hold_frame(&mut s, 128, 128, 3);
    assert_eq!(things(&frame), [BLADE, POST], "{called}");
    looked_at(&mut s, &frame, &figures, &format!("props-{called}"));

    // After a save state too: he comes no nearer than its edge, where the
    // button is on it.
    let iso = s.env.iso.clone();
    let mut s = nc::through_a_state_file(&iso, s, &format!("props-{called}"));
    drill(&mut s);
    let post = at(&s, "post").expect("the post after a state");
    let near = nearest(&mut s, post, 40);
    println!("{called}: he comes to {near} from its middle");
    assert!((near - solid as f32 - KITE).abs() < 10.0, "{called}: {near} from its middle");
    until(&mut s, &mut pad, "the button is not on it", pointed_at);

    // Put again it is where it is put, and in nobody's way.
    ask(&mut s, &vec![stands("post", "", POST, 0, [200, 0])]);
    until(&mut s, &mut pad, "it has not moved", |s| at(s, "post").is_some_and(|p| p != post));
    let frame = area15::hold_frame(&mut s, 128, 128, 1);
    assert_eq!(things(&frame).iter().filter(|t| **t == POST).count(), 1, "{called}");
    let there = at(&s, "post").unwrap();
    let near = nearest(&mut s, there, 40);
    assert!(near < 20.0, "{called}: {near} from the middle of what is not solid");

    s.console("rule drill off");
    let frame = area15::hold_frame(&mut s, 128, 128, 3);
    assert_eq!((things(&frame).len(), at(&s, "post")), (0, None), "{called}");
}

#[test]
fn a_thing_stands_where_it_is_put() {
    for volume in Volume::PLAYED {
        let Some(s) = mac_anu_with(volume.dir(), &[]) else { continue };
        seen_and_solid(s, &format!("{}-town", volume.dir()));
    }
    for disc in ["infection", "outbreak-jp"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        until(&mut s, &mut Pad::default(), "not in play", plays);
        seen_and_solid(s, &format!("{disc}-field"));
    }
}

/// The example mod `mods/signposts`, played: who comes into a field finds one
/// that is turned to the dungeon.
#[test]
fn a_signpost_shows_the_way() {
    crate::test_mods::load();
    let Some((mut s, _)) = new_game_in_field("infection") else { return };
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    s.console("rule signposts on");
    let piney_rules::hook::Place::Field { area } = nc::world(&s).rules_place().expect("a place") else {
        panic!("no field")
    };
    let [a, b, c] = area.words;
    assert!(s.console_line(&format!("gate {} {b} {c}", a + 1)).starts_with("to "));
    until(&mut s, &mut pad, "no signpost", |s| at(s, "post").is_some());
    let dungeon = nc::world(&s).state().rules.entrance.expect("the dungeon");
    let post = at(&s, "post").unwrap();
    let round = |d: i32| (d as f32 + 24000.0).rem_euclid(48000.0) - 24000.0;
    let way = round(dungeon.x - post.x).atan2(-round(dungeon.y - post.y)).to_degrees();
    let person = nc::world(&s).people().find(|p| p.who == "post").expect("the post");
    let turn = f32::from_bits(person.pc.core.ch.dirc[2]).to_degrees();
    let apart = (turn - way + 180.0).rem_euclid(360.0) - 180.0;
    assert!(apart.abs() < 12.0, "it looks to {turn}, and the way is {way}");
    let frame = area15::hold_frame(&mut s, 128, 128, 5);
    assert_eq!(things(&frame), [POST]);

    // What is written on it.
    step_up(&mut s, &mut pad, post);
    until(&mut s, &mut pad, "the button is not on it", pointed_at);
    down(&mut s, &mut pad, confirm(Volume::Inf), 1);
    until(&mut s, &mut pad, "nothing to read", |s| menus(s).msg.window_status != 0);
    down(&mut s, &mut pad, Buttons::NONE, 60);
    shot(&mut s, "signpost-read");
}

/// A field goes round: what stands past its one edge is before the eyes of who
/// comes to its other, a thing and a person alike.
#[test]
fn they_are_seen_over_the_edge() {
    let Some((mut s, _)) = new_game_in_field("infection") else { return };
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    drill(&mut s);
    let bounds = nc::world(&s).area().core().hits.bounds.expect("a field's bounds").map(f32::from_bits);
    let kite = nc::world(&s).player().pos().map(f32::from_bits);
    let [x, y, z] = [bounds[2] - 150.0, kite[1], kite[2]].map(|v| (v / 10.0) as i16);
    nc::world_mut(&mut s).pc_command(PcCommand::Put { pc: 0, x, y, z });
    down(&mut s, &mut pad, Buttons::NONE, 5);
    let over = |by: f32| Spot::At(Point { x: (bounds[0] + by) as i32, y: kite[1] as i32 });
    let who = Person { who: "one".into(), look: Likeness::Member(15), ..Person::default() };
    let thing = Put { at: over(200.0), ..stands("post", "", POST, 0, [0, 0]) };
    ask(&mut s, &vec![thing, Put { what: What::Person(who), at: over(300.0) }]);
    until(&mut s, &mut pad, "they do not come", |s| nc::world(s).state().rules.people.len() == 2);
    let frame = area15::hold_frame(&mut s, 128, 128, 5);
    let far = |of: &dyn Fn(&piney_render::ModelDraw) -> bool| {
        let model = frame.cmds.iter().find_map(|c| if let Cmd::Model(m) = c { of(m).then_some(m) } else { None });
        // How deep in the picture, before or behind the eye.
        model.map(|m| m.nodes.first().unwrap_or(&m.to_screen)[3][3].abs())
    };
    let [post, one] = [far(&|m| m.alone().is_some()), far(&|m| m.file == "chb1body")];
    println!("the post {post:?} deep, the person {one:?}");
    assert!(post.is_some_and(|w| w < 3000.0) && one.is_some_and(|w| w < 3000.0), "{post:?} and {one:?}");
}
