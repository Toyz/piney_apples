//! Not the game's: a thing of a mod's own that stands in the world
//! (docs/port/spots.md): seen, in the way or not, examined, put somewhere else
//! and gone; and the example mod of one.
//! `PINEY_SHOTS=DIR` keeps the pictures.

use std::collections::BTreeSet;

use piney_event::host::PcCommand;
use piney_input::Buttons;
use piney_mods::{Models, Recipe, Shape};
use piney_render::{Cmd, Figures, Frame};
use piney_rules::Point;
use piney_rules::ground::Ground;
use piney_rules::hook::Target;
use piney_rules::put::{Lamp, Likeness, Person, Put, Site, Solid, Spot, Thing, What};
use piney_world::shape::{Face, Solids};

use super::figures::drawn;
use super::foe_habits::{ask, drill};
use super::no_cheese as nc;
use super::own_menus::shot;
use super::own_models::looked_at;
use super::party_call::mac_anu_with;
use super::people::step_up;
use super::quick_slots::{down, menus, plays, until};
use super::ride::new_game_in_field;
use super::*;
use crate::render::Kind;

/// The example's signpost, and as big a blade as nobody has.
const POST: &str = "signpost";
const BLADE: &str = "blade";
/// How wide Kite is as he runs: 45, and his step.
const KITE: f32 = 72.5;

fn models_of_mods(s: &Session) -> Figures {
    let post = crate::test_mods::shape("signpost");
    let blade = Shape::Disc { file: "cwdhsw02".into(), models: vec!["MDL_cwdhsw02l".into()] };
    let of = |shape| Recipe::of(shape);
    let lookout = crate::test_mods::shape("lookout");
    let models = [(POST.to_string(), of(post)), (BLADE.to_string(), of(blade)), ("lookout".to_string(), of(lookout))];
    let models: Models = models.into();
    crate::figures::of(models, true, &s.env.iso, &s.env.archive, s.env.volume)
}

fn stands(who: &str, name: &str, model: &str, solid: i32, [by, aside]: [i32; 2]) -> Put {
    let size = (model == BLADE).then_some(300);
    let thing = Some(Thing { model: model.into(), size, ..Thing::default() });
    let solid = (solid > 0).then_some(Solid::Round(solid));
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

/// From one place to another, the shorter way: a field goes round.
fn round(d: f32) -> f32 {
    (d + 24000.0).rem_euclid(48000.0) - 24000.0
}

/// How far Kite is from `p`.
fn off(s: &Session, p: Point) -> f32 {
    let kite = nc::world(s).player().pos().map(f32::from_bits);
    round(kite[0] - p.x as f32).hypot(round(kite[1] - p.y as f32))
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

/// Steps of 20 to a deck 120 high with a wall behind it, going up the way one
/// comes who has them before him; and another thing by its own name.
const STEPS: &str = "steps";
const DECK: f32 = 120.0;
const STEP: f32 = 20.0;
const WIDE: f32 = 200.0;
const WALL: f32 = 480.0;

fn solid_of(name: &str, from: &piney_data::keyed::Source) -> Result<Solids, String> {
    match name {
        STEPS => Ok(steps().into()),
        "lookout" => crate::figures::solids_of(name, &Recipe::of(crate::test_mods::shape(name)), from),
        _ => crate::figures::solids(name, from),
    }
}

fn steps() -> Vec<Face> {
    let side = |a: [f32; 2], b: [f32; 2]| {
        let v = |x: f32, [y, z]: [f32; 2]| glam::vec3(x, y, z);
        let [p, q, r, s] = [v(-WIDE, a), v(WIDE, a), v(WIDE, b), v(-WIDE, b)];
        [[p, q, r], [p, r, s]].map(|at| Face { at, ground: Ground::named("Wood").unwrap() })
    };
    let steps = (0..(DECK / STEP) as i32).map(|i| [i as f32 * 30.0, i as f32 * STEP]);
    let steps = steps.flat_map(|[y, z]| {
        let far = if z + STEP < DECK { y + 30.0 } else { WALL };
        [side([y, z], [y, z + STEP]), side([y, z + STEP], [far, z + STEP])]
    });
    steps.chain([side([WALL, DECK], [WALL, 400.0])]).flatten().collect()
}

pub(super) fn read_solid() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| piney_world::shape::read_by(solid_of));
}

