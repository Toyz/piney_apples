//! "Cleared areas" (issue #95): the Chaos Gate writes an area's words in a
//! colour once nothing is left in it to open: every chest of its dungeon
//! opened, on one visit or over several, and its boss, if one was met there,
//! felled. By its setting `portals` every magic portal too, the field's as
//! well as the dungeon's.
//!
//! What it keeps of an area is what stood each time the party left: a chest
//! opened once is off the list, though the game sets it out again.

use serde::{Deserialize, Serialize};

use super::upgrade_hints::{GREEN, ORANGE};
use crate::action::Action;
use crate::book::State;
use crate::hook::{AreaKey, Foe, Hook, HookKind, Object, Place, Thing};
use crate::{Choice, Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "cleared_areas";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Cleared areas",
    about: "the Chaos Gate shows an area's words in green once you have opened every chest in its dungeon and beaten its boss, counted from when this is switched on",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[
        HookKind::DungeonEntered,
        HookKind::DungeonLeft,
        HookKind::FieldLeft,
        HookKind::FoeMet,
        HookKind::FoeFelled,
        HookKind::AreaNamed,
    ],
    settings: &[
        Setting {
            name: "portals",
            label: "Magic portals count too",
            help: "every portal in the field and the dungeon has to be opened as well as every chest",
            kind: Kind::Switch(false),
        },
        Setting {
            name: "unfinished",
            label: "Show what is unfinished",
            help: "an area you have been to with something left in it is orange",
            kind: Kind::Switch(false),
        },
        Setting {
            name: "colour",
            label: "Colour",
            help: "the colour of a cleared area",
            kind: Kind::Choice(&[
                Choice { name: "green", label: "Green" },
                Choice { name: "gold", label: "Gold" },
                Choice { name: "grey", label: "Grey" },
            ]),
        },
    ],
};

/// The rows of `gimTbl` that are chests: one shut, one with a trap.
const CHESTS: [i32; 2] = [0, 1];

pub struct ClearedAreas;

/// The areas the party has been to: the rule's saved state.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memory {
    pub areas: Vec<Area>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Area {
    pub server: i32,
    pub words: [i32; 3],
    /// Its dungeon is a lake's: another lies under it.
    pub lake: bool,
    pub boss: Boss,
    /// What was never found opened, by `game.field` and by `game.dungeon`.
    pub fields: Vec<Left>,
    pub dungeons: Vec<Left>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Boss {
    #[default]
    None,
    Met,
    Felled,
}

/// A place's chests and portals that stood each time the party left it, in
/// the layout of `seed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Left {
    pub place: i32,
    pub seed: u32,
    pub things: Vec<Thing>,
}

/// `standing` as the party leaves place `place` among those of `lefts`.
fn leave(lefts: &mut Vec<Left>, place: i32, seed: u32, standing: &[Thing]) {
    let counts = |t: &&Thing| t.object == Object::Portal || CHESTS.contains(&t.row);
    match lefts.iter_mut().find(|l| l.place == place) {
        Some(l) if l.seed == seed => l.things.retain(|t| standing.iter().any(|s| s.matches(t))),
        other => {
            let left = Left { place, seed, things: standing.iter().filter(counts).copied().collect() };
            match other {
                Some(l) => *l = left,
                None => lefts.push(left),
            }
        }
    }
}

impl Memory {
    fn get(&self, server: i32, words: [i32; 3]) -> Option<&Area> {
        self.areas.iter().find(|a| (a.server, a.words) == (server, words))
    }

    /// The area's entry, begun empty if there is none.
    fn entry(&mut self, server: i32, words: [i32; 3]) -> &mut Area {
        let i = self.areas.iter().position(|a| (a.server, a.words) == (server, words)).unwrap_or_else(|| {
            self.areas.push(Area { server, words, ..Area::default() });
            self.areas.len() - 1
        });
        &mut self.areas[i]
    }

    fn boss(&mut self, at: Option<Place>, now: Boss) {
        // A boss's own scene has the words of the area it was reached from.
        if let Some(Place::Field { area } | Place::Floor { area, .. }) = at {
            self.entry(area.server, area.words).boss = now;
        }
    }
}

impl Area {
    /// Nothing left in it, as the area `field` (`game.field`) of its words.
    fn cleared(&self, field: i32, portals: bool) -> bool {
        let empty = |l: &Left| !l.things.iter().any(|t| portals || t.object == Object::Gimmick);
        let at = |lefts: &[Left], place| lefts.iter().find(|l| l.place == place).is_some_and(empty);
        let dungeons = if self.lake { 0..=1 } else { 0..=0 };
        self.boss != Boss::Met
            && dungeons.into_iter().all(|d| at(&self.dungeons, d))
            && (!portals || self.lake || at(&self.fields, field))
    }
}

impl Rule for ClearedAreas {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let mut memory: Memory = state.saved();
        match hook {
            Hook::AreaNamed(named) => {
                let AreaKey { server, words, field } = named.area;
                let area = memory.get(server, words);
                let colour = match area.map(|a| a.cleared(field, cx.switch("portals"))) {
                    Some(true) => match cx.choice("colour").as_str() {
                        "gold" => Some([128, 112, 40]),
                        "grey" => Some([72, 72, 72]),
                        _ => Some(GREEN),
                    },
                    Some(false) => cx.switch("unfinished").then_some(ORANGE),
                    None => None,
                };
                return colour.map(Action::Colour).into_iter().collect();
            }
            Hook::DungeonEntered(e) if e.fresh.as_ref().is_some_and(|f| f.lake) => {
                memory.entry(e.key.server, e.key.words).lake = true;
            }
            Hook::DungeonLeft(d) => {
                let key = d.key;
                leave(&mut memory.entry(key.server, key.words).dungeons, key.dungeon, key.seed, &d.standing);
            }
            Hook::FieldLeft(f) => {
                leave(&mut memory.entry(f.area.server, f.area.words).fields, f.area.field, 0, &f.standing);
            }
            Hook::FoeMet(m) if matches!(m.foe, Foe { boss: true, .. }) => memory.boss(m.at, Boss::Met),
            Hook::FoeFelled(m) if matches!(m.foe, Foe { boss: true, .. }) => memory.boss(m.at, Boss::Felled),
            _ => return Vec::new(),
        }
        state.set_saved(&memory);
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use piney_data::save::SaveData;

