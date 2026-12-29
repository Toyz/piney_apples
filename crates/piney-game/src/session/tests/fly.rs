//! Not the game's: the console's `fly` and `solids` (docs/port/eye.md), and the eye
//! of another program (docs/port/toolset.md).
//! `PINEY_SHOTS=DIR` keeps `fly_shots`'.

use glam::Vec3;
use piney_battle::camera::CamId;
use piney_rules::hook::Target;
use piney_world::eye::{Eye, Stands};

use super::no_cheese as nc;
use super::ride::new_game_in_field;
use super::*;
use crate::extra::stage::{Ask, Held, Move, Told, answer, run};

/// `n` frames of a pad with these held and the left stick so.
fn held(s: &mut Session, pad: &mut Pad, buttons: Buttons, [lx, ly]: [u8; 2], n: u32) -> Frame {
    let mut last = Frame::new();
    for _ in 0..n {
        pad.read(&Raw { buttons, analog: true, lx, ly, rx: 128, ry: 128, ..Raw::default() });
        last = s.step(pad);
        s.take_events();
    }
    last
}

const STILL: [u8; 2] = [128; 2];

fn pos(p: [u32; 4]) -> Vec3 {
    Vec3::from_array([p[0], p[1], p[2]].map(f32::from_bits))
}

fn kite(s: &Session) -> Vec3 {
    pos(nc::world(s).player().pos())
}

/// How many flat triangles of the faces' are in a command.
fn flat(c: &piney_render::Cmd) -> usize {
    match c {
        piney_render::Cmd::Prim(p) if !p.gouraud && !p.state.depth.write && p.state.texture.is_none() => {
            p.verts.iter().filter(|v| [0x28, 0x70].contains(&v.rgba.0[3])).count() / 3
        }
        _ => 0,
    }
}

/// How many of them are in `f`.
fn laid_over(f: &Frame) -> usize {
    f.cmds.iter().map(flat).sum()
}

/// How much of the picture they are seen in, by either renderer.
fn covered(s: &Session, f: &Frame) -> [f32; 2] {
    let mut without = f.clone();
    without.cmds.retain(|c| flat(c) == 0);
    [crate::render::Kind::Classic, crate::render::Kind::Modern].map(|kind| {
        let [with, without] = [f, &without].map(|f| {
            let mut g = kind.headless(s.env.archive.clone()).unwrap();
            g.set_overlay(Mode::archive(s));
            g.render(f);
            g.read_back()
        });
        let other = with.chunks(4).zip(without.chunks(4)).filter(|(a, b)| a != b).count();
        other as f32 / (with.len() / 4) as f32
    })
}

