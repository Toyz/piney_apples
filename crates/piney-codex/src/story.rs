//! What the volume's event scripts hand out and place, which no table holds:
//! the items an event gives (`item_add`, `item_add_menu`) and the PCs it
//! stands somewhere (`entry` type 3, the PC's `npcTbl` id as its code),
//! each where its block plays. The scripts are piney_event's IR of the
//! build's events, read as the event walk reads its settings
//! (`SetCurrentOpen`, `piney_event::Vm::set_current`).

use piney_data::volume::Volume;
use piney_data::world::{Server, Town};
use piney_event::ir::{Cond, Event, Op, Tag};

use crate::Piece;
use crate::describe::{Section, text};
use crate::items::ItemId;
use crate::sources::Source;

/// Where an event's block plays: its scene (`ccGame` area, town, field,
/// dungeon, floor) or the mode it waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Spot {
    /// A root town (area 0).
    Town(Town),
    /// A story area's field (area 1), on the server the town names.
    Field { server: Server, area: i32 },
    /// A story area's dungeon (area 2): `dungeon` 0 the first (a field
    /// type 4 area's lake), 1 the one below, where the scene names it; a
    /// floor where it names one.
    Dungeon { server: Server, area: i32, dungeon: Option<u8>, floor: Option<u8> },
    /// The desktop (`game_status` 2).
    Desktop,
    /// The board (`game_status` 3).
    Board,
}

impl Spot {
    /// A scene setting (`area, town, field, dungeon, floor, block`, -1
    /// anything) as a spot; None where it names no place.
    fn of_scene(s: [i16; 6]) -> Option<Spot> {
        let [area, town, field, dungeon, floor, _] = s.map(i32::from);
        let server = Server::from_index(town);
        match area {
            0 => Town::from_index(town).map(Spot::Town),
            1 => (field > 0).then_some(Spot::Field { server: server?, area: field }),
            2 => (field > 0).then_some(Spot::Dungeon {
                server: server?,
                area: field,
                dungeon: u8::try_from(dungeon).ok(),
                floor: u8::try_from(floor).ok(),
            }),
            _ => None,
        }
    }

    fn of_status(status: i16) -> Option<Spot> {
        match status {
            2 => Some(Spot::Desktop),
            3 => Some(Spot::Board),
            _ => None,
        }
    }

    /// The story area a field or dungeon spot is in, and its server.
    pub fn area(self) -> Option<(Server, i32)> {
        match self {
            Spot::Field { server, area } | Spot::Dungeon { server, area, .. } => Some((server, area)),
            Spot::Town(_) | Spot::Desktop | Spot::Board => None,
        }
    }
}

/// An item an event gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Given {
    pub event: u16,
    /// Whose list it goes into: 0 Kite, else a member (`charTbl` row).
    pub to: u16,
    pub item: ItemId,
    pub count: i16,
    pub spot: Option<Spot>,
}

/// A PC an event stands somewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub event: u16,
    /// Its `npcTbl` id.
    pub pc: u16,
    pub spot: Option<Spot>,
}

/// An event's `entry` of something to fight: enemies of an `enemyTbl`
/// row (types 5 and 6) or a boss's fight (type 7, its `bossFunc` code).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fought {
    pub event: u16,
    pub foe: Foe,
    pub spot: Option<Spot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Foe {
    Enemy(u16),
    Boss(i32),
}

/// The volume's events' items, PCs and fights, in the events' order, and
/// the towns their `town_move` opens to the gate.
#[derive(Debug, Default)]
pub struct Story {
    pub given: Vec<Given>,
    pub placed: Vec<Placed>,
    pub fought: Vec<Fought>,
    /// `townMoveFlag`'s towns the events set, with Mac Anu, which a new
    /// save has (`ccSaveData::Init`); None without the events.
    pub towns: Option<Vec<Town>>,
}

/// The `entry` types: a PC (2 a member, 4 the Administrator), enemies,
/// a boss.
const ENTRY_PC: i16 = 3;
const ENTRY_ENEMIES: [i16; 2] = [5, 6];
const ENTRY_BOSS: i16 = 7;