    use super::*;
    use crate::hook::{AreaNamed, DungeonEntered, DungeonKey, DungeonLeft, FieldLeft, FoeFelled, FoeMet, Fresh};
    use crate::{Book, Config, Volume};

    const WORDS: [i32; 3] = [1, 13, 26];

    struct Play {
        book: Book,
        save: SaveData,
    }

    impl Play {
        fn new(lines: &[&str]) -> Play {
            let mut config = Config::default();
            for l in lines {
                config.apply_line(&format!("rule {ID} {l}")).unwrap();
            }
            let mut book = Book::default();
            book.configure(&config);
            Play { book, save: SaveData::new() }
        }

        fn hook(&mut self, hook: &Hook) -> Vec<Action> {
            self.book.hook(Volume::Inf, hook, &mut self.save)
        }

        /// Out of the area's dungeon `dungeon` with these left standing.
        fn out(&mut self, dungeon: i32, standing: &[Thing]) {
            let key = DungeonKey { server: 0, words: WORDS, dungeon, seed: 7 };
            self.hook(&Hook::DungeonLeft(DungeonLeft { key, standing: standing.to_vec() }));
        }

        fn off_the_field(&mut self, standing: &[Thing]) {
            let area = AreaKey { server: 0, words: WORDS, field: 0 };
            self.hook(&Hook::FieldLeft(FieldLeft { area, standing: standing.to_vec() }));
        }

        fn colour(&mut self) -> Option<[u8; 3]> {
            let area = AreaKey { server: 0, words: WORDS, field: 0 };
            match self.hook(&Hook::AreaNamed(AreaNamed { menu: 60, area }))[..] {
                [] => None,
                [Action::Colour(c)] => Some(c),
                ref other => panic!("{other:?}"),
            }
        }
    }

    fn thing(object: Object, row: i32, x: f32) -> Thing {
        Thing { object, row, floor: 0, block: 1, at: [x.to_bits(), 0] }
    }

    fn chest(x: f32) -> Thing {
        thing(Object::Gimmick, 0, x)
    }

    #[test]
    fn a_chest_opened_on_one_visit_need_not_be_on_the_next() {
        let mut p = Play::new(&["on", "unfinished on"]);
        assert_eq!(p.colour(), None, "never there");
        let statue = thing(Object::Gimmick, 38, 0.0);
        p.out(0, &[chest(100.0), chest(200.0), statue]);
        assert_eq!(p.colour(), Some(ORANGE));
        // The first is shut again, as the game has it; the second is opened.
        p.out(0, &[chest(100.0), statue]);
        assert_eq!(p.colour(), Some(ORANGE));
        p.out(0, &[chest(200.2), statue]);
        assert_eq!(p.colour(), Some(GREEN), "a statue is no chest");
        p.out(0, &[chest(100.0), chest(200.0)]);
        assert_eq!(p.colour(), Some(GREEN), "it stays cleared");
    }

    #[test]
    fn portals_count_by_the_setting() {
        let portal = thing(Object::Portal, 3, 50.0);
        let mut p = Play::new(&["on", "colour gold"]);
        p.out(0, &[portal]);
        assert_eq!(p.colour(), Some([128, 112, 40]));
        let mut p = Play::new(&["on", "portals on"]);
        p.out(0, &[portal]);
        p.out(0, &[]);
        assert_eq!(p.colour(), None, "the field was not left yet");
        p.off_the_field(&[portal]);
        assert_eq!(p.colour(), None, "and unfinished areas have no colour of their own");
        p.off_the_field(&[]);
        assert_eq!(p.colour(), Some(GREEN));
    }

    #[test]
    fn a_boss_met_has_to_fall() {
        let mut p = Play::new(&["on"]);
        p.out(0, &[]);
        assert_eq!(p.colour(), Some(GREEN));
        let at = Some(Place::Field { area: AreaKey { server: 0, words: WORDS, field: 15 } });
        let foe = |boss| Foe { boss, row: 2, ..Foe::default() };
        p.hook(&Hook::FoeMet(FoeMet { foe: foe(false), at }));
        assert_eq!(p.colour(), Some(GREEN), "an enemy is no boss");
        p.hook(&Hook::FoeMet(FoeMet { foe: foe(true), at }));
        assert_eq!(p.colour(), None);
        p.hook(&Hook::FoeFelled(FoeFelled { foe: foe(true), at }));
        assert_eq!(p.colour(), Some(GREEN));
    }

    #[test]
    fn a_lakes_second_dungeon_counts() {
        let mut p = Play::new(&["on", "portals on"]);
        let key = DungeonKey { server: 0, words: WORDS, dungeon: 0, seed: 7 };
        let fresh = Some(Fresh { story: false, lake: true, statue: None, placed: Vec::new() });
        p.hook(&Hook::DungeonEntered(DungeonEntered { key, field: 0, floor: 0, block: 0, fresh, breakables: 0 }));
        p.out(0, &[]);
        assert_eq!(p.colour(), None);
        p.out(1, &[]);
        assert_eq!(p.colour(), Some(GREEN), "it has no field");
    }
}
