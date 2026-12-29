//! The Recent tab: what happened in play, from the game's journal
//! (piney-events' `recent.jsonl`, read with a `Tail` on the window's
//! timer, so it moves while the game runs). Where the party is (or was
//! last) on top, then the volume's entries newest first, each a row in the
//! Settings page's look whose name links to its row in the reference: a
//! foe to Enemies, an item to Items, an area to Keywords with the place
//! the party is in lit in its tables.

use std::time::{SystemTime, UNIX_EPOCH};

use piney_codex::items::{Category, ItemId};
use piney_codex::keywords::Place as Spot;
use piney_codex::{Codex, Link, Piece};
use piney_data::volume::Volume;
use piney_data::world::Server;
use piney_events::journal::{Entry, Tail};
use piney_events::{Event, Floor, Foe, Item, Place, Source};

/// Entries shown at first, and how many more each Show more adds.
pub const PAGE: usize = 30;

/// An area's address on a server.
pub type Address = (Server, [i32; 3]);

/// A place in an area: its address and where in it.
pub type At = (Address, Spot);

/// The tab's state: the journal read so far, and its rows for the volume
/// shown, made again when either changes.
pub struct Recent {
    pub tail: Option<Tail>,
    /// Rows shown of the volume's.
    pub shown: usize,
    /// The volume the rows are of, newest first, and where the party is.
    made: Option<Volume>,
    pub lines: Vec<Line>,
    pub here: Option<Here>,
}

impl Default for Recent {
    fn default() -> Recent {
        Recent { tail: None, shown: PAGE, made: None, lines: Vec::new(), here: None }
    }
}

/// A row of the tab: what happened, its links, and when.
pub struct Line {
    pub pieces: Vec<Piece>,
    /// What the row as a whole opens (its subject's row).
    pub link: Option<Link>,
    /// The place in the area an Entered or a floor's row is about.
    pub spot: Option<At>,
    /// Where it happened (the area and floor, or the town), for the row's
    /// second line; empty for a row that says its place itself.
    pub sub: String,
    /// A play's start, drawn as a heading over its rows.
    pub start: bool,
    /// Seconds since 1970.
    pub time: u64,
}

/// Where the party is, as the newest Entered (and floor) say.
pub struct Here {
    pub title: String,
    /// The place's line under the title.
    pub sub: String,
    pub spot: Option<At>,
    pub time: u64,
}

impl Recent {
    /// The newest volume written about.
    pub fn newest_volume(&self) -> Option<Volume> {
        self.tail.as_ref()?.entries().back().map(|e| e.volume)
    }

    /// The journal read on; true when anything changed (the rows made
    /// again for the volume shown).
    pub fn poll(&mut self, c: Option<&Codex>) -> bool {
        let read = self.tail.as_mut().is_some_and(Tail::poll);
        if read {
            self.made = None;
        }
        self.remake(c) || read
    }

    /// The rows made for `c`'s volume, unless they are; true when made.
    pub fn remake(&mut self, c: Option<&Codex>) -> bool {
        let Some(c) = c.filter(|c| self.made != Some(c.volume)) else { return false };
        let entries: Vec<&Entry> =
            self.tail.iter().flat_map(|t| t.entries()).filter(|e| e.volume == c.volume).collect();
        self.lines = lines(c, &entries);
        self.here = here(c, &entries);
        self.made = Some(c.volume);
        true
    }
}

/// An item's id as the codex has it.
pub fn item_id(i: Item) -> Option<ItemId> {
    Some(ItemId { category: Category::from_number(i32::from(i.category))?, id: i.id })
}

/// A foe's row in the codex's list (an enemy's index is its row; the
/// bosses come after).
pub fn foe_index(c: &Codex, f: Foe) -> Option<u16> {
    match f {
        Foe::Enemy(r) => c.enemy(r).filter(|e| !e.boss).map(|e| e.index),
        Foe::Boss(r) => c.enemies.iter().find(|e| e.boss && e.row == r).map(|e| e.index),
    }
}

