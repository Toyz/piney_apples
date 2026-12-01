//! The player's reference to one volume: what the game's own tables say,
//! read from the build as the game reads them, decoded to readable text and
//! cross-linked. [`Codex::of`] builds a volume's once; the launcher's
//! Database page and the game console's `items` read it. Nothing of the
//! discs is in this crate: every name and line comes from the build
//! (`PINEY/TABLES`, `piney_data::store`).
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

pub mod items;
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
use sources::{Holder, Index, Source, Trader, Use};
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
    index: Index,
    /// `charTbl`'s names, by row.
    members: Vec<Text>,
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
        Codex {
            volume: v,
            items: items::all(b),
            skills: b.skills.iter().enumerate().map(|(i, s)| Skill::of(i, s)).collect(),
            index: Index::build(v, b, f, n, &pcs),
            members: n.chars.iter().map(|c| Text::of(c.base.name)).collect(),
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
        self.members.get(usize::from(id)).map_or_else(|| format!("member {id}"), Text::plain)
    }

    pub fn pc_name(&self, id: u16) -> String {
        match self.pcs.get(&id) {
            Some(n) if !n.is_empty() => format!("{} (PC {id})", n.plain()),
            _ => format!("PC {id}"),
        }
    }

    pub fn town_name(&self, t: Town) -> String {
        self.towns.get(t as usize).map_or_else(|| format!("{t:?}"), Text::plain)
    }

    pub fn server_name(&self, s: Server) -> String {
        self.servers.get(s as usize).map_or_else(|| format!("{s:?}"), |t| format!("{} server", t.plain().trim()))
    }

    fn item_link(&self, id: ItemId) -> Piece {
        let name = self.item(id).map(|i| i.name.plain()).filter(|n| !n.is_empty());
        Piece::Link(Link::Item(id), name.unwrap_or_else(|| format!("item {id}")))
    }

    fn skill_link(&self, id: u16) -> Piece {
        let name = self.skill(id).map(|s| s.name.plain()).filter(|n| !n.is_empty());
        Piece::Link(Link::Skill(id), name.unwrap_or_else(|| format!("skill {id}")))
    }

    /// A source as a line, its items linked.
    pub fn describe_source(&self, id: ItemId, s: &Source) -> Vec<Piece> {
        let t = |s: String| Piece::Text(s);
        match s {
            Source::Shop { shop, town } => {
                let price = self.item(id).map_or(0, |i| i.price);
                vec![t(format!("Sold at {}'s {} for {price} GP", self.town_name(*town), shop.name()))]
            }
            Source::AreaList { list, server, element, positions } => {
                let field = element.and_then(|e| Element::from_index(usize::from(e)));
                let field = field.map_or(String::new(), |e| format!(", {} fields", e.name()));
                let (a, b) = positions;
                let at = if a == b { format!("position {a}") } else { format!("positions {a}-{b}") };
                vec![t(format!(
                    "In the {} list of the {}{field} ({at} of 130)",
                    list.name(),
                    self.server_name(*server)
                ))]
            }
            Source::TimeIdol { place } => vec![t(format!("A time attack idol's reward for place {place}"))],
            Source::Start { holder: Holder::Kite, count } => vec![t(format!("Kite starts with {count}"))],
            Source::Start { holder: Holder::Member(m), count } => {
                vec![t(format!("{} carries {count} from the start", self.member_name(*m)))]
            }
            Source::Trade { trader: Trader::Member(m) } => {
                vec![t(format!("Offered in trade by {}", self.member_name(*m)))]
            }
            Source::Trade { trader: Trader::Pc(pc) } => vec![t(format!("Offered in trade by {}", self.pc_name(*pc)))],
            Source::TownTrade { pc, wants } => {
                let mut v = vec![t(format!("{} trades it for ", self.pc_name(*pc)))];
                for (k, (w, n)) in wants.iter().enumerate() {
                    if k > 0 {
                        v.push(t(" and ".into()));
                    }
                    v.push(t(format!("{n} x ")));
                    v.push(self.item_link(*w));
                }
                v
            }
        }
    }

    /// A use as a line, its items linked.
    pub fn describe_use(&self, u: &Use) -> Vec<Piece> {
        let t = |s: String| Piece::Text(s);
        match u {
            Use::TownTrade { pc, gives, count } => {
                vec![t(format!("{} takes {count} for ", self.pc_name(*pc))), self.item_link(*gives)]
            }
            Use::Gift { member } => vec![t(format!("{} wants it as a gift", self.member_name(*member)))],
            Use::Food(f) => vec![t(format!(
                "Grunty food: size {:+}, smell {:+}, crooked {:+}, cruel {:+}, IQ {:+}, pure {:+}",
                f.size, f.smell, f.crooked, f.cruel, f.iq, f.pure
            ))],
        }
    }

    /// What an item does, as lines: its skill, its stats and wearers.
    pub fn describe_detail(&self, item: &Item) -> Vec<Vec<Piece>> {
        let t = |s: String| Piece::Text(s);
        match &item.detail {
            items::Detail::Item { skill, usable } => {
                let mut v = Vec::new();
                v.push(vec![t(match usable {
                    items::Usable::Never => "Not used from the menu".into(),
                    items::Usable::OnATarget => "Used on a target".into(),
                    items::Usable::AtOnce => "Used at once".into(),
                })]);
                if let Some(s) = skill {
                    v.push(vec![t("Casts ".into()), self.skill_link(*s), t(self.skill_summary(*s))]);
                }
                v
            }
            items::Detail::Equipment(e) => {
                let mut v = Vec::new();
                let jobs: Vec<&str> = e.worn_by.iter().map(|j| j.name()).collect();
                let worn = if jobs.is_empty() { "nobody".to_string() } else { jobs.join(", ") };
                let class = match item.id.category {
                    items::Category::Weapon(_) => String::new(),
                    _ => format!(" (class {})", e.level),
                };
                v.push(vec![t(format!("Worn by {worn}{class}"))]);
                if !e.stats.is_empty() {
                    let s: Vec<String> = e.stats.iter().map(|(s, n)| format!("{} {n:+}", s.name())).collect();
                    v.push(vec![t(s.join(", "))]);
                }
                if !e.effects.is_empty() {
                    let s: Vec<String> = e.effects.iter().map(|(s, n)| format!("{} {n}", s.name())).collect();
                    v.push(vec![t(format!("Added effects: {}", s.join(", ")))]);
                }
                for &s in &e.skills {
                    v.push(vec![t("Skill ".into()), self.skill_link(s), t(self.skill_summary(s))]);
                }
                v
            }
        }
    }

    /// A skill's SP and kinds, after its name.
    fn skill_summary(&self, id: u16) -> String {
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
                for s in c.sources(i.id) {
                    assert!(!plain(&c.describe_source(i.id, s)).is_empty());
                }
            }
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
