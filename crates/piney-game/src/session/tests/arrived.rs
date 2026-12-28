//! Not the game's: the rules' `Arrived` hook (docs/port/rules.md), told once
//! for each town, field and dungeon floor the party comes to, as soon as the
//! player can act there, and the bundled rule Fairy's Orb on arrival on it;
//! and `PlaceMade`, told before it, and `Draw`, asked in each. A toy rule
//! writes them down in its state.

use std::sync::Once;

use piney_data::save::bag;
use piney_rules::hook::{Arrived, Draw, Hook, HookKind, Place};
use piney_rules::{Action, Config, Cx, Manifest, Rule, State};

use super::no_cheese::{self as nc, Drive};
use super::ride::new_game_in_field;
use super::*;

const ARRIVALS: &str = "arrivals";

static MANIFEST: Manifest = Manifest {
    id: ARRIVALS,
    name: "Arrivals",
    about: "a test's: every arrival written down",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::Arrived, HookKind::PlaceMade, HookKind::Draw],
    settings: &[],
};

struct Arrivals;

/// What it has heard, and of `Draw` how many arrivals it had heard of then.
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Heard {
    arrived: Vec<Arrived>,
    made: Vec<Place>,
    asked: Vec<(Option<Place>, usize)>,
}

impl Rule for Arrivals {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let mut heard = state.saved::<Heard>();
        match hook {
            Hook::Arrived(a) => {
                assert_eq!(heard.made.last(), Some(&a.at), "made before it is come to");
                heard.arrived.push(a.clone());
            }
            Hook::PlaceMade(p) => heard.made.push(p.at),
            Hook::Draw(Draw { at, .. }) => heard.asked.push((*at, heard.arrived.len())),
            _ => {}
        }
        state.set_saved(&heard);
        Vec::new()
    }
}

/// The toy rule in the registry (once for every test of the run), and on in
/// `s`, with Fairy's Orb on arrival's `lines` given.
fn watch(s: &mut Session, lines: &[&str]) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Arrivals).expect("the toy rule"));
    s.console(&Config::line(ARRIVALS, true));
    for l in lines {
        s.console(&format!("rule orb_on_arrival {l}"));
    }
}

fn world_of(s: &Session) -> &piney_world::World {
    let Stage::Area(a) = &s.stage else { panic!("not in The World") };
    a.world()
}

fn heard(s: &Session) -> Heard {
    world_of(s).state().rules.state(ARRIVALS).map(|r| r.saved()).unwrap_or_default()
}

fn told(s: &Session) -> Vec<Arrived> {
    heard(s).arrived
}

/// Kite's bag emptied but for `n` Fairy's Orbs.
fn give_orbs(s: &mut Session, n: u8) {
    let Stage::Area(a) = &mut s.stage else { panic!("not in The World") };
    let save = &mut a.world_mut().state_mut().save;
    for k in 0..40 {
        let (id, cat, num) = if k == 0 && n > 0 { (2, 13, n) } else { (-1, 0xff, 0) };
        save.set_i16(offset::ITEM_LIST + 4 * k, id);
        save.set_u8(offset::ITEM_LIST + 4 * k + 2, cat);
        save.set_u8(offset::ITEM_LIST + 4 * k + 3, num);
    }
}

fn orbs(s: &Session) -> i32 {
    bag::get_item_num(&world_of(s).state().save, 0, 13, 2)
}

/// How many marks the map leaves out now.
fn hidden(s: &Session) -> usize {
    let w = world_of(s);
    let modes = piney_world::map::MapModes::default();
    w.area().map_hidden(&modes, &w.map_entries(), w.kite().pos()).expect("a map").len()
}

/// No menu up and none asked for, the world awake.
fn idle(s: &Session) -> bool {
    let Stage::Area(a) = &s.stage else { return false };
    a.ui().menu_type() == -1 && a.ui().ctrl.still == 0 && !a.world().targeting().in_menu
}

/// The floor of an arrival's place, if a dungeon's.
fn floor(p: Place) -> Option<i32> {
    if let Place::Floor { floor, .. } = p { Some(floor) } else { None }
}

