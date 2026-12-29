//! Not the game's: someone of a mod's own, and a foe, with a model that nobody
//! else of their looks has (docs/port/people.md, docs/port/foes.md), and the
//! example mod of one.
//! `PINEY_SHOTS=DIR` keeps the pictures.

use std::path::Path;
use std::sync::Once;

use glam::Mat4;
use piney_data::save::bag;
use piney_data::volume::Volume;
use piney_desktop::draw::layers::Layers;
use piney_fieldui::menus::own::MENUS;
use piney_mods::{Recipe, Shape};
use piney_render::{Cmd, Figures, Frame, Lights, Renderer};
use piney_rules::hook::{Hook, HookKind, Place};
use piney_rules::put::{Likeness, Monster, Person, Put, Spot, Traits, What};
use piney_rules::{Action, Cx, Look, Manifest, Rule, State};

use super::figures::{apart, back, bodies, drawn};
use super::foe_habits::{ask, begin, drill, foe};
use super::no_cheese as nc;
use super::own_menus::{push, up};
use super::party_call::mac_anu_with;
use super::people::{meet, read, step_up};
use super::quick_slots::{menus, plays, until};
use super::ride::new_game_in_field;
use super::*;
use crate::render::Kind;

const BLACK_ROSE: i32 = 15;
/// A Goblin, on every disc.
const GOBLIN: i32 = 130;

/// How many of `frame`'s models of `file` are drawn as each of a shape of
/// their own and the file's.
fn shapes(frame: &Frame, file: &str, shape: &str) -> [usize; 2] {
    let of = |own: Option<&str>| {
        frame.cmds.iter().filter(|c| matches!(c, Cmd::Model(m) if m.file == file && m.shape.as_deref() == own)).count()
    };
    [of(Some(shape)), of(None)]
}

/// `frame` without the shapes, or without those that have one.
fn without(frame: &Frame, them: bool) -> Frame {
    let mut frame = frame.clone();
    frame.cmds.retain(|c| !(them && matches!(c, Cmd::Model(m) if m.shape.is_some())));
    for c in &mut frame.cmds {
        if let Cmd::Model(m) = c {
            m.shape = None;
        }
    }
    frame
}

/// Both renderers draw `frame` with `figures`, and only what has a shape
/// otherwise than without them.
pub(super) fn looked_at(s: &mut Session, frame: &Frame, figures: &Figures, called: &str) {
    for (kind, by) in [(Kind::Classic, "classic"), (Kind::Modern, "modern")] {
        let Ok(mut gs) = kind.headless(s.env.archive.clone()) else { return };
        let gs = gs.as_mut();
        gs.set_scale(2);
        gs.set_figures(figures.clone());
        let mut shot =
            |gs: &mut dyn Renderer, f: &Frame, n: &str| drawn(s, gs, f, &["off"], &format!("{called}-{by}-{n}"));
        let own = shot(gs, frame, "own");
        let look = shot(gs, &without(frame, false), "look");
        let others = shot(gs, &without(frame, true), "others");
        gs.set_figures(Figures::default());
        assert!(shot(gs, frame, "off") == look, "{called} {by}: with no models of mods");
        assert!(shot(gs, &without(frame, true), "alone") == others, "{called} {by}: the others are as they were");
        let much = apart(&own, &look);
        println!("{called} {by}: {much} pixels apart");
        assert!(much > 500, "{called} {by}: {much} pixels apart");
    }
}

