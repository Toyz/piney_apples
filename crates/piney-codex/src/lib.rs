//! The player's reference to one volume: what the game's own tables say,
//! read from the build as the game reads them, decoded to readable text and
//! cross-linked. [`Codex::of`] builds a volume's once; the launcher's
//! Database page and the game console's `items` read it. Nothing of the
//! discs is in this crate: every name and line comes from the build
//! (`PINEY/TABLES`, `piney_data::store`).
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

pub mod describe;
pub mod enemies;
mod error;
pub mod items;
pub mod keywords;
pub mod members;
pub mod skills;
pub mod sources;
pub mod spring;
pub mod story;
pub mod text;
pub mod trades;

use std::collections::HashMap;
use std::path::Path;

use piney_data::tables::types as gt;
use piney_data::tables::{battle, fieldui, loaddisp, newgame};
use piney_data::volume::Volume;
use piney_data::world::{Server, Town};

pub use error::CodexError;
use items::{Item, ItemId};
use skills::Skill;
use sources::{Index, Source, Use};
use text::Text;

/// The six elements (`ccAttribute`'s order, and a field's, `GetFieldAttrb`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Element {
    Earth,
    Water,
    Fire,
    Wood,
    Thunder,
    Darkness,
}

impl Element {
    pub const ALL: [Element; 6] =
        [Element::Earth, Element::Water, Element::Fire, Element::Wood, Element::Thunder, Element::Darkness];

    pub fn name(self) -> &'static str {
        match self {
            Element::Earth => "Earth",
            Element::Water => "Water",
            Element::Fire => "Fire",
            Element::Wood => "Wood",
            Element::Thunder => "Thunder",
            Element::Darkness => "Darkness",
        }
    }

    pub fn from_index(n: usize) -> Option<Element> {
        Element::ALL.get(n).copied()
    }
}

/// A `ccAttribute`'s six values, by element.
pub(crate) fn elements(a: &gt::Attribute) -> impl Iterator<Item = (Element, i16)> {
    Element::ALL.into_iter().zip([a.soil, a.water, a.fire, a.wind, a.thunder, a.dark])
}

/// What a piece of a described line points at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Link {
    Item(ItemId),
    Skill(u16),
    Enemy(u16),
    /// An address on a server: the area it makes.
    Area(Server, [i32; 3]),
    /// A town PC that trades, by its `npcTbl` id.
    Trader(u16),
    /// A character (`charTbl`'s row).
    Member(u16),
    /// A PC the story's events stand somewhere, by its `npcTbl` id.
    Pc(u16),
}

/// A piece of a described line: text, or text that is a link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    Link(Link, String),
}

/// A described line's text alone.
pub fn plain(line: &[Piece]) -> String {
    line.iter()
        .map(|p| match p {
            Piece::Text(s) | Piece::Link(_, s) => s.as_str(),
        })
        .collect()
}

/// A volume's reference.
#[derive(Debug)]
pub struct Codex {
    pub volume: Volume,
    /// Every item and piece of equipment, in [`ItemId`]'s order.
    pub items: Vec<Item>,
    pub skills: Vec<Skill>,
    /// The enemies (`enemyTbl`'s rows) then the bosses.
    pub enemies: Vec<enemies::Enemy>,
    pub members: Vec<members::Member>,
    pub keywords: keywords::Keywords,
    /// The town PCs that trade, by id, and the ladders a town's pick of
    /// equipment for a walking PC's list reads.
    pub traders: Vec<trades::Trader>,
    pub ladders: Vec<trades::Ladder>,
    /// What the volume's event scripts give and where they stand PCs.
    pub story: story::Story,
    index: Index,
    /// `npcTbl`'s names, by the PC's id (the first row of each id).
    pcs: HashMap<u16, Text>,
    /// The towns' names (`townNameTbl`'s second line), by town.
    towns: Vec<Text>,
    servers: Vec<Text>,
}

impl Codex {
    /// Volume `v`'s, from the tables `piney_data::store` reads (the disc
    /// registered for it, or the tools' copy) and the event scripts the
    /// game read this run, else the registered disc's, else the tools'
    /// image's (none where there is none).
    pub fn of(v: Volume) -> Codex {
        Codex::with_events(v, &scripts(v))
    }

