//! "Dungeons remember" (docs/port/no-cheese.md): a random dungeon whose
//! idol slot makes a Gott statue keeps what the player opened, broke and
//! cleared until its statue is opened. A visit begins as such a dungeon
//! is entered from outside with the rule on and lasts until it is left,
//! whatever the switch does meanwhile; each room left records its
//! breakables, the dungeon left what still stands, and the statue opened
//! forgets the dungeon. Off, it forgets nothing.

use serde::{Deserialize, Serialize};

use crate::action::{Action, Breakable};
use crate::book::{Legacy, State};
use crate::hook::{DungeonEntered, DungeonKey, Fresh, Hook, HookKind, Object, Statue, Thing};
use crate::{Cx, Manifest, Rule};

pub const ID: &str = "dungeons_remember";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Dungeons remember",
    about: "a random dungeon with a Gott statue keeps its opened chests, broken objects and cleared portals until its statue is opened",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::DungeonEntered, HookKind::StatueOpened, HookKind::RoomLeft, HookKind::DungeonLeft],
    settings: &[],
};

pub struct DungeonsRemember;

/// The dungeons remembered, in the order first entered: the rule's saved
/// state, as 0.1.13's sidecar wrote them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memory {
    pub dungeons: Vec<Dungeon>,
}

/// One dungeon's memory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dungeon {
    pub key: DungeonKey,
    /// What the setters placed that still stood when the party last left
    /// the dungeon; None until it first leaves.
    pub standing: Option<Vec<Standing>>,
    /// Each room's breakables, by the room's dummies' order.
    pub rooms: Vec<Room>,
}

/// A box, food, portal or statue left standing (0.1.13's names: `circle`
/// a portal, `id` its row).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standing {
    pub circle: bool,
    pub id: i32,
    pub floor: i32,
    pub block: i32,
    pub at: [u32; 2],
}

impl Standing {
    fn thing(&self) -> Thing {
        let object = if self.circle { Object::Portal } else { Object::Gimmick };
        Thing { object, row: self.id, floor: self.floor, block: self.block, at: self.at }
    }
}

impl From<&Thing> for Standing {
    fn from(t: &Thing) -> Standing {
        Standing { circle: t.object == Object::Portal, id: t.row, floor: t.floor, block: t.block, at: t.at }
    }
}

/// A room's breakables: each dummy's row while it stands, None once broken.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    pub floor: i32,
    pub block: i32,
    pub breakables: Vec<Option<i32>>,
}

impl Memory {
    pub fn get(&self, key: &DungeonKey) -> Option<&Dungeon> {
        self.dungeons.iter().find(|d| d.key == *key)
    }

    /// The dungeon's memory, begun empty if there is none.
    pub fn entry(&mut self, key: DungeonKey) -> &mut Dungeon {
        let i = match self.dungeons.iter().position(|d| d.key == key) {
            Some(i) => i,
            None => {
                self.dungeons.push(Dungeon { key, standing: None, rooms: Vec::new() });
                self.dungeons.len() - 1
            }
        };
        &mut self.dungeons[i]
    }

    /// The statue opened: the dungeon is the game's again.
    pub fn forget(&mut self, key: &DungeonKey) {
        self.dungeons.retain(|d| d.key != *key);
    }
}

impl Dungeon {
    pub fn room(&self, floor: i32, block: i32) -> Option<&Room> {
        self.rooms.iter().find(|r| (r.floor, r.block) == (floor, block))
    }

    /// The room's breakables as the party leaves it.
    pub fn set_room(&mut self, floor: i32, block: i32, breakables: Vec<Option<i32>>) {
        match self.rooms.iter_mut().find(|r| (r.floor, r.block) == (floor, block)) {
            Some(r) => r.breakables = breakables,
            None => self.rooms.push(Room { floor, block, breakables }),
        }
    }
}

/// A dungeon it remembers: a random one (no story rows), not a lake's,
/// out of the tutorial's (`game.field` 14), whose idol slot makes a Gott
/// statue.
fn remembers(f: &Fresh, field: i32) -> bool {
    !f.story && !f.lake && field != 14 && f.statue == Some(Statue::Gott)
}

