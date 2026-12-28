//! Not the game's: what the game has standing in a field, told to the rules and
//! cleared away by them (docs/port/spots.md), and the example mod of it.
//! `PINEY_SHOTS=DIR` keeps the pictures.

use std::sync::Once;

use piney_event::host::PcCommand;
use piney_render::{Cmd, Frame};
use piney_rules::hook::{HookKind, Place};
use piney_rules::scenery::{Kind, Landmark, near};
use piney_rules::{Action, Cx, Hook, Manifest, Point, Rule, State};
use piney_world::field::area::FieldArea;
use piney_world::map::sprite::Out;

use super::no_cheese as nc;
use super::own_menus::shot;
use super::quick_slots::{down, plays, until};
use super::ride::new_game_in_field;
use super::*;

/// How far before a thing Kite is put, and the frames he walks at it: well
/// past its middle, were it not there.
const BEFORE: f32 = 1500.0;
const WALK: u32 = 220;

/// Clears what the test has written down for it, and fells whatever comes out of
/// a portal: in a fight the map is not up.
struct Axe;

const AXE: &str = "axe";
static MANIFEST: Manifest = Manifest {
    id: AXE,
    name: "Axe",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn],
    settings: &[],
};

impl Rule for Axe {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let mut told = vec![Action::ClearScenery { which: state.saved(), gone: true }];
        if matches!(hook, Hook::ScreenDrawn(s) if s.in_battle) {
            told.push(Action::HarmFoes(9999));
        }
        told
    }
}

/// The rule on in `s`, to clear `which`.
fn axe(s: &mut Session, which: &[usize]) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Axe).expect("the toy rule"));
    nc::world_mut(s).state_mut().rules.state_mut(AXE).set_saved(&which);
    s.console("rule axe on");
}

fn scenery(s: &Session) -> Vec<Landmark> {
    nc::world(s).state().rules.scenery.to_vec()
}

fn kite(s: &Session) -> Point {
    let [x, y, ..] = nc::world(s).player().pos().map(|v| f32::from_bits(v) as i32);
    Point::on(x, y)
}

/// How high the ground is in its middle: -500 where the game has hidden it.
fn ground(s: &Session, it: &Landmark) -> f32 {
    let [x, y] = [it.at.x, it.at.y].map(|n| (n as f32).to_bits());
    f32::from_bits(nc::world(s).area().core().hits.ground_height(x, y))
}

/// How often `frame` draws the model `named`.
fn drawn(s: &Session, frame: &Frame, named: &str) -> usize {
    let file = &nc::world(s).area().get::<FieldArea>().unwrap().core.file;
    let is = |c: &&Cmd| matches!(c, Cmd::Model(m) if named == format!("{}+{}", m.file, file.ccs.object_name(m.model).unwrap_or("")));
    frame.cmds.iter().filter(is).count()
}

/// How many signs the map in the corner has.
fn on_the_map(s: &Session) -> usize {
    let Stage::Area(a) = &s.stage else { panic!("not in play") };
    let signs = |o: &Out| if let Out::Send(s) = o { s.packets.len() } else { 0 };
    a.map_state().last.iter().map(signs).sum()
}

/// Kite put before `it` with the camera behind him, and what he sees once no
/// fight is on.
fn before(s: &mut Session, it: &Landmark) -> Frame {
    let [x, y] = [0, 1].map(|k| f32::from_bits(nc::world(s).player().pos()[k]));
    let from = nc::world(s).camera().list.active().pos.map(f32::from_bits);
    let long = (x - from[0]).hypot(y - from[1]);
    let back = |at: i32, way: f32| (at as f32 - way / long * BEFORE).rem_euclid(48_000.0);
    let [x, y] = [back(it.at.x, x - from[0]), back(it.at.y, y - from[1])];
    // On the ground there, not under a hill.
    let field = &nc::world(s).area().get::<FieldArea>().unwrap().field;
    let z = f32::from_bits(field.get_height(x.to_bits(), y.to_bits())).max(0.0) + 20.0;
    let [x, y, z] = [x, y, z].map(|n| (n / 10.0) as i16);
    let put = PcCommand::Put { pc: 0, x, y, z };
    let world = nc::world_mut(s);
    assert!(world.pc_command(put));
    // What is drawn goes with his steps, not with a jump.
    let at = world.player().pos();
    world.area_mut().core_mut().hits.centre_on(at);
    let mut seen = area15::hold_frame(s, 128, 128, 60);
    for _ in 0..600 {
        if on_the_map(s) > 0 {
            break;
        }
        seen = area15::hold_frame(s, 128, 128, 1);
    }
    seen
}

