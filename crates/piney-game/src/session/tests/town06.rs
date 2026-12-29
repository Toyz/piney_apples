//! Lia Fail, Quarantine's town 5 (`town06`, `ROOTTOWN06`): event 301 played
//! from its start under the story autopilot, with no aid. Event 301's block 3
//! sets `eventStatus[51]`, so the gate's town 4 lands in town 5, where blocks
//! 7 and 8 play; block 8's `scene` takes the party on to Net Slum.
//! docs/engine/root-towns.md.

use piney_fieldui::MenuCtrl;
use piney_input::Buttons;
use piney_sound::SqContext;
use piney_world::area::kind;
use piney_world::hit::LAND_MASK;

use super::no_cheese as nc;
use super::props::{height, read_solid, walk_to};
use super::ride::{new_game_in_field, raw};
use super::survey::{StoryPilot, event_flag};
use super::*;
use crate::mode::area::AreaMode;
use crate::render::Kind;

#[test]
fn event_301_goes_through_town_5() {
    let Some(mut s) = story_session_on("quarantine", 301, |_| {}) else { return };
    let mut pad = Pad::default();
    let mut pilot = StoryPilot::default();
    let mut towns: Vec<i32> = Vec::new();
    let mut ended = None;
    for f in 0..20_000u64 {
        let raw = pilot.next(&s, f);
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
        if let Stage::Area(w) = &s.stage
            && w.in_town()
        {
            let t = w.world().scene().town;
            if towns.last() != Some(&t) {
                towns.push(t);
            }
        }
        if event_flag(&mut s, 301).is_some_and(|x| x & 3 << 62 != 0) {
            ended = Some(f);
            break;
        }
    }
    eprintln!("towns {towns:?}, event 301 ended at {ended:?}");
    assert!(ended.is_some(), "event 301 did not end: towns {towns:?}, {}", Mode::title(&s));
    // Fort Ouph (Elk), Lia Fail (Helba's warp), Net Slum (the meeting).
    let at = |t: i32| towns.iter().position(|&x| x == t);
    assert!(at(3) < at(5) && at(5) < at(4), "towns {towns:?}");
}

const LOG_OUT: i16 = 11;
const OTHER_SERVERS: i16 = 61;

fn area(s: &Session) -> &AreaMode {
    let Stage::Area(a) = &s.stage else { panic!("not in The World: {}", Mode::title(s)) };
    a
}

pub(super) fn area_mut(s: &mut Session) -> &mut AreaMode {
    let Stage::Area(a) = &mut s.stage else { panic!("not in The World") };
    a
}

pub(super) fn menus(s: &Session) -> &MenuCtrl {
    &area(s).ui().ctrl
}

/// `n` frames with `buttons` down, and the banks of music loaded in them.
pub(super) fn down(s: &mut Session, pad: &mut Pad, buttons: Buttons, n: u32) -> Vec<SqContext> {
    let mut banks = Vec::new();
    for _ in 0..n {
        pad.read(&raw(buttons, 128));
        s.step(pad);
        banks.extend(s.take_events().into_iter().filter_map(|e| match e {
            Event::SqLoad(bank) => Some(bank),
            _ => None,
        }));
    }
    banks
}

/// To `(area, town, server)` and in play there, with the music loaded on the way.
pub(super) fn arrive(s: &mut Session, pad: &mut Pad, want: (i32, i32, i32)) -> Vec<SqContext> {
    let mut banks = Vec::new();
    // The scene's numbers change before the place before it is gone.
    let mut left = false;
    for _ in 0..1500 {
        banks.extend(down(s, pad, Buttons::NONE, 1));
        let Stage::Area(a) = &s.stage else {
            left = true;
            continue;
        };
        let piney_world::Phase::Play(n) = a.world().phase() else {
            left = true;
            continue;
        };
        let scene = a.world().scene();
        if left && n > 30 && (scene.area, scene.town, scene.server) == want && a.world().may_open_menu() {
            return banks;
        }
    }
    panic!("not at {want:?}: {}", Mode::title(s));
}

/// A page open by itself, past its first frames.
pub(super) fn open(s: &mut Session, pad: &mut Pad, menu: i16, step: i16) {
    let a = area_mut(s);
    a.ui_mut().open_menu(menu);
    a.world_mut().wait_for_menu();
    for _ in 0..200 {
        down(s, pad, Buttons::NONE, 1);
        if (menus(s).menu, menus(s).proccess) == (menu, step) {
            down(s, pad, Buttons::NONE, 12);
            return;
        }
    }
    panic!("menu {} step {}", menus(s).menu, menus(s).proccess);
}

