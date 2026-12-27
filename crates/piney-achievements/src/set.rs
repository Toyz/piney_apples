//! The sets: files of achievements, the port's own built in.

use std::collections::HashSet;
use std::sync::LazyLock;

use piney_data::volume::Volume;
use serde::Deserialize;

use crate::ledger::Ledger;
use crate::when::{When, in_volume};

/// A file of achievements, `sets/ID.toml`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Set {
    pub id: String,
    pub name: String,
    #[serde(rename = "achievement")]
    pub all: Vec<Achievement>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Achievement {
    /// Its name in the player's list, with its set's before it. Never changed
    /// once it is out: what was earned goes by it.
    pub id: String,
    pub name: String,
    /// What the player does for it.
    pub about: String,
    pub points: u32,
    /// The games it is in, by their folders (`infection`), Japan's with
    /// America's; none for all four.
    #[serde(default)]
    pub games: Vec<String>,
    /// The list says neither its name nor what it asks until it is earned: it
    /// would tell the story.
    #[serde(default)]
    pub hidden: bool,
    pub when: When,
}

impl Achievement {
    pub fn is_in(&self, volume: Volume) -> bool {
        in_volume(&self.games, volume)
    }
}

impl Set {
    /// A set from its file's text.
    pub fn read(text: &str) -> Result<Set, String> {
        let set: Set = toml::from_str(text).map_err(|e| e.to_string())?;
        let mut ids = HashSet::new();
        for a in &set.all {
            if !ids.insert(&a.id) {
                return Err(format!("{} is there twice", a.id));
            }
            let games = ["infection", "mutation", "outbreak", "quarantine"];
            if let Some(g) = a.games.iter().find(|g| !games.contains(&g.as_str())) {
                return Err(format!("{}: there is no game {g}", a.id));
            }
        }
        Ok(set)
    }

    /// The name an achievement of this set has in the player's list.
    pub fn key(&self, a: &Achievement) -> String {
        format!("{}/{}", self.id, a.id)
    }

    /// How far along one that counts is, so many of so many.
    pub fn progress(&self, a: &Achievement, ledger: &Ledger) -> Option<(u32, u32)> {
        let When::Times { count, .. } = a.when else { return None };
        Some((ledger.count(&self.key(a), 0).min(count), count))
    }
}

/// The port's own sets, in the order the launcher shows them.
pub fn bundled() -> &'static [Set] {
    static ALL: LazyLock<Vec<Set>> = LazyLock::new(|| {
        [include_str!("../sets/story.toml"), include_str!("../sets/world.toml")]
            .iter()
            .filter_map(|text| Set::read(text).inspect_err(|e| tracing::error!("a bundled set: {e}")).ok())
            .collect()
    });
    &ALL
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_sets_read() {
        assert_eq!(bundled().iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["story", "world"]);
        for v in Volume::ALL {
            assert!(bundled().iter().all(|s| s.all.iter().any(|a| a.is_in(v))), "{v:?} has some of each");
        }
        let all = bundled().iter().flat_map(|s| &s.all);
        for a in all {
            assert!(a.name.len() <= 40 && a.about.len() <= 90 && a.points > 0, "{}", a.id);
            assert!(!a.about.ends_with('.'), "{}", a.id);
        }
    }

    #[test]
    fn a_wrong_file_says_so() {
        let one = |line: &str| {
            let head = "id = \"a\"\nname = \"A\"\n[[achievement]]\nname = \"B\"\nabout = \"c\"\npoints = 1\n";
            Set::read(&format!("{head}{line}"))
        };
        assert!(one("id = \"b\"\nwhen = { level = 5 }").is_ok());
        assert!(one("id = \"b\"\nwhen = { height = 5 }").is_err());
        let no_game = one("id = \"b\"\ngames = [\"frontier\"]\nwhen = { level = 5 }").unwrap_err();
        assert_eq!(no_game, "b: there is no game frontier");
    }
}
