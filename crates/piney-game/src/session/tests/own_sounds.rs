//! Not the game's: music and sounds a rule wants heard (docs/port/music.md),
//! as the sound is told of them: once, and again as the player walks; put
//! right after a save state, and gone with the place, all rooms of a floor
//! being one.

use std::sync::Once;

use piney_event::host::PcCommand;
use piney_rules::hook::{Arrived, Place};
use piney_rules::put::{Point, Put, Site, Spot, What};
use piney_rules::sound::{Origin, Sound, Source, Tune};
use piney_rules::{Action, Air, Cx, Hook, HookKind, Manifest, Rule, State};
use piney_sound::brought::Order;
use piney_world::area::kind;

use super::no_cheese as nc;
use super::quick_slots::{plays, until};
use super::ride::{new_game_in_field, raw};
use super::town06::{area_mut, arrive};
use super::*;

const BAND: &str = "band";

/// Music and a well that hums wherever the player comes, but in a town: at
/// once where it is switched on, and in the next place on arriving.
struct Band;

static MANIFEST: Manifest = Manifest {
    id: BAND,
    name: "Band",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn, HookKind::Arrived],
    settings: &[],
};

fn once(what: Source) -> Sound {
    Sound { what, volume: 100, from: None, reach: 3000, loops: false, voice: false }
}

impl Rule for Band {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let at = match hook {
            Hook::Arrived(a) => Some(a.at),
            Hook::ScreenDrawn(s) if !state.saved::<bool>() => s.at,
            _ => None,
        };
        if matches!(at, Some(Place::Town { .. }) | None) {
            return Vec::new();
        }
        state.set_saved(&true);
        let well = Site { who: "well".into(), radius: 900, ..Site::default() };
        let from = Some(Origin::With("well".into()));
        vec![
            Action::PlayMusic(Tune { place: Some("cave".into()), battle: None }),
            Action::Put(Put { what: What::Spot(well), at: Spot::Ahead { by: 1000, aside: 0 } }),
            Action::PlaySound(Sound { from, reach: 2000, loops: true, ..once(Source::Own("hum".into())) }),
            Action::PlaySound(once(Source::Own("bell".into()))),
            Action::PlaySound(once(Source::Game(12))),
            Action::StopSound("horn".into()),
        ]
    }
}

/// On arriving on a dungeon's first floor: music, a red air, a hum all over
/// and one from a corner.
struct Cellar;

const CELLAR: &str = "cellar";
const RED: Air =
    Air { near: None, far: None, least: None, most: None, colour: Some([150, 40, 40]), sky: None, light: None };

static CELLARS: Manifest = Manifest {
    id: CELLAR,
    name: "Cellar",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::Arrived],
    settings: &[],
};

impl Rule for Cellar {
    fn manifest(&self) -> &'static Manifest {
        &CELLARS
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, _: &mut State) -> Vec<Action> {
        let Hook::Arrived(Arrived { at: Place::Floor { floor: 0, .. }, .. }) = hook else { return Vec::new() };
        let from = Some(Origin::At(Point { x: 1000, y: 1000 }));
        let on = |name: &str, from| Sound { from, loops: true, ..once(Source::Own(name.into())) };
        vec![
            Action::PlayMusic(Tune { place: Some("cave".into()), battle: None }),
            Action::Air(RED),
            Action::PlaySound(on("drip", from)),
            Action::PlaySound(on("hum", None)),
        ]
    }
}

/// What the sound is told of the rules' over `n` frames, and the game's own
/// effect 12 if it is asked for.
fn told(s: &mut Session, pad: &mut Pad, n: u32) -> (Vec<Order>, usize) {
    let (mut orders, mut twelves) = (Vec::new(), 0);
    for _ in 0..n {
        pad.read(&raw(Buttons::NONE, 128));
        s.step(pad);
        for e in s.take_events() {
            match e {
                Event::Brought(order) => orders.push(order),
                Event::Se(12) => twelves += 1,
                _ => {}
            }
        }
    }
    (orders, twelves)
}