fn text(s: impl Into<String>) -> Piece {
    Piece::Text(s.into())
}

fn foe(c: &Codex, f: Foe) -> Piece {
    match foe_index(c, f) {
        Some(i) => c.enemy_link(i),
        None => text("a foe"),
    }
}

fn item(c: &Codex, i: Item) -> Piece {
    item_id(i).map_or_else(|| text("an item"), |id| c.item_link(id))
}

fn member(c: &Codex, m: u8) -> Piece {
    Piece::Link(Link::Member(u16::from(m)), c.member_name(u16::from(m)))
}

/// The link a piece is, if it is one.
fn link_of(p: &Piece) -> Option<Link> {
    match p {
        Piece::Link(l, _) => Some(*l),
        Piece::Text(_) => None,
    }
}

/// A place's address, where it has one: an area's, or a story area's
/// that the keywords list.
fn address(c: &Codex, p: Place) -> Option<Address> {
    match p {
        Place::Area { server, words, .. } => Some((server, words)),
        Place::Story(n) => {
            let s = c.keywords.stories.iter().find(|s| s.code == i32::from(n))?;
            Some((s.server?, s.words?))
        }
        Place::Town(_) => None,
    }
}

/// A place by name: an area's link, a town's name, a story place's number.
fn place(c: &Codex, p: Place) -> Piece {
    match (p, address(c, p)) {
        (Place::Town(t), _) => text(c.town_name(t)),
        (_, Some((server, words))) => c.area_link(server, words),
        (Place::Story(n), None) | (Place::Area { story: Some(n), .. }, None) => text(format!("story area {n}")),
        (Place::Area { .. }, None) => text("an area"),
    }
}

/// The codex's place in an area for a floor (None: its field), and how
/// a player says it. `lake`: the area's field is a lake (type 4), whose
/// dungeon 0 is the lake itself.
fn spot(lake: bool, floor: Option<Floor>) -> (Spot, String) {
    let s = match floor {
        None => Spot::Field,
        Some(f) if lake && f.dungeon == 0 => Spot::Lake,
        Some(f) => Spot::Floor(f.floor),
    };
    let said = match s {
        Spot::Field => "the field".to_string(),
        Spot::Lake => "the lake".to_string(),
        Spot::Floor(n) => format!("floor {}", n + 1),
    };
    (s, said)
}

/// Whether an area's field is a lake, each area made once.
struct Lakes<'a> {
    c: &'a Codex,
    known: std::collections::HashMap<Address, bool>,
}

impl Lakes<'_> {
    fn of(&mut self, a: Option<Address>) -> bool {
        let Some(a) = a else { return false };
        let c = self.c;
        *self.known.entry(a).or_insert_with(|| c.keywords.area(a.0, a.1).is_some_and(|x| x.lake()))
    }
}

/// How long ago `time` (seconds since 1970) was.
pub fn ago(time: u64) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let s = now.saturating_sub(time);
    match s {
        0..60 => "just now".into(),
        60..120 => "a minute ago".into(),
        120..3600 => format!("{} minutes ago", s / 60),
        3600..7200 => "an hour ago".into(),
        7200..86_400 => format!("{} hours ago", s / 3600),
        86_400..172_800 => "yesterday".into(),
        _ => format!("{} days ago", s / 86_400),
    }
}