/// A random dungeon of two floors or more with something past its first
/// room, Kite just in it with five orbs and the rule's `lines` given.
fn in_a_dungeon(disc: &str, lines: &[&str]) -> Option<(Session, Drive)> {
    let iso = crate::check_image(disc);
    if !iso.exists() || !piney_data::store::has_tables(volume_of(&iso)) {
        eprintln!("{disc}.iso or its tables not present; skipped");
        return None;
    }
    let found = nc::candidates(&iso, 12).into_iter().find_map(|words| {
        let mut s = nc::in_dungeon(&iso, words);
        watch(&mut s, lines);
        give_orbs(&mut s, 5);
        s.console("god");
        let mut drive = Drive::new(&s);
        assert!(drive.until(&mut s, 900, |s| nc::dungeon_at(s, 0).is_some()), "{disc} {words:?}: the dungeon");
        let deep = nc::dungeon_at(&s, 0).is_some_and(|d| d.floors.len() > 1 && d.floors[0].rooms.len() > 1);
        (deep && hidden(&s) > 0).then_some((s, drive))
    });
    Some(found.expect("a dungeon of two floors"))
}

/// Down a dungeon and out: an orb on each floor the first time, none for
/// another room of it, for a floor lit before, or for the field outside.
fn each_floor_once(disc: &str) {
    let Some((mut s, mut drive)) = in_a_dungeon(disc, &["on"]) else { return };
    assert!(drive.until(&mut s, 600, |s| orbs(s) == 4), "{disc}: no orb on the first floor");
    assert!(drive.until(&mut s, 600, |s| hidden(s) == 0 && idle(s)), "{disc}: its map, the menu shut");
    let first = told(&s);
    assert_eq!((first.len(), first[0].from, floor(first[0].at)), (1, None, Some(0)), "{disc}: {first:?}");
    assert!(!first[0].hidden.is_empty() && first[0].bag.iter().map(|c| (c.cat, c.id, c.count)).eq([(13, 2, 5)]));

    let d = nc::dungeon_at(&s, 0).expect("the dungeon");
    let (here, up) = (d.room_at.expect("a room").1, d.floors[0].up);
    let beside = (0..d.floors[0].rooms.len()).find(|&b| b != here).expect("another room") as i32;
    nc::go_to(&mut drive, &mut s, (0, beside));
    drive.wait(&mut s, 120);
    assert_eq!((told(&s).len(), orbs(&s)), (1, 4), "{disc}: another room is no arrival");

    nc::go_to(&mut drive, &mut s, (1, 0));
    assert!(drive.until(&mut s, 600, |s| orbs(s) == 3 && idle(s)), "{disc}: no orb on the second floor");
    let second = told(&s)[1].clone();
    assert_eq!((second.from, floor(second.at)), (Some(first[0].at), Some(1)));
    assert!(nc::dungeon_at(&s, 0).is_some_and(|d| d.floors[1].rooms.len() < 2 || !second.hidden.is_empty()));
    assert!(drive.until(&mut s, 600, |s| hidden(s) == 0 && idle(s)), "{disc}: the second floor's map");

    nc::go_to(&mut drive, &mut s, (0, up as i32));
    drive.wait(&mut s, 120);
    let back = told(&s)[2].clone();
    assert_eq!((floor(back.at), back.hidden.len(), orbs(&s)), (Some(0), 0, 3), "{disc}: a floor lit before");

    nc::take_stairs(&mut s, up);
    assert!(drive.until(&mut s, 1500, |s| nc::in_field(s, 200)), "{disc}: the field");
    let out = told(&s)[3].clone();
    let (Place::Field { area: field }, Place::Floor { area, .. }) = (out.at, back.at) else { panic!("{out:?}") };
    assert_eq!((field, told(&s).len()), (area, 4), "{disc}: the dungeon's own field");
    assert!(!out.hidden.is_empty() && orbs(&s) == 3, "{disc}: an orb in the field come back to");

    // Each was there before it was come to, once, and how it is drawn asked
    // as it was, and again when what the rule kept was no longer the same.
    let Heard { arrived, made, asked } = heard(&s);
    let came: Vec<Place> = arrived.iter().map(|a| a.at).collect();
    assert_eq!(made, came, "{disc}");
    let mut in_the_world: Vec<_> = asked.into_iter().filter_map(|(at, before)| Some((at?, before))).collect();
    in_the_world.dedup();
    let twice = came.iter().enumerate().flat_map(|(n, &at)| [(at, n), (at, n + 1)]);
    assert!(in_the_world.iter().copied().eq(twice), "{disc}: {in_the_world:?}");
}

