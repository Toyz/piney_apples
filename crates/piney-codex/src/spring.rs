//! The Spring of Myst (`FountainMenu3`'s answer, `piney_battle::spring`)
//! for players: which lakes it stands in, what each kind of lake does to a
//! piece thrown in, and what it knows on each server below and from area
//! level 4. A lake's kind is its `bgnum` (`WORLD_MAN::GetBG`), the
//! area's weather row: field type 4 holds it below 4
//! (`piney_data::area::clamp_weather`), so a lake is 0-3.

use piney_battle::spring::{self as rule, Answer};
use piney_data::tables::fieldui::FieldUi;
use piney_data::world::Server;

use crate::describe::{and, or, text};
use crate::items::{Category, ItemId};
use crate::keywords::{Place, time_name, weather_name};
use crate::sources::Source;
use crate::{Codex, Piece};

/// The `bgnum`s a lake can have (field type 4's weather rows).
pub const LAKES: [i32; 4] = [0, 1, 2, 3];

/// Where an area's spring stands, and its lake's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spring {
    pub place: Place,
    pub bgnum: i32,
}

/// The two halves of `f_limitTbl` the spring reads by the area level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Level {
    /// Area levels 1-3.
    Low,
    /// From area level 4 ([`rule::HIGH_LEVEL`]).
    High,
}

impl Level {
    pub const ALL: [Level; 2] = [Level::Low, Level::High];

    pub fn of(area_level: i32) -> Level {
        if area_level >= rule::HIGH_LEVEL { Level::High } else { Level::Low }
    }

    /// An area level of the half, as the rule takes one.
    pub fn area_level(self) -> i32 {
        match self {
            Level::Low => 1,
            Level::High => rule::HIGH_LEVEL,
        }
    }

    pub fn words(self) -> String {
        match self {
            Level::Low => format!("below area level {}", rule::HIGH_LEVEL),
            Level::High => format!("from area level {}", rule::HIGH_LEVEL),
        }
    }
}

/// What the spring gives for a piece thrown in on `server` at `level` by a
/// lake of `bgnum`, Neither answered.
pub fn answer(f: &FieldUi, server: Server, level: Level, bgnum: i32, id: ItemId) -> Answer {
    let code = (i32::from(id.category.number()) << 16) | i32::from(id.id);
    rule::answer(f.fe_tbl, f.f_limit, server as i32, level.area_level(), bgnum, code)
}

/// Whether a piece can be thrown in at all (`FountainMenu2` lists the
/// bag's categories 0-9).
pub fn throwable(id: ItemId) -> bool {
    matches!(id.category, Category::Weapon(_) | Category::Armour(_))
}

/// How many rows of `category`'s ladder the spring knows on `server` at
/// `level`: rows 0 to this less one are known, and this row is the
/// furthest it gives back (the answer is held at it).
pub fn limit(f: &FieldUi, server: Server, level: Level, category: Category) -> usize {
    let cat = i32::from(category.number());
    usize::try_from(rule::limit(f.f_limit, server as i32, level.area_level(), cat)).unwrap_or(0)
}

/// The Golden and Silver Axes.
pub fn axes() -> [ItemId; 2] {
    [rule::GOLDEN_AXE, rule::SILVER_AXE].map(|c| ItemId::of_code(c).expect("the axes are Heavy Axes"))
}

/// A move along a ladder in words.
fn step_words(step: i32) -> &'static str {
    match step {
        2.. => "two places up",
        1 => "one place up",
        0 => "where it was",
        _ => "one place down",
    }
}

impl Codex {
    /// A kind of lake as its sky reads (field type 4's weather and time
    /// for the row, `piney_data::field::skies`).
    pub fn lake_name(&self, bgnum: i32) -> String {
        let skies = piney_data::field::skies(4);
        let b = bgnum.max(0) as u32;
        format!("{} by {}", weather_name(skies.weather(b)), time_name(skies.time(b)))
    }

