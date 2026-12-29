//! Not the game's: the rules told that all portals are open
//! (docs/port/encounters.md): those of a field, and those of a dungeon with
//! all its floors.

use std::collections::BTreeSet;
use std::sync::Once;

use piney_battle::enemy::entry::Kind as List;
use piney_rules::hook::Place;
use piney_rules::{Action, Cx, Hook, HookKind, Manifest, Rule, State};
use serde::{Deserialize, Serialize};

use super::area15::wait;
use super::no_cheese::{world, world_mut};
use super::portal_draws::{in_giants_dungeon, play_in};
use super::quick_slots::plays;
use super::ride::new_game_in_field;
use super::*;

const SWEEP: &str = "sweep";

/// How many portals were left as each began to open, and where all were said
/// to be.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Told {
    left: Vec<usize>,
    cleared: Vec<Option<Place>>,
}

struct Sweep;

static MANIFEST: Manifest = Manifest {
    id: SWEEP,
    name: "Sweep",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::PortalOpened, HookKind::AreaCleared],
    settings: &[],
};

impl Rule for Sweep {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let mut told = state.saved::<Told>();
        match hook {
            Hook::PortalOpened(p) => told.left.push(p.left),
            Hook::AreaCleared(c) => told.cleared.push(c.at),
            _ => {}
        }
        state.set_saved(&told);
        Vec::new()
    }
}

fn listen(s: &mut Session) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Sweep).expect("the toy rule"));
    s.console(&format!("rule {SWEEP} on"));
    s.console("god");
}

fn told(s: &Session) -> Told {
    world(s).state().rules.state(SWEEP).map(|r| r.saved()).unwrap_or_default()
}

/// The rooms of the portals there are, by floor and block: one for each.
fn portals(s: &Session) -> Vec<(i32, i32)> {
    let ctrl = &world(s).combat().ctrl;
    let room = |who| ctrl.entry_obj(who).map(|o| (o.ent.floor, o.ent.block));
    ctrl.list(List::Circle).into_iter().filter_map(room).collect()
}

/// The portals that are here opened one by one, as when Kite comes near, each
/// until it is gone.
fn open_all(s: &mut Session) {
    loop {
        let ctrl = &mut world_mut(s).combat_mut().ctrl;
        let here = ctrl.list(List::Circle).into_iter().find(|&c| ctrl.entry_obj(c).is_some_and(|o| o.obj_flag));
        let Some(who) = here else { return };
        ctrl.entry_obj_mut(who).expect("a portal").act_num = 1;
        let had = portals(s).len();
        assert!(
            (0..600).any(|_| {
                wait(s, 1);
                portals(s).len() < had
            }),
            "it does not go"
        );
    }
}

/// A field's portals one after another: how many are left is told of each, and
/// once that all are open, with the last.
#[test]
fn a_field_is_told_of_as_cleared_once() {
    for disc in ["infection", "outbreak-jp"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        assert!(
            (0..900).any(|_| {
                wait(&mut s, 1);
                plays(&s)
            }),
            "{disc}: no field"
        );
        listen(&mut s);
        let all = portals(&s).len();
        assert!(all > 1, "{disc}");
        open_all(&mut s);
        wait(&mut s, 60);
        let told = told(&s);
        assert_eq!(told.left, (1..=all).rev().collect::<Vec<_>>(), "{disc}");
        assert!(matches!(told.cleared[..], [Some(Place::Field { .. })]), "{disc}: {:?}", told.cleared);
    }
}

/// A dungeon's are counted together: neither a room without any left nor a
/// floor is cleared, only the whole of it.
#[test]
fn a_dungeon_is_cleared_with_the_last_of_all_its_floors() {
    let Some(mut s) = in_giants_dungeon(0) else { return };
    play_in(&mut s, (0, 0));
    listen(&mut s);
    let all = portals(&s);
    let rooms: BTreeSet<_> = all.iter().copied().collect();
    let floors: BTreeSet<_> = rooms.iter().map(|r| r.0).collect();
    assert!(floors.len() == 2 && rooms.len() > 2, "{all:?}");
    for room in rooms {
        assert!(told(&s).cleared.is_empty(), "before {room:?} of {all:?}");
        assert!(world_mut(&mut s).room_select(room.0, room.1));
        // Its number is the new one's at once, while the old one still plays.
        assert!((0..300).any(|_| {
            wait(&mut s, 1);
            !plays(&s)
        }));
        play_in(&mut s, room);
        wait(&mut s, 30);
        open_all(&mut s);
    }
    wait(&mut s, 60);
    let told = told(&s);
    assert_eq!(told.left, (1..=all.len()).rev().collect::<Vec<_>>());
    assert!(matches!(told.cleared[..], [Some(Place::Floor { floor: 1, .. })]), "{:?}", told.cleared);
}