    /// Volume `v`'s with these event scripts.
    pub fn with_events(v: Volume, events: &[piney_event::ir::Event]) -> Codex {
        let b = battle::of(v);
        let f = fieldui::of(v);
        let n = newgame::of(v);
        let l = loaddisp::of(v);
        let mut pcs = HashMap::new();
        for r in b.npcs {
            if let Ok(id) = u16::try_from(r.param.base.id) {
                pcs.entry(id).or_insert_with(|| Text::of(r.param.base.name));
            }
        }
        let keywords = keywords::Keywords::of(v);
        let race_num: Vec<i32> = b.races.iter().map(|r| r.race_num).collect();
        let foes: Vec<enemies::Enemy> = b
            .enemies
            .iter()
            .enumerate()
            .map(|(i, e)| enemies::Enemy::of_enemy(v, i, e, &race_num))
            .chain(b.bosses.iter().enumerate().map(|(i, x)| enemies::Enemy::of_boss(b.enemies.len() + i, i, x)))
            .collect();
        let story = story::Story::of(v, events);
        let open = open_servers(&story);
        let mut index = Index::build(v, b, f, n, &pcs);
        index.keep_open(&open);
        index.story_areas(&keywords);
        index.enemies(v, &foes, &keywords, &story, &open);
        index.story(&story);
        index.spring(f, &open);
        index.foods(&keywords);
        Codex {
            volume: v,
            items: items::all(v, b),
            skills: b.skills.iter().enumerate().map(|(i, s)| Skill::of(i, s)).collect(),
            enemies: foes,
            members: n.chars.iter().enumerate().map(|(i, ch)| members::Member::of(i, ch, b.level_up.get(i))).collect(),
            keywords,
            traders: trades::traders(v, n, f, |id| pcs.get(&id).filter(|t| !t.is_empty()).cloned()),
            ladders: trades::ladders(v, f),
            story,
            index,
            pcs,
            towns: l.card.iter().map(|c| Text::read(c.sub)).collect(),
            servers: l.symbol.iter().map(|s| Text::read(s)).collect(),
        }
    }

    /// Volume `v`'s from a build's disc: registered as the volume's
    /// tables, its event scripts read, then built. An error, not a panic,
    /// for a disc without them.
    pub fn open(v: Volume, disc: &Path) -> Result<Codex, CodexError> {
        let path = || disc.to_path_buf();
        let at = |error| CodexError::Disc { path: path(), error };
        let mut iso = piney_data::iso::Iso::open(disc).map_err(at)?;
        iso.find(&format!("{}/battle.bin", piney_data::store::TABLES_DIR)).map_err(at)?;
        let events =
            piney_event::official::read_events(&mut iso).map_err(|error| CodexError::Events { path: path(), error })?;
        drop(iso);
        piney_data::store::use_disc(v, disc.to_path_buf())
            .and_then(|()| piney_data::store::preload(v))
            .map_err(|error| CodexError::Tables { volume: v, error })?;
        Ok(Codex::with_events(v, &events))
    }

    pub fn trader(&self, id: u16) -> Option<&trades::Trader> {
        self.traders.iter().find(|t| t.id == id)
    }

    pub fn item(&self, id: ItemId) -> Option<&Item> {
        self.items.binary_search_by_key(&id, |i| i.id).ok().map(|k| &self.items[k])
    }

    pub fn skill(&self, id: u16) -> Option<&Skill> {
        self.skills.get(usize::from(id))
    }