/// A field out of the gate: one orb, its portals on the map, the bag down
/// by one and Kite free again.
fn a_field_s_portals(disc: &str) {
    let Some((mut s, _)) = new_game_in_field(disc) else { return };
    watch(&mut s, &["on"]);
    give_orbs(&mut s, 2);
    let mut drive = Drive::new(&s);
    assert!(drive.until(&mut s, 1500, |s| orbs(s) == 1), "{disc}: no orb used");
    assert!(drive.until(&mut s, 600, |s| hidden(s) == 0 && idle(s)), "{disc}: the portals, the menu shut");
    drive.wait(&mut s, 300);
    let told = told(&s);
    assert!(matches!(told[..], [Arrived { at: Place::Field { .. }, from: None, .. }]), "{disc}: {told:?}");
    assert_eq!(orbs(&s), 1, "{disc}: a second orb");
    let Stage::Area(a) = &s.stage else { unreachable!() };
    assert_eq!(a.calls().iter().filter(|c| c.1 == "use_item 0xd0002").count(), 1, "{disc}");
}

macro_rules! on_each_disc {
    ($($name:ident $disc:literal)*) => {$(
        mod $name {
            #[test]
            fn an_orb_on_each_floor_once() {
                super::each_floor_once($disc);
            }

            #[test]
            fn an_orb_shows_a_field_s_portals() {
                super::a_field_s_portals($disc);
            }
        }
    )*};
}

on_each_disc! {
    inf "infection" mut_ "mutation" out "outbreak" qua "quarantine"
    inf_jp "infection-jp" mut_jp "mutation-jp" out_jp "outbreak-jp" qua_jp "quarantine-jp"
}

/// Not before the player could open PERSONAL: with the menus banned, then
/// with the operation shut, nothing is told; once both are free, it is.
#[test]
fn an_arrival_waits_for_the_events() {
    let Some((mut s, _)) = new_game_in_field("infection") else { return };
    watch(&mut s, &["on"]);
    give_orbs(&mut s, 2);
    let set = |s: &mut Session, ban: bool, operate: u64| {
        let Stage::Area(a) = &mut s.stage else { panic!("not in The World") };
        a.ui_mut().menu_ban(ban);
        a.world_mut().state_mut().operate = operate;
    };
    // From the first frame that plays: a scene's set-up makes the menus anew.
    let mut drive = Drive::new(&s);
    assert!(drive.until(&mut s, 1500, |s| nc::in_field(s, 0)));
    let open = world_of(&s).state().operate;
    set(&mut s, true, open);
    drive.wait(&mut s, 200);
    assert_eq!((told(&s).len(), orbs(&s)), (0, 2), "told with the menus banned");
    set(&mut s, false, open | 1 << 11);
    drive.wait(&mut s, 60);
    assert_eq!((told(&s).len(), orbs(&s)), (0, 2), "told with PERSONAL shut");
    set(&mut s, false, open);
    drive.wait(&mut s, 2);
    assert_eq!((told(&s).len(), orbs(&s)), (1, 1));
}

/// A rule switched on half way through a floor hears of the next place, not
/// of this one; and with no orb in the bag the frames are the rule's off.
#[test]
fn a_rule_switched_on_there_waits_for_the_next_place() {
    let Some((mut s, mut drive)) = in_a_dungeon("infection", &[]) else { return };
    drive.wait(&mut s, 120);
    s.console("rule orb_on_arrival on");
    let rooms = nc::dungeon_at(&s, 0).map_or(0, |d| d.floors[0].rooms.len()) as i32;
    nc::go_to(&mut drive, &mut s, (0, rooms - 1));
    drive.wait(&mut s, 120);
    assert!(orbs(&s) == 5 && hidden(&s) > 0, "an orb used half way through the floor");
    nc::go_to(&mut drive, &mut s, (1, 0));
    assert!(drive.until(&mut s, 600, |s| orbs(s) == 4), "no orb on the next floor");
}

#[test]
fn with_no_orb_the_frames_are_the_game_s() {
    let walk = |lines: &[&str]| {
        let (mut s, _) = new_game_in_field("infection")?;
        for l in lines {
            s.console(&format!("rule orb_on_arrival {l}"));
        }
        give_orbs(&mut s, 0);
        let mut drive = Drive::new(&s);
        drive.wait(&mut s, 700);
        assert!(nc::in_field(&s, 100), "the field");
        Some(drive.finish())
    };
    let Some(off) = walk(&[]) else { return };
    assert!(Some(off) == walk(&["on"]), "the rule on with an empty bag");
}
