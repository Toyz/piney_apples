//! Not the game's: a place in the fog and the light a rule wants
//! (docs/port/air.md), the characters, the land and the sky; kept by a save
//! state, and gone with the place or the rule. `PINEY_SHOTS=DIR` keeps
//! pictures.

use std::collections::BTreeSet;
use std::sync::Once;

use piney_render::{Cmd, Frame, Lights, ModelDraw};
use piney_rules::{Action, Air, Cx, Hook, HookKind, Manifest, Rule, State};
use piney_world::area::kind;

use super::no_cheese as nc;
use super::own_menus::shot;
use super::quick_slots::{plays, until};
use super::ride::new_game_in_field;
use super::town06::{area_mut, arrive, down};
use super::*;

const MIST: &str = "mist";
const COLOUR: [u8; 3] = [150, 40, 40];
const AIR: Air = Air {
    near: Some(200),
    far: Some(3000),
    least: Some(10),
    most: Some(100),
    colour: Some(COLOUR),
    sky: Some(60),
    light: Some([64, 128, 255]),
};

/// A red mist wherever the player comes, but in a town.
struct Mist;

static MANIFEST: Manifest = Manifest {
    id: MIST,
    name: "Mist",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::Arrived, HookKind::ScreenDrawn],
    settings: &[],
};

impl Rule for Mist {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, _: &mut State) -> Vec<Action> {
        let place = match hook {
            Hook::Arrived(a) => Some(a.at),
            Hook::ScreenDrawn(s) => s.at,
            _ => None,
        };
        match place {
            Some(piney_rules::hook::Place::Town { .. }) | None => Vec::new(),
            Some(_) => vec![Action::Air(AIR)],
        }
    }
}

fn models(f: &Frame) -> impl Iterator<Item = &ModelDraw> {
    f.cmds.iter().filter_map(|c| match c {
        Cmd::Model(m) => Some(&**m),
        _ => None,
    })
}

/// The colours of the frame's fogs: by depth, and over a whole model.
fn fogs(f: &Frame) -> [BTreeSet<[u8; 3]>; 2] {
    [
        models(f).filter_map(|m| Some(m.depth_fog?.colour)).collect(),
        models(f).filter_map(|m| Some(m.fog?.colour)).collect(),
    ]
}

/// The light on Kite.
fn light(s: &Session) -> Lights {
    let at = glam::Mat4::from_translation(glam::Vec3::ZERO);
    piney_world::chara::kite::light_matrix(&nc::world(s).area().core().lights, at, false)
}

fn a_mist(mut s: Session, disc: &str) {
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    let games = s.step(&pad);
    let (before, lit) = (fogs(&games), light(&s));
    assert!(!before[0].contains(&COLOUR) && !before[1].contains(&COLOUR), "{disc}: {before:?}");
    s.console("rule mist on");
    down(&mut s, &mut pad, Buttons::NONE, 5);
    let f = s.step(&pad);
    assert_eq!(fogs(&f)[0], BTreeSet::from([COLOUR]), "{disc}: all of the land and who stands there");
    assert!(fogs(&f)[1].contains(&COLOUR), "{disc}: the sky");
    let thick = models(&f).find_map(|m| m.depth_fog).unwrap();
    assert_eq!([0.0, 200.0, 3000.0, 9000.0].map(|w| thick.at(w)), [229.0, 229.0, 0.0, 0.0], "{disc}");
    let is = light(&s);
    let by = |c: [f32; 3]| [c[0] * 0.5, c[1], c[2] * 255.0 / 128.0];
    assert_eq!((is.dirs, is.ambient), (lit.dirs, by(lit.ambient)), "{disc}");
    assert_eq!(is.colours, lit.colours.map(by), "{disc}");
    shot(&mut s, &format!("{disc}-air-field"));

    // A save state has it; the session restored has the rule off, and with
    // its first frame the game's own is back.
    let mut s = nc::through_a_state_file(&s.env.iso.clone(), s, &format!("air-{disc}"));
    assert_eq!(nc::world(&s).state().rules.air(), AIR, "{disc}");
    down(&mut s, &mut pad, Buttons::NONE, 3);
    let f = s.step(&pad);
    assert_eq!((fogs(&f)[0].clone(), light(&s)), (before[0].clone(), lit), "{disc}: the game's again");

    // In the dungeon the frame behind the rooms is of its colour too, and in
    // a town after it nothing is left of it.
    s.console("rule mist on");
    area_mut(&mut s).world_mut().change_area(kind::DUNGEON, 0);
    let scene = nc::world(&s).scene();
    let (server, town) = (scene.server, scene.town);
    arrive(&mut s, &mut pad, (kind::DUNGEON, server, town));
    until(&mut s, &mut pad, "not in the dungeon", |s| nc::dungeon_at(s, 60).is_some());
    down(&mut s, &mut pad, Buttons::NONE, 30);
    let f = s.step(&pad);
    assert_eq!((&f.clear.0[..3], fogs(&f)[0].clone()), (&COLOUR[..], BTreeSet::from([COLOUR])), "{disc}");
    shot(&mut s, &format!("{disc}-air-dungeon"));
    area_mut(&mut s).world_mut().change_area(kind::TOWN, town);
    arrive(&mut s, &mut pad, (kind::TOWN, server, town));
    down(&mut s, &mut pad, Buttons::NONE, 30);
    let f = s.step(&pad);
    assert!(nc::world(&s).state().rules.air() == Air::default() && !fogs(&f)[0].contains(&COLOUR), "{disc}");
}

#[test]
fn a_place_has_the_air_a_rule_wants() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Mist).expect("the toy rule"));
    for disc in ["infection", "infection-jp", "outbreak", "quarantine-jp"] {
        let Some((s, _)) = new_game_in_field(disc) else { continue };
        a_mist(s, disc);
    }
}