/// What an event says, in a player's words, with its links; and the place
/// in the area it is about (`area` the one it happened in).
fn say(c: &Codex, lakes: &mut Lakes<'_>, e: &Event, area: Option<Place>) -> Option<(Vec<Piece>, Option<At>)> {
    let from = |s: Source| match s {
        Source::Chest => " from a treasure box",
        Source::TrappedChest => " from a trapped box",
        Source::Idol => " from a Gott statue",
        Source::TimeStatue => " from a Zeit statue",
        Source::Spring => " from a Spring of Myst",
        Source::Shop => " at a shop",
        Source::Drop => " from a broken object",
        Source::Trade => " in a trade",
        Source::Gift => " from a Grunty",
        Source::Drain => " from Data Drain",
        Source::Event => " in the story",
    };
    let mut at = None;
    let pieces = match e {
        Event::VolumeStarted { volume } => vec![text(format!("Played {}", volume.name()))],
        Event::Entered { place: p @ Place::Town(_), .. } => vec![text("Arrived in "), place(c, *p)],
        Event::Entered { place: p, floor } => {
            let a = address(c, *p);
            let (s, said) = spot(lakes.of(a), *floor);
            at = a.map(|a| (a, s));
            // Between an area's field and its dungeon the area stays.
            let verb = match (area == Some(*p), floor) {
                (false, None) => return Some((vec![text("Entered "), place(c, *p)], at)),
                (false, Some(_)) => "Entered",
                (true, None) => "Went out to",
                (true, Some(_)) => "Went down to",
            };
            vec![text(format!("{verb} {said} of ")), place(c, *p)]
        }
        Event::FloorChanged { floor } => {
            let a = area.and_then(|p| address(c, p));
            let (s, said) = spot(lakes.of(a), Some(*floor));
            at = a.map(|a| (a, s));
            let mut v = vec![text(format!("Went to {said}"))];
            if let Some(p) = area {
                v.extend([text(" of "), place(c, p)]);
            }
            v
        }
        Event::Fought { foe: f } => vec![text("Fought "), foe(c, *f)],
        Event::Defeated { foe: f } => vec![text("Beat "), foe(c, *f)],
        Event::ProtectBroken { foe: f } => vec![text("Broke the protect of "), foe(c, *f)],
        Event::Drained { foe: f, got } => {
            let mut v = vec![text("Data Drained "), foe(c, *f)];
            for (k, i) in got.iter().enumerate() {
                v.push(text(if k == 0 { " for " } else { " and " }));
                v.push(item(c, *i));
            }
            v
        }
        Event::GotItem { item: i, n, from: s } => {
            let mut v = vec![text("Got "), item(c, *i)];
            if *n > 1 {
                v.push(text(format!(" x{n}")));
            }
            v.push(text(from(*s)));
            v
        }
        Event::Sold { item: i, n, gold, .. } => {
            let many = if *n > 1 { format!(" x{n}") } else { String::new() };
            vec![text("Sold "), item(c, *i), text(format!("{many} for {gold} GP"))]
        }
        Event::Gave { member: m, item: i } => vec![text("Gave "), item(c, *i), text(" to "), member(c, *m)],
        Event::LearnedSkill { member: 0, skill } => vec![text("Learned "), c.skill_link(*skill)],
        Event::LearnedSkill { member: m, skill } => vec![member(c, *m), text(" learned "), c.skill_link(*skill)],
        Event::LevelUp { member: 0, level } => vec![text(format!("Reached level {level}"))],
        Event::LevelUp { member: m, level } => vec![member(c, *m), text(format!(" reached level {level}"))],
        Event::MemberFell { member: m, by } => {
            let mut v = if *m == 0 { vec![text("Fell")] } else { vec![member(c, *m), text(" fell")] };
            if let Some(f) = by {
                v.extend([text(" to "), foe(c, *f)]);
            }
            v
        }
        Event::MemberRevived { member: 0 } => vec![text("Was revived")],
        Event::MemberRevived { member: m } => vec![member(c, *m), text(" was revived")],
        Event::Saved { .. } => vec![text("Saved the game")],
        _ => return None,
    };
    Some((pieces, at))
}

