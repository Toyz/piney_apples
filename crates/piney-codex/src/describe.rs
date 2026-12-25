//! The reference worded for players: each row's detail as headed sections
//! of lines and tables, every item, skill, enemy and area a link. What
//! repeats (a list per floor, an item in six elements' lists) is folded
//! into one table or one line.

use std::collections::BTreeMap;

use crate::items::{self, Category, Item, ItemId, Stat};
use crate::keywords::{Area, Dungeon, FieldKind, Place};
use crate::sources::{AreaList, Holder, RaceResult, Source, Trader, Use};
use crate::{Codex, Element, Link, Piece};

/// A table: a row per thing, a column per place, a mark where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    pub caption: String,
    pub columns: Vec<String>,
    pub rows: Vec<TableRow>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableRow {
    pub head: Vec<Piece>,
    pub marks: Vec<bool>,
}

/// A part of a section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Line(Vec<Piece>),
    Table(Table),
}

/// A headed section of a detail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub title: &'static str,
    pub parts: Vec<Part>,
}

impl Section {
    pub(crate) fn lines(title: &'static str, lines: Vec<Vec<Piece>>) -> Section {
        Section { title, parts: lines.into_iter().map(Part::Line).collect() }
    }

    /// Its links in order: the lines', then each table row's.
    pub fn links(&self) -> Vec<Link> {
        let pieces = self.parts.iter().flat_map(|p| match p {
            Part::Line(l) => l.iter().collect::<Vec<_>>(),
            Part::Table(t) => t.rows.iter().flat_map(|r| r.head.iter()).collect(),
        });
        pieces
            .filter_map(|p| match p {
                Piece::Link(l, _) => Some(*l),
                Piece::Text(_) => None,
            })
            .collect()
    }
}

pub(crate) fn text(s: impl Into<String>) -> Piece {
    Piece::Text(s.into())
}

/// Places as words: "the field and floors 1-4".
pub fn places_text(places: &[Place]) -> String {
    let lead =
        [Place::Field, Place::Lake].into_iter().find(|p| places.contains(p)).map(|p| format!("the {}", p.name()));
    let mut floors: Vec<u8> = places
        .iter()
        .filter_map(|p| match p {
            Place::Floor(f) => Some(f + 1),
            Place::Field | Place::Lake => None,
        })
        .collect();
    floors.sort_unstable();
    floors.dedup();
    let mut runs: Vec<(u8, u8)> = Vec::new();
    for f in floors {
        match runs.last_mut() {
            Some((_, end)) if *end + 1 == f => *end = f,
            _ => runs.push((f, f)),
        }
    }
    let runs: Vec<String> =
        runs.iter().map(|&(a, b)| if a == b { format!("{a}") } else { format!("{a}-{b}") }).collect();
    let floors = match runs.len() {
        0 => String::new(),
        1 if !runs[0].contains('-') => format!("floor {}", runs[0]),
        _ => format!("floors {}", runs.join(", ")),
    };
    match (lead, floors.is_empty()) {
        (Some(lead), true) => lead,
        (Some(lead), false) => format!("{lead} and {floors}"),
        (None, _) => floors,
    }
}