/// It flies where the stick has it with Kite standing still, everything seen
/// by it and the game's own camera as it was; Kite is set down where it looks,
/// and the camera is his again.
#[test]
fn an_eye_flies_over_a_field() {
    for disc in ["infection", "infection-jp", "outbreak"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        let mut pad = Pad::default();
        held(&mut s, &mut pad, Buttons::NONE, STILL, 90);
        let (stood, before) = (kite(&s), nc::world(&s).eye());
        assert!(s.console("fly").starts_with("fly: "), "{disc}");
        held(&mut s, &mut pad, Buttons::NONE, [128, 0], 60);
        let world = nc::world(&s);
        let eye = world.eye();
        let gone = eye.at - before.at;
        assert!(gone.normalize().dot(before.ahead()) > 0.999, "{disc}: {before:?} to {eye:?}");
        assert!((2000.0..2500.0).contains(&gone.length()), "{disc}: {gone}");
        let cams = &world.camera().list;
        assert!(pos(cams.active().pos).distance(eye.at) < 1.0, "{disc}: all is seen by it");
        assert!(pos(cams.driven().pos).distance(before.at) < 60.0, "{disc}: the camera is where it was");
        assert_eq!((cams.id(), kite(&s)), (CamId::Field, stood), "{disc}");

        // Up, and down at the ground some way off.
        s.flight_to(Eye::between(stood + Vec3::new(0.0, 0.0, 1500.0), stood + Vec3::new(900.0, 700.0, 0.0)));
        let written = held(&mut s, &mut pad, Buttons::NONE, STILL, 1);
        let seen = nc::world(&s).looked_at().unwrap_or_else(|| panic!("{disc}: nothing under it"));
        assert_eq!(seen.face.stands, Stands::Floor, "{disc}");
        assert!(laid_over(&written) == 0, "{disc}: what is solid is not shown unasked");
        held(&mut s, &mut pad, Buttons::CROSS, STILL, 1);
        assert!((kite(&s) - seen.at).truncate().length() < 1.0, "{disc}: at {} and not {}", kite(&s), seen.at);
        let over = held(&mut s, &mut pad, Buttons::TRIANGLE, STILL, 1);
        assert!(laid_over(&over) > 200, "{disc}: {} triangles", laid_over(&over));
        assert!(covered(&s, &over).iter().all(|&c| c > 0.4), "{disc}: {:?} of the picture", covered(&s, &over));
        held(&mut s, &mut pad, Buttons::CIRCLE, STILL, 1);
        held(&mut s, &mut pad, Buttons::NONE, STILL, 30);
        let world = nc::world(&s);
        assert!(!world.camera().list.is_aside(), "{disc}");
        assert!(pos(world.camera().list.active().pos).distance(kite(&s)) < 2000.0, "{disc}: the camera is his");
        assert!((kite(&s).z - seen.at.z).abs() < 60.0, "{disc}: he stands on the ground there");
    }
}

/// Over a field's edge there is ground under it, whose place is told as it is on
/// the map.
#[test]
fn an_eye_flies_over_a_fields_edge() {
    let Some((mut s, _)) = new_game_in_field("quarantine") else { return };
    let mut pad = Pad::default();
    held(&mut s, &mut pad, Buttons::NONE, STILL, 60);
    nc::world_mut(&mut s).set_down(Vec3::new(300.0, 5000.0, 2000.0));
    s.console("fly");
    held(&mut s, &mut pad, Buttons::NONE, STILL, 30);
    let at = kite(&s);
    assert!(at.x < 1000.0, "{at}");
    s.flight_to(Eye::between(Vec3::new(-900.0, at.y, 2500.0), Vec3::new(-1000.0, at.y, 0.0)));
    held(&mut s, &mut pad, Buttons::NONE, STILL, 2);
    let world = nc::world(&s);
    let seen = world.looked_at().expect("the ground");
    let [x, y, _] = world.on_the_map(seen.at);
    assert!(seen.at.x < 0.0 && (46_900..47_200).contains(&x) && (4000..6000).contains(&y), "{} is {x}, {y}", seen.at);
    // Set down there he is on the map, and it is beside him.
    held(&mut s, &mut pad, Buttons::CROSS, STILL, 1);
    held(&mut s, &mut pad, Buttons::NONE, STILL, 2);
    assert!((46_900.0..47_200.0).contains(&kite(&s).x), "{}", kite(&s));
    assert!((nc::world(&s).eye().at - kite(&s)).truncate().length() < 500.0);
}

