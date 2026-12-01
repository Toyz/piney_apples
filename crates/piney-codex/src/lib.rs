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
pub mod items;
pub mod keywords;
pub mod members;
pub mod skills;
pub mod sources;
pub mod text;

use std::collections::HashMap;
use std::path::Path;

use piney_data::tables::types as gt;
use piney_data::tables::{battle, fieldui, loaddisp, newgame};
use piney_data::volume::Volume;
use piney_data::world::{Server, Town};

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
    index: Index,
    /// `npcTbl`'s names, by the PC's id (the first row of each id).
    pcs: HashMap<u16, Text>,
    /// The towns' names (`townNameTbl`'s second line), by town.
    towns: Vec<Text>,
    servers: Vec<Text>,
}

impl Codex {
    /// Volume `v`'s, from the tables `piney_data::store` reads (the disc
    /// registered for it, or the tools' copy).
    pub fn of(v: Volume) -> Codex {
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
        let foes: Vec<enemies::Enemy> = b
            .enemies
            .iter()
            .enumerate()
            .map(|(i, e)| enemies::Enemy::of_enemy(i, e))
            .chain(b.bosses.iter().enumerate().map(|(i, x)| enemies::Enemy::of_boss(b.enemies.len() + i, i, x)))
            .collect();
        let mut index = Index::build(v, b, f, n, &pcs);
        index.story_areas(&keywords);
        index.enemies(v, &foes, &keywords);
        Codex {
            volume: v,
            items: items::all(b),
            skills: b.skills.iter().enumerate().map(|(i, s)| Skill::of(i, s)).collect(),
            enemies: foes,
            members: n.chars.iter().enumerate().map(|(i, ch)| members::Member::of(i, ch, b.level_up.get(i))).collect(),
            keywords,
            index,
            pcs,
            towns: l.card.iter().map(|c| Text::read(c.sub)).collect(),
            servers: l.symbol.iter().map(|s| Text::read(s)).collect(),
        }
    }

    /// Volume `v`'s from a build's disc: registered as the volume's
    /// tables, then read. An error, not a panic, for a disc without them.
    pub fn open(v: Volume, disc: &Path) -> Result<Codex, String> {
        let mut iso = piney_data::iso::Iso::open(disc).map_err(|e| format!("{}: {e}", disc.display()))?;
        let path = format!("{}/battle.bin", piney_data::store::TABLES_DIR);
        iso.find(&path).map_err(|e| format!("{}: {e}", disc.display()))?;
        piney_data::store::use_disc(v, disc.to_path_buf());
        std::panic::catch_unwind(|| Codex::of(v)).map_err(|e| {
            let why = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
            format!("{}'s tables: {}", v.title(), why.unwrap_or_default())
        })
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

    pub fn server_name(&self, s: Server) -> String {
        self.servers.get(s as usize).map_or_else(|| format!("{s:?}"), |t| format!("{} server", t.plain().trim()))
    }

    pub fn item_link(&self, id: ItemId) -> Piece {
        let name = self.item(id).map(|i| i.name.plain()).filter(|n| !n.is_empty());
        Piece::Link(Link::Item(id), name.unwrap_or_else(|| format!("item {id}")))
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

/// The volumes whose tables the tools' copy holds (`work/data`), for the
/// tests: none on a machine without the discs.
#[cfg(test)]
pub(crate) fn test_volumes() -> Vec<Volume> {
    Volume::ALL.into_iter().filter(|&v| piney_data::store::work_tables(v).join("battle.bin").is_file()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use items::{Category, Detail, Kind};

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
                let lines = c.describe_sources(i.id);
                assert_eq!(lines.is_empty(), c.sources(i.id).is_empty(), "{v:?} {}", i.id);
                assert!(lines.iter().all(|l| !plain(l).is_empty()));
                assert!(!c.item_sections(i).is_empty());
            }
        }
    }

    /// Every story area with an address makes the first story area with
    /// that address on its server (itself, but where rows share one), its
    /// address typed back reads as its words, and a field map is made for
    /// those with a field; a random address makes no story area.
    #[test]
    fn keywords_make_their_areas() {
        use keywords::Slot;
        for v in test_volumes() {
            let c = Codex::of(v);
            let k = &c.keywords;
            assert!(k.words.len() > 300, "{v:?}");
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
                if let Some(p) = a.field.filter(|_| fields < 4) {
                    let map = keywords::field_map(v, &p).unwrap();
                    assert_eq!(map.len(), keywords::CELLS * keywords::CELLS);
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