pub(super) fn height(s: &Session) -> f32 {
    f32::from_bits(nc::world(s).player().pos()[2])
}

/// What is solid by its shape has steps to go up and a wall that holds, is the
/// same after a save state, and goes with its rule.
#[test]
fn one_goes_up_the_steps_of_a_thing() {
    read_solid();
    for volume in Volume::PLAYED {
        let Some(mut s) = mac_anu_with(volume.dir(), &[]) else { continue };
        let (called, mut pad) = (volume.dir(), Pad::default());
        drill(&mut s);
        area15::wait(&mut s, 150);
        let ground = height(&s);
        let thing = Some(Thing { model: STEPS.into(), unseen: true, ..Thing::default() });
        let what = What::Spot(Site { who: STEPS.into(), solid: Some(Solid::Shaped), thing, ..Site::default() });
        ask(&mut s, &vec![Put { what, at: Spot::Ahead { by: 200, aside: 0 } }]);
        until(&mut s, &mut pad, "no steps", |s| at(s, STEPS).is_some());
        let steps = at(&s, STEPS).unwrap();
        let mut way: Vec<[f32; 2]> = Vec::new();
        for _ in 0..90 {
            let frame = area15::hold_frame(&mut s, 128, 0, 1);
            assert_eq!(things(&frame), [""; 0], "{called}: it is seen");
            way.push([off(&s, steps), height(&s) - ground]);
        }
        let last = *way.last().unwrap();
        println!("{called}: he comes to {last:?}");
        assert!((last[1] - DECK).abs() < 1.0, "{called}: {way:?}");
        assert!((WALL - KITE - 5.0..WALL - 40.0).contains(&last[0]), "{called}: {way:?}");
        assert!(way.iter().any(|[_, z]| (1.0..DECK - 1.0).contains(z)), "{called}: {way:?}");
        let on = match nc::world(&s).player() {
            piney_world::world::Kite::Built(kite) => kite.spc.hit_attribute,
            piney_world::world::Kite::Starting { .. } => 0,
        };
        assert_eq!(on & 0x00f0_f0f0, 0x0070_c0e0, "{called}: on wood");

        let iso = s.env.iso.clone();
        let mut s = nc::through_a_state_file(&iso, s, &format!("steps-{called}"));
        drill(&mut s);
        area15::hold_frame(&mut s, 128, 128, 5);
        assert!((height(&s) - ground - DECK).abs() < 1.0, "{called}: after a state");
        s.console("rule drill off");
        area15::hold_frame(&mut s, 128, 128, 30);
        assert_eq!((height(&s), at(&s, STEPS)), (ground, None), "{called}: after its rule");
    }
}

/// A wall 4 m wide and 2 high, a half of each material: `colour`, or what its
/// name says.
fn wall(materials: [&str; 2], colour: glam::Vec4) -> piney_glb::Shape {
    use piney_glb::{Alpha, Material, Mesh, Shape, Vertex};
    let half = |(k, x): (usize, f32)| {
        let corner = |[s, t]: [f32; 2]| {
            let place = glam::vec3(x + 2.0 * s, 2.0 * (1.0 - t), 0.0);
            Vertex { place, normal: glam::Vec3::Z, st: [s, t], on: Vec::new() }
        };
        let vertices = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]].map(corner).into();
        let triangles = vec![[0, 1, 2], [0, 2, 3]];
        Mesh { name: format!("half {k}"), material: Some(k), vertices, triangles, ..Mesh::default() }
    };
    let material = |name: &str| Material {
        name: name.into(),
        picture: None,
        colour,
        alpha: Alpha::Unused,
        clamps: [false; 2],
        unlit: false,
    };
    Shape {
        meshes: [(0, -2.0), (1, 0.0)].map(half).into(),
        materials: materials.map(material).into(),
        ..Shape::default()
    }
}