fn a_band(mut s: Session, disc: &str) {
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    assert!(told(&mut s, &mut pad, 60).0.is_empty(), "{disc}: with no rule on");
    s.console("rule band on");
    let (orders, twelves) = told(&mut s, &mut pad, 10);
    let [Order::Once(bell, [256, 256]), Order::Stop(horn), Order::Music(music), rest @ ..] = &orders[..] else {
        panic!("{disc}: {orders:?}")
    };
    assert_eq!((&bell[..], &horn[..], twelves), ("bell", "horn", 1), "{disc}");
    assert_eq!(music, &[Some("cave".into()), None], "{disc}");
    // Half way to where it is not heard, before the camera.
    let Some(Order::Lasting(all)) = rest.last() else { panic!("{disc}: {rest:?}") };
    let [(name, [left, right])] = &all[..] else { panic!("{disc}: {all:?}") };
    assert_eq!(name, "hum");
    assert!([left, right].iter().all(|v| (100..=135).contains(*v)), "{disc}: {left} {right}");
    assert!(told(&mut s, &mut pad, 30).0.is_empty(), "{disc}: nothing has changed");

    // To its left it is heard on the right, out of its reach not at all.
    let world = area_mut(&mut s).world_mut();
    let well = world.whereabouts(BAND, "well").expect("the well").map(f32::from_bits);
    let cam = world.camera().list.active();
    let of = |v: [u32; 4]| [f32::from_bits(v[0]), f32::from_bits(v[1])];
    let (eye, view) = (of(cam.pos), of(cam.view));
    let ahead = [view[0] - eye[0], view[1] - eye[1]];
    let long = ahead[0].hypot(ahead[1]);
    let right = [ahead[1] / long, -ahead[0] / long];
    let mut sides = |by: f32| {
        let world = area_mut(&mut s).world_mut();
        let [x, y] = [0, 1].map(|i| ((well[i] + right[i] * by) / 10.0).round() as i16);
        let z = (f32::from_bits(world.player().pos()[2]) / 10.0) as i16;
        assert!(world.pc_command(PcCommand::Put { pc: 0, x, y, z }));
        let got = told(&mut s, &mut pad, 3).0;
        // A field goes round, and its edge may lie between.
        let circle = nc::world(&s).state().rules.circle(BAND, "well").expect("its circle");
        assert_eq!(circle.inside, by.abs() < 900.0, "{disc}: {by} from the well");
        match got.last().cloned() {
            Some(Order::Lasting(all)) => all[0].1,
            other => panic!("{disc}: {other:?}"),
        }
    };
    let [one, other] = [sides(-800.0), sides(800.0)];
    assert!(one[1] > one[0] + 20 && other[0] > other[1] + 20, "{disc}: {one:?} {other:?}");
    assert_eq!(sides(0.0), [256, 256], "{disc}: where it is");
    assert_eq!(sides(2500.0), [0, 0], "{disc}");

    // The session restored has the rule off: the sound, which has it from the
    // state, is told so.
    let mut s = nc::through_a_state_file(&s.env.iso.clone(), s, &format!("sounds-{disc}"));
    let rules = &nc::world(&s).state().rules;
    assert_eq!((rules.tune().place.as_deref(), rules.lasting().len()), (Some("cave"), 1), "{disc}");
    let none = [Order::Music([None, None]), Order::Lasting(Vec::new())];
    assert_eq!(told(&mut s, &mut pad, 3).0, none, "{disc}");

    // And it goes with the place.
    nc::world_mut(&mut s).state_mut().rules.state_mut(BAND).set_saved(&false);
    s.console("rule band on");
    let orders = told(&mut s, &mut pad, 10).0;
    assert!(orders.contains(&Order::Music([Some("cave".into()), None])), "{disc}: {orders:?}");
    let Some(Place::Field { area }) = nc::world(&s).rules_place() else { panic!("{disc}: no field") };
    let scene = nc::world(&s).scene();
    area_mut(&mut s).world_mut().change_area(kind::TOWN, scene.town);
    arrive(&mut s, &mut pad, (kind::TOWN, scene.server, scene.town));
    let rules = &nc::world(&s).state().rules;
    assert!(rules.tune() == Tune::default() && rules.lasting().is_empty(), "{disc}");

    // In the next one the same is asked for again: the sound has forgotten it.
    let [a, b, c] = area.words;
    for next in [kind::FIELD, kind::DUNGEON] {
        match next {
            kind::FIELD => drop(s.console(&format!("gate {a} {b} {c}"))),
            _ => area_mut(&mut s).world_mut().change_area(next, 0),
        }
        // Until the last place's are gone, which the camera moves on its way out.
        until(&mut s, &mut pad, "it is not left", |s| nc::world(s).state().rules.lasting().is_empty());
        let mut heard = Vec::new();
        for _ in 0..1500 {
            let (orders, _) = told(&mut s, &mut pad, 1);
            heard.extend(orders);
            if matches!(heard.last(), Some(Order::Lasting(all)) if !all.is_empty()) {
                break;
            }
        }
        let music = heard.iter().rfind(|o| matches!(o, Order::Music(_)));
        assert_eq!(music, Some(&Order::Music([Some("cave".into()), None])), "{disc}: {heard:?} at {}", Mode::title(&s));
        until(&mut s, &mut pad, "not in play", plays);
    }
}