fn shut(s: &mut Session, pad: &mut Pad, v: Volume) {
    down(s, pad, cancel(v), 1);
    down(s, pad, Buttons::NONE, 60);
    if menus(s).menu != -1 {
        shut(s, pad, v);
    }
}

/// Quarantine's Fort Ouph with every server open, the story over or not.
pub(super) fn in_fort_ouph(disc: &str, ended: bool) -> Option<(Session, Pad, Volume)> {
    let (mut s, _) = new_game_in_field(disc)?;
    let v = volume_of(&s.env.iso);
    let mut pad = Pad::default();
    let state = area_mut(&mut s).world_mut().state_mut();
    // The beginning of the story bars Other Servers.
    state.operate = 0;
    state.save.set_town_move_flag(0x1f);
    state.save.set_clear_flag(if ended { 4 } else { 3 });
    down(&mut s, &mut pad, Buttons::NONE, 60);
    area_mut(&mut s).world_mut().change_area(kind::TOWN, 3);
    arrive(&mut s, &mut pad, (kind::TOWN, 3, 3));
    Some((s, pad, v))
}

/// How many towns the gate's page lists.
fn listed(s: &mut Session, pad: &mut Pad, v: Volume) -> i16 {
    open(s, pad, OTHER_SERVERS, 2);
    let n = menus(s).list().y;
    shut(s, pad, v);
    n
}

/// Not the game's: by the mod Back to Lia Fail the gate goes there
/// once the story is over. Kite stands before its gate on Net Slum's server,
/// with Net Slum's music; a field has him back there, and a log out leaves
/// Net Slum in the save.
#[test]
fn a_rule_goes_back_to_lia_fail() {
    read_solid();
    crate::test_mods::load();
    for disc in ["quarantine", "quarantine-jp"] {
        let Some((mut s, mut pad, v)) = in_fort_ouph(disc, false) else { continue };
        s.console("rule lia_fail on");
        assert_eq!(listed(&mut s, &mut pad, v), 4, "{disc}: the story is not over");
        s.console("rule lia_fail when always");
        assert_eq!(listed(&mut s, &mut pad, v), 5, "{disc}");
        s.console("rule lia_fail off");
        area_mut(&mut s).world_mut().state_mut().save.set_clear_flag(4);
        assert_eq!(listed(&mut s, &mut pad, v), 4, "{disc}: the rule is off");

        s.console("rule lia_fail on");
        s.console("rule lia_fail when after_the_end");
        open(&mut s, &mut pad, OTHER_SERVERS, 2);
        down(&mut s, &mut pad, Buttons::UP, 1);
        down(&mut s, &mut pad, Buttons::NONE, 12);
        assert_eq!(menus(&s).list().select, 4, "{disc}: the last row");
        down(&mut s, &mut pad, confirm(v), 1);
        down(&mut s, &mut pad, Buttons::NONE, 40);
        down(&mut s, &mut pad, confirm(v), 1);
        let music = |banks: &[SqContext]| match banks {
            [SqContext::Town { town, .. }] => i32::from(*town),
            _ => panic!("{disc}: {banks:?}"),
        };
        let banks = arrive(&mut s, &mut pad, (kind::TOWN, 5, 4));
        assert_eq!(music(&banks), 4, "{disc}: Net Slum's");
        let world = area(&s).world();
        let at = world.start().0.map(f32::from_bits);
        assert_eq!((at[0], at[1]), (0.0, 300.0), "{disc}: before the gate");
        assert_eq!(listed(&mut s, &mut pad, v), 5, "{disc}: its own gate goes to the five others");

        area_mut(&mut s).world_mut().change_area(kind::FIELD, 0);
        arrive(&mut s, &mut pad, (kind::FIELD, 5, 4));
        s.console("rule lia_fail music mac_anu");
        area_mut(&mut s).world_mut().change_area(kind::TOWN, 5);
        let banks = arrive(&mut s, &mut pad, (kind::TOWN, 5, 4));
        assert_eq!(music(&banks), 0, "{disc}: the setting's");

        open(&mut s, &mut pad, LOG_OUT, 1);
        down(&mut s, &mut pad, Buttons::UP, 1);
        down(&mut s, &mut pad, Buttons::NONE, 12);
        down(&mut s, &mut pad, confirm(v), 1);
        let mut kept = None;
        for _ in 0..600 {
            down(&mut s, &mut pad, Buttons::NONE, 1);
            if let Stage::TopPage(t) = &s.stage {
                kept = t.save().map(|save| save.u8(offset::LAST_TOWN));
                break;
            }
        }
        assert_eq!(kept, Some(4), "{disc}: logged out");
    }
}