/// Whether event `n` is volume `v`'s own: its story's and side events
/// (`n / 100` the volume's index; a later disc carries the earlier
/// volumes' to replay, done before its own start) or a mail event (400 on).
pub fn own_event(v: Volume, n: u16) -> bool {
    usize::from(n / 100) == v as usize || n >= 400
}

impl Story {
    pub fn of(v: Volume, events: &[Event]) -> Story {
        let mut s = Story::default();
        for e in events.iter().filter(|e| own_event(v, e.number)) {
            s.read(e);
        }
        if !events.is_empty() {
            s.towns = Some(opened_towns(v, events));
        }
        s
    }

    /// One event's blocks, the settings carried from block to block as
    /// the walk carries them (a `game_status` but 5 clears the scene;
    /// `in_point` names a room, not a place, so it keeps the scene's).
    fn read(&mut self, e: &Event) {
        let open = conds_spot(&e.script.open);
        let mut scene = [-1i16; 6];
        let mut status = None;
        for b in e.script.blocks.iter().take(piney_event::ir::MAX_BLOCKS) {
            for t in &b.tags {
                match *t {
                    Tag::GameStatus { status: s } => {
                        status = Some(s);
                        if s != 5 {
                            scene = [-1; 6];
                        }
                    }
                    Tag::Scene { area, town, field, dungeon, floor, block } => {
                        scene = [area, town, field, dungeon, floor, block]
                    }
                    Tag::InTown { town } => scene = [0, town, -1, -1, -1, -1],
                    Tag::InField { town, field } => scene = [1, town, field, -1, -1, -1],
                    Tag::InDungeon { town, field, dungeon } => scene = [2, town, field, dungeon, -1, -1],
                    _ => {}
                }
            }
            // The block's own conditions name its place first; then the
            // settings in force; then the event's open conditions.
            let spot = conds_spot(&b.conds)
                .or_else(|| Spot::of_scene(scene))
                .or_else(|| status.and_then(Spot::of_status))
                .or(open);
            for op in &b.ops {
                match *op {
                    Op::ItemAdd { pc, category, id, num } | Op::ItemAddMenu { pc, category, id, num } => {
                        let item = ItemId::of_code((i32::from(category) << 16) | i32::from(id));
                        if let (Some(item), Ok(to)) = (item, u16::try_from(pc)) {
                            self.given.push(Given { event: e.number, to, item, count: num, spot });
                        }
                    }
                    Op::Entry { ty: ENTRY_PC, code, .. } => {
                        if let Ok(pc) = u16::try_from(code) {
                            self.placed.push(Placed { event: e.number, pc, spot });
                        }
                    }
                    Op::Entry { ty, code, .. } if ENTRY_ENEMIES.contains(&ty) => {
                        if let Ok(row) = u16::try_from(code) {
                            self.fought.push(Fought { event: e.number, foe: Foe::Enemy(row), spot });
                        }
                    }
                    Op::Entry { ty: ENTRY_BOSS, code, .. } => {
                        self.fought.push(Fought { event: e.number, foe: Foe::Boss(i32::from(code)), spot });
                    }
                    _ => {}
                }
            }
        }
    }

    /// Where the events stand PC `pc`, each event and place once.
    pub fn places_of(&self, pc: u16) -> Vec<(u16, Option<Spot>)> {
        let mut out: Vec<(u16, Option<Spot>)> = Vec::new();
        for p in self.placed.iter().filter(|p| p.pc == pc) {
            if !out.contains(&(p.event, p.spot)) {
                out.push((p.event, p.spot));
            }
        }
        out
    }

    /// The PCs the events place, in id order, each once.
    pub fn pcs(&self) -> Vec<u16> {
        let mut ids: Vec<u16> = self.placed.iter().map(|p| p.pc).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }
}