/// On every disc someone who has BlackRose's looks and the finer model stands
/// by BlackRose, who has the game's, and there is one whose model no mod has.
#[test]
fn a_person_has_a_model_nobody_else_has() {
    crate::test_mods::load();
    let look = Likeness::Member(BLACK_ROSE);
    let one = |who: &str, model: &str, aside| {
        let person = Person { who: who.into(), look, model: Some(model.into()), ..Person::default() };
        Put { what: What::Person(person), at: Spot::Ahead { by: 40, aside } }
    };
    for volume in Volume::PLAYED {
        let Some(mut s) = mac_anu_with(volume.dir(), &[BLACK_ROSE]) else { continue };
        drill(&mut s);
        // Round to the camera, so that she is in the picture.
        area15::hold_frame(&mut s, 128, 255, 60);
        ask(&mut s, &vec![one("twin", "blackrose", -160), one("lost", "nobodys", 160)]);
        let mut pad = Pad::default();
        until(&mut s, &mut pad, "they do not come", |s| nc::world(s).state().rules.people.len() == 2);
        let frame = area15::hold_frame(&mut s, 128, 128, 5);
        let ([twin, own], [lost, _]) = (shapes(&frame, "chb1body", "blackrose"), shapes(&frame, "chb1body", "nobodys"));
        assert!(twin > 0 && lost == twin && own > 0, "{volume:?}: {twin}, {lost} and {own} models");
        let screen = crate::settings::Settings::default().display();
        let figures = crate::figures::figures(&screen, true, &s.env.iso, &s.env.archive, s.env.volume);
        looked_at(&mut s, &frame, &figures, "twin");

        // And after a save state.
        let iso = s.env.iso.clone();
        let mut s = nc::through_a_state_file(&iso, s, &format!("models-{}", volume.dir()));
        let frame = area15::hold_frame(&mut s, 128, 128, 2);
        assert_eq!(shapes(&frame, "chb1body", "blackrose")[0], twin, "{volume:?}: out of a state");
    }
}

/// A foe of a mod's own has its model in the field and in Data Drain's movie;
/// the one beside it is a Goblin like any other.
#[test]
fn a_foe_has_a_model_no_other_has() {
    for volume in Volume::PLAYED {
        let Some((mut s, mut pad)) = begin(volume.dir()) else { continue };
        let goblin = |who: &str, model: Option<&str>, aside| {
            let own = Traits { who: who.into(), model: model.map(str::to_string), ..Traits::default() };
            Put { what: Monster { row: GOBLIN, own }.into(), at: Spot::Ahead { by: 400, aside } }
        };
        ask(&mut s, &vec![goblin("0", Some("big"), -100), goblin("1", None, 100)]);
        until(&mut s, &mut pad, "they do not come", |s| foe(s, 0).is_some() && foe(s, 1).is_some());
        let frame = area15::hold_frame(&mut s, 128, 128, 40);
        let (i, ..) = foe(&s, 0).unwrap();
        let file = nc::world(&s).combat().cast.looks.enemy(GOBLIN).unwrap().stem().to_string();
        let [own, others] = shapes(&frame, &file, "big");
        assert!(own > 0 && others > 0, "{volume:?}: {own} and {others} models of {file}");
        let mut big = bodies(&s, &[&file]);
        big[0].0 = "big".into();
        big[0].1.meshes.iter_mut().flat_map(|m| &mut m.vertices).for_each(|v| v.place *= 1.4);
        looked_at(&mut s, &frame, &back(big, "PINEY_NONE"), "goblin");

        let mut drained = nc::world(&s).drain_enemy(i).unwrap();
        drained.at_frame(piney_world::chara::foe::DRAIN_ENEMY_ON);
        let mut layers = Layers::default();
        let dark = |_| Lights { dirs: [[0.0; 3]; 3], colours: [[0.0; 3]; 3], ambient: [0.0; 3] };
        drained.draw(&mut layers, 5, Mat4::IDENTITY, &dark);
        let movie = Frame { cmds: layers.flatten(), ..Frame::new() };
        let [own, others] = shapes(&movie, &file, "big");
        assert!(own > 0 && others == 0, "{volume:?}: {own} and {others} models in the movie");
    }
}

/// Has Kite's body left out.
struct Unseen;

static UNSEEN: Manifest = Manifest {
    id: "unseen",
    name: "Unseen",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::Draw],
    settings: &[],
};

const KITE: &str = "ctu1body";

impl Rule for Unseen {
    fn manifest(&self) -> &'static Manifest {
        &UNSEEN
    }

    fn hook(&self, _: &Cx<'_>, _: &Hook, _: &mut State) -> Vec<Action> {
        vec![Action::Look(Look::Model { name: KITE.into(), instead: None })]
    }
}