/// A town and a room of a dungeon have their walls and floors, and what a mod
/// has put there is its own; a new place is seen by the camera.
#[test]
fn a_town_is_shown_with_what_is_solid() {
    for disc in ["infection", "quarantine-jp"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        let mut pad = Pad::default();
        held(&mut s, &mut pad, Buttons::NONE, STILL, 60);
        s.console("fly");
        assert_eq!(s.console("town 0"), "to MacAnu");
        for _ in 0..900 {
            if matches!(&s.stage, Stage::Area(a) if a.in_town()) && s.stage_playing() {
                break;
            }
            held(&mut s, &mut pad, Buttons::NONE, STILL, 1);
        }
        held(&mut s, &mut pad, Buttons::NONE, STILL, 30);
        assert!(!nc::world(&s).camera().list.is_aside(), "{disc}: another place, another flight");
        assert!(s.console("solids").starts_with("solids on"));
        let shown = held(&mut s, &mut pad, Buttons::NONE, STILL, 1);
        let world = nc::world(&s);
        let faces = world.area().core().hits.faces(world.eye().at);
        let some = |stands| faces.iter().any(|f| f.stands == stands);
        assert!(some(Stands::Floor) && some(Stands::Wall) && laid_over(&shown) > 200, "{disc}: {} faces", faces.len());
        assert!(covered(&s, &shown).iter().all(|&c| c > 0.4), "{disc}: {:?} of the picture", covered(&s, &shown));
        assert_eq!(s.console("solids"), "solids off");
        assert_eq!(laid_over(&held(&mut s, &mut pad, Buttons::NONE, STILL, 1)), 0, "{disc}");
    }
}

/// Pictures of a town, a field and a dungeon with what is solid in them.
#[test]
#[ignore]
fn fly_shots() {
    let Ok(dir) = std::env::var("PINEY_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let shot = |s: &mut Session, pad: &mut Pad, name: &str| {
        let mut g = crate::render::Kind::Modern.headless(s.env.archive.clone()).unwrap();
        g.set_scale(3);
        let frame = held(s, pad, Buttons::NONE, STILL, 2);
        g.set_overlay(Mode::archive(s));
        g.render(&frame);
        let (w, h) = g.target_size();
        std::fs::write(format!("{dir}/{name}.png"), piney_data::png::encode(w, h, &g.read_back())).unwrap();
    };
    let Some((mut s, _)) = new_game_in_field("quarantine") else { return };
    let mut pad = Pad::default();
    held(&mut s, &mut pad, Buttons::NONE, STILL, 60);
    s.console("solids");
    shot(&mut s, &mut pad, "field-walked");
    s.console("fly");
    let at = kite(&s);
    s.flight_to(Eye::between(at + Vec3::new(-600.0, -1800.0, 1400.0), at));
    shot(&mut s, &mut pad, "field-flown");
    for (n, name) in [(0, "mac-anu"), (3, "fort-ouph"), (5, "lia-fail")] {
        s.console(&format!("town {n}"));
        for _ in 0..900 {
            if nc::world(&s).scene().town == n && matches!(&s.stage, Stage::Area(a) if a.in_town()) && s.stage_playing()
            {
                break;
            }
            held(&mut s, &mut pad, Buttons::NONE, STILL, 1);
        }
        held(&mut s, &mut pad, Buttons::NONE, STILL, 60);
        let at = kite(&s);
        s.console("fly");
        s.flight_to(Eye::between(at + Vec3::new(500.0, -1500.0, 900.0), at));
        shot(&mut s, &mut pad, name);
    }
    let iso = crate::check_image("infection");
    let mut s = nc::in_dungeon(&iso, nc::candidates(&iso, 1)[0]);
    for _ in 0..900 {
        if nc::dungeon_at(&s, 0).is_some() && s.stage_playing() {
            break;
        }
        held(&mut s, &mut pad, Buttons::NONE, STILL, 1);
    }
    held(&mut s, &mut pad, Buttons::NONE, STILL, 60);
    s.console("solids");
    shot(&mut s, &mut pad, "dungeon");
}

/// The answers to the lines of another program.
fn answers(s: &mut Session, asks: &str) -> Vec<(Told, Vec<u8>)> {
    let mut screen = crate::render::Kind::Classic.headless(s.env.archive.clone()).unwrap();
    let mut out = b"piney apples, and a \0piney of somebody else's\n".to_vec();
    run(s, screen.as_mut(), asks.as_bytes(), &mut out).unwrap();
    let mut from = &out[..];
    let answers = asks.lines().map(|_| answer(&mut from).unwrap()).collect();
    assert!(from.is_empty());
    answers
}