/// The towns the gate can warp to on volume `v`: Mac Anu and each
/// `town_move` of its events and the earlier volumes' (which a later
/// disc replays, or whose save it carries on), as `townMoveFlag` holds
/// them.
fn opened_towns(v: Volume, events: &[Event]) -> Vec<Town> {
    let upto = |n: u16| usize::from(n / 100) <= v as usize || n >= 400;
    let moves = events.iter().filter(|e| upto(e.number)).flat_map(|e| e.script.blocks.iter()).flat_map(|b| &b.ops);
    let mut towns: Vec<Town> = moves
        .filter_map(|op| match *op {
            Op::TownMove { town } => Town::from_index(i32::from(town)),
            _ => None,
        })
        .chain([Town::MacAnu])
        .collect();
    towns.sort_unstable();
    towns.dedup();
    towns
}

/// The place a list of conditions requires, where one names it: a scene
/// condition, else the mode one.
fn conds_spot(conds: &[Cond]) -> Option<Spot> {
    let scene = conds.iter().find_map(|c| match *c {
        Cond::Scene { area, town, field, dungeon, floor, block } => {
            Spot::of_scene([area, town, field, dungeon, floor, block])
        }
        Cond::InTown { town } => Spot::of_scene([0, town, -1, -1, -1, -1]),
        Cond::InField { town, field } => Spot::of_scene([1, town, field, -1, -1, -1]),
        Cond::InDungeon { town, field, dungeon } => Spot::of_scene([2, town, field, dungeon, -1, -1]),
        _ => None,
    });
    scene.or_else(|| {
        conds.iter().find_map(|c| match *c {
            Cond::GameStatus { status } => Spot::of_status(status),
            _ => None,
        })
    })
}

impl crate::Codex {
    /// Where a block plays, in words with its area linked: "in Mac Anu",
    /// "in the dungeon of <area>, floor 3", "on the desktop".
    pub fn spot_pieces(&self, spot: Spot) -> Vec<Piece> {
        let area = |server: Server, code: i32| {
            let story = self.keywords.stories.iter().find(|s| s.code == code);
            match story.and_then(|s| Some((s.server?, s.words?))) {
                Some((server, words)) => self.area_link(server, words),
                None => text(format!("story area {code} on the {}", self.server_name(server))),
            }
        };
        match spot {
            Spot::Town(t) => vec![text(format!("in {}", self.town_name(t)))],
            Spot::Desktop => vec![text("on the desktop")],
            Spot::Board => vec![text("on the board")],
            Spot::Field { server, area: code } => vec![text("in the field of "), area(server, code)],
            Spot::Dungeon { server, area: code, dungeon, floor } => {
                let lake = self.keywords.story_lake(code);
                let what = match (lake, dungeon) {
                    (true, Some(0)) => "in the lake of ",
                    (true, Some(_)) => "in the dungeon below the lake of ",
                    _ => "in the dungeon of ",
                };
                let mut v = vec![text(what), area(server, code)];
                if let Some(f) = floor {
                    v.push(text(format!(", floor {}", u16::from(f) + 1)));
                }
                v
            }
        }
    }

    /// Who an event gives an item to: Kite, or a member by name.
    fn given_to(&self, to: u16) -> String {
        match to {
            0 => "Kite".into(),
            m => self.member_name(m),
        }
    }

    /// The events among an item's sources, a line each.
    pub(crate) fn event_source_lines(&self, id: ItemId) -> Vec<Vec<Piece>> {
        self.sources(id)
            .iter()
            .filter_map(|s| match s {
                Source::Event { event, to, count, spot } => {
                    let n = if *count > 1 { format!(" ({count})") } else { String::new() };
                    let mut line = vec![text(format!("Given to {}{n} in story event {event}", self.given_to(*to)))];
                    if let Some(spot) = spot {
                        line.push(text(", "));
                        line.extend(self.spot_pieces(*spot));
                    }
                    Some(line)
                }
                _ => None,
            })
            .collect()
    }

    /// Where the story's events stand a PC, a line each.
    pub fn story_place_lines(&self, pc: u16) -> Vec<Vec<Piece>> {
        self.story
            .places_of(pc)
            .into_iter()
            .map(|(event, spot)| {
                let mut line = vec![text(format!("Story event {event} stands it "))];
                match spot {
                    Some(s) => line.extend(self.spot_pieces(s)),
                    None => line.push(text("where the event plays")),
                }
                line
            })
            .collect()
    }

