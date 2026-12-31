//! The Spring of Myst (`FountainMenu3`'s answer, `piney_battle::rules::spring`)
//! for players: where it stands, what it does to a piece thrown in under
//! each sky, and what it knows on each server below and from area level 4.
//! It stands in every lake: the one field type 4 has in place of a field,
//! and the one in a field of the types `WORLD::Generate` gives one. The sky
//! is the area's `bgnum` (`WORLD_MAN::GetBG`), its weather row after
//! `piney_data::area::clamp_weather`.

use piney_battle::rules::spring::{self as rule, Answer};
use piney_data::tables::fieldui::FieldUi;
use piney_data::world::Server;

use crate::describe::{and, or, text};
use crate::items::{Category, ItemId};
use crate::keywords::{Place, time_name, weather_name};
use crate::sources::Source;
use crate::{Codex, Piece};

/// The `bgnum`s an area with a spring can have: 0-3 any, 4-7 (rain and
/// storm) the fields of types 8 to 10 alone.
pub const SKIES: [i32; 8] = [0, 1, 2, 3, 4, 5, 6, 7];

/// Where an area's spring stands, and the sky over it.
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

/// What the spring gives for a piece thrown in on `server` at `level` under
/// the sky `bgnum`, Neither answered.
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
    /// A sky in words: "fine by day" (`piney_data::field::skies`, of which
    /// all the types with a spring have the same).
    pub fn sky_name(&self, bgnum: i32) -> String {
        let skies = piney_data::field::skies(4);
        let b = bgnum.max(0) as u32;
        format!("{} by {}", weather_name(skies.weather(b)), time_name(skies.time(b)))
    }

    /// The skies that move a piece of `category` by `step`, in words: "fine
    /// by day or cloudy by day".
    fn skies_moving(&self, category: Category, step: i32) -> String {
        let cat = i32::from(category.number());
        let bgs: Vec<i32> = SKIES.into_iter().filter(|&b| rule::step(cat, b) == step).collect();
        let names: Vec<String> = bgs.iter().map(|&b| self.sky_name(b)).collect();
        or(&names)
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
    /// knows it and what it gives back for it under each sky (as links),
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
        let mut steps: Vec<i32> = SKIES.map(|b| rule::step(cat, b)).to_vec();
        steps.sort_by_key(|&s| std::cmp::Reverse(s));
        steps.dedup();
        for step in steps {
            let bg = SKIES.into_iter().find(|&b| rule::step(cat, b) == step).unwrap_or(0);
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
                "In weather {}, answered Neither, it comes back {}: ",
                self.skies_moving(id.category, step),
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

    /// An area's Spring of Myst: where it stands under which sky, what that
    /// does to a weapon and to armour, and how much of each ladder it knows
    /// here.
    pub fn spring_area_lines(&self, a: &crate::keywords::Area) -> Vec<Vec<Piece>> {
        let Some(sp) = a.spring else { return Vec::new() };
        let f = piney_data::tables::fieldui::of(self.volume);
        let at = a.code.attrs.area_level;
        let level = Level::of(at);
        let mut out = vec![
            vec![text(format!(
                "The Spring of Myst stands in the {}, in weather {}",
                sp.place.name(),
                self.sky_name(sp.bgnum)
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
    /// back for, by sky; or, for an axe, how it gives that.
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
                line.push(text(format!(" in weather {}", self.skies_moving(id.category, i32::from(step)))));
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

    /// The field types with a spring, and the skies each can have, on every
    /// volume: the lake (4) and the fields with a lake in them.
    const WITH: [(i32, usize); 6] = [(4, 4), (2, 4), (3, 4), (8, 8), (9, 8), (10, 8)];

    /// A spring stands in every area of those types that is no map of the
    /// story's own, in the lake or the field, and in no other; every sky the
    /// types can have comes up. The story's lakes are all under sky 0
    /// (`eventAreaInfo`'s weather).
    #[test]
    fn springs_and_their_skies() {
        for v in test_volumes() {
            let c = Codex::of(v);
            let k = &c.keywords;
            let mut seen = std::collections::BTreeSet::new();
            let ids = |slot| k.words.iter().filter(move |w| w.slot == slot).map(|w| w.id);
            let (mut springs, mut areas) = (0, 0);
            for a in ids(Slot::A).step_by(3) {
                for b in ids(Slot::B).step_by(5) {
                    for w in ids(Slot::C).step_by(5) {
                        let Some(area) = k.area(Server::Delta, [a, b, w]) else { continue };
                        areas += 1;
                        let ft = area.code.attrs.field_type;
                        let with = WITH.iter().any(|&(t, _)| t == ft) && !area.story_map;
                        assert_eq!(area.spring.is_some(), with, "{v:?} {:?}", area.words);
                        if let Some(sp) = area.spring {
                            assert_eq!(sp.place, if area.lake() { Place::Lake } else { Place::Field });
                            assert!(plain_lines(&c.spring_area_lines(&area)).contains(&sp.place.name()));
                            seen.insert((ft, sp.bgnum));
                            springs += 1;
                        }
                    }
                }
            }
            assert!(springs > 0 && springs < areas, "{v:?}: {springs} of {areas}");
            let all = WITH.iter().flat_map(|&(t, n)| SKIES[..n].iter().map(move |&b| (t, b)));
            assert_eq!(seen, all.collect(), "{v:?}");
            let story: Vec<i32> = k.stories.iter().map(|s| s.code).filter(|&n| k.story_lake(n)).collect();
            assert!(story.len() >= 5, "{v:?} {story:?}");
            for n in story {
                if let Some(a) = k.story_area(n) {
                    assert_eq!(a.spring.map(|s| s.bgnum), Some(0), "{v:?} {n}");
                }
            }
        }
    }

    /// All those types read a sky the same way, so one name stands for it.
    #[test]
    fn one_name_a_sky() {
        let lake = piney_data::field::skies(4);
        for (ft, n) in WITH {
            let own = piney_data::field::skies(ft as u32);
            for b in 0..n as u32 {
                assert_eq!((own.weather(b), own.time(b)), (lake.weather(b), lake.time(b)), "type {ft}, sky {b}");
            }
        }
    }

    /// In rain and storms the spring turns round: armour comes back two
    /// places up and a weapon one down, and both are told of and in the
    /// index.
    #[test]
    fn rain_favours_armour() {
        for v in test_volumes() {
            let c = Codex::of(v);
            let f = piney_data::tables::fieldui::of(v);
            let id = |cat: usize, row: usize| ItemId { category: Category::ALL[cat], id: f.fe_tbl[cat][row] as u16 };
            for (thrown, given, step) in [(id(6, 0), id(6, 2), 2), (id(0, 1), id(0, 0), -1)] {
                assert!(c.sources(given).contains(&Source::Spring { thrown, step }), "{v:?} {thrown:?}");
                let lines = plain_lines(&c.spring_lines(thrown));
                assert!(lines.contains("rain by day, rain by night, storm by day or storm by night"), "{v:?}: {lines}");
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