pub(super) fn asked(s: &mut Session, ask: &Ask) -> Told {
    answers(s, &serde_json::to_string(ask).unwrap()).remove(0).0
}

/// Another program asks for frames by lines and gets each with its picture and
/// what is under any place of it: the way there is the one the eye would look.
#[test]
fn another_program_flies_it() {
    let Some((mut s, _)) = new_game_in_field("infection") else { return };
    held(&mut s, &mut Pad::default(), Buttons::NONE, STILL, 90);
    let stood = kite(&s);

    let all = answers(&mut s, "{\"lines\": [\"where\", \"gold 5\"]}\n{\"eyes\": 1}\n{\"eye\": {}}\n");
    let [(plain, picture), (wrong, _), (open, _)] = &all[..] else { unreachable!() };
    assert_eq!((plain.answers.len(), plain.fault.as_ref(), plain.flies, plain.blanks), (2, None, false, 2));
    assert_eq!((plain.size, picture.len()), ([512, 448], 512 * 448 * 4));
    assert!(picture.chunks(4).any(|p| p[..3] != picture[..3]), "a picture");
    assert!(wrong.fault.as_ref().is_some_and(|f| f.contains("eyes")), "{wrong:?}");
    assert!(open.flies && open.under.is_none() && !open.place.is_empty(), "{open:?}");

    // Up, and down at the ground: the middle, and to either side of it. Kite
    // stands, whatever the pad says.
    s.flight_to(Eye::between(stood + Vec3::Z * 1500.0, stood + Vec3::new(900.0, 700.0, 0.0)));
    for point in [[0.5, 0.5], [0.2, 0.7], [0.9, 0.55]] {
        let eye = Some(Move::default());
        let pad = Held { left: [128, 0], ..Held::default() };
        let told = asked(&mut s, &Ask { eye, pad, point: Some(point), ..Ask::default() });
        let under = told.under.unwrap_or_else(|| panic!("nothing at {point:?}"));
        assert_eq!((&under.what[..], kite(&s)), ("Floor", stood));
        let there = Vec3::from_array(under.at.map(|v| v as f32));
        let before = nc::world(&s).eye();
        s.flight_to(Eye::between(before.at, there));
        held(&mut s, &mut Pad::default(), Buttons::NONE, STILL, 1);
        let seen = nc::world(&s).looked_at().expect("the same place");
        assert!(seen.at.distance(there) < 3.0, "{point:?}: {} and {there}", seen.at);
        s.flight_to(before);
    }

    // Who is there: Kite, whom it goes to and sees in the middle.
    let here = asked(&mut s, &Ask { here: true, ..Ask::default() }).here.unwrap();
    let him = here.iter().find(|h| h.what == Target::Member(0)).expect("Kite").clone();
    assert_eq!((&him.name[..], him.at), ("Kite", nc::world(&s).on_the_map(stood)));
    let told = asked(&mut s, &Ask { look: Some(him.at), point: Some([0.5, 0.5]), ..Ask::default() });
    let under = told.under.expect("him");
    assert_eq!((&under.what[..], under.at, under.whom), ("", him.at, Some(him)));
    assert!(told.here.is_none());

    // It goes on from where it was, and `fly` ends it.
    held(&mut s, &mut Pad::default(), Buttons::NONE, STILL, 1);
    let before = nc::world(&s).eye();
    let by = Move { turned: [0.0, 0.1], flown: [0.0, 300.0, 0.0] };
    let told = asked(&mut s, &Ask { eye: Some(by), ..Ask::default() });
    let after = nc::world(&s).eye();
    assert!((after.at.distance(before.at) - 300.0).abs() < 1.0 && (after.tilt - before.tilt - 0.1).abs() < 1e-3);
    assert!(told.flies && told.under.is_none());
    let told = asked(&mut s, &Ask { lines: vec!["fly".into()], ..Ask::default() });
    assert_eq!((told.flies, &told.answers[..]), (false, &["fly off".to_string()][..]));
}