/// The floor's room `block` built and played in: what the sound was told on
/// the way.
fn to_room(s: &mut Session, pad: &mut Pad, floor: i32, block: usize) -> Vec<Order> {
    assert!(area_mut(s).world_mut().room_select(floor, block as i32), "the room {floor} {block}");
    let (mut heard, mut left) = (Vec::new(), false);
    for _ in 0..1500 {
        heard.extend(told(s, pad, 1).0);
        left |= nc::dungeon_at(s, 0).is_none();
        let there = nc::dungeon_at(s, 30).is_some_and(|d| d.room_at == Some((floor as usize, block)));
        if left && there && plays(s) {
            return heard;
        }
    }
    panic!("not in the room: {}", Mode::title(s))
}

/// Through a door of the floor it was asked for on it all stays but the
/// sound from the corner; down the stairs it ends.
fn a_cellar(mut s: Session, disc: &str) {
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    s.console("rule cellar on");
    let scene = nc::world(&s).scene();
    area_mut(&mut s).world_mut().change_area(kind::DUNGEON, 0);
    arrive(&mut s, &mut pad, (kind::DUNGEON, scene.server, scene.town));
    until(&mut s, &mut pad, "not in play", plays);
    let rules = |s: &Session| {
        let rules = &nc::world(s).state().rules;
        (rules.tune().place, rules.air(), rules.lasting().len())
    };
    assert_eq!(rules(&s), (Some("cave".into()), RED, 2), "{disc}");
    told(&mut s, &mut pad, 5);

    let [first, second] = [0, 1].map(|n| nc::dungeon_at(&s, 0).expect("a dungeon").floors[n].clone());
    let heard = to_room(&mut s, &mut pad, 0, first.down);
    assert_eq!(rules(&s), (Some("cave".into()), RED, 1), "{disc}: behind the door");
    assert_eq!(heard.last(), Some(&Order::Lasting(vec![("hum".into(), [256, 256])])), "{disc}: behind the door");
    assert!(!heard.iter().any(|o| matches!(o, Order::Music(_))), "{disc}: {heard:?}");

    let heard = to_room(&mut s, &mut pad, 1, second.up);
    assert_eq!(rules(&s), (None, Air::default(), 0), "{disc}: down the stairs");
    assert_eq!(heard, [Order::Music([None, None]), Order::Lasting(Vec::new())], "{disc}: down the stairs");
}

#[test]
fn a_floor_is_one_place() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Cellar).expect("the toy rule"));
    for disc in ["infection", "infection-jp", "outbreak", "quarantine-jp"] {
        let Some((s, _)) = new_game_in_field(disc) else { continue };
        a_cellar(s, disc);
    }
}

#[test]
fn a_place_sounds_as_a_rule_wants() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Band).expect("the toy rule"));
    for disc in ["infection", "infection-jp", "outbreak", "quarantine-jp"] {
        let Some((s, _)) = new_game_in_field(disc) else { continue };
        a_band(s, disc);
    }
}
