//! What an achievement asks, as its set's file writes it.

use piney_data::volume::Volume;
use piney_events::{Item, View};
use serde::Deserialize;
use serde_json::Value;

/// A condition. All but [`When::Event`] and [`When::Times`] are read from the
/// save, so they hold for what a player did before the port kept a list.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum When {
    /// Something like this happens.
    Event(Pattern),
    /// It has happened so many times, counted over all the player's play.
    Times {
        of: Pattern,
        count: u32,
    },
    /// The story's event of this number is over.
    Story(u16),
    /// This volume's story is over.
    Ended(bool),
    /// Kite's level, his gold or his Data Drains, this many or more.
    Level(u8),
    Gold(i32),
    Drains(i32),
    /// Kite carries so many of an item.
    Holds {
        category: u8,
        id: u16,
        count: u16,
    },
    All(Vec<When>),
    Any(Vec<When>),
}

/// What an event has to be like: the fields given here, with these values, as
/// the event is written in the journal (docs/port/events.md). A list asks that
/// each of its entries be in the event's.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct Pattern(pub Value);

impl Pattern {
    pub fn fits(&self, event: &Value) -> bool {
        fits(&self.0, event)
    }
}

fn fits(want: &Value, is: &Value) -> bool {
    match (want, is) {
        (Value::Object(want), Value::Object(is)) => want.iter().all(|(k, w)| is.get(k).is_some_and(|v| fits(w, v))),
        (Value::Array(want), Value::Array(is)) => want.iter().all(|w| is.iter().any(|v| fits(w, v))),
        _ => want == is,
    }
}

impl When {
    /// Whether it holds after `event`, as the journal writes it; `counted`
    /// says how often a pattern has come, this time too.
    pub(crate) fn holds(&self, event: &Value, view: &View<'_>, counted: &dyn Fn(&Pattern) -> u32) -> bool {
        match self {
            When::Event(p) => p.fits(event),
            When::Times { of, count } => counted(of) >= *count,
            When::Story(n) => view.event_over((*n).into()).unwrap_or(false),
            When::Ended(is) => view.cleared().is_some_and(|n| (i32::from(n) >= view.volume().number()) == *is),
            When::Level(n) => view.level().is_some_and(|l| l >= *n),
            When::Gold(n) => view.gold().is_some_and(|g| g >= *n),
            When::Drains(n) => view.drains().is_some_and(|d| d >= *n),
            When::Holds { category, id, count } => {
                view.count(Item { category: *category, id: *id }).is_some_and(|n| n >= *count)
            }
            When::All(all) => all.iter().all(|w| w.holds(event, view, counted)),
            When::Any(any) => any.iter().any(|w| w.holds(event, view, counted)),
        }
    }

    /// The patterns it counts.
    pub(crate) fn counts<'a>(&'a self, into: &mut Vec<&'a Pattern>) {
        match self {
            When::Times { of, .. } => into.push(of),
            When::All(all) | When::Any(all) => all.iter().for_each(|w| w.counts(into)),
            _ => {}
        }
    }
}

/// The volumes an achievement is in: a game's, America's and Japan's alike.
pub(crate) fn in_volume(games: &[String], volume: Volume) -> bool {
    let game = volume.dir();
    games.is_empty() || games.iter().any(|g| g == game.trim_end_matches("-jp"))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_pattern_asks_only_for_what_it_names() {
        let e = json!({ "kind": "GotItem", "item": { "category": 15, "id": 9 }, "n": 1, "from": "Chest" });
        let fits = |p: Value| Pattern(p).fits(&e);
        assert!(fits(json!({ "kind": "GotItem" })));
        assert!(fits(json!({ "kind": "GotItem", "item": { "category": 15 } })));
        assert!(!fits(json!({ "kind": "GotItem", "item": { "category": 14 } })));
        assert!(!fits(json!({ "kind": "GotItem", "to": 1 })), "a field the event has not");
        let got = json!({ "got": [{ "category": 10, "id": 2 }, { "category": 1, "id": 7 }] });
        assert!(Pattern(json!({ "got": [{ "category": 1 }] })).fits(&got));
        assert!(!Pattern(json!({ "got": [{ "category": 2 }] })).fits(&got));
    }

    #[test]
    fn a_game_is_both_its_discs() {
        let quarantine = ["quarantine".to_string()];
        assert!(in_volume(&quarantine, Volume::Qua) && in_volume(&quarantine, Volume::QuaJp));
        assert!(!in_volume(&quarantine, Volume::Inf) && in_volume(&[], Volume::Inf));
    }
}
