//! "Later Grunties" (issue #87): what the later volumes let the Grunties do,
//! in the ones before them too. From Mutation on the Grunty Flute asks which
//! of them comes, where Infection's brings one at random; from Outbreak on
//! Triangle in the saddle sends the Grunty to the nearest thing it has a nose
//! for.

use crate::action::Action;
use crate::book::State;
use crate::hook::{Hook, HookKind};
use crate::{Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "later_grunties";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Later Grunties",
    about: "What the later volumes let the Grunties do, in all of them",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::FluteBlown, HookKind::SaddleButton],
    settings: &[
        Setting {
            name: "choose",
            label: "The flute asks",
            help: "the Grunty Flute asks which of the Grunties comes, as from Mutation on, not one at random",
            kind: Kind::Switch(true),
        },
        Setting {
            name: "search",
            label: "They search",
            help: "in a field, Triangle in the saddle sends the Grunty to the nearest food, dungeon or magic portal, by its kind, as from Outbreak on",
            kind: Kind::Switch(true),
        },
    ],
};

pub struct LaterGrunties;

impl Rule for LaterGrunties {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        match hook {
            Hook::FluteBlown(f) if cx.on && cx.switch("choose") && !f.asks => vec![Action::AskGrunty],
            Hook::SaddleButton(b) if cx.on && cx.switch("search") && !b.searches => vec![Action::Search(b.nose)],
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{FluteBlown, SaddleButton, Sought};
    use crate::{Book, Config, Volume};

    fn asked(lines: &[&str], hook: &Hook) -> Vec<Action> {
        let (mut book, mut config) = (Book::default(), Config::default());
        for l in lines {
            config.apply_line(&format!("rule later_grunties {l}")).unwrap();
        }
        book.configure(&config);
        assert_eq!(book.listening(hook.kind()), lines.contains(&"on"), "off by default");
        book.hook(Volume::Inf, hook, &mut piney_data::save::SaveData::new())
    }

    /// It asks where the game would not, and leaves the flutes that ask alone.
    #[test]
    fn the_flute_asks_where_the_games_does_not() {
        let blown = |lines: &[&str], asks| asked(lines, &Hook::FluteBlown(FluteBlown { grunties: vec![0, 4], asks }));
        assert_eq!(blown(&["on"], false), [Action::AskGrunty]);
        assert_eq!(blown(&["on"], true), []);
        assert_eq!(blown(&["on", "choose off"], false), []);
        assert_eq!(blown(&[], false), []);
    }

    /// Each kind goes by its own nose, where the game sends none.
    #[test]
    fn they_search_where_the_games_do_not() {
        let pushed = |lines: &[&str], nose, searches| {
            asked(lines, &Hook::SaddleButton(SaddleButton { kind: 3, nose, searches }))
        };
        for nose in [Sought::Food, Sought::Dungeon, Sought::Portal] {
            assert_eq!(pushed(&["on"], nose, false), [Action::Search(nose)]);
            assert_eq!(pushed(&["on"], nose, true), []);
        }
        assert_eq!(pushed(&["on", "search off"], Sought::Food, false), []);
        assert_eq!(pushed(&[], Sought::Food, false), []);
    }
}