/// What a rule has left out is not drawn, by either renderer, and all the rest
/// is as it was; with the models of mods off in the settings it is there.
#[test]
fn a_model_of_the_games_is_left_out() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Unseen).expect("the toy rule"));
    let Some(mut s) = mac_anu_with("infection", &[BLACK_ROSE]) else { return };
    let frame = area15::hold_frame(&mut s, 128, 255, 60);
    let mut others = frame.clone();
    others.cmds.retain(|c| !matches!(c, Cmd::Model(m) if m.file == KITE));
    assert!(others.cmds.len() < frame.cmds.len());
    for (kind, by) in [(Kind::Classic, "classic"), (Kind::Modern, "modern")] {
        let Ok(mut gs) = kind.headless(s.env.archive.clone()) else { return };
        let gs = gs.as_mut();
        gs.set_scale(2);
        let screen = crate::settings::Settings::default().display();
        gs.set_figures(crate::figures::figures(&screen, true, &s.env.iso, &s.env.archive, s.env.volume));
        s.console("rule unseen off");
        let alone = drawn(&mut s, gs, &others, &["off"], &format!("unseen-{by}-others"));
        let all = drawn(&mut s, gs, &frame, &["off"], &format!("unseen-{by}-all"));
        s.console("rule unseen on");
        assert!(drawn(&mut s, gs, &frame, &["off"], &format!("unseen-{by}")) == alone, "{by}: not as without him");
        gs.set_figures(Figures::default());
        assert!(drawn(&mut s, gs, &frame, &["off"], &format!("unseen-{by}-off")) == all, "{by}: switched off");
        assert!(apart(&all, &alone) > 500, "{by}");
    }
}

/// Fells whatever comes out of a portal: a foe that is by takes the button's
/// target from the one to talk to.
struct Calm;

static CALM: Manifest = Manifest {
    id: "calm",
    name: "Calm",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn],
    settings: &[],
};

impl Rule for Calm {
    fn manifest(&self) -> &'static Manifest {
        &CALM
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, _: &mut State) -> Vec<Action> {
        let fight = matches!(hook, Hook::ScreenDrawn(s) if s.in_battle);
        fight.then_some(Action::HarmFoes(9999)).into_iter().collect()
    }
}

/// The example mod `mods/scarecrow`, played: he stands in a field in his own
/// model, pays for the right answer, and goes at a wrong one.
#[test]
fn the_scarecrow_asks_riddles() {
    crate::test_mods::load();
    let Some((mut s, _)) = new_game_in_field("infection") else { return };
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Calm).expect("the toy rule"));
    s.console("rule calm on");
    s.console("rule scarecrow on");
    let Some(Place::Field { area }) = nc::world(&s).rules_place() else { panic!("no field") };
    let [a, b, c] = area.words;
    let his = (a + 1..).find(|a| (a + b + c) % 4 == 0).unwrap();
    assert!(s.console_line(&format!("gate {his} {b} {c}")).starts_with("to "));
    let there = |s: &Session| nc::world(s).state().rules.people.first().map(|p| p.at);
    until(&mut s, &mut pad, "no scarecrow", |s| there(s).is_some());
    until(&mut s, &mut pad, "not in his field", plays);

    // From the mod itself: the tests' copy of it is gone by now.
    let shape = Shape::Own(Path::new(crate::test_mods::EXAMPLES).join("scarecrow/models/scarecrow.glb").into());
    let recipe = Recipe::of(shape);
    let models = [("scarecrow".to_string(), recipe)].into();
    let figures = crate::figures::of(models, true, &s.env.iso, &s.env.archive, s.env.volume);
    // Ahead of them as they arrive, and so in the picture.
    let frame = area15::hold_frame(&mut s, 128, 128, 60);
    looked_at(&mut s, &frame, &figures, "scarecrow");
    let at = there(&s).unwrap();
    step_up(&mut s, &mut pad, at);

    // The first answer of the riddle's three.
    let mut answered = |s: &mut Session| {
        meet(s, &mut pad, "scarecrow");
        read(s, &mut pad, "scarecrow");
        until(s, &mut pad, "no riddle", |s| MENUS.iter().any(|&m| up(s, m)) && menus(s).msg.window_status == 0);
        push(s, &mut pad, confirm(Volume::Inf));
        until(s, &mut pad, "no word", |s| menus(s).msg.window_status != 0);
        read(s, &mut pad, "scarecrow");
    };
    let drinks = |s: &Session| bag::get_item_num(&nc::world(s).state().save, 0, 10, 0);
    let had = drinks(&s);
    answered(&mut s);
    assert_eq!((drinks(&s), there(&s)), (had + 3, Some(at)));
    // A shop is no Magic Portal.
    answered(&mut s);
    until(&mut s, &mut Pad::default(), "he stays", |s| there(s).is_none());
    assert_eq!(drinks(&s), had + 3);
}