    /// The items `query` finds ([`Item::matches`]), of one category or all.
    pub fn search<'a>(
        &'a self,
        query: &'a str,
        category: Option<items::Category>,
    ) -> impl Iterator<Item = &'a Item> + 'a {
        self.items.iter().filter(move |i| category.is_none_or(|c| i.id.category == c) && i.matches(query))
    }

    pub fn sources(&self, id: ItemId) -> &[Source] {
        self.index.sources.get(&id).map_or(&[], Vec::as_slice)
    }

    /// Where an enemy appears.
    pub fn seen(&self, enemy: u16) -> &[sources::Seen] {
        self.index.seen.get(&enemy).map_or(&[], Vec::as_slice)
    }

    /// The skills whose name has every term of `query`.
    pub fn search_skills<'a>(&'a self, query: &'a str) -> impl Iterator<Item = &'a Skill> + 'a {
        let terms = text::terms(query);
        self.skills.iter().filter(move |s| {
            let name = s.name.plain().to_lowercase();
            !s.name.is_empty() && terms.iter().all(|t| name.contains(t.as_str()))
        })
    }

    /// The enemies and bosses whose name has every term of `query` (or a
    /// number term their level).
    pub fn search_enemies<'a>(&'a self, query: &'a str) -> impl Iterator<Item = &'a enemies::Enemy> + 'a {
        let terms = text::terms(query);
        self.enemies.iter().filter(move |e| {
            let name = e.name.plain().to_lowercase();
            !e.name.is_empty()
                && terms.iter().all(|t| name.contains(t.as_str()) || t.parse::<i16>().is_ok_and(|n| n == e.level))
        })
    }

    /// The enemies that cast a skill.
    pub fn enemies_with_skill(&self, skill: u16) -> impl Iterator<Item = &enemies::Enemy> {
        self.enemies.iter().filter(move |e| e.magic.contains(&skill))
    }

    pub fn uses(&self, id: ItemId) -> &[Use] {
        self.index.uses.get(&id).map_or(&[], Vec::as_slice)
    }

    /// The items that cast a skill or are worn with it.
    pub fn items_with_skill(&self, skill: u16) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(move |i| match &i.detail {
            items::Detail::Item { skill: s, .. } => *s == Some(skill),
            items::Detail::Equipment(e) => e.skills.contains(&skill),
        })
    }

    pub fn member_name(&self, id: u16) -> String {
        self.members.get(usize::from(id)).map_or_else(|| format!("member {id}"), |m| m.name.plain())
    }

    /// A walking or trading PC's name (`npcTbl`), or a plain "a PC".
    pub fn pc_name(&self, id: u16) -> String {
        match self.pcs.get(&id) {
            Some(n) if !n.is_empty() => n.plain(),
            _ => "a PC".into(),
        }
    }

    pub fn town_name(&self, t: Town) -> String {
        self.towns.get(t as usize).map_or_else(|| format!("{t:?}"), Text::plain)
    }

    /// A server as the page names it: its symbol and its root town (server
    /// n's is town n, `@1489`), "Δ Mac Anu".
    pub fn server_label(&self, s: Server) -> String {
        let town = Town::from_index(s as i32).map(|t| self.town_name(t)).unwrap_or_default();
        format!("{} {}", self.server_symbol(s), town.trim())
    }

    /// A server in a sentence: "the Δ Mac Anu server" reads "on the {}".
    pub fn server_name(&self, s: Server) -> String {
        format!("{} server", self.server_label(s))
    }

    /// The servers the gate can reach on this volume, in order: those of
    /// the towns the events open ([`story::Story::towns`]); every server
    /// without the events.
    pub fn servers(&self) -> Vec<Server> {
        open_servers(&self.story)
    }

    pub fn item_link(&self, id: ItemId) -> Piece {
        let name = self.item(id).map(|i| i.name.plain()).filter(|n| !n.is_empty());
        Piece::Link(Link::Item(id), name.unwrap_or_else(|| format!("item {id}")))
    }

    /// A trading PC's name, a link where it has a trade list (or, with
    /// none, where the story stands it somewhere).
    pub fn trader_link(&self, id: u16) -> Piece {
        match self.trader(id) {
            Some(t) => Piece::Link(Link::Trader(id), t.name.plain()),
            None if self.story.placed.iter().any(|p| p.pc == id) => Piece::Link(Link::Pc(id), self.pc_name(id)),
            None => Piece::Text(self.pc_name(id)),
        }
    }

    /// The PCs the story's events stand somewhere, by id.
    pub fn story_pcs(&self) -> Vec<u16> {
        self.story.pcs()
    }

    pub fn enemy(&self, id: u16) -> Option<&enemies::Enemy> {
        self.enemies.get(usize::from(id))
    }

    pub fn enemy_link(&self, id: u16) -> Piece {
        let name = self.enemy(id).map(|e| e.name.plain()).filter(|n| !n.is_empty());
        Piece::Link(Link::Enemy(id), name.unwrap_or_else(|| format!("enemy {id}")))
    }

    /// An address's words, as text.
    pub fn address(&self, words: [i32; 3]) -> String {
        let w: Vec<String> = words
            .iter()
            .map(|&id| self.keywords.word(id).map_or_else(|| format!("#{id}"), |w| w.text.plain()))
            .collect();
        w.join(" ")
    }

    pub fn area_link(&self, server: Server, words: [i32; 3]) -> Piece {
        let name = format!("{} {}", self.server_symbol(server), self.address(words));
        Piece::Link(Link::Area(server, words), name)
    }

    /// The server's symbol alone.
    pub fn server_symbol(&self, s: Server) -> String {
        self.servers.get(s as usize).map_or_else(|| format!("{s:?}"), |t| t.plain().trim().to_string())
    }

    pub fn skill_link(&self, id: u16) -> Piece {
        let name = self.skill(id).map(|s| s.name.plain()).filter(|n| !n.is_empty());
        Piece::Link(Link::Skill(id), name.unwrap_or_else(|| format!("skill {id}")))
    }

    /// A skill's SP and kinds, after its name.
    pub(crate) fn skill_summary(&self, id: u16) -> String {
        let Some(s) = self.skill(id) else { return String::new() };
        let kinds: Vec<&str> = s.kinds.iter().map(|k| k.name()).collect();
        let kinds = if kinds.is_empty() { String::new() } else { format!(", {}", kinds.join(", ")) };
        format!(" ({} SP{kinds})", s.sp)
    }
}

/// Volume `v`'s event scripts: those the game read this run, else the
/// registered disc's, else the tools' image's; none where none reads.
fn scripts(v: Volume) -> std::sync::Arc<[piney_event::ir::Event]> {
    if let Ok(read) = piney_event::official::events_of(v) {
        return read;
    }
    let disc = piney_data::store::disc(v).or_else(|| Some(piney_data::store::work_image(v)).filter(|p| p.is_file()));
    disc.and_then(|d| piney_data::iso::Iso::open(&d).ok())
        .and_then(|mut iso| piney_event::official::read_events(&mut iso).ok())
        .unwrap_or_default()
        .into()
}

fn open_servers(story: &story::Story) -> Vec<Server> {
    match &story.towns {
        Some(towns) => towns.iter().filter_map(|&t| Server::from_index(t as i32)).collect(),
        None => Server::ALL.to_vec(),
    }
}