impl DungeonsRemember {
    /// A room set up: a visit decided as the dungeon is entered from
    /// outside, what was gone taken away again, the room's breakables.
    fn entered(cx: &Cx<'_>, e: &DungeonEntered, visit: &mut Option<DungeonKey>, memory: &mut Memory) -> Vec<Action> {
        let mut out = Vec::new();
        if let Some(f) = &e.fresh {
            *visit = (cx.on && remembers(f, e.field)).then_some(e.key);
            if visit.is_some()
                && let Some(standing) = memory.entry(e.key).standing.clone()
            {
                let gone = |t: &Thing| !standing.iter().any(|s| s.thing().matches(t));
                out.extend(f.placed.iter().filter(|p| gone(&p.thing)).map(|p| Action::Remove(p.handle)));
            }
        }
        let room = visit.and_then(|key| memory.get(&key)?.room(e.floor, e.block));
        if let Some(r) = room {
            let each = |b: &Option<i32>| b.map_or(Breakable::Broken, Breakable::Stands);
            out.push(Action::Breakables(r.breakables.iter().map(each).collect()));
        }
        out
    }
}

impl Rule for DungeonsRemember {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let mut visit: Option<DungeonKey> = state.run();
        let mut memory: Memory = state.saved();
        let before = (visit, memory.clone());
        let out = match hook {
            Hook::DungeonEntered(e) => Self::entered(cx, e, &mut visit, &mut memory),
            Hook::StatueOpened(s) => {
                if let (Some(key), Statue::Gott) = (visit, s.statue) {
                    memory.forget(&key);
                    visit = None;
                }
                Vec::new()
            }
            Hook::RoomLeft(r) => {
                if let Some(key) = visit {
                    let at = memory.entry(key);
                    if !r.breakables.is_empty() {
                        at.set_room(r.floor, r.block, r.breakables.clone());
                    }
                }
                Vec::new()
            }
            Hook::DungeonLeft(d) => {
                if let Some(key) = visit.take() {
                    memory.entry(key).standing = Some(d.standing.iter().map(Standing::from).collect());
                }
                Vec::new()
            }
            _ => Vec::new(),
        };
        if before.0 != visit {
            state.set_run(&visit);
        }
        // Nothing remembered keeps nothing (no sidecar for it, as 0.1.13).
        if before.1 != memory {
            state.set_saved(&Some(&memory).filter(|m| !m.dungeons.is_empty()));
        }
        out
    }

    /// 0.1.13's `.nocheese`: its dungeons are this rule's memory.
    fn migrate(&self, legacy: &Legacy, state: &mut State) -> Vec<Action> {
        if let Some(dungeons) = &legacy.no_cheese
            && state.saved::<Option<Memory>>().is_none()
        {
            match serde_json::from_value::<Vec<Dungeon>>(dungeons.clone()) {
                Ok(dungeons) if !dungeons.is_empty() => state.set_saved(&Memory { dungeons }),
                Ok(_) => {}
                Err(e) => tracing::warn!("a .nocheese sidecar's dungeons: {e}"),
            }
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Config;
    use crate::book::Book;
    use crate::hook::{DungeonLeft, Placed, RoomLeft, StatueOpened};
    use piney_data::save::SaveData;
    use piney_data::volume::Volume;

    fn at(x: f32, y: f32) -> [u32; 2] {
        [x.to_bits(), y.to_bits()]
    }

    const KEY: DungeonKey = DungeonKey { server: 0, words: [1, 13, 26], dungeon: 0, seed: 7 };

    fn chest() -> Thing {
        Thing { object: Object::Gimmick, row: 0, floor: 0, block: 2, at: at(100.0, 200.0) }
    }

    fn portal() -> Thing {
        Thing { object: Object::Portal, row: 15, floor: 0, block: 3, at: at(12000.0, 30000.0) }
    }

    fn entered(fresh: bool) -> Hook {
        let placed = vec![Placed { handle: 7, thing: chest() }, Placed { handle: 9, thing: portal() }];
        let fresh = fresh.then_some(Fresh { story: false, lake: false, statue: Some(Statue::Gott), placed });
        Hook::DungeonEntered(DungeonEntered { key: KEY, field: 3, floor: 0, block: 2, fresh, breakables: 2 })
    }

    fn book(on: bool) -> Book {
        let mut b = Book::default();
        let mut c = Config::default();
        c.on.insert(ID.into(), on);
        b.configure(&c);
        b
    }

    /// A visit: the room's breakables and what stands recorded as it is
    /// left; the next entry takes away the chest that went and breaks the
    /// broken breakable, keeping the portal.
    #[test]
    fn a_dungeon_is_kept_as_left() {
        let (mut b, mut save) = (book(true), SaveData::new());
        let v = Volume::Out;
        assert!(b.hook(v, &entered(true), &mut save).is_empty(), "the first visit takes nothing");
        let left = RoomLeft { key: KEY, floor: 0, block: 2, breakables: vec![Some(8), None] };
        b.hook(v, &Hook::RoomLeft(left), &mut save);
        b.hook(v, &Hook::DungeonLeft(DungeonLeft { key: KEY, standing: vec![portal()] }), &mut save);
        assert!(!b.state(ID).unwrap().running(), "the visit over");
        let got = b.hook(v, &entered(true), &mut save);
        assert_eq!(got, [Action::Remove(7), Action::Breakables(vec![Breakable::Stands(8), Breakable::Broken])]);
        // Off: a new entry is the game's, the memory kept.
        b.hook(v, &Hook::DungeonLeft(DungeonLeft { key: KEY, standing: vec![portal()] }), &mut save);
        let mut off = book(false);
        off.state_mut(ID).set_saved(&b.state(ID).unwrap().saved::<Memory>());
        assert!(!off.listening(HookKind::DungeonEntered));
        assert_eq!(off.state(ID).unwrap().saved::<Memory>().dungeons.len(), 1);
    }

    /// The Gott statue opened forgets the dungeon and ends the visit; the
    /// Zeit statue does not count.
    #[test]
    fn the_statue_forgets() {
        let (mut b, mut save) = (book(true), SaveData::new());
        b.hook(Volume::Inf, &entered(true), &mut save);
        let zeit = StatueOpened { key: KEY, statue: Statue::Zeit, row: 44 };
        b.hook(Volume::Inf, &Hook::StatueOpened(zeit), &mut save);
        assert!(b.state(ID).unwrap().running());
        let gott = StatueOpened { key: KEY, statue: Statue::Gott, row: 38 };
        b.hook(Volume::Inf, &Hook::StatueOpened(gott), &mut save);
        let s = b.state(ID).unwrap();
        assert!(!s.running() && s.saved::<Memory>().dungeons.is_empty());
    }

    /// Switched off mid-visit, the visit still records: it hears the
    /// hooks while it has one under way.
    #[test]
    fn off_mid_visit_still_records() {
        let (mut b, mut save) = (book(true), SaveData::new());
        b.hook(Volume::Inf, &entered(true), &mut save);
        b.configure(&Config { on: [(ID.to_string(), false)].into(), ..Config::default() });
        assert!(b.listening(HookKind::DungeonLeft));
        b.hook(Volume::Inf, &Hook::DungeonLeft(DungeonLeft { key: KEY, standing: vec![] }), &mut save);
        let s = b.state(ID).unwrap();
        assert!(!s.running() && s.saved::<Memory>().get(&KEY).unwrap().standing == Some(vec![]));
        assert!(!b.listening(HookKind::DungeonLeft));
    }

    #[test]
    fn a_standing_object_matches_its_place_within_a_unit() {
        let a = portal();
        assert!(a.matches(&Thing { at: at(12000.5, 29999.5), ..a }));
        assert!(!a.matches(&Thing { at: at(12002.0, 30000.0), ..a }));
        assert!(!a.matches(&Thing { block: 4, ..a }));
        assert!(!a.matches(&Thing { object: Object::Gimmick, ..a }));
        assert_eq!(Standing::from(&a).thing(), a);
    }
}