    /// The kinds of lake that move a piece of `category` by `step`, in
    /// words: "fine by day or cloudy by day (bgnum 0 or 3)".
    fn lakes_moving(&self, category: Category, step: i32) -> String {
        let cat = i32::from(category.number());
        let bgs: Vec<i32> = LAKES.into_iter().filter(|&b| rule::step(cat, b) == step).collect();
        let names: Vec<String> = bgs.iter().map(|&b| self.lake_name(b)).collect();
        let nums: Vec<String> = bgs.iter().map(i32::to_string).collect();
        format!("{} (bgnum {})", or(&names), or(&nums))
    }

    /// Servers and level halves as words: "on every server at any area
    /// level", "on the Δ server from area level 4 and the Θ server at any".
    fn where_known(&self, at: &[(Server, Level)]) -> String {
        if at.len() == self.servers().len() * Level::ALL.len() {
            return "on every server at any area level".into();
        }
        let parts: Vec<String> = self
            .servers()
            .into_iter()
            .filter_map(|s| {
                let levels: Vec<Level> = at.iter().filter(|(x, _)| *x == s).map(|&(_, l)| l).collect();
                let when = match levels[..] {
                    [] => return None,
                    [l] => l.words(),
                    _ => "at any area level".into(),
                };
                Some(format!("the {} {when}", self.server_name(s)))
            })
            .collect();
        format!("on {}", and(&parts))
    }

    /// What the Spring of Myst does with a piece thrown in: where it
    /// knows it and what each kind of lake gives back for it (as links),
    /// or that it comes back with both axes. Nothing for what cannot be
    /// thrown in.
    pub fn spring_lines(&self, id: ItemId) -> Vec<Vec<Piece>> {
        if !throwable(id) {
            return Vec::new();
        }
        let f = piney_data::tables::fieldui::of(self.volume);
        let [gold, silver] = axes().map(|a| self.item_link(a));
        let every = self.servers().into_iter().flat_map(|s| Level::ALL.map(|l| (s, l)));
        let at: Vec<(Server, Level)> = every.filter(|&(s, l)| answer(f, s, l, 0, id) != Answer::BothAxes).collect();
        if at.is_empty() {
            return vec![vec![
                text("The Spring of Myst does not know it: thrown in, it comes back with both axes, "),
                gold,
                text(" and "),
                silver,
            ]];
        }
        let mut out = vec![vec![text(format!("The Spring of Myst knows it {}", self.where_known(&at)))]];
        let cat = i32::from(id.category.number());
        let mut steps: Vec<i32> = LAKES.map(|b| rule::step(cat, b)).to_vec();
        steps.sort_by_key(|&s| std::cmp::Reverse(s));
        steps.dedup();
        for step in steps {
            let bg = LAKES.into_iter().find(|&b| rule::step(cat, b) == step).unwrap_or(0);
            // The result by server and level: the same but where held.
            let mut given: Vec<(ItemId, Vec<(Server, Level)>)> = Vec::new();
            for &(s, l) in &at {
                let Answer::Moved { item, .. } = answer(f, s, l, bg, id) else { continue };
                let Some(item) = ItemId::of_code(item) else { continue };
                match given.iter_mut().find(|(i, _)| *i == item) {
                    Some((_, w)) => w.push((s, l)),
                    None => given.push((item, vec![(s, l)])),
                }
            }
            let mut line = vec![text(format!(
                "At a lake {}, answered Neither, it comes back {}: ",
                self.lakes_moving(id.category, step),
                step_words(step)
            ))];
            let n = given.len();
            for (k, (item, w)) in given.into_iter().enumerate() {
                if k > 0 {
                    line.push(text(if k + 1 == n { " or " } else { ", " }));
                }
                line.push(self.item_link(item));
                if n > 1 {
                    line.push(text(format!(" ({})", self.where_known(&w))));
                }
            }
            out.push(line);
        }
        if at.len() < self.servers().len() * Level::ALL.len() {
            out.push(vec![text("Elsewhere it comes back with both axes, "), gold, text(" and "), silver]);
        }
        out
    }