/// Kite some way down the street, off the gate's light, before the model
/// `wall`.
fn before_the_wall(s: &mut Session) -> Frame {
    area15::hold_frame(s, 128, 0, 110);
    drill(s);
    area15::wait(s, 150);
    ask(s, &vec![stands("wall", "", "wall", 0, [330, 0])]);
    until(s, &mut Pad::default(), "no wall", |s| at(s, "wall").is_some());
    area15::hold_frame(s, 128, 128, 3)
}

/// The pixels of `frame` that `figures` draw otherwise than nothing does, by
/// each renderer.
fn seen(s: &mut Session, frame: &Frame, figures: &Figures, called: &str) -> Vec<(&'static str, Vec<[u8; 3]>)> {
    let mut all = Vec::new();
    for (kind, by) in [(Kind::Classic, "classic"), (Kind::Modern, "modern")] {
        let Ok(mut gs) = kind.headless(s.env.archive.clone()) else { break };
        let [with, without] = [figures.clone(), Figures::default()].map(|f| {
            let which = if f.make.is_some() { "with" } else { "without" };
            gs.set_figures(f);
            drawn(s, gs.as_mut(), frame, &["off"], &format!("{called}-{which}-{by}"))
        });
        let both = with.as_chunks::<4>().0.iter().zip(without.as_chunks::<4>().0);
        all.push((by, both.filter(|(a, b)| a != b).map(|(&[r, g, b, _], _)| [r, g, b]).collect()));
    }
    all
}

/// A material of a mod's own model that names a picture of the disc's is drawn
/// with that; one whose file the disc has not is in its own colour.
#[test]
fn a_wall_wears_a_picture_of_the_discs() {
    let file = std::env::temp_dir().join(format!("piney-wall-{}.glb", std::process::id()));
    let red = glam::vec4(1.0, 0.0, 0.0, 1.0);
    let shape = wall(["Street town01+TEX_sr1roa1 Unlit Stone.001", "town99+TEX_none Unlit"], red);
    std::fs::write(&file, piney_glb::write(&shape)).unwrap();
    for volume in Volume::PLAYED {
        let Some(mut s) = mac_anu_with(volume.dir(), &[]) else { continue };
        let models: Models = [("wall".to_string(), Recipe::of(Shape::Own(file.clone().into())))].into();
        let figures = crate::figures::of(models, true, &s.env.iso, &s.env.archive, volume);
        let figure = figures.make.as_ref().unwrap()("wall").expect("a figure");
        let shape = figure.by_itself().expect("a shape");
        let town = s.env.archive.inflate_named("town01").unwrap();
        let theirs = piney_render::pictures_of(&piney_data::ccs::Ccs::parse(town).unwrap()).unwrap();
        let cobbles = theirs.iter().find(|p| p.name == "TEX_sr1roa1").expect("the town's cobbles");
        let ours = |k: usize| &shape.pictures[shape.materials[k].picture.unwrap()];
        assert_eq!(ours(0).name, "TEX_sr1roa1", "{volume}");
        assert!(ours(0).data == cobbles.png(), "{volume}: the picture is another");
        assert_eq!(ours(1).data, piney_data::png::encode(1, 1, &[255, 0, 0, 255]), "{volume}: its own colour");

        let frame = before_the_wall(&mut s);
        assert_eq!(things(&frame), ["wall"], "{volume}");
        if volume != Volume::Inf {
            continue;
        }
        looked_at(&mut s, &frame, &figures, "wall");
        for (by, pixels) in seen(&mut s, &frame, &figures, "worn") {
            let (red, others): (Vec<&[u8; 3]>, Vec<&[u8; 3]>) =
                pixels.iter().partition(|[r, g, b]| *r > 250 && g.max(b) < &4);
            let (red, others) = (red.len(), BTreeSet::from_iter(others));
            println!("{by}: {red} pixels of {} are red, the others of {} colours", pixels.len(), others.len());
            assert!(red > 1000 && pixels.len() - red > 1000, "{by}: {red} of {}", pixels.len());
            assert!(others.len() > 100, "{by}: the cobbles in {} colours", others.len());
        }
    }
    std::fs::remove_file(&file).unwrap();
}