/// How near Kite comes to its middle, who walks at it.
fn nearest(s: &mut Session, it: &Landmark) -> f64 {
    let mut away = f64::MAX;
    for _ in 0..WALK {
        area15::hold_frame(s, 128, 0, 1);
        away = near(std::slice::from_ref(it), kite(s), f64::MAX)[0].0.min(away);
    }
    away
}

/// On every disc: a thing of the game's stops Kite and is seen; cleared it is
/// neither, nor after a save state, and with the rule off it is back.
#[test]
fn what_is_cleared_is_gone_with_its_walls() {
    for volume in Volume::PLAYED {
        let Some((mut s, _)) = new_game_in_field(volume.dir()) else { continue };
        let mut pad = Pad::default();
        until(&mut s, &mut pad, "not in play", plays);
        axe(&mut s, &[]);
        let all = scenery(&s);
        assert!(all.len() > 20 && all.iter().all(|l| l.model.contains("+MDL_")), "{volume}: {all:?}");
        // One that stops him: what is walked at is not always as wide as it
        // looks, and the ground before it can be a slope.
        let stops = |s: &mut Session, it: &&Landmark| {
            before(s, it);
            nearest(s, it) > 60.0
        };
        let it = all.iter().take(12).find(|it| stops(&mut s, it)).expect("something in the way");
        let frame = before(&mut s, it);
        let there = drawn(&s, &frame, &it.model);
        assert!(there > 0, "{volume}: {it:?} is not seen");
        let signs = on_the_map(&s);
        shot(&mut s, &format!("scenery-{}-there", volume.dir()));

        assert_eq!(ground(&s, it), -500.0, "{volume}: {it:?} has a floor of its own");

        axe(&mut s, &[it.id]);
        let frame = before(&mut s, it);
        assert_eq!(drawn(&s, &frame, &it.model), there - 1, "{volume}: {it:?} is still seen");
        assert_eq!(on_the_map(&s), signs - 1, "{volume}: {it:?} is still on the map");
        assert!(ground(&s, it).abs() < 1.0, "{volume}: a hole under {it:?}");
        shot(&mut s, &format!("scenery-{}-gone", volume.dir()));
        let iso = s.env.iso.clone();
        let mut s = nc::through_a_state_file(&iso, s, &format!("scenery-{}", volume.dir()));
        until(&mut s, &mut pad, "not in play again", plays);
        axe(&mut s, &[it.id]);
        let away = nearest(&mut s, it);
        println!("{volume}: {it:?} cleared, he comes to {away} from its middle");
        assert!(away < 40.0, "{volume}: {away} from the middle of what is gone");

        s.console("rule axe off");
        let frame = before(&mut s, it);
        assert_eq!(drawn(&s, &frame, &it.model), there, "{volume}: {it:?} is not back");
        assert_eq!(ground(&s, it), -500.0, "{volume}");
        assert!(nearest(&mut s, it) > 60.0, "{volume}: {it:?} is in nobody's way");
    }
}

/// The example mod `mods/woodcutter`, played: the two buttons beside a hut bring
/// it down, and when Kite comes back to the field it is not there.
#[test]
fn a_woodcutter_brings_a_hut_down() {
    crate::test_mods::load();
    let Some((mut s, _)) = new_game_in_field("infection") else { return };
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    axe(&mut s, &[]);
    s.console("rule woodcutter on");
    let cleared = |s: &Session| nc::world(s).state().rules.cleared().collect::<Vec<_>>();
    let cut = |s: &mut Session, pad: &mut Pad| {
        down(s, pad, Buttons::L2, 3);
        down(s, pad, Buttons::L2 | Buttons::SQUARE, 2);
        down(s, pad, Buttons::NONE, 2);
        cleared(s)
    };
    let hut = scenery(&s).into_iter().find(|l| l.kind == Kind::Sub).expect("a hut");
    before(&mut s, &hut);
    let away = |s: &Session| near(std::slice::from_ref(&hut), kite(s), f64::MAX)[0].0;
    for _ in 0..WALK {
        if away(&s) < 620.0 {
            break;
        }
        area15::hold_frame(&mut s, 128, 0, 1);
    }
    assert_eq!(cut(&mut s, &mut pad), [hut.id], "{hut:?} from {} away", away(&s));

    let Some(Place::Field { area }) = nc::world(&s).rules_place() else { panic!("no field") };
    let [a, b, c] = area.words;
    for (word, gone) in [(a + 1, vec![]), (a, vec![hut.id])] {
        assert!(s.console_line(&format!("gate {word} {b} {c}")).starts_with("to "));
        let there = |s: &Session| {
            let place = nc::world(s).state().rules.place;
            plays(s) && matches!(place, Some(Place::Field { area }) if area.words == [word, b, c])
        };
        until(&mut s, &mut pad, "not in the other field", there);
        down(&mut s, &mut pad, Buttons::NONE, 5);
        assert_eq!(cleared(&s), gone, "in {word} {b} {c}");
    }
}