/// Whether there is a floor at Kite's feet: where there is none, all that is
/// asked for has the height one asks from.
pub(super) fn on_a_floor(s: &mut Session) -> bool {
    let world = area_mut(s).world_mut();
    let mut at = world.kite().pos();
    let feet = f32::from_bits(at[2]);
    at[2] = (feet + 20.0).to_bits();
    let floor = f32::from_bits(world.area_mut().core_mut().hits.land(at, LAND_MASK));
    (floor - feet).abs() < 1.0
}

/// By the same mod all that the disc has of the town can be walked: from the gate up
/// the long stair to the ring on the hill, and from there whichever way, but not
/// off it. The city it builds there instead is in `lia_fail.rs`.
#[test]
fn all_of_lia_fail_can_be_walked() {
    read_solid();
    crate::test_mods::load();
    for disc in ["quarantine", "quarantine-jp"] {
        let Some((mut s, mut pad, _)) = in_fort_ouph(disc, true) else { continue };
        s.console("rule lia_fail on");
        s.console("rule lia_fail town disc");
        area_mut(&mut s).world_mut().change_area(kind::TOWN, 5);
        arrive(&mut s, &mut pad, (kind::TOWN, 5, 4));
        assert!(height(&s).abs() < 0.01, "{disc}: the plaza is {} up", height(&s));
        walk_to(&mut s, [0.0, 1000.0], 90);
        walk_to(&mut s, [0.0, 3400.0], 200);
        println!("{disc}: at the ring he is {} up", height(&s));
        assert!(height(&s) > 1000.0 && on_a_floor(&mut s), "{disc}: {} up", height(&s));
        // From there straight on, each way until something stops him, round the
        // compass and back over the middle of the hill.
        for k in 0..8 {
            let turn = k as f32 * std::f32::consts::FRAC_PI_4;
            walk_to(&mut s, [5000.0 * turn.sin(), 3000.0 + 5000.0 * turn.cos()], 150);
            let at = area(&s).world().kite().pos().map(f32::from_bits);
            println!("{disc}: {k} of 8 to {at:?}");
            assert!(on_a_floor(&mut s), "{disc}: {k} of 8 has him off it at {at:?}");
        }
        s.console("rule lia_fail off");
        down(&mut s, &mut pad, Buttons::NONE, 30);
        assert!(nc::world(&s).people().next().is_none(), "{disc}: the ground goes with the mod");
    }
}

/// The gate's page with Lia Fail chosen, the question, the town and its hill,
/// to `$PINEY_SHOTS`.
#[test]
#[ignore]
fn lia_fail_shots() {
    let Ok(dir) = std::env::var("PINEY_SHOTS") else { return };
    read_solid();
    crate::test_mods::load();
    std::fs::create_dir_all(&dir).unwrap();
    for disc in ["quarantine", "quarantine-jp"] {
        let Some((mut s, mut pad, v)) = in_fort_ouph(disc, true) else { continue };
        s.console("rule lia_fail on");
        s.console("rule lia_fail town disc");
        let mut g = Kind::Modern.headless(s.env.archive.clone()).unwrap();
        g.set_scale(3);
        let mut shot = |s: &mut Session, pad: &mut Pad, name: &str| {
            pad.read(&raw(Buttons::NONE, 128));
            let frame = s.step(pad);
            println!("{disc} {name}: he is at {:?}", nc::world(s).player().pos().map(f32::from_bits));
            g.set_overlay(Mode::archive(s));
            g.render(&frame);
            let (w, h) = g.target_size();
            std::fs::write(format!("{dir}/{disc}-{name}.png"), piney_data::png::encode(w, h, &g.read_back())).unwrap();
        };
        open(&mut s, &mut pad, OTHER_SERVERS, 2);
        down(&mut s, &mut pad, Buttons::UP, 1);
        down(&mut s, &mut pad, Buttons::NONE, 40);
        shot(&mut s, &mut pad, "gate");
        down(&mut s, &mut pad, confirm(v), 1);
        down(&mut s, &mut pad, Buttons::NONE, 40);
        shot(&mut s, &mut pad, "question");
        down(&mut s, &mut pad, confirm(v), 1);
        arrive(&mut s, &mut pad, (kind::TOWN, 5, 4));
        shot(&mut s, &mut pad, "there");
        for (name, to) in [("foot", [0.0, 1000.0]), ("stair", [0.0, 2300.0]), ("ring", [0.0, 3400.0])] {
            walk_to(&mut s, to, 200);
            shot(&mut s, &mut pad, name);
        }
        walk_to(&mut s, [0.0, 0.0], 60);
        shot(&mut s, &mut pad, "down");
    }
}