/// What is painted at a wall's corners is seen as it is where no light falls
/// on it, as on the town's own houses, and by the town's light where it does.
#[test]
fn a_wall_is_painted_with_light() {
    let Some(mut s) = mac_anu_with("infection", &[]) else { return };
    let mut shape = wall(["Paint Unlit.001", "Paint"], glam::Vec4::ONE);
    // Half of the red a screen has, and all the green.
    let paint = [glam::vec4(0.214_041, 0.0, 0.0, 1.0), glam::vec4(0.0, 1.0, 0.0, 1.0)];
    for (mesh, colour) in shape.meshes.iter_mut().zip(paint) {
        mesh.colours = vec![colour; mesh.vertices.len()];
    }
    let file = std::env::temp_dir().join(format!("piney-paint-{}.glb", std::process::id()));
    std::fs::write(&file, piney_glb::write(&shape)).unwrap();
    let models: Models = [("wall".to_string(), Recipe::of(Shape::Own(file.clone().into())))].into();
    let figures = crate::figures::of(models, true, &s.env.iso, &s.env.archive, Volume::Inf);
    let frame = before_the_wall(&mut s);
    for (by, pixels) in seen(&mut s, &frame, &figures, "paint") {
        let many = |of: &dyn Fn([u8; 3]) -> bool| pixels.iter().filter(|&&p| of(p)).count();
        let unlit = many(&|[r, g, b]| r.abs_diff(127) < 3 && [g, b] == [0, 0]);
        let lit = many(&|[r, g, b]| [r, b] == [0, 0] && (30..=255).contains(&g));
        println!("{by}: {unlit} pixels as painted, {lit} by the town's light");
        assert!(unlit > 1000 && lit > 1000, "{by}: {unlit} and {lit} pixels");
    }
    std::fs::remove_file(&file).unwrap();
}

/// A floor of `cuts` squares each way, 80 m wide, 3 m over the ground it is put
/// on.
fn floor(cuts: u16) -> piney_glb::Shape {
    let mut shape = wall(["Floor Unlit", "Nothing"], glam::vec4(1.0, 0.0, 0.0, 1.0));
    shape.meshes.truncate(1);
    let step = 80.0 / f32::from(cuts);
    let across = cuts + 1;
    let corner = |k: u16| {
        let [x, z] = [k % across, k / across].map(|n| f32::from(n) * step - 40.0);
        piney_glb::Vertex { place: glam::vec3(x, 3.0, z), normal: glam::Vec3::Y, st: [0.0; 2], on: Vec::new() }
    };
    let square = |k: u16| {
        let [a, b] = [k, k + across].map(u32::from);
        [[a, b, b + 1], [a, b + 1, a + 1]]
    };
    let floor = &mut shape.meshes[0];
    floor.vertices = (0..across * across).map(corner).collect();
    floor.triangles = (0..cuts * across).filter(|k| k % across < cuts).flat_map(square).collect();
    shape
}