/// Names joined as a sentence: "a, b and c".
pub(crate) fn and(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Links joined as a sentence.
pub(crate) fn and_links(links: Vec<Piece>) -> Vec<Piece> {
    let n = links.len();
    let mut out = Vec::new();
    for (k, l) in links.into_iter().enumerate() {
        if k > 0 {
            out.push(text(if k + 1 == n { " and " } else { ", " }));
        }
        out.push(l);
    }
    out
}

/// Past this many names a list of links is a table, a name a row.
const LONG_LIST: usize = 8;

/// Links as a section's parts: a sentence when short, else a table of one
/// name a row (no marks); each name once.
pub(crate) fn link_parts(caption: &str, links: Vec<Piece>) -> Vec<Part> {
    let mut seen: Vec<String> = Vec::new();
    let links: Vec<Piece> = links
        .into_iter()
        .filter(|p| {
            let name = crate::plain(std::slice::from_ref(p));
            let new = !seen.contains(&name);
            seen.push(name);
            new
        })
        .collect();
    if links.len() <= LONG_LIST {
        return vec![Part::Line(and_links(links))];
    }
    let rows = links.into_iter().map(|l| TableRow { head: vec![l], marks: Vec::new() }).collect();
    vec![Part::Table(Table { caption: caption.into(), columns: Vec::new(), rows })]
}

impl Codex {
    /// An item's detail: its price, what it does, where it comes from and
    /// what takes it.
    pub fn item_sections(&self, i: &Item) -> Vec<Section> {
        let mut price = vec![vec![text(format!("A shop asks {} GP", i.price))]];
        if let Some(sell) = i.sell_price() {
            price.push(vec![text(format!("A shop pays {sell} GP"))]);
        }
        let mut out = vec![Section::lines("Price", price), Section::lines("What it does", self.describe_detail(i))];
        let sources = self.describe_sources(i.id);
        if !sources.is_empty() {
            out.push(Section::lines("Where it comes from", sources));
        }
        if let Some(drain) = self.drain_section(i.id) {
            out.push(drain);
        }
        let traders = self.trader_pieces(i.id);
        if traders.len() > LONG_LIST {
            out.push(Section { title: "Offered in trade by", parts: link_parts("Trader", traders) });
        }
        let uses: Vec<Vec<Piece>> = self.uses(i.id).iter().map(|u| self.describe_use(u)).collect();
        if !uses.is_empty() {
            out.push(Section::lines("What takes it", uses));
        }
        let spring = self.spring_lines(i.id);
        if !spring.is_empty() {
            out.push(Section::lines("Spring of Myst", spring));
        }
        out
    }

    /// Who offers an item in trade: members by name, PCs as links.
    fn trader_pieces(&self, id: ItemId) -> Vec<Piece> {
        self.sources(id)
            .iter()
            .filter_map(|s| match s {
                Source::Trade { trader: Trader::Member(m) } => Some(text(self.member_name(*m))),
                Source::Trade { trader: Trader::Pc(pc) } => Some(self.trader_link(*pc)),
                _ => None,
            })
            .collect()
    }

    /// Where an item comes from, a line per kind of source: the six
    /// elements' lists of a server on one line, a story area's places on
    /// one, every start and every trader on one.
    pub fn describe_sources(&self, id: ItemId) -> Vec<Vec<Piece>> {
        let all = self.sources(id);
        let mut out: Vec<Vec<Piece>> = Vec::new();
        let price = self.item(id).map_or(0, |i| i.price);
        for s in all {
            if let Source::Shop { shop, town } = s {
                out.push(vec![text(format!("Sold at {}'s {} for {price} GP", self.town_name(*town), shop.name()))]);
            }
        }
        let mut lists: BTreeMap<(AreaList, piney_data::world::Server), Vec<Element>> = BTreeMap::new();
        for s in all {
            if let Source::AreaList { list, server, element, .. } = s {
                let e = lists.entry((*list, *server)).or_default();
                e.extend(element.and_then(|n| Element::from_index(usize::from(n))));
            }
        }
        for ((list, server), elements) in lists {
            let fields = match elements.len() {
                0 => String::new(),
                6 => " (every element's fields)".into(),
                _ => {
                    let names: Vec<String> = elements.iter().map(|e| e.name().to_string()).collect();
                    format!(" ({} fields)", and(&names))
                }
            };
            out.push(vec![text(format!(
                "Can be in a {} on the {}{fields}, by the area's level",
                list.name(),
                self.server_name(server)
            ))]);
        }
        let mut stories: BTreeMap<i32, BTreeMap<AreaList, Vec<Place>>> = BTreeMap::new();
        for s in all {
            if let Source::StoryArea { code, list, place } = s {
                stories.entry(*code).or_default().entry(*list).or_default().push(*place);
            }
        }
        for (code, lists) in stories {
            let story = self.keywords.stories.iter().find(|s| s.code == code);
            let mut line = match story.and_then(|s| Some((s.server?, s.words?))) {
                Some((server, words)) => vec![self.area_link(server, words)],
                None => vec![text(format!("Story area {code}"))],
            };
            let what: Vec<String> =
                lists.iter().map(|(list, places)| format!("{} on {}", list.name(), places_text(places))).collect();
            line.push(text(format!(": {}", what.join("; "))));
            out.push(line);
        }
        let idols: Vec<String> = all
            .iter()
            .filter_map(|s| match s {
                Source::TimeIdol { place } => Some(place.to_string()),
                _ => None,
            })
            .collect();
        if !idols.is_empty() {
            out.push(vec![text(format!("A time attack idol's reward for place {}", and(&idols)))]);
        }
        let starts: Vec<String> = all
            .iter()
            .filter_map(|s| match s {
                Source::Start { holder: Holder::Kite, count } => Some(format!("Kite ({count})")),
                Source::Start { holder: Holder::Member(m), count } => {
                    Some(format!("{} ({count})", self.member_name(*m)))
                }
                _ => None,
            })
            .collect();
        if !starts.is_empty() {
            out.push(vec![text(format!("Carried from a new game's start by {}", and(&starts)))]);
        }
        out.extend(self.event_source_lines(id));
        let traders = self.trader_pieces(id);
        match traders.len() {
            0 => {}
            n if n > LONG_LIST => out.push(vec![text(format!("Offered in trade by {n} characters (listed below)"))]),
            _ => {
                let mut line = vec![text("Offered in trade by ")];
                line.extend(and_links(traders));
                out.push(line);
            }
        }
        for s in all {
            if let Source::TownTrade { pc, wants } = s {
                let mut line = vec![self.trader_link(*pc), text(" trades it in town for ")];
                let wants =
                    wants.iter().flat_map(|(w, n)| [text(format!("{n} x ")), self.item_link(*w)]).collect::<Vec<_>>();
                // Each want is a count and a link: join them by pairs.
                let pairs: Vec<Vec<Piece>> = wants.chunks(2).map(<[Piece]>::to_vec).collect();
                for (k, pair) in pairs.into_iter().enumerate() {
                    if k > 0 {
                        line.push(text(" and "));
                    }
                    line.extend(pair);
                }
                out.push(line);
            }
        }
        out.extend(self.spring_source_lines(id));
        out.extend(self.food_source_lines(id));
        out.extend(self.race_source_lines(id));
        if all.contains(&Source::Breeder) {
            out.push(vec![text(
                "A breeder's gift to Kite, while he has none, when a Grunty grows into a kind the town does not have",
            )]);
        }
        out
    }

    /// A Grunty food's fields and dungeons, a line each.
    fn food_source_lines(&self, id: ItemId) -> Vec<Vec<Piece>> {
        let all = self.sources(id);
        let named = |kinds: Vec<FieldKind>| and(&kinds.iter().map(|k| k.name().to_string()).collect::<Vec<_>>());
        let fields: Vec<FieldKind> = all
            .iter()
            .filter_map(|s| match s {
                Source::FieldFood { kind } => Some(*kind),
                _ => None,
            })
            .collect();
        let mut out = Vec::new();
        if !fields.is_empty() {
            out.push(vec![text(format!("Lies in fields of this kind: {}", named(fields)))]);
        }
        let mut dungeons: BTreeMap<u8, Vec<FieldKind>> = BTreeMap::new();
        for s in all {
            if let Source::DungeonFood { under, odds } = s {
                dungeons.entry(*odds).or_default().push(*under);
            }
        }
        for (odds, under) in dungeons {
            let place = format!("Stands in a treasure box's place {odds} times in 100");
            out.push(vec![text(match under.len() == FieldKind::ALL.len() {
                true => format!("{place}, in any dungeon but a lake"),
                false => format!("{place}, in dungeons under: {}", named(under)),
            })]);
        }
        for s in all {
            if let Source::LakeFood { odds } = s {
                out.push(vec![text(format!("Stands in a treasure box's place {odds} times in 100, in a forest lake"))]);
            }
        }
        out
    }

    /// The Flag Races that give an item, a line for each result.
    fn race_source_lines(&self, id: ItemId) -> Vec<Vec<Piece>> {
        let mut races: BTreeMap<RaceResult, Vec<String>> = BTreeMap::new();
        for s in self.sources(id) {
            if let Source::Race { town, result } = s {
                races.entry(*result).or_default().push(self.town_name(*town).trim().to_string());
            }
        }
        let place = |rank: u8| ["first", "second", "third"].get(usize::from(rank) - 1).copied().unwrap_or("third");
        races
            .into_iter()
            .map(|(result, towns)| {
                let what = match result {
                    RaceResult::Ranked { rank, gone: false } => {
                        format!("for {} place (three in each town)", place(rank))
                    }
                    RaceResult::Ranked { rank, gone: true } => {
                        format!("for {} place, once the town's three first prizes for it are gone", place(rank))
                    }
                    RaceResult::Close => "for a time less than a second behind third place".to_string(),
                    RaceResult::Unranked => "for any slower time".to_string(),
                };
                vec![text(format!("The Flag Race's prize at {} {what}", and(&towns)))]
            })
            .collect()
    }

    /// A use as a line, its items linked.
    pub fn describe_use(&self, u: &Use) -> Vec<Piece> {
        match u {
            Use::TownTrade { pc, gives, count } => {
                vec![self.trader_link(*pc), text(format!(" takes {count} of it in trade for ")), self.item_link(*gives)]
            }
            Use::Gift { member } => vec![text(format!(
                "{} wants it as a gift: worth {} to them{}",
                self.member_name(*member),
                piney_battle::rules::item::GIFT_WANTED,
                match piney_battle::rules::item::GiftRule::of(self.volume) {
                    piney_battle::rules::item::GiftRule::Price => "",
                    piney_battle::rules::item::GiftRule::Weighed =>
                        " unless it is equipment they already carry or wear",
                }
            ))],
            Use::Food(f) => vec![text(format!(
                "Grunty food: size {:+}, smell {:+}, crooked {:+}, cruel {:+}, IQ {:+}, pure {:+}",
                f.size, f.smell, f.crooked, f.cruel, f.iq, f.pure
            ))],
        }
    }

    /// What an item does, as lines: its skill, its stats and wearers.
    pub fn describe_detail(&self, item: &Item) -> Vec<Vec<Piece>> {
        match &item.detail {
            items::Detail::Item { skill, usable } => {
                let mut v = vec![vec![text(match usable {
                    items::Usable::Never => "Not used from the menu",
                    items::Usable::OnATarget => "Used on a target",
                    items::Usable::AtOnce => "Used at once",
                })]];
                if let Some(s) = skill {
                    v.push(vec![text("Casts "), self.skill_link(*s), text(self.skill_summary(*s))]);
                }
                v
            }
            items::Detail::Equipment(e) => {
                let jobs: Vec<String> = e.worn_by.iter().map(|j| j.name().to_string()).collect();
                let worn = if jobs.is_empty() { "nobody".to_string() } else { and(&jobs) };
                let class = match item.id.category {
                    Category::Weapon(_) => String::new(),
                    _ => format!(" (weight {})", e.level),
                };
                let mut v = vec![vec![text(format!("Worn by {worn}{class}"))]];
                if !e.stats.is_empty() {
                    let s: Vec<String> = e.stats.iter().map(|(s, n)| format!("{} {n:+}", s.name())).collect();
                    v.push(vec![text(s.join(", "))]);
                }
                if !e.effects.is_empty() {
                    let s: Vec<String> = e.effects.iter().map(|(s, n)| format!("{} {n}", s.name())).collect();
                    v.push(vec![text(format!("Added effects: {}", s.join(", ")))]);
                }
                for &s in &e.skills {
                    v.push(vec![text("Teaches "), self.skill_link(s), text(self.skill_summary(s))]);
                }
                v
            }
        }
    }

    /// A skill's detail, and the items that give it.
    pub fn skill_sections(&self, id: u16) -> Vec<Section> {
        let Some(s) = self.skill(id) else { return Vec::new() };
        let mut what = vec![vec![text(format!("{} SP, attack {}, accuracy {}", s.sp, s.attack, s.accuracy))]];
        if !s.kinds.is_empty() {
            what.push(vec![text(s.kinds.iter().map(|k| k.name()).collect::<Vec<_>>().join(", "))]);
        }
        if !s.elements.is_empty() {
            let e: Vec<String> = s.elements.iter().map(|(e, v)| format!("{} {v}", e.name())).collect();
            what.push(vec![text(e.join(", "))]);
        }
        let party = if s.on_party { ", on the party" } else { "" };
        what.push(vec![text(format!("Range {}, area {}{party}", s.reach, s.radius))]);
        let mut out = vec![Section::lines("Skill", what)];
        let help: Vec<Vec<Piece>> = s.help.iter().map(|l| vec![text(l.plain())]).collect();
        if !help.is_empty() {
            out.push(Section::lines("Help", help));
        }
        let given: Vec<Piece> = self.items_with_skill(id).map(|i| self.item_link(i.id)).collect();
        if !given.is_empty() {
            out.push(Section { title: "Given by", parts: link_parts("Item", given) });
        }
        // Only the enemies the game places; a name its rows share once.
        let cast: Vec<Piece> = self
            .enemies_with_skill(id)
            .filter(|e| !self.seen(e.index).is_empty())
            .map(|e| self.enemy_link(e.index))
            .collect();
        if !cast.is_empty() {
            out.push(Section { title: "Cast by", parts: link_parts("Enemy", cast) });
        }
        out
    }

    /// An enemy's detail: what it is, what a Data Drain of it gives, the
    /// skills it uses and where it appears.
    pub fn enemy_sections(&self, id: u16) -> Vec<Section> {
        let Some(e) = self.enemy(id) else { return Vec::new() };
        let mut what = vec![vec![text(format!(
            "Level {}, {} HP, {} SP{}",
            e.level,
            e.hp,
            e.sp,
            if e.boss { ", a boss" } else { "" }
        ))]];
        // The rows' own experience and gold are 0 for most: a kill's
        // experience comes from the level difference (expCalcTbl).
        if e.exp > 0 || e.gold > 0 {
            what.push(vec![text(format!("Gives {} experience and {} GP", e.exp, e.gold))]);
        }
        let group = |pick: fn(&Stat) -> bool| -> Vec<String> {
            e.stats.iter().filter(|(s, _)| pick(s)).map(|(s, n)| format!("{} {n}", s.name())).collect()
        };
        let abilities = group(|s| !matches!(s, Stat::Element(_) | Stat::Spirit | Stat::Body));
        let elements = group(|s| matches!(s, Stat::Element(_)));
        let tolerance = group(|s| matches!(s, Stat::Spirit | Stat::Body));
        for (head, list) in [("", abilities), ("Element resistance: ", elements), ("Status resistance: ", tolerance)] {
            if !list.is_empty() {
                what.push(vec![text(format!("{head}{}", list.join(", ")))]);
            }
        }
        let mut out = vec![Section::lines("The enemy", what), Section::lines("Protect", self.protect_lines(e))];
        let guards = self.guard_lines(e);
        if !guards.is_empty() {
            out.push(Section::lines("Guards", guards));
        }
        if !e.effects.is_empty() {
            out.push(Section::lines(
                "Added effects",
                e.effects.iter().map(|&(f, v)| vec![text(self.effect_rule(f, v))]).collect(),
            ));
        }
        if let Some(b) = e.behaviour {
            out.push(Section::lines("Behaviour", behaviour_lines(&b)));
        }
        let mut drain: Vec<Vec<Piece>> =
            e.drains.iter().map(|&(odds, item)| vec![text(capital(odds.name())), self.item_link(item)]).collect();
        if !drain.is_empty() {
            drain.push(vec![text(match e.boss {
                true => "A boss always gives this one.",
                false => "The higher the bracelet's infection, the better the odds; Drain Heart and 2128 Drain do better still.",
            })]);
        }
        if let Some(d) = e.drained {
            drain.push(vec![text("Drained, it becomes "), self.enemy_link(d)]);
        }
        match (e.protect.is_some(), e.drained_form) {
            (false, _) if !drain.is_empty() => {
                drain.push(vec![text("It has no protect gauge, so a Data Drain never takes it and these are never given")])
            }
            (true, true) if !drain.is_empty() => drain.push(vec![text(
                "The first of its race: its protect never fills, so a Data Drain never takes it and these are never given",
            )]),
            _ => {}
        }
        if !drain.is_empty() {
            out.push(Section::lines("Data Drain", drain));
        }
        let mut skills: Vec<Vec<Piece>> = Vec::new();
        if !e.attacks.is_empty() {
            let names: Vec<String> = e.attacks.iter().map(|t| t.plain()).collect();
            skills.push(vec![text(format!("Attacks: {}", and(&names)))]);
        }
        if !e.magic.is_empty() {
            let mut line = vec![text("Casts ")];
            line.extend(and_links(e.magic.iter().map(|&s| self.skill_link(s)).collect()));
            skills.push(line);
        }
        if !skills.is_empty() {
            out.push(Section::lines("Skills", skills));
        }
        let mut seen: Vec<Vec<Piece>> = Vec::new();
        let mut fields: BTreeMap<piney_data::world::Server, Vec<Element>> = BTreeMap::new();
        for s in self.seen(id) {
            let at = |line: &mut Vec<Piece>, spot: &Option<crate::story::Spot>| {
                if let Some(spot) = spot {
                    line.push(text(", "));
                    line.extend(self.spot_pieces(*spot));
                }
            };
            match s {
                crate::sources::Seen::Event { event, spot } => {
                    let mut line = vec![text(format!("Brought in by story event {event}"))];
                    at(&mut line, spot);
                    seen.push(line);
                }
                crate::sources::Seen::Boss { event, spot } => {
                    let mut line = vec![text(format!("Fought in story event {event}'s boss battle"))];
                    at(&mut line, spot);
                    seen.push(line);
                }
                crate::sources::Seen::Drained { from } => {
                    seen.push(vec![text("What a Data Drain leaves of "), self.enemy_link(*from)])
                }
                crate::sources::Seen::Story { code, places } => {
                    let story = self.keywords.stories.iter().find(|x| x.code == *code);
                    let mut line = match story.and_then(|x| Some((x.server?, x.words?))) {
                        Some((server, words)) => vec![self.area_link(server, words)],
                        None => vec![text(format!("Story area {code}"))],
                    };
                    line.push(text(format!(": {}", places_text(places))));
                    seen.push(line);
                }
                crate::sources::Seen::Fields { server, element } => fields.entry(*server).or_default().push(*element),
            }
        }
        for (server, elements) in fields {
            let names: Vec<String> = elements.iter().map(|e| e.name().to_string()).collect();
            seen.insert(
                0,
                vec![text(format!(
                    "In generated areas on the {} with {} fields, by their battle level",
                    self.server_name(server),
                    and(&names)
                ))],
            );
        }
        if seen.is_empty() {
            seen.push(vec![text(
                "Not placed in this volume's game: no area list, story area, event or boss fight uses its row, so its Data Drain items are not listed as sources",
            )]);
        }
        out.push(Section::lines("Where it appears", seen));
        out
    }

    /// The enemies a player can Data Drain an item from ([`can_drain`],
    /// met in the game), a row per name (the rows a name shares merged,
    /// linked by the first), rare first. The item code 0 gives (category
    /// 0 row 0: the drain row's blank, `GetItemMenu` reads it as that
    /// item) is said in one line instead of listing nearly every enemy.
    ///
    /// [`can_drain`]: crate::sources::can_drain
    pub fn drain_section(&self, id: ItemId) -> Option<Section> {
        use crate::enemies::Odds;
        let mut by_name: Vec<(String, Vec<u16>, [bool; 3])> = Vec::new();
        for s in self.sources(id) {
            let Source::Drain { enemy, odds } = *s else { continue };
            let Some(e) = self.enemy(enemy) else { continue };
            let name = e.name.plain();
            let k = by_name.iter().position(|(n, ..)| *n == name).unwrap_or_else(|| {
                by_name.push((name, Vec::new(), [false; 3]));
                by_name.len() - 1
            });
            let (_, rows, marks) = &mut by_name[k];
            if !rows.contains(&enemy) {
                rows.push(enemy);
            }
            marks[2 - odds as usize] = true;
        }
        if by_name.is_empty() {
            return None;
        }
        let blank = id == ItemId { category: crate::items::Category::ALL[0], id: 0 };
        if blank {
            let n: usize = by_name.iter().map(|(_, rows, _)| rows.len()).sum();
            return Some(Section::lines(
                "Data Drain",
                vec![vec![text(format!(
                    "Any of {n} enemies a Data Drain can take whose drain list holds 0 for a roll gives it: the game reads 0 as category 0 row 0, this item, so it stands for a list's blank"
                ))]],
            ));
        }
        let level = |rows: &[u16]| rows.iter().filter_map(|&r| self.enemy(r)).map(|e| e.level).min().unwrap_or(0);
        by_name.sort_by_key(|(_, rows, marks)| (marks.iter().position(|&m| m), level(rows)));
        let rows = by_name
            .into_iter()
            .map(|(_, rows, marks)| {
                let mut levels: Vec<i16> = rows.iter().filter_map(|&r| self.enemy(r)).map(|e| e.level).collect();
                levels.sort_unstable();
                levels.dedup();
                let levels: Vec<String> = levels.iter().map(i16::to_string).collect();
                let mut head = vec![self.enemy_link(rows[0])];
                let lv = if levels.len() > 1 { "levels" } else { "level" };
                head.push(text(format!(", {lv} {}", and(&levels))));
                let at = self.met_short(&rows);
                if !at.is_empty() {
                    head.push(text(format!(": {at}")));
                }
                TableRow { head, marks: marks.to_vec() }
            })
            .collect();
        let columns = [Odds::Rare, Odds::Uncommon, Odds::Common].map(|o| capital(o.name())).to_vec();
        Some(Section {
            title: "Data Drain",
            parts: vec![
                Part::Line(vec![text("A Data Drain of these gives it, by the roll's odds")]),
                Part::Table(Table { caption: "Enemy".into(), columns, rows }),
            ],
        })
    }

    /// Where enemy rows are met, in a few words: "Δ Θ fields; story
    /// areas 14 and 15; event 12; boss of event 30".
    fn met_short(&self, rows: &[u16]) -> String {
        use crate::sources::Seen;
        let (mut servers, mut stories, mut events, mut bosses) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut drained = false;
        for s in rows.iter().flat_map(|&r| self.seen(r)) {
            match s {
                Seen::Fields { server, .. } => servers.push(*server),
                Seen::Story { code, .. } => stories.push(*code),
                Seen::Event { event, .. } => events.push(*event),
                Seen::Boss { event, .. } => bosses.push(*event),
                Seen::Drained { .. } => drained = true,
            }
        }
        let numbers = |one: &str, many: &str, mut v: Vec<String>| -> Option<String> {
            v.dedup();
            match v.len() {
                0 => None,
                1 => Some(format!("{one} {}", v[0])),
                _ => Some(format!("{many} {}", and(&v))),
            }
        };
        servers.sort_unstable();
        servers.dedup();
        stories.sort_unstable();
        events.sort_unstable();
        bosses.sort_unstable();
        let sym: Vec<String> = servers.iter().map(|&s| self.server_symbol(s)).collect();
        let parts = [
            (!sym.is_empty()).then(|| format!("{} fields", sym.join(" "))),
            numbers("story area", "story areas", stories.iter().map(i32::to_string).collect()),
            numbers("event", "events", events.iter().map(u16::to_string).collect()),
            numbers("boss of event", "boss of events", bosses.iter().map(u16::to_string).collect()),
            drained.then(|| "a drained form".to_string()),
        ];
        parts.into_iter().flatten().collect::<Vec<_>>().join("; ")
    }

    /// A character's detail: class and stats at the start, what each level
    /// adds, what it wears and carries, what it wants and trades.
    pub fn member_sections(&self, id: u16) -> Vec<Section> {
        let Some(m) = self.members.get(usize::from(id)) else { return Vec::new() };
        let class = m.job.map_or_else(|| "no class".to_string(), |j| j.name().to_string());
        let mut what = vec![vec![text(format!("{class}, level {}, {} HP, {} SP", m.level, m.hp, m.sp))]];
        if !m.stats.is_empty() {
            let s: Vec<String> = m.stats.iter().map(|(s, n)| format!("{} {n}", s.name())).collect();
            what.push(vec![text(s.join(", "))]);
        }
        let mut out = vec![Section::lines("At a new game's start", what)];
        let mut growth = vec![vec![text(format!("{:+} HP, {:+} SP", m.growth_hp, m.growth_sp))]];
        if !m.growth.is_empty() {
            let s: Vec<String> = m.growth.iter().map(|(s, n)| format!("{} {n:+}", s.name())).collect();
            growth.push(vec![text(s.join(", "))]);
        }
        out.push(Section::lines("Each level adds", growth));
        if !m.equipment.is_empty() {
            let worn = m.equipment.iter().filter(|&&i| self.item(i).is_some()).map(|&i| self.item_link(i)).collect();
            out.push(Section::lines("Wears", vec![and_links(worn)]));
        }
        let mut carries = Vec::new();
        let mut trades = Vec::new();
        let mut wants = Vec::new();
        for i in &self.items {
            for s in self.sources(i.id) {
                match s {
                    Source::Start { holder: Holder::Member(x), count } if *x == id => {
                        carries.push(vec![text(format!("{count} x")), self.item_link(i.id)]);
                    }
                    Source::Trade { trader: Trader::Member(x) } if *x == id => trades.push(self.item_link(i.id)),
                    _ => {}
                }
            }
            if self.uses(i.id).iter().any(|u| matches!(u, Use::Gift { member } if *member == id)) {
                wants.push(self.item_link(i.id));
            }
        }
        if !carries.is_empty() {
            out.push(Section::lines("Carries", carries));
        }
        if !trades.is_empty() {
            out.push(Section { title: "Offers in trade", parts: link_parts("Item", trades) });
        }
        let gifts = self.gift_lines(id, wants);
        if !gifts.is_empty() {
            out.push(Section::lines("Wants as a gift", gifts));
        }
        out
    }

    /// A member's wanted gifts and what one does, as the volume's
    /// `PresentMenu` weighs a gift (`piney_battle::rules::item::GiftRule`).
    fn gift_lines(&self, id: u16, wants: Vec<Piece>) -> Vec<Vec<Piece>> {
        use piney_battle::rules::item::{GIFT_WANTED, GiftRule};
        let f = piney_data::tables::fieldui::of(self.volume);
        let mut lines = Vec::new();
        if !wants.is_empty() {
            lines.push(and_links(wants));
        }
        match GiftRule::of(self.volume) {
            GiftRule::Price if !lines.is_empty() => {
                // Japan's Vols. 1 and 2 have no rates by kind.
                let rate = if self.volume.early() { "" } else { " at their rate for its kind" };
                lines.push(vec![text(format!(
                    "Worth {GIFT_WANTED} to them, the most thanks; any other gift is worth its price{rate}"
                ))]);
            }
            GiftRule::Price => {}
            GiftRule::Weighed if crate::sources::blank_gift_row(f, usize::from(id)) => {
                // A blank entry is category 0, id 0: item code 0.
                let Some(blank) = ItemId::of_code(0) else { return lines };
                lines.push(vec![
                    text("None chosen: their row of the game's table is blank, and the game's check still matches a blank entry, so "),
                    self.item_link(blank),
                    text(format!(" counts as wanted (worth {GIFT_WANTED} unless they carry or wear one)")),
                ]);
            }
            GiftRule::Weighed if !lines.is_empty() => lines.push(vec![text(format!(
                "A wanted gift is worth {GIFT_WANTED} to them unless it is equipment they already carry or wear; any other gift is weighed by its price against their best of its kind"
            ))]),
            GiftRule::Weighed => {}
        }
        lines
    }

    /// The protect gauge, its defences, how a hit fills it and what a
    /// break does (`piney_battle::rules::damage`'s `protect`, `calc_real`).
    fn protect_lines(&self, e: &crate::enemies::Enemy) -> Vec<Vec<Piece>> {
        let Some(p) = e.protect else {
            return vec![vec![text("No protect gauge: it cannot be Protect Broken")]];
        };
        let over = if e.boss { 80 } else { 100 };
        let mut lines = vec![
            format!("Gauge {}: full, its protect breaks (Protect Break)", p.gauge),
            format!("Protect defence: physical {}, magic {}", p.physical, p.magic),
            format!(
                "A hit fills it by the attack (with the skill's) squared over twice the protect defence of its kind, times the hit rate over {over}, at least 1, plus the elements' damage, times the skill's rate: the higher the defence, the more hits it takes"
            ),
        ];
        lines.push(match e.boss {
            true => "Broken, it stays down 300 frames (5 s), then comes back half full; from its second return, three quarters".into(),
            false => "Broken, it stays down 300 frames (5 s), the time for a Data Drain, then comes back half full; a hit that kills it does not break it".into(),
        });
        if e.drained_form {
            lines.push("As the form a Data Drain leaves, its gauge never fills".into());
        }
        lines.into_iter().map(|l| vec![text(l)]).collect()
    }

    /// The Exdefense guards: no damage (so no protect either) from a kind
    /// of attack while the defence against it is not lowered below the
    /// row's. From Mutation on, bit 0x100 turns them off; Japan's Vol. 1
    /// has none.
    fn guard_lines(&self, e: &crate::enemies::Enemy) -> Vec<Vec<Piece>> {
        if e.guards.is_empty() {
            return Vec::new();
        }
        if e.guards_off && self.volume.later() {
            return vec![vec![text("Its guards are turned off")]];
        }
        e.guards
            .iter()
            .map(|g| {
                let (what, held) = g.words();
                vec![text(format!(
                    "Takes no damage from {what}, nor protect, until its {held} is lowered below its own"
                ))]
            })
            .collect()
    }

    /// An added effect of a foe's attacks, as `battle_effects` rolls it on a
    /// physical hit by an attack that costs no SP.
    fn effect_rule(&self, f: items::Effect, v: i16) -> String {
        use items::Effect;
        let c = chance(v);
        match f {
            Effect::Critical => format!("Critical hit {v}: a {c} chance its hit does double damage"),
            Effect::Death => {
                let spared = if self.volume.first() { "" } else { " (never a boss's)" };
                format!("Death {v}: a {c} chance its hit takes at least three quarters of the target's HP{spared}")
            }
            Effect::DrainHp => format!("Life drain {v}: a {c} chance it takes half the damage as HP"),
            Effect::DrainSp => format!("Skill drain {v}: a {c} chance it takes half the damage from the target's SP"),
            Effect::NoDamage => format!(
                "No damage {v}: a hit on it does nothing at a chance of the attacker's own No damage plus 1 in 100 (the game reads the attacker's value); its own {v} is the chance its hit does nothing to a target that has No damage"
            ),
        }
    }

    /// A town PC's trades: where it stands, what it offers and for what,
    /// as `TradeMenu` and `SetTradeItemTown` have it.
    pub fn trader_sections(&self, id: u16) -> Vec<Section> {
        use crate::trades::{Trades, Where};
        let Some(t) = self.trader(id) else { return Vec::new() };
        let walks = "Each visit to a root town draws its walking PCs at random, so it may stand in any town";
        let place = match &t.place {
            Where::Walks { after: None } => {
                vec![vec![text(format!("{walks}: it is one of the fifty they are drawn from"))]]
            }
            Where::Walks { after: Some(n) } => {
                vec![vec![text(format!("{walks}: it joins those they are drawn from once story event {n} is done"))]]
            }
            Where::Pens(towns) => {
                let names: Vec<String> = towns.iter().map(|&w| self.town_name(w)).collect();
                vec![vec![text(format!(
                    "In the Grunty pens of {}, once a Grunty raised there has grown into it",
                    or(&names)
                ))]]
            }
        };
        let mut place = place;
        place.extend(self.story_place_lines(id));
        let mut out = vec![Section::lines("Where", place)];
        match &t.trades {
            Trades::List { offers, rates } => {
                let mut lines: Vec<Vec<Piece>> = Vec::new();
                for (restocks, head) in [(true, "Back on each arrival in a town once traded: "), (false, "Once: ")] {
                    let these: Vec<Piece> =
                        offers.iter().filter(|o| o.restocks == restocks).map(|o| self.item_link(o.item)).collect();
                    if !these.is_empty() {
                        let mut l = vec![text(head)];
                        l.extend(and_links(these));
                        lines.push(l);
                    }
                }
                for o in offers.iter().filter(|o| o.count > 1) {
                    lines.push(vec![self.item_link(o.item), text(format!(" comes {} at a time", o.count))]);
                }
                lines.push(vec![text(
                    "A town may add one piece of equipment to its list on arrival: see Random offers",
                )]);
                out.push(Section::lines("Offers", lines));
                let mut take = vec![vec![text(
                    "It trades when what you offer is worth as much as what you take: each item's price times its count times its rate for the item's kind",
                )]];
                let rated: Vec<String> = (0..14)
                    .filter_map(|k| Some(format!("{} x{}", rate_kind(k)?, f64::from(rates[k]) / 10.0)))
                    .collect();
                take.push(vec![text(rated.join(", "))]);
                take.push(vec![text("Anything else is rated x1")]);
                out.push(Section::lines("Takes in trade", take));
            }
            Trades::Swaps { swaps, open } => {
                let mut lines: Vec<Vec<Piece>> = swaps
                    .iter()
                    .map(|s| {
                        let mut l = vec![self.item_link(s.gives)];
                        if s.count > 1 {
                            l.push(text(format!(" x {}", s.count)));
                        }
                        l.push(text(" for "));
                        let wants: Vec<Piece> =
                            s.wants.iter().flat_map(|&(w, n)| [text(format!("{n} x ")), self.item_link(w)]).collect();
                        for (k, pair) in wants.chunks(2).enumerate() {
                            if k > 0 {
                                l.push(text(" and "));
                            }
                            l.extend(pair.iter().cloned());
                        }
                        l
                    })
                    .collect();
                lines.push(vec![text(match open {
                    true => "Each swap once: offered from the start, gone once made",
                    false => "Never offered: a new game opens its swaps only when the first gives an item",
                })]);
                out.push(Section::lines("Swaps", lines));
            }
        }
        out
    }

    /// The piece a town may add to a walking PC's list
    /// (`piney_battle::rules::restock::set_trade_item_town`), and each
    /// category's ladder with the servers' last rows.
    pub fn random_offer_sections(&self) -> Vec<Section> {
        let rule = [
            "On each arrival in a root town, and on leaving one for a field or dungeon, each list a PC trades from (a walking PC's or a grown Grunty's) has a 1 in 2 chance of a piece of equipment in its last slot, unless its list already has that piece; it stays until traded or replaced",
            "The kind is 1 in 10: the six weapons, head, body, hands or legs",
            "The piece is found from Kite's own: the place of his weapon (for any weapon) or of his armour of that kind in the kind's ladder below, moved one down to two up, 1 in 4 each, and held at the server's last row; none when his own is not among the rows before that one",
            "The server is the one of the town or the field being entered",
            "Each ladder below runs in the game's order; a mark is a row the server can give",
        ];
        let mut out = vec![Section::lines("Random offers", rule.iter().map(|&l| vec![text(l)]).collect())];
        let columns: Vec<String> = piney_data::world::Server::ALL.iter().map(|&s| self.server_symbol(s)).collect();
        let tables = self
            .ladders
            .iter()
            .map(|l| {
                let rows = l
                    .items
                    .iter()
                    .enumerate()
                    .map(|(k, &id)| TableRow {
                        head: vec![self.item_link(id)],
                        marks: l.last.iter().map(|&m| k <= m).collect(),
                    })
                    .collect();
                Part::Table(Table { caption: l.category.name().to_string(), columns: columns.clone(), rows })
            })
            .collect();
        out.push(Section { title: "Ladders", parts: tables });
        out
    }

    /// An area's detail: what it is, its words, its enemies by place, and
    /// a table of treasure for each kind of box or statue.
    pub fn area_sections(&self, a: &Area) -> Vec<Section> {
        let at = &a.code.attrs;
        let mut what = vec![vec![text(match a.story {
            Some(n) => format!("Story area {n}, fixed by the story, on the {}", self.server_name(a.server)),
            None => format!("A generated area on the {}", self.server_name(a.server)),
        })]];
        let elsewhere = self.keywords.stories.iter().find(|s| s.words == Some(a.words) && s.server != Some(a.server));
        if let (None, Some(s)) = (a.story, elsewhere.and_then(|s| Some((s, s.server?)))) {
            what.push(vec![
                text(format!("On the {} these words make story area {}: ", self.server_name(s.1), s.0.code)),
                self.area_link(s.1, a.words),
            ]);
        }
        what.push(vec![text(format!(
            "Battle level {}, {} element, {} by {}",
            a.level,
            a.element.name(),
            crate::keywords::weather_name(a.weather),
            crate::keywords::time_name(a.time)
        ))]);
        let hills = ["3", "5", "8"].get(at.ground as usize).copied().unwrap_or("some");
        let objects = ["most of its", "more of its", "all its"].get(at.object as usize).copied().unwrap_or("its");
        what.push(vec![text(match (a.field, a.story_map) {
            (_, true) => "Its field is the story's own map".to_string(),
            (Some(_), _) => format!("Its field is {}, with {hills} small hills and {objects} scenery", kind(a)),
            (None, _) => "No field: its gate leads into a lake".to_string(),
        })]);
        what.push(vec![text(match (a.dungeon, a.floors, a.lake()) {
            (Dungeon::Story, n, false) => format!("The story's own dungeon, {n} floor{}", plural(n)),
            (Dungeon::Story, n, true) => format!("The story's own dungeon below the lake, {n} floor{}", plural(n)),
            (Dungeon::Random, n, false) => format!("A dungeon of {n} floor{}", plural(n)),
            (Dungeon::Random, n, true) => format!("A dungeon of {n} floor{} below the lake", plural(n)),
        })]);
        if a.code.time_sym {
            what.push(vec![text("Its dungeon ends at a time attack idol")]);
        }
        if let Some(food) = a.foods.field {
            what.push(vec![text("Grunty food in its field: "), self.item_link(food)]);
        }
        if let Some(food) = a.foods.lake {
            what.push(vec![
                text("Grunty food in its lake, in a treasure box's place: "),
                self.item_link(food),
                text(" 30 times in 100"),
            ]);
        }
        what.push(vec![
            text("Grunty food in its dungeon, in a treasure box's place: "),
            self.item_link(a.foods.dungeon),
            text(" 20 times in 100, "),
            self.item_link(ItemId::of_food(crate::sources::GOLDEN_EGG)),
            text(" 10"),
        ]);
        let mut words = vec![vec![text(
            "Where two words set the same thing, the one of higher priority wins; what no word sets the address's own draw decides.",
        )]];
        words.extend(a.words.iter().filter_map(|&id| self.keywords.word(id)).map(|w| {
            let pins: Vec<String> = w.pins.iter().map(|p| p.name()).collect();
            let pins = if pins.is_empty() { "sets nothing".to_string() } else { format!("sets {}", pins.join(", ")) };
            vec![text(format!("{} word {}: {pins} (priority {})", w.slot.letter(), w.text.plain().trim(), w.priority))]
        }));
        let columns: Vec<String> = a.enemies.iter().map(|(p, _)| p.column()).collect();
        let mut foes: Vec<u16> = a.enemies.iter().flat_map(|(_, ids)| ids.iter().copied()).collect();
        foes.sort_by_key(|&id| (self.enemy(id).map_or(0, |e| e.level), id));
        foes.dedup();
        let rows = foes
            .iter()
            .map(|&id| TableRow {
                head: vec![
                    self.enemy_link(id),
                    text(self.enemy(id).map_or(String::new(), |e| format!(" level {}", e.level))),
                ],
                marks: a.enemies.iter().map(|(_, ids)| ids.contains(&id)).collect(),
            })
            .collect();
        let enemies = Section {
            title: "Enemies",
            parts: vec![Part::Table(Table { caption: "Where each enemy appears".into(), columns, rows })],
        };
        let mut treasure = Vec::new();
        for &list in AreaList::of(self.volume) {
            let places: Vec<(Place, &Vec<ItemId>)> =
                a.items.iter().filter(|(l, _, _)| *l == list).map(|(_, p, ids)| (*p, ids)).collect();
            let mut ids: Vec<ItemId> = places.iter().flat_map(|(_, ids)| ids.iter().copied()).collect();
            ids.sort_by_key(|&id| (id.category, self.item(id).map(|i| i.name.plain()).unwrap_or_default()));
            ids.dedup();
            if ids.is_empty() {
                continue;
            }
            let rows = ids
                .iter()
                .map(|&id| TableRow {
                    head: vec![self.item_link(id)],
                    marks: places.iter().map(|(_, got)| got.contains(&id)).collect(),
                })
                .collect();
            let columns = places.iter().map(|(p, _)| p.column()).collect();
            treasure.push(Part::Table(Table { caption: capital(list.name()), columns, rows }));
        }
        let mut out = vec![Section::lines("The area", what)];
        let spring = self.spring_area_lines(a);
        if !spring.is_empty() {
            out.push(Section::lines("Spring of Myst", spring));
        }
        out.extend([Section::lines("Its words", words), enemies, Section { title: "Treasure", parts: treasure }]);
        out
    }
}

/// The kind a trade rate row's rate `k` is for
/// (`piney_battle::rules::item::trade_rate_slot`'s order).
fn rate_kind(k: usize) -> Option<String> {
    Some(match k {
        0..=4 => Category::from_number(10 + k as i32)?.name().to_string(),
        5..=7 => format!("armour of weight class {}", k - 4),
        8..=13 => Category::from_number(k as i32 - 8)?.name().to_string(),
        _ => return None,
    })
}

/// Names joined as a choice: "a, b or c".
pub(crate) fn or(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

/// A chance read as `rand() % 100 <= value`: value + 1 in 100.
fn chance(v: i16) -> String {
    format!("{} in 100", (i32::from(v) + 1).clamp(0, 100))
}

/// How a foe moves and fights, in the world's units and frames.
fn behaviour_lines(b: &crate::enemies::Behaviour) -> Vec<Vec<Piece>> {
    use crate::enemies::Target;
    let whom = match b.target {
        Target::Nearest => "the nearest party member in sight",
        Target::LeastHp => "the party member in sight with the least HP",
        Target::LowestLevel => "the party member in sight of the lowest level",
        Target::First => "the first party member in sight",
    };
    let seconds = f64::from(b.attack_delay) / 60.0;
    [
        format!("Goes for {whom}"),
        format!("Sees {} away; turns back {} from where it appeared, to within {}", b.sight, b.leash, b.home),
        format!("Top speed {} a frame", b.speed),
        format!("Waits {} frames ({seconds:.1} s) between attacks, and 8 more for each enemy fighting", b.attack_delay),
    ]
    .into_iter()
    .map(|l| vec![text(l)])
    .collect()
}

/// An area's kind of field with its article: "an ice field".
fn kind(a: &Area) -> String {
    let name = FieldKind::of(a.code.attrs.field_type).map_or("field", FieldKind::name);
    match name {
        "cactus land" | "red badlands" => name.into(),
        _ if name.starts_with(['a', 'e', 'i', 'o', 'u']) => format!("an {name}"),
        _ => format!("a {name}"),
    }
}

fn plural(n: u32) -> &'static str {
    if n == 1 { "" } else { "s" }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_read_as_words() {
        let f = |p: &[Place]| places_text(p);
        assert_eq!(f(&[Place::Field]), "the field");
        assert_eq!(f(&[Place::Field, Place::Floor(0), Place::Floor(1), Place::Floor(2)]), "the field and floors 1-3");
        assert_eq!(f(&[Place::Floor(3)]), "floor 4");
        assert_eq!(f(&[Place::Lake, Place::Floor(0)]), "the lake and floor 1");
        assert_eq!(f(&[Place::Floor(0), Place::Floor(2), Place::Floor(3)]), "floors 1, 3-4");
        assert_eq!(and(&["a".into(), "b".into(), "c".into()]), "a, b and c");
    }
}