    /// An area's Spring of Myst: its lake's kind, what that does to a
    /// weapon and to armour, and how much of each ladder it knows here.
    pub fn spring_area_lines(&self, a: &crate::keywords::Area) -> Vec<Vec<Piece>> {
        let Some(sp) = a.spring else { return Vec::new() };
        let f = piney_data::tables::fieldui::of(self.volume);
        let at = a.code.attrs.area_level;
        let level = Level::of(at);
        let mut out = vec![
            vec![text(format!(
                "The Spring of Myst stands in the {}: a lake {} (bgnum {})",
                sp.place.name(),
                self.lake_name(sp.bgnum),
                sp.bgnum
            ))],
            vec![text(format!(
                "Throw in a weapon it knows and answer Neither: it comes back {} its ladder; a piece of armour comes back {} (held at the ladder's first, and at the last it gives here)",
                step_words(rule::step(0, sp.bgnum)),
                step_words(rule::step(6, sp.bgnum))
            ))],
            vec![text(format!(
                "On the {} at area level {at} ({}) it knows, of each ladder:",
                self.server_name(a.server),
                level.words()
            ))],
        ];
        for (cat, ladder) in
            Category::ALL.into_iter().zip(f.fe_tbl.iter()).filter(|(c, _)| throwable(ItemId { category: *c, id: 0 }))
        {
            let n = limit(f, a.server, level, cat);
            let link = |row: usize| {
                let id = ladder.get(row).and_then(|&i| u16::try_from(i).ok());
                id.map(|id| self.item_link(ItemId { category: cat, id }))
            };
            let mut line = vec![text(format!("{}: ", cat.name()))];
            match (link(0), n.checked_sub(1).and_then(link), link(n)) {
                (Some(first), Some(last), Some(up_to)) if n > 0 => {
                    line.extend([text(format!("the first {n}, ")), first, text(" to "), last]);
                    line.extend([text(", and gives back up to "), up_to]);
                }
                _ => line.push(text("nothing")),
            }
            out.push(line);
        }
        let [gold, silver] = axes().map(|x| self.item_link(x));
        out.push(vec![
            text("Anything else thrown in comes back with both axes, "),
            gold.clone(),
            text(" and "),
            silver.clone(),
            text("; answer "),
            gold,
            text(" or "),
            silver,
            text(" to its question instead and that axe is all it gives"),
        ]);
        out
    }