/// A floor of two triangles that pass under the camera lies in the same fog as
/// one cut into small ones.
#[test]
fn a_floor_of_two_triangles_lies_in_the_fog() {
    let Some(mut s) = mac_anu_with("infection", &[]) else { return };
    let file = |cuts: u16| std::env::temp_dir().join(format!("piney-floor-{cuts}-{}.glb", std::process::id()));
    let frame = before_the_wall(&mut s);
    let seen_with = |s: &mut Session, cuts: u16| {
        std::fs::write(file(cuts), piney_glb::write(&floor(cuts))).unwrap();
        let models: Models = [("wall".to_string(), Recipe::of(Shape::Own(file(cuts).into())))].into();
        let figures = crate::figures::of(models, true, &s.env.iso, &s.env.archive, Volume::Inf);
        seen(s, &frame, &figures, &format!("floor-{cuts}"))
    };
    let [whole, cut] = [1, 160].map(|cuts| seen_with(&mut s, cuts));
    for ((by, whole), (_, cut)) in whole.iter().zip(&cut) {
        let shades = |of: &[[u8; 3]]| -> BTreeSet<u8> { of.iter().map(|p| p[0]).collect() };
        // As many pixels of every shade, from the nearest to the farthest.
        let sorted = |of: &[[u8; 3]]| {
            let mut all = of.to_vec();
            all.sort_unstable();
            all
        };
        let [a, b] = [whole, cut].map(|p| sorted(p));
        println!(
            "{by}: {} and {} pixels in {} and {} shades",
            a.len(),
            b.len(),
            shades(whole).len(),
            shades(cut).len()
        );
        assert!(a.len() > 10_000 && a.len().abs_diff(b.len()) < a.len() / 100, "{by}: {} and {}", a.len(), b.len());
        assert!(shades(cut).len() > 10, "{by}: no fog to speak of");
        for k in (0..100).map(|k| k * a.len().min(b.len()) / 100) {
            let far = (0..3).map(|c| a[k][c].abs_diff(b[k][c])).max().unwrap();
            assert!(far < 6, "{by}: {:?} and {:?} at {k} of {}", a[k], b[k], a.len());
        }
    }
    for cuts in [1, 160] {
        std::fs::remove_file(file(cuts)).unwrap();
    }
}

/// Kite walks to `to` for at most `n` frames, whichever way the camera looks:
/// the stick turns by what his last step was off by.
pub(super) fn walk_to(s: &mut Session, to: [f32; 2], n: u32) {
    use std::f32::consts::{PI, TAU};
    let here = |s: &Session| nc::world(s).player().pos().map(f32::from_bits);
    let mut stick = 0.0_f32;
    for _ in 0..n {
        let [x, y, ..] = here(s);
        let [far, up] = [to[0] - x, to[1] - y].map(round);
        if far.hypot(up) < 40.0 {
            break;
        }
        let [lx, ly] = [128.0 + 127.0 * stick.sin(), 128.0 - 127.0 * stick.cos()].map(|v| v as u8);
        area15::hold_frame(s, lx, ly, 1);
        let now = here(s);
        let step = [now[0] - x, now[1] - y].map(round);
        if step[0].hypot(step[1]) > 1.0 {
            let off = far.atan2(up) - step[0].atan2(step[1]);
            stick += 0.3 * ((off + PI).rem_euclid(TAU) - PI);
        }
    }
}