    /// A story PC's detail: where the events stand it, and its trades.
    pub fn pc_sections(&self, pc: u16) -> Vec<Section> {
        let places = self.story_place_lines(pc);
        if places.is_empty() {
            return Vec::new();
        }
        let mut out = vec![Section::lines("Where the story puts it", places)];
        if self.trader(pc).is_some() {
            out.push(Section::lines("Trades", vec![vec![text("It trades: see "), self.trader_link(pc)]]));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Codex, Link, test_volumes};

    /// On every volume the events give items, each a source of its item
    /// worded with its place, and stand PCs, each with its places; a
    /// field or dungeon is its story area's, on that area's server.
    #[test]
    fn events_give_items_and_stand_pcs() {
        for v in test_volumes() {
            let c = Codex::of(v);
            let s = &c.story;
            assert!(s.given.len() >= 10 && s.placed.len() >= 10, "{v:?}: {} {}", s.given.len(), s.placed.len());
            assert!(s.given.iter().all(|g| own_event(v, g.event)) && s.placed.iter().all(|p| own_event(v, p.event)));
            for g in &s.given {
                assert!(c.item(g.item).is_some(), "{v:?} {}", g.item);
                let lines = c.event_source_lines(g.item);
                let want = format!("story event {}", g.event);
                assert!(lines.iter().any(|l| crate::plain(l).contains(&want)), "{v:?} {}", g.item);
            }
            let spots = s.given.iter().map(|g| g.spot).chain(s.placed.iter().map(|p| p.spot));
            for (server, code) in spots.flatten().filter_map(Spot::area) {
                let story = c.keywords.stories.iter().find(|x| x.code == code);
                assert_eq!(story.and_then(|x| x.server), Some(server), "{v:?} area {code}");
            }
            assert!(s.given.iter().any(|g| g.spot.is_some_and(|x| x.area().is_some())), "{v:?}");
            let pcs = c.story_pcs();
            assert!(!pcs.is_empty(), "{v:?}");
            for &pc in &pcs {
                let secs = c.pc_sections(pc);
                assert!(!secs.is_empty(), "{v:?} {pc}");
                let trades = secs.iter().any(|x| x.title == "Trades");
                assert_eq!(trades, c.trader(pc).is_some(), "{v:?} {pc}");
                if c.trader(pc).is_none() {
                    assert!(matches!(c.trader_link(pc), crate::Piece::Link(Link::Pc(x), _) if x == pc));
                }
            }
            // The Book of 1000 rewards desktop things (BGM, wallpaper,
            // movie, and from Mutation on its last entry), none of them
            // a bag item (`BookAddItem` calls no `AddItem`).
            let book = piney_data::tables::book::of(v);
            assert!(book.item_list.iter().all(|b| matches!(b.category, 1 | 2 | 4 | 80)), "{v:?}");
        }
    }

    /// A scene setting names a town, a story area's field or its dungeon
    /// and floor; the desktop and board are the modes.
    #[test]
    fn spots_of_scenes() {
        assert_eq!(Spot::of_scene([0, 1, -1, -1, -1, -1]), Town::from_index(1).map(Spot::Town));
        assert_eq!(Spot::of_scene([1, 0, -1, -1, -1, -1]), None);
        let d = Spot::of_scene([2, 1, 33, 0, 2, -1]).unwrap();
        assert_eq!(d.area(), Some((Server::from_index(1).unwrap(), 33)));
        assert!(matches!(d, Spot::Dungeon { dungeon: Some(0), floor: Some(2), .. }));
        assert_eq!(Spot::of_status(2), Some(Spot::Desktop));
        assert_eq!(Spot::of_status(5), None);
        assert!(own_event(Volume::Mut, 150) && own_event(Volume::Mut, 402) && !own_event(Volume::Mut, 50));
    }
}