/// A volume's rows, newest first, from its entries (oldest first).
pub fn lines(c: &Codex, entries: &[&Entry]) -> Vec<Line> {
    let mut lakes = Lakes { c, known: Default::default() };
    // The area each entry happened in, for a floor's line, and its words.
    let mut area = None;
    let mut where_ = String::new();
    let mut out = Vec::with_capacity(entries.len());
    for e in entries {
        let said = say(c, &mut lakes, &e.event, area);
        match e.event {
            Event::Entered { place, .. } => area = Some(place),
            // A new play starts nowhere.
            Event::VolumeStarted { .. } => area = None,
            _ => {}
        }
        let Some((pieces, at)) = said else { continue };
        let start = matches!(e.event, Event::VolumeStarted { .. });
        let placed = match e.event {
            Event::Entered { place: p, floor } => Some((p, floor)),
            Event::FloorChanged { floor } => area.map(|p| (p, Some(floor))),
            _ => None,
        };
        if let Some((p, floor)) = placed {
            where_ = piney_codex::plain(&[place(c, p)]);
            if floor.is_some() {
                let (_, said) = spot(lakes.of(address(c, p)), floor);
                where_ = format!("{where_}, {said}");
            }
        } else if start {
            where_.clear();
        }
        // A row opens its subject: the foe, the item, the area.
        let link = pieces.iter().find_map(link_of).filter(|_| !start);
        let line = Line { pieces, link, spot: at, sub: where_.clone(), start, time: e.time };
        out.push((line, placed.is_some()));
    }
    // Newest first, each play's heading over its rows: the plays in
    // turn from the last, each its start then its rows from the newest.
    let mut plays: Vec<Vec<(Line, bool)>> = vec![Vec::new()];
    for l in out {
        if l.0.start {
            plays.push(Vec::new());
        }
        if let Some(p) = plays.last_mut() {
            p.push(l);
        }
    }
    let rows = plays.into_iter().rev().flat_map(|mut p| {
        let start = p.first().is_some_and(|l| l.0.start).then(|| p.remove(0));
        start.into_iter().chain(p.into_iter().rev())
    });
    // A row says where it happened only where the row over it was
    // elsewhere; a play's heading and a row that names its place, never.
    let mut above: Option<String> = None;
    rows.map(|(mut l, placed)| {
        let here = std::mem::take(&mut l.sub);
        if !l.start && !placed && above.as_ref() != Some(&here) {
            l.sub.clone_from(&here);
        }
        above = (!l.start).then_some(here);
        l
    })
    .collect()
}