/// The example mod `mods/lookout`, played: Kite goes round to its stair and up
/// to the chest on its deck, and its rails keep him there.
#[test]
fn a_lookout_is_climbed() {
    read_solid();
    crate::test_mods::load();
    let Some((mut s, _)) = new_game_in_field("infection") else { return };
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    s.console("rule lookout on");
    s.console("god");
    let piney_rules::hook::Place::Field { area } = nc::world(&s).rules_place().expect("a place") else {
        panic!("no field")
    };
    let [a, b, c] = area.words;
    assert!(s.console_line(&format!("gate {} {b} {c}", a + 1)).starts_with("to "));
    until(&mut s, &mut pad, "no lookout", |s| at(s, "lookout").is_some());
    let tower = at(&s, "lookout").unwrap();
    let low = tower.z.expect("how high it stands") as f32;
    let person = nc::world(&s).people().find(|p| p.who == "lookout").expect("the lookout");
    let turn = f32::from_bits(person.pc.core.ch.dirc[2]);
    let front = |by: f32| [tower.x as f32 + by * turn.sin(), tower.y as f32 - by * turn.cos()];
    let figures = models_of_mods(&s);
    let frame = area15::hold_frame(&mut s, 128, 128, 5);
    looked_at(&mut s, &frame, &figures, "lookout-far");
    walk_to(&mut s, front(1300.0), 400);
    walk_to(&mut s, front(1000.0), 40);
    let frame = area15::hold_frame(&mut s, 128, 128, 5);
    assert_eq!(things(&frame), ["lookout"]);
    looked_at(&mut s, &frame, &figures, "lookout");
    walk_to(&mut s, front(0.0), 400);
    let up = height(&s) - low;
    println!("on the deck he is {up} up, {} from its middle", off(&s, tower));
    // The chest has the middle.
    assert!((up - 240.0).abs() < 1.0 && off(&s, tower) < 130.0, "{up} up, {} from its middle", off(&s, tower));
    let frame = area15::hold_frame(&mut s, 128, 128, 5);
    looked_at(&mut s, &frame, &figures, "lookout-deck");
    let on_the_deck = |t: &nc::Thing| (f32::from_bits(t.at[2]) - low - 240.0).abs() < 1.0;
    let chest = nc::things(&s).iter().filter(|t| on_the_deck(t)).count();
    assert_eq!(chest, 1, "the chest on the deck");

    // Over the rail nobody goes, be it at the back or at a side.
    s.console("kill");
    let aside = |by: f32| [tower.x as f32 + by * turn.cos(), tower.y as f32 + by * turn.sin()];
    for to in [aside(-500.0), aside(500.0)] {
        walk_to(&mut s, to, 90);
        println!("at its rail he is {} from its middle", off(&s, tower));
        assert!((height(&s) - low - 240.0).abs() < 1.0, "{} up at its rail", height(&s) - low);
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
    let [x, y] = [dungeon.x - post.x, dungeon.y - post.y].map(|d| round(d as f32));
    let way = x.atan2(-y).to_degrees();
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
/// comes to its other, a thing and a person alike, and in his way.
/// The red light on Kite in `frame`, which no light of the game's is.
fn red(frame: &Frame) -> f32 {
    let lit = frame.cmds.iter().filter_map(|c| match c {
        Cmd::Model(m) if m.file.starts_with("ctu1") => m.lights.as_ref(),
        _ => None,
    });
    lit.flat_map(|l| l.colours).filter(|[_, g, b]| (*g, *b) == (0.0, 0.0)).map(|[r, ..]| r).fold(0.0, f32::max)
}

fn lamp(who: &str, reach: Option<i32>, by: i32) -> Put {
    let shines = vec![Lamp { colour: [255, 0, 0], reach, x: 0, y: 0, up: 200 }];
    let what = What::Spot(Site { who: who.into(), shines, ..Site::default() });
    Put { what, at: Spot::Ahead { by, aside: 0 } }
}

/// A spot shines on who is within its reach, less the farther they are, and
/// without one on everybody, as bright as it is anywhere.
fn lit(mut s: Session, called: &str) {
    drill(&mut s);
    let mut pad = Pad::default();
    assert_eq!(red(&area15::hold_frame(&mut s, 128, 128, 3)), 0.0, "{called}");
    ask(&mut s, &vec![lamp("lamp", Some(1000), 300)]);
    until(&mut s, &mut pad, "no lamp", |s| at(s, "lamp").is_some());
    let near = red(&area15::hold_frame(&mut s, 128, 128, 3));
    assert!((0.5..1.8).contains(&near), "{called}: {near}");

    let iso = s.env.iso.clone();
    let mut s = nc::through_a_state_file(&iso, s, &format!("lamp-{called}"));
    drill(&mut s);
    let after = red(&area15::hold_frame(&mut s, 128, 128, 3));
    assert!((after - near).abs() < 0.05, "{called}: {after} and not {near}");

    let was = at(&s, "lamp");
    ask(&mut s, &vec![lamp("lamp", Some(200), 600)]);
    until(&mut s, &mut pad, "it has not moved", |s| at(s, "lamp") != was);
    assert_eq!(red(&area15::hold_frame(&mut s, 128, 128, 3)), 0.0, "{called}: out of its reach");
    ask(&mut s, &vec![lamp("moon", None, 1500)]);
    until(&mut s, &mut pad, "no moon", |s| at(s, "moon").is_some());
    assert_eq!(red(&area15::hold_frame(&mut s, 128, 128, 3)), 2.0, "{called}: everywhere");

    // One that looks at Kite from 400 away has its lamp as far before it: over him.
    let thing = Thing { model: BLADE.into(), turn: Some(90), size: Some(50), ..Thing::default() };
    let shines = vec![Lamp { colour: [255, 0, 0], reach: Some(500), x: 0, y: -800, up: 100 }];
    let what = What::Spot(Site { who: "moon".into(), thing: Some(thing), shines, ..Site::default() });
    let kite = nc::world(&s).player().pos().map(f32::from_bits);
    ask(&mut s, &vec![Put { what, at: Spot::At(Point::on(kite[0] as i32 - 400, kite[1] as i32)) }]);
    until(&mut s, &mut pad, "no blade", |s| at(s, "moon").is_some_and(|p| (p.x - kite[0] as i32 + 400).abs() < 2));
    let turned = red(&area15::hold_frame(&mut s, 128, 128, 3));
    assert!(turned > 1.2, "{called}: {turned} right under it");
    s.console("rule drill off");
    assert_eq!(red(&area15::hold_frame(&mut s, 128, 128, 3)), 0.0, "{called}: it is off");
}

#[test]
fn a_lamp_shines_on_who_is_near() {
    for volume in Volume::PLAYED {
        let Some((mut s, _)) = new_game_in_field(volume.dir()) else { continue };
        until(&mut s, &mut Pad::default(), "not in play", plays);
        lit(s, volume.dir());
    }
}

#[test]
fn they_are_seen_over_the_edge() {
    let Some((mut s, _)) = new_game_in_field("infection") else { return };
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    drill(&mut s);
    let figures = models_of_mods(&s);
    // He looks down the map, along -y, and stands close to that edge.
    let bounds = nc::world(&s).area().core().hits.bounds.expect("a field's bounds").map(f32::from_bits);
    let kite = nc::world(&s).player().pos().map(f32::from_bits);
    let [x, y, z] = [kite[0], bounds[1] + 150.0, kite[2]].map(|v| (v / 10.0) as i16);
    nc::world_mut(&mut s).pc_command(PcCommand::Put { pc: 0, x, y, z });
    down(&mut s, &mut pad, Buttons::NONE, 5);
    let over = |aside: i32| Spot::At(Point::on(kite[0] as i32 + aside, bounds[3] as i32 - 250));
    let who = Person { who: "one".into(), look: Likeness::Member(15), ..Person::default() };
    let thing = Put { at: over(0), ..stands("post", "", POST, 90, [0, 0]) };
    ask(&mut s, &vec![thing, Put { what: What::Person(who), at: over(160) }]);
    until(&mut s, &mut pad, "they do not come", |s| nc::world(s).state().rules.people.len() == 2);
    let frame = area15::hold_frame(&mut s, 128, 128, 5);
    looked_at(&mut s, &frame, &figures, "props-over-the-edge");
    // How far aside in the picture, and how deep.
    let place = |of: &dyn Fn(&piney_render::ModelDraw) -> bool| {
        let model = frame.cmds.iter().find_map(|c| if let Cmd::Model(m) = c { of(m).then_some(m) } else { None });
        let [x, _, _, w] = model.map(|m| m.nodes.first().unwrap_or(&m.to_screen)[3]).expect("it is drawn");
        [x / w, w]
    };
    let [post, one] = [place(&|m| m.alone().is_some()), place(&|m| m.file == "chb1body")];
    println!("the post {post:?}, the person {one:?}");
    assert!([post, one].iter().all(|[_, w]| (1.0..3000.0).contains(w)), "{post:?} and {one:?}");
    assert!((post[0] - one[0]).abs() < 200.0, "{post:?} and {one:?}");

    // Told of, they are on the map; and nobody walks through the post.
    let there = at(&s, "post").unwrap();
    assert_eq!([there.x, there.y], [kite[0] as i32, bounds[3] as i32 - 250]);
    let near = nearest(&mut s, there, 40);
    assert!((near - 90.0 - KITE).abs() < 10.0, "{near} from its middle");
}