/// The volumes whose tables the tools' copy holds (`work/data`), for the
/// tests: none on a machine without the discs, those the port does not play
/// yet with `PINEY_UNFINISHED`.
#[cfg(test)]
pub(crate) fn test_volumes() -> Vec<Volume> {
    let there = |v: Volume| piney_data::store::work_tables(v).join("battle.bin").is_file();
    Volume::ALL.into_iter().filter(|&v| v.taken() && there(v)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use items::{Category, Detail, Kind};
    use piney_data::volume::Game;

    /// Every volume's tables give each category's rows, named, with the
    /// console's ids in order, and the index points at rows that exist.
    #[test]
    fn every_volume_reads() {
        for v in test_volumes() {
            let c = Codex::of(v);
            for cat in Category::ALL {
                let rows: Vec<&Item> = c.items.iter().filter(|i| i.id.category == cat).collect();
                assert!(!rows.is_empty(), "{v:?} {cat}");
                assert!(rows.iter().enumerate().all(|(k, i)| usize::from(i.id.id) == k), "{v:?} {cat}");
                assert!(rows.iter().filter(|i| !i.name.is_empty()).count() > rows.len() / 2, "{v:?} {cat}");
            }
            for i in &c.items {
                assert_eq!(c.item(i.id).map(|x| x.id), Some(i.id));
                if let Detail::Item { skill: Some(s), .. } = i.detail {
                    assert!(c.skill(s).is_some(), "{v:?} {}: skill {s}", i.id);
                }
            }
            let sold = c.items.iter().filter(|i| c.sources(i.id).iter().any(|s| matches!(s, Source::Shop { .. })));
            assert!(sold.count() > 20, "{v:?}: the shops");
            // The key items 26 on are the Grunties' food.
            let food = ItemId { category: Category::Item(Kind::Key), id: 26 };
            assert!(c.uses(food).iter().any(|u| matches!(u, Use::Food(_))), "{v:?}");
            for i in &c.items {
                // Data Drains have a section of their own, a table.
                let lines = c.describe_sources(i.id);
                let other = c.sources(i.id).iter().filter(|s| !matches!(s, Source::Drain { .. })).count();
                assert_eq!(lines.is_empty(), other == 0, "{v:?} {}", i.id);
                let drains = c.sources(i.id).iter().any(|s| matches!(s, Source::Drain { .. }));
                assert_eq!(c.drain_section(i.id).is_some(), drains, "{v:?} {}", i.id);
                assert!(lines.iter().all(|l| !plain(l).is_empty()));
                assert!(!c.item_sections(i).is_empty());
            }
        }
    }

    /// Every story area with an address makes the first story area with
    /// that address on its server (itself, but where rows share one), its
    /// address typed back reads as its words, and a field map is made for
    /// those with a field, its spring marked where it has one; a random
    /// address makes no story area.
    #[test]
    fn keywords_make_their_areas() {
        use keywords::Slot;
        for v in test_volumes() {
            let c = Codex::of(v);
            let k = &c.keywords;
            // Japan's Vol. 1 lacks six.
            assert!(k.words.len() > if v.first() { 294 } else { 300 }, "{v:?}");
            let mut fields = 0;
            let mut story_maps = 0;
            for s in k.stories.iter().filter(|s| s.server.is_some() && s.words.is_some()) {
                let a = k.story_area(s.code).unwrap_or_else(|| panic!("{v:?} story {}", s.code));
                // The first row with the address wins (ccCheckEventAreaNum):
                // a few story areas share one with an earlier row.
                let made = a.story.unwrap_or_else(|| panic!("{v:?} story {}", s.code));
                let first = k.stories.iter().find(|x| x.words == s.words && x.server == s.server).unwrap();
                assert_eq!(made, first.code, "{v:?} story {}", s.code);
                assert!(!a.enemies.is_empty() && !a.items.is_empty(), "{v:?} story {}", s.code);
                let typed = a.console(&k.words);
                assert_eq!(k.parse_address(typed.trim_start_matches("gate ")), Some(a.words), "{v:?} {typed}");
                story_maps += usize::from(a.story_map);
                assert!(!(a.story_map && a.field.is_some()));
                if let Some(p) = a.field {
                    let map = keywords::field_map(v, &p).unwrap();
                    assert_eq!(map.len(), keywords::CELLS * keywords::CELLS);
                    assert_eq!(map.contains(&keywords::SPRING), a.spring.is_some(), "{v:?} {typed}");
                    fields += 1;
                }
            }
            assert!(fields > 0 && story_maps > 0, "{v:?}: {fields} fields, {story_maps} story maps");
            // A few slots hold one text twice, under two ids.
            for w in &k.words {
                let found = k.word_named(w.slot, &w.text.plain().to_uppercase()).unwrap();
                assert_eq!(found.text, w.text);
            }
            let first = Slot::ALL.map(|s| k.words.iter().find(|w| w.slot == s).unwrap().id);
            let ids = first.map(|i| i.to_string()).join(" ");
            assert_eq!(k.parse_address(&ids), Some(first));
            assert_eq!(k.parse_address("nothing at all"), None);
        }
    }

    /// The enemies have their places and Data Drain items (linked back from
    /// the items), the bosses are there, skills an enemy casts link back,
    /// Kite is a Twin Blade wearing a twin blade, every detail is worded.
    #[test]
    fn enemies_skills_and_characters() {
        use items::Job;
        for v in test_volumes() {
            let c = Codex::of(v);
            let placed = c.enemies.iter().filter(|e| !e.boss && !c.seen(e.index).is_empty()).count();
            assert!(placed > 100, "{v:?}: {placed}");
            let e = c.enemies.iter().find(|e| !e.boss && e.level > 0 && !e.drains.is_empty()).unwrap();
            let (_, item) = e.drains[0];
            assert!(c.sources(item).iter().any(|s| matches!(s, Source::Drain { enemy, .. } if *enemy == e.index)));
            assert!(c.enemies.iter().any(|e| e.boss));
            assert_eq!(c.members[0].job, Some(Job::TwinBlade));
            assert!(c.members[0].equipment.iter().any(|i| i.category == Category::Weapon(Job::TwinBlade)));
            if let Some(e) = c.enemies.iter().find(|e| !e.magic.is_empty()) {
                assert!(c.enemies_with_skill(e.magic[0]).any(|x| x.index == e.index));
            }
            assert!(c.search_skills("").count() > 100);
            assert!(c.enemies.iter().all(|e| !c.enemy_sections(e.index).is_empty()));
            assert!(c.members.iter().all(|m| !c.member_sections(m.id).is_empty()));
        }
    }

    /// Every area lists each floor of its dungeon as the game makes it:
    /// a story dungeon's down to its first floor without stairs down
    /// (area 108 ten floors, area 125 fifteen from Mutation on), a
    /// generated one's `dungeonData` floors (four for the four-floor word,
    /// a lake first for field type 4); every floor has its enemies and
    /// treasure, past the fifth too.
    #[test]
    fn every_floor_has_its_enemies_and_treasure() {
        use keywords::{Dungeon, Place};
        use piney_data::dungeon::{random_floors, story_floors, tables_of};
        for v in test_volumes() {
            let c = Codex::of(v);
            let k = &c.keywords;
            let dt = tables_of(v);
            let at = <piney_data::area::AreaTables as piney_data::store::Table>::of(v);
            let check = |a: &keywords::Area, what: &str| {
                let main = i32::from(a.lake());
                let want = match a.story.and_then(|e| story_floors(dt, e, main)) {
                    Some(n) => (Dungeon::Story, n),
                    None => {
                        let types = a.code.dungeon_type(at, piney_data::area::AreaFlags::default());
                        (
                            Dungeon::Random,
                            random_floors(types[main as usize], a.code.level_max as u32, a.words[0] as u32),
                        )
                    }
                };
                assert_eq!((a.dungeon, a.floors), want, "{v:?} {what}");
                let first = if a.lake() { Place::Lake } else { Place::Field };
                let places: Vec<Place> = a.enemies.iter().map(|(p, _)| *p).collect();
                let floors: Vec<Place> = (0..a.floors as u8).map(Place::Floor).collect();
                assert_eq!(places, [vec![first], floors].concat(), "{v:?} {what}");
                for p in &places {
                    assert!(a.enemies.iter().any(|(q, e)| q == p && !e.is_empty()), "{v:?} {what} {p:?}: enemies");
                    assert!(a.items.iter().any(|(_, q, i)| q == p && !i.is_empty()), "{v:?} {what} {p:?}: treasure");
                }
            };
            let mut deep = 0;
            for s in k.stories.iter().filter(|s| s.server.is_some() && s.words.is_some()) {
                let a = k.story_area(s.code).unwrap();
                check(&a, &format!("story {}", s.code));
                deep += usize::from(a.floors > 5);
            }
            assert_eq!(k.story_area(108).map(|a| a.floors), Some(10), "{v:?}");
            // Japan's Vol. 1 ends its story areas at 117.
            let want_125 = (!v.first()).then_some(if v.later() { 15 } else { 10 });
            assert_eq!(k.story_area(125).map(|a| a.floors), want_125, "{v:?}");
            assert_eq!(deep, 1 + usize::from(want_125.is_some()), "{v:?}: story dungeons past floor 5");
            // A sample of generated addresses on every server.
            let ids = |slot| k.words.iter().filter(move |w| w.slot == slot).map(|w| w.id);
            let (mut made, mut lakes) = (0, 0);
            for (n, ((a, b), c3)) in ids(keywords::Slot::A)
                .step_by(7)
                .zip(ids(keywords::Slot::B).step_by(5).cycle())
                .zip(ids(keywords::Slot::C).step_by(3).cycle())
                .enumerate()
            {
                let server = Server::ALL[n % 5];
                let Some(area) = k.area(server, [a, b, c3]).filter(|x| x.story.is_none()) else { continue };
                check(&area, &format!("{server:?} {a} {b} {c3}"));
                made += 1;
                lakes += usize::from(area.lake());
            }
            assert!(made > 10 && lakes > 0, "{v:?}: {made} generated, {lakes} lakes");
        }
    }

    /// The enemies' protect, guards, added effects, behaviour and drained
    /// forms are read from their rows, as the battle code reads them.
    #[test]
    fn enemies_protect_guards_and_forms() {
        for v in test_volumes() {
            let c = Codex::of(v);
            let b = battle::of(v);
            for (row, e) in b.enemies.iter().enumerate() {
                let x = &c.enemies[row];
                let p = &e.param;
                assert_eq!(x.protect.is_some(), p.max_pp >= 0, "{v:?} {row}");
                if let Some(pp) = x.protect {
                    assert_eq!((pp.gauge, pp.physical, pp.magic), (p.max_pp, p.p_def_pp, p.m_def_pp));
                }
                assert_eq!(x.guards.len(), (p.exdefense & 0xff).count_ones() as usize, "{v:?} {row}");
                assert!(x.behaviour.is_some());
                // ccGetDrainId: rows 203-206 become 203.
                if let Some(d) = x.drained {
                    assert!(c.enemies[usize::from(d)].drained_form || x.middle_boss || d == 203, "{v:?} {row} -> {d}");
                }
                let sections = c.enemy_sections(x.index);
                assert!(sections.iter().any(|s| s.title == "Protect"), "{v:?} {row}");
            }
            assert!(c.enemies.iter().any(|e| e.protect.is_some_and(|p| p.physical != p.magic)));
            // Japan's Vol. 1 has `itemRate` in Exdefense's place.
            let guarded = c.enemies.iter().any(|e| !e.guards.is_empty() && !e.effects.is_empty());
            assert_eq!(guarded, !v.first(), "{v:?}");
            assert!(c.enemies.iter().filter(|e| e.middle_boss).all(|e| e.gold == 0 && e.drained.is_some()));
            assert!(c.enemies.iter().any(|e| e.drained_form));
        }
    }

    /// The wanted gifts are what the game's check matches
    /// (`piney_battle::rules::item::gift_wanted`): Infection's one, the later
    /// volumes' table; a row of blank entries (members 18-20 on Mutation
    /// and Outbreak) is worded as the quirk it is, not listed.
    #[test]
    fn wanted_gifts_as_the_code_reads_them() {
        use piney_battle::rules::item::{GiftRule, gift_wanted};
        for v in test_volumes() {
            let c = Codex::of(v);
            let f = fieldui::of(v);
            let mut blank = Vec::new();
            for m in c.members.iter().skip(1) {
                let sid = i32::from(m.id);
                let is_blank = sources::blank_gift_row(f, usize::from(m.id));
                if is_blank {
                    blank.push(m.id);
                }
                for i in &c.items {
                    let listed = c.uses(i.id).iter().any(|u| matches!(u, Use::Gift { member } if *member == m.id));
                    let wanted = gift_wanted(v, sid, i32::from(i.id.category.number()), i32::from(i.id.id));
                    assert_eq!(listed, wanted && !is_blank, "{v:?} member {sid} {}", i.id);
                }
                let lines = c.member_sections(m.id);
                let said = lines
                    .iter()
                    .filter(|s| s.title == "Wants as a gift")
                    .flat_map(|s| &s.parts)
                    .any(|p| matches!(p, describe::Part::Line(l) if plain(l).contains("blank")));
                assert_eq!(said, is_blank, "{v:?} member {sid}");
            }
            let want: &[u16] = match v {
                Volume::Mut | Volume::Out => &[18, 19, 20],
                _ => &[],
            };
            assert_eq!(blank, want, "{v:?}");
            let gifts = c.items.iter().filter(|i| c.uses(i.id).iter().any(|u| matches!(u, Use::Gift { .. }))).count();
            let enough = match GiftRule::of(v) {
                GiftRule::Price => gifts == 1,
                GiftRule::Weighed => gifts > 5,
            };
            assert!(enough, "{v:?}: {gifts}");
        }
    }

    /// Every PC with a trade list is there with where it stands: the
    /// walking and trading PCs in any town, the Grunties in their pens;
    /// the town's pick has its ten ladders.
    #[test]
    fn town_pcs_and_their_trades() {
        use trades::{Kind, Trades, Where};
        for v in test_volumes() {
            let c = Codex::of(v);
            assert!(c.traders.iter().filter(|t| t.kind == Kind::Walking).count() > 30, "{v:?}");
            assert!(c.traders.iter().filter(|t| t.kind == Kind::Trading).count() >= 10, "{v:?}");
            assert!(c.traders.iter().any(|t| t.kind == Kind::Grunty), "{v:?}");
            for t in &c.traders {
                match (t.kind, &t.place, &t.trades) {
                    (Kind::Walking, Where::Walks { after }, Trades::List { offers, .. }) => {
                        assert!(!offers.is_empty());
                        assert_eq!(after.is_some(), !piney_data::world::WALKING_PCS.contains(&i32::from(t.id)));
                    }
                    (Kind::Trading, Where::Walks { after: None }, Trades::Swaps { swaps, .. }) => {
                        assert!(!swaps.is_empty())
                    }
                    (Kind::Grunty, Where::Pens(towns), Trades::List { .. }) => {
                        let id = i32::from(t.id);
                        let want: Vec<Town> = (1..=4)
                            .filter(|&w| (0..3).any(|k| piney_data::world::grown_grunty(k, w) == Some(id)))
                            .filter_map(Town::from_index)
                            .collect();
                        assert!(!towns.is_empty() && *towns == want, "{v:?} {id}");
                    }
                    other => panic!("{v:?} {}: {other:?}", t.id),
                }
                assert!(c.trader_sections(t.id).len() >= 2);
                assert!(matches!(c.trader_link(t.id), Piece::Link(Link::Trader(id), _) if id == t.id));
            }
            // From Mutation on the six later NPCs trade from rows 48-53.
            let later = c.traders.iter().filter(|t| t.row.is_some_and(|r| r >= 48) && t.kind == Kind::Walking);
            let rows = newgame::of(v).npc_trade.iter().skip(48);
            let stocked = rows.filter(|l| l.iter().any(|t| t.lst.category >= 0 && t.lst.num > 0)).count();
            assert_eq!(later.count(), if v.later() { stocked } else { 0 }, "{v:?}");
            assert!(v != Volume::Qua || stocked == 6);
            assert_eq!(c.ladders.len(), 10);
            for l in &c.ladders {
                assert_eq!(l.items.len(), l.last.iter().max().unwrap() + 1, "{v:?} {}", l.category);
                assert!(l.items.iter().all(|&i| c.item(i).is_some()), "{v:?} {}", l.category);
            }
            assert_eq!(c.random_offer_sections().len(), 2);
        }
    }

    /// The gate's servers grow volume by volume as the events open their
    /// towns; shops and area lists are only of those.
    #[test]
    fn servers_the_gate_opens() {
        use piney_data::world::Server::*;
        let want = |v: Volume| match v.game() {
            Game::Infection => vec![Delta, Theta],
            Game::Mutation => vec![Delta, Theta, Lambda],
            Game::Outbreak => vec![Delta, Theta, Lambda, Sigma],
            Game::Quarantine => vec![Delta, Theta, Lambda, Sigma, Omega],
        };
        for v in test_volumes() {
            let c = Codex::of(v);
            assert_eq!(c.servers(), want(v), "{v:?}");
            let (delta, omega) =
                v.region().pick(("Δ Mac Anu", "Ω Lia Fail"), ("Δ(デルタ) マク・アヌ", "Ω(オメガ) リア・ファイル"));
            assert_eq!(c.server_label(Delta), delta);
            assert_eq!(c.server_label(Omega), omega);
            for i in &c.items {
                for s in c.sources(i.id) {
                    match s {
                        Source::AreaList { server, .. } => assert!(c.servers().contains(server), "{v:?}"),
                        Source::Shop { town, .. } => {
                            assert!(c.servers().contains(&Server::from_index(*town as i32).unwrap()), "{v:?}")
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    /// Each Grunty food has the fields or the dungeons that hold it; the
    /// area page names the area's.
    #[test]
    fn grunty_foods_by_field_and_dungeon() {
        use keywords::FieldKind;
        let food = |row| ItemId::of_food(row);
        for v in test_volumes() {
            let c = Codex::of(v);
            let lies = |id| {
                let s = c.sources(id).iter();
                s.filter(|s| {
                    matches!(s, Source::FieldFood { .. } | Source::DungeonFood { .. } | Source::LakeFood { .. })
                })
                .cloned()
                .collect()
            };
            let none: Vec<i32> = (22..38).filter(|&r| Vec::is_empty(&lies(food(r)))).collect();
            assert!(none.is_empty(), "{v:?}: {none:?}");
            assert_eq!(lies(food(33)), [Source::LakeFood { odds: 30 }], "{v:?}");
            assert_eq!(lies(food(25)), [Source::FieldFood { kind: FieldKind::Cactus }], "{v:?}");
            let under = |under| Source::DungeonFood { under, odds: 20 };
            assert_eq!(lies(food(34)), [under(FieldKind::Ruins), under(FieldKind::Meadow)], "{v:?}");
            assert_eq!(lies(food(22)).len(), 11, "{v:?}: the Golden Egg");
            // A story area's page: its kind of field and both its foods.
            let k = &c.keywords;
            for a in k.stories.iter().filter_map(|s| k.story_area(s.code)) {
                assert_eq!(a.foods.field.is_none(), a.lake() || a.story_map, "{v:?} {:?}", a.story);
                assert!(a.foods.lake.is_none() || a.lake(), "{v:?} {:?}", a.story);
                let what = &c.area_sections(&a)[0];
                assert!(what.links().contains(&Link::Item(a.foods.dungeon)), "{v:?} {:?}", a.story);
            }
        }
    }

    /// The Flag Race's prizes are Mutation's on, in the open towns with a
    /// ranch; the breeder's flute is every volume's.
    #[test]
    fn race_prizes_and_the_flute() {
        let flute = ItemId { category: Category::Item(Kind::Key), id: 49 };
        for v in test_volumes() {
            let c = Codex::of(v);
            assert_eq!(c.sources(flute), [Source::Breeder], "{v:?}");
            let mut towns: Vec<Town> = Vec::new();
            for i in &c.items {
                towns.extend(c.sources(i.id).iter().filter_map(|s| match s {
                    Source::Race { town, .. } => Some(*town),
                    _ => None,
                }));
            }
            towns.sort_by_key(|&t| t as i32);
            towns.dedup();
            let open = c.servers().len();
            let want: &[Town] = if v.after_inf() { &Town::ALL[1..open] } else { &[] };
            assert_eq!(towns, want, "{v:?}");
        }
    }

    /// Data Drain sources come only from enemies the game puts in front of
    /// the player and a drain can take; the rest say they are not placed;
    /// each volume's boss fights place their rows; a drain table names an
    /// enemy once, rare first.
    #[test]
    fn drains_only_from_enemies_met() {
        use crate::describe::Part;
        let boss_rows = |v: Volume| match v.game() {
            Game::Infection => vec![0],
            Game::Mutation => vec![1, 10, 12, 2, 11],
            Game::Outbreak => vec![3, 13, 4, 40, 41],
            Game::Quarantine => vec![5, 13, 6, 42, 43, 15, 7, 8, 9, 44, 45, 46, 47, 48],
        };
        for v in test_volumes() {
            let c = Codex::of(v);
            let first_boss = c.enemies.iter().position(|e| e.boss).unwrap();
            for r in boss_rows(v) {
                let seen = c.seen((first_boss + r) as u16);
                assert!(seen.iter().any(|s| matches!(s, sources::Seen::Boss { .. })), "{v:?} boss row {r}");
            }
            let unplaced = c.enemies.iter().filter(|e| c.seen(e.index).is_empty()).count();
            assert!(unplaced > 0 && c.enemies.len() - unplaced > 100, "{v:?} {unplaced}");
            for i in &c.items {
                for s in c.sources(i.id) {
                    if let Source::Drain { enemy, .. } = s {
                        let e = c.enemy(*enemy).unwrap();
                        assert!(!c.seen(e.index).is_empty() && sources::can_drain(e), "{v:?} {}", e.name.plain());
                    }
                }
                let Some(sec) = c.drain_section(i.id) else { continue };
                for p in &sec.parts {
                    let Part::Table(t) = p else { continue };
                    let names: Vec<String> = t.rows.iter().map(|r| plain(&r.head[..1])).collect();
                    let mut once = names.clone();
                    once.sort();
                    once.dedup();
                    assert_eq!(once.len(), names.len(), "{v:?} {}", i.id);
                    let best: Vec<usize> = t.rows.iter().map(|r| r.marks.iter().position(|&m| m).unwrap()).collect();
                    assert!(best.windows(2).all(|w| w[0] <= w[1]), "{v:?} {}", i.id);
                }
            }
            let lost = c.enemies.iter().find(|e| c.seen(e.index).is_empty()).unwrap();
            let lines = c.enemy_sections(lost.index);
            let r#where = lines.iter().find(|s| s.title == "Where it appears").unwrap();
            assert!(matches!(&r#where.parts[0], Part::Line(l) if plain(l).starts_with("Not placed")));
        }
    }

    /// Names read as the game draws them: no escape is left over, no
    /// control character; the corrupted rows' names (`EUCX1`'s
    /// "Maga*umk\ro") are the table's own bytes, which the font draws.
    #[test]
    fn names_have_no_escapes_left() {
        for v in test_volumes() {
            let c = Codex::of(v);
            let others = c.items.iter().map(|i| i.name.plain()).chain(c.skills.iter().map(|s| s.name.plain()));
            // Japan's names of the foes a Data Drain cures hold signs of
            // their own, `#` and `%` among them.
            let foes = c.enemies.iter().map(|e| (e.name.plain(), v.region().pick(false, e.drained.is_some())));
            for (n, signs) in foes.chain(others.map(|n| (n, false))) {
                assert!(!n.chars().any(|ch| ch.is_control() || ('\u{f0000}'..).contains(&ch)), "{v:?} {n:?}");
                assert!(signs || !n.contains(['#', '%']), "{v:?} {n:?}");
            }
            let corrupted = v.region().pick("Maga*umk\\ro", "マガ#ム@ロ");
            assert!(c.enemies.iter().any(|e| e.name.plain() == corrupted), "{v:?}");
        }
    }

    /// A search by name finds the row, in any case, and `CAT ID` too.
    #[test]
    fn search_by_name_and_id() {
        for v in test_volumes() {
            let c = Codex::of(v);
            let i = c.items.iter().find(|i| i.id.category == Category::Item(Kind::Recovery) && !i.name.is_empty());
            let i = i.expect("a named recovery item");
            let name = i.name.plain().to_uppercase();
            assert!(c.search(&name, None).any(|x| x.id == i.id), "{v:?} {name}");
            assert!(c.search(&i.id.to_string(), None).any(|x| x.id == i.id));
            let books = Some(Category::Item(Kind::Book));
            assert!(c.search("", books).all(|x| x.id.category == Category::Item(Kind::Book)));
        }
    }
}