/// Where the newest Entered and the floors after it put the party.
pub fn here(c: &Codex, entries: &[&Entry]) -> Option<Here> {
    let at = entries.iter().rposition(|e| matches!(e.event, Event::Entered { .. }))?;
    let Event::Entered { place: p, floor } = entries[at].event else { return None };
    let (floor, time) = entries[at..].iter().fold((floor, entries[at].time), |(f, t), e| match e.event {
        Event::FloorChanged { floor } => (Some(floor), e.time),
        _ => (f, t),
    });
    let area = address(c, p);
    let (title, sub, spot) = match p {
        Place::Town(t) => (c.town_name(t), "A Root Town".to_string(), None),
        _ => {
            let lake = Lakes { c, known: Default::default() }.of(area);
            let (s, said) = spot(lake, floor);
            let name = area.map_or_else(
                || piney_codex::plain(&[place(c, p)]),
                |(sv, w)| format!("{} {}", c.server_symbol(sv), c.address(w)),
            );
            let story = match p {
                Place::Area { story: Some(n), .. } | Place::Story(n) => format!("story area {n}, "),
                _ => String::new(),
            };
            let server = area.map_or_else(String::new, |(sv, _)| format!(" on the {}", c.server_name(sv)));
            (name, capital(&format!("{story}{said}{server}")), area.map(|a| (a, s)))
        }
    };
    Some(Here { title, sub, spot, time })
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use piney_events::Frame;

    fn entry(event: Event, time: u64) -> Entry {
        Entry { volume: Volume::Inf, at: Frame(time), time, event }
    }

    /// The rows read in a player's words, newest first, each opening its
    /// subject: a foe its Enemies row, an item its Items row; a floor's
    /// row names the area it is in, moves between an area's field and its
    /// dungeon say so, and the party is placed where the last one left it.
    #[test]
    fn rows_say_and_link() {
        if !piney_data::store::work_tables(Volume::Inf).join("battle.bin").is_file() {
            return;
        }
        let c = Codex::of(Volume::Inf);
        let (code, server, words) = c
            .keywords
            .stories
            .iter()
            .filter_map(|s| Some((s.code, s.server?, s.words?)))
            .find(|&(_, sv, w)| c.keywords.area(sv, w).is_some_and(|a| !a.lake() && a.floors >= 2))
            .unwrap();
        let area = Place::Area { server, words, story: Some(code as u16) };
        let potion = Item { category: 10, id: 0 };
        let floor = |n| Some(Floor { dungeon: 0, floor: n });
        let all = [
            entry(Event::VolumeStarted { volume: Volume::Inf }, 1),
            entry(Event::Entered { place: area, floor: None }, 2),
            entry(Event::Fought { foe: Foe::Enemy(1) }, 3),
            entry(Event::GotItem { item: potion, n: 2, from: Source::Chest }, 4),
            entry(Event::Entered { place: area, floor: floor(0) }, 5),
            entry(Event::FloorChanged { floor: Floor { dungeon: 0, floor: 1 } }, 6),
        ];
        let refs: Vec<&Entry> = all.iter().collect();
        let rows = lines(&c, &refs);
        assert_eq!(rows.len(), 6);
        // The play's heading over its rows, then the newest first.
        assert!(rows[0].start && rows[0].link.is_none());
        let rows = &rows[1..];
        let said: Vec<String> = rows.iter().map(|l| piney_codex::plain(&l.pieces)).collect();
        assert!(said[0].starts_with("Went to floor 2 of "), "{}", said[0]);
        assert!(said[1].starts_with("Went down to floor 1 of "), "{}", said[1]);
        assert_eq!(rows[0].link, Some(Link::Area(server, words)));
        assert!(said[2].starts_with("Got ") && said[2].ends_with(" x2 from a treasure box"), "{}", said[2]);
        assert_eq!(rows[2].link, Some(Link::Item(item_id(potion).unwrap())));
        // Where it happened: said once over the rows of one place.
        assert!(!rows[2].sub.is_empty() && rows[3].sub.is_empty());
        assert_eq!(rows[3].link, Some(Link::Enemy(1)));
        assert!(said[4].starts_with("Entered ") && rows[4].sub.is_empty(), "{}", said[4]);
        assert_eq!(rows[0].spot, Some(((server, words), Spot::Floor(1))));
        assert_eq!(rows[4].spot, Some(((server, words), Spot::Field)));
        let h = here(&c, &refs).unwrap();
        assert_eq!(h.spot, rows[0].spot);
        assert_eq!(h.time, 6);
        // A new play entering the same area enters it.
        let again = [
            entry(Event::VolumeStarted { volume: Volume::Inf }, 7),
            entry(Event::Entered { place: area, floor: floor(0) }, 8),
        ];
        let refs: Vec<&Entry> = all.iter().chain(&again).collect();
        let said = piney_codex::plain(&lines(&c, &refs)[1].pieces);
        assert!(said.starts_with("Entered floor 1 of "), "{said}");
    }

    /// A boss is found by its `bossTbl` row among the codex's bosses.
    #[test]
    fn bosses_by_their_row() {
        if !piney_data::store::work_tables(Volume::Inf).join("battle.bin").is_file() {
            return;
        }
        let c = Codex::of(Volume::Inf);
        let b = c.enemies.iter().find(|e| e.boss).unwrap();
        assert_eq!(foe_index(&c, Foe::Boss(b.row)), Some(b.index));
        assert_eq!(foe_index(&c, Foe::Enemy(3)), Some(3));
    }
}