    /// The spring among an item's sources: the pieces it gives this one
    /// back for, by kind of lake; or, for an axe, how it gives that.
    pub(crate) fn spring_source_lines(&self, id: ItemId) -> Vec<Vec<Piece>> {
        let mut by_step: Vec<(i8, Vec<ItemId>)> = Vec::new();
        let mut axe = false;
        for s in self.sources(id) {
            match s {
                Source::Spring { thrown, step } => match by_step.iter_mut().find(|(x, _)| x == step) {
                    Some((_, v)) => v.push(*thrown),
                    None => by_step.push((*step, vec![*thrown])),
                },
                Source::SpringAxe => axe = true,
                _ => {}
            }
        }
        by_step.sort_by_key(|&(s, _)| std::cmp::Reverse(s));
        let mut out: Vec<Vec<Piece>> = by_step
            .into_iter()
            .map(|(step, thrown)| {
                let mut line = vec![text("The Spring of Myst gives it back for ")];
                let n = thrown.len();
                for (k, t) in thrown.into_iter().enumerate() {
                    if k > 0 {
                        line.push(text(if k + 1 == n { " or " } else { ", " }));
                    }
                    line.push(self.item_link(t));
                }
                line.push(text(format!(" at a lake {}", self.lakes_moving(id.category, i32::from(step)))));
                line
            })
            .collect();
        if axe {
            let name = self.item(id).map_or_else(String::new, |i| i.name.plain());
            let other = axes().into_iter().find(|&a| a != id).map(|a| self.item_link(a));
            let mut line = vec![text(format!(
                "The Spring of Myst gives it for any piece thrown in when you answer {name} to its question; or with "
            ))];
            line.extend(other);
            line.push(text(" for a piece it does not know, which comes back too"));
            out.push(line);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::Job;
    use crate::keywords::Slot;
    use crate::test_volumes;

    /// Every lake on every volume is of kind 0-3, at the place whose
    /// dungeon is a lake type; the story's lakes are field type 4's story
    /// areas, all of kind 0 (`eventAreaInfo`'s weather).
    #[test]
    fn lakes_and_their_kinds() {
        for v in test_volumes() {
            let c = Codex::of(v);
            let k = &c.keywords;
            let ids = |slot| k.words.iter().filter(move |w| w.slot == slot).map(|w| w.id);
            let (mut lakes, mut areas) = (0, 0);
            for a in ids(Slot::A).step_by(3) {
                for b in ids(Slot::B).step_by(5) {
                    for w in ids(Slot::C).step_by(11) {
                        let Some(area) = k.area(Server::Delta, [a, b, w]) else { continue };
                        areas += 1;
                        let four = area.code.attrs.field_type == 4;
                        assert_eq!(area.spring.is_some(), four, "{v:?} {:?}", area.words);
                        if let Some(sp) = area.spring {
                            assert!(LAKES.contains(&sp.bgnum), "{v:?} {:?}", area.words);
                            assert_eq!(sp.place, Place::Lake);
                            assert!(!c.spring_area_lines(&area).is_empty());
                            lakes += 1;
                        }
                    }
                }
            }
            assert!(lakes > 0 && lakes < areas, "{v:?}: {lakes} of {areas}");
            let story: Vec<i32> = k.stories.iter().map(|s| s.code).filter(|&n| k.story_lake(n)).collect();
            assert!(story.len() >= 5, "{v:?} {story:?}");
            for n in story {
                if let Some(a) = k.story_area(n) {
                    assert_eq!(a.spring.map(|s| s.bgnum), Some(0), "{v:?} {n}");
                }
            }
        }
    }

    /// An item's spring lines link what the rule gives back, and the
    /// sources hold the same the other way; a piece past every limit
    /// brings both axes; the axes say how they are got.
    #[test]
    fn items_at_the_spring() {
        for v in test_volumes() {
            let c = Codex::of(v);
            let f = piney_data::tables::fieldui::of(v);
            let blade = ItemId { category: Category::Weapon(Job::TwinBlade), id: f.fe_tbl[0][0] as u16 };
            let Answer::Moved { item, step: 2, .. } = answer(f, Server::Delta, Level::Low, 0, blade) else {
                panic!("{v:?}: the first Twin Blade is known")
            };
            let up = ItemId::of_code(item).unwrap();
            let lines = c.spring_lines(blade);
            let links = |id: ItemId| {
                lines.iter().flatten().any(|p| matches!(p, Piece::Link(crate::Link::Item(x), _) if *x == id))
            };
            assert!(links(up), "{v:?}");
            assert!(c.sources(up).iter().any(|s| matches!(s, Source::Spring { thrown, step: 2 } if *thrown == blade)));
            let most = Server::ALL.into_iter().flat_map(|s| Level::ALL.map(|l| limit(f, s, l, blade.category))).max();
            let past = f.fe_tbl[0].get(most.unwrap()).filter(|&&i| i > 0 && !f.fe_tbl[0][..most.unwrap()].contains(&i));
            if let Some(&id) = past {
                let past = ItemId { category: blade.category, id: id as u16 };
                assert!(plain_lines(&c.spring_lines(past)).contains("does not know it"), "{v:?}");
            }
            let potion = ItemId { category: Category::ALL[10], id: 0 };
            assert!(c.spring_lines(potion).is_empty());
            for axe in axes() {
                assert!(c.sources(axe).contains(&Source::SpringAxe), "{v:?}");
                assert!(!c.spring_source_lines(axe).is_empty());
            }
        }
    }

    fn plain_lines(lines: &[Vec<Piece>]) -> String {
        lines.iter().map(|l| crate::plain(l)).collect::<Vec<_>>().join("\n")
    }
}
