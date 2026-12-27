//! Not the game's: music and sounds a rule wants heard (docs/port/music.md),
//! as the sound is told of them: once, and again as the player walks; put
//! right after a save state, and gone with the place.

use std::sync::Once;

use piney_event::host::PcCommand;
use piney_rules::put::{Put, Site, Spot, What};
use piney_rules::sound::{Origin, Sound, Source, Tune};
use piney_rules::{Action, Cx, Hook, HookKind, Manifest, Rule, State};
use piney_sound::brought::Order;
use piney_world::area::kind;

use super::no_cheese as nc;
use super::quick_slots::{plays, until};
use super::ride::{new_game_in_field, raw};
use super::town06::{area_mut, arrive};
use super::*;

const BAND: &str = "band";

/// Music and a well that hums wherever the player comes, but in a town.
struct Band;

static MANIFEST: Manifest = Manifest {
    id: BAND,
    name: "Band",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn],
    settings: &[],
};

fn once(what: Source) -> Sound {
    Sound { what, volume: 100, from: None, reach: 3000, loops: false }
}

impl Rule for Band {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let Hook::ScreenDrawn(s) = hook else { return Vec::new() };
        if matches!(s.at, Some(piney_rules::hook::Place::Town { .. }) | None) || state.saved::<bool>() {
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
    told(&mut s, &mut pad, 60);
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
    let scene = nc::world(&s).scene();
    area_mut(&mut s).world_mut().change_area(kind::TOWN, scene.town);
    arrive(&mut s, &mut pad, (kind::TOWN, scene.server, scene.town));
    let rules = &nc::world(&s).state().rules;
    assert!(rules.tune() == Tune::default() && rules.lasting().is_empty(), "{disc}");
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
