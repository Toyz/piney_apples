//! "Fairy's Orb on arrival" (issue #106): coming to a field or a dungeon's
//! floor whose map leaves something out uses a Fairy's Orb from the bag, as
//! the Items menu would. None is spent where the map has nothing to add, nor
//! in a field come back to out of its own dungeon, whose portals were shown
//! on the way in. Off, or with no orb to spare, nothing is used.

use crate::action::Action;
use crate::book::State;
use crate::hook::{Arrived, Hook, HookKind, Place};
use crate::{Choice, Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "orb_on_arrival";

/// The Fairy's Orb: tool 2.
pub const ORB: (i32, i32) = (13, 2);

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Fairy's Orb on arrival",
    about: "entering a field or a dungeon's floor uses a Fairy's Orb from the bag, if its map has anything left to show",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::Arrived],
    settings: &[
        Setting {
            name: "where",
            label: "Where",
            help: "in fields, on each floor of a dungeon, or both",
            kind: Kind::Choice(&[
                Choice { name: "both", label: "Both" },
                Choice { name: "fields", label: "Fields" },
                Choice { name: "dungeons", label: "Dungeons" },
            ]),
        },
        Setting {
            name: "keep",
            label: "Orbs to keep",
            help: "the bag is never brought below this many",
            kind: Kind::Number { default: 0, from: 0, to: 99, step: 1 },
        },
    ],
};

pub struct OrbOnArrival;

impl Rule for OrbOnArrival {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        match hook {
            Hook::Arrived(a) if cx.on && wanted(a, &cx.choice("where")) && orbs(a) > cx.number("keep") => {
                vec![Action::UseItem { cat: ORB.0, id: ORB.1 }]
            }
            _ => Vec::new(),
        }
    }
}

/// Whether an orb would show anything here, where the player wants them used.
fn wanted(a: &Arrived, places: &str) -> bool {
    let here = match (a.at, a.from) {
        (Place::Field { area }, Some(Place::Floor { area: left, .. })) if area == left => false,
        (Place::Field { .. }, _) => places != "dungeons",
        (Place::Floor { .. }, _) => places != "fields",
        _ => false,
    };
    here && !a.hidden.is_empty()
}

fn orbs(a: &Arrived) -> i64 {
    a.bag.iter().filter(|c| (c.cat, c.id) == ORB).map(|c| i64::from(c.count)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{AreaKey, Carried, Mark};
    use crate::{Book, Config, Volume};

    const AREA: AreaKey = AreaKey { server: 0, words: [1, 2, 3], field: 0 };
    const TOWN: Place = Place::Town { server: 0, town: 0 };
    const FIELD: Place = Place::Field { area: AREA };
    const FLOOR: Place = Place::Floor { area: AREA, dungeon: 0, floor: 0 };

    /// Whether an orb is asked for with the rule's `lines` given, coming to
    /// `at` out of `from` with `orbs` in the bag, something left off the map
    /// there or nothing.
    fn uses(lines: &[&str], at: Place, from: Option<Place>, orbs: i32, hidden: bool) -> bool {
        let (mut book, mut config) = (Book::default(), Config::default());
        for l in lines {
            config.apply_line(&format!("rule orb_on_arrival {l}")).unwrap();
        }
        book.configure(&config);
        assert_eq!(book.listening(HookKind::Arrived), lines.contains(&"on"), "off by default");
        let bag = vec![Carried { cat: 13, id: 0, count: 9 }, Carried { cat: 13, id: 2, count: orbs }];
        let hidden = if hidden { vec![Mark::StairsDown] } else { Vec::new() };
        let hook = Hook::Arrived(Arrived { at, from, hidden, bag });
        let did = book.hook(Volume::Inf, &hook, &mut piney_data::save::SaveData::new());
        assert!(did.is_empty() || did == [Action::UseItem { cat: 13, id: 2 }], "{did:?}");
        !did.is_empty()
    }

    #[test]
    fn an_orb_where_the_map_leaves_something_out() {
        for at in [FIELD, FLOOR] {
            assert!(uses(&["on"], at, Some(TOWN), 1, true), "{at:?}");
            assert!(!uses(&["on"], at, Some(TOWN), 1, false), "nothing to show at {at:?}");
            assert!(!uses(&["on"], at, Some(TOWN), 0, true), "no orb at {at:?}");
            assert!(!uses(&[], at, Some(TOWN), 1, true), "off at {at:?}");
        }
        assert!(!uses(&["on"], TOWN, None, 1, true));
    }

    #[test]
    fn a_field_come_back_to_out_of_its_dungeon_gets_none() {
        assert!(!uses(&["on"], FIELD, Some(FLOOR), 1, true));
        let other = Place::Floor { area: AreaKey { words: [4, 5, 6], ..AREA }, dungeon: 0, floor: 0 };
        assert!(uses(&["on"], FIELD, Some(other), 1, true));
        assert!(uses(&["on"], FLOOR, Some(FIELD), 1, true));
    }

    #[test]
    fn where_and_how_many_are_kept() {
        let used = |line| [FIELD, FLOOR].map(|at| uses(&["on", line], at, Some(TOWN), 3, true));
        assert_eq!(used("where both"), [true, true]);
        assert_eq!(used("where fields"), [true, false]);
        assert_eq!(used("where dungeons"), [false, true]);
        assert_eq!(used("keep 2"), [true, true]);
        assert_eq!(used("keep 3"), [false, false]);
    }
}
