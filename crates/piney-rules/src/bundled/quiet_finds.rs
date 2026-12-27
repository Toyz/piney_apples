//! "Quiet finds" (issue #87): what a chest or a pickup gives is told by a line
//! at the side of the screen, and play goes on, where the games stop and wait
//! for the button at a window.

use crate::action::{Action, Note};
use crate::book::State;
use crate::hook::{Hook, HookKind, Source};
use crate::{Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "quiet_finds";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Quiet finds",
    about: "What you find is told at the side, and play goes on",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ItemShown],
    settings: &[
        Setting {
            name: "drains",
            label: "After a Data Drain",
            help: "what a Data Drain gives is told at the side too",
            kind: Kind::Switch(true),
        },
        Setting {
            name: "story",
            label: "In the story",
            help: "what someone gives Kite in a scene of the story is told at the side too, not in a window that waits for the button",
            kind: Kind::Switch(false),
        },
    ],
};

pub struct QuietFinds;

impl Rule for QuietFinds {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        let Hook::ItemShown(shown) = hook else { return Vec::new() };
        let told = match shown.from {
            Source::Drain => cx.switch("drains"),
            Source::Event => cx.switch("story"),
            _ => true,
        };
        if cx.on && told && shown.room {
            vec![Action::NoWindow, Action::Note(Note::Item(shown.item))]
        } else {
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{Carried, ItemShown};
    use crate::{Book, Config, Volume};

    const DRINK: Carried = Carried { cat: 13, id: 0, count: 1 };

    /// Whether the window stays shut, and what is written.
    fn asked(lines: &[&str], from: Source, room: bool) -> (bool, Vec<Note>) {
        let (mut book, mut config) = (Book::default(), Config::default());
        for l in lines {
            config.apply_line(&format!("rule quiet_finds {l}")).unwrap();
        }
        book.configure(&config);
        let shown = Hook::ItemShown(ItemShown { item: DRINK, from, room });
        let done = book.hook(Volume::Inf, &shown, &mut piney_data::save::SaveData::new());
        (done == [Action::NoWindow], book.take_notes())
    }

    #[test]
    fn a_find_is_told_at_the_side() {
        let (quiet, shown) = ((true, vec![Note::Item(DRINK)]), (false, vec![]));
        for from in [Source::Chest, Source::TrappedChest, Source::Idol, Source::Spring, Source::Drop, Source::Drain] {
            assert_eq!(asked(&["on"], from, true), quiet, "{from:?}");
            assert_eq!(asked(&["on"], from, false), shown, "{from:?}: a full bag asks");
            assert_eq!(asked(&[], from, true), shown, "{from:?}: off by default");
        }
        assert_eq!(asked(&["on", "drains off"], Source::Drain, true), shown);
        assert_eq!(asked(&["on"], Source::Event, true), shown);
        assert_eq!(asked(&["on", "story on"], Source::Event, true), quiet);
    }
}
