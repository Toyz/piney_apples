//! "Later Grunties" (issue #87): what Mutation changed about the Grunties a
//! player raises, in Infection too. From there on the Grunty Flute asks which
//! of them comes, where Infection's brings one at random.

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
    hooks: &[HookKind::FluteBlown],
    settings: &[Setting {
        name: "choose",
        label: "The flute asks",
        help: "the Grunty Flute asks which of the Grunties comes, as from Mutation on, not one at random",
        kind: Kind::Switch(true),
    }],
};

pub struct LaterGrunties;

impl Rule for LaterGrunties {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        match hook {
            Hook::FluteBlown(f) if cx.on && cx.switch("choose") && !f.asks => vec![Action::AskGrunty],
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::FluteBlown;
    use crate::{Book, Config, Volume};

    fn blown(lines: &[&str], asks: bool) -> Vec<Action> {
        let (mut book, mut config) = (Book::default(), Config::default());
        for l in lines {
            config.apply_line(&format!("rule later_grunties {l}")).unwrap();
        }
        book.configure(&config);
        assert_eq!(book.listening(HookKind::FluteBlown), lines.contains(&"on"), "off by default");
        let hook = Hook::FluteBlown(FluteBlown { grunties: vec![0, 4], asks });
        book.hook(Volume::Inf, &hook, &mut piney_data::save::SaveData::new())
    }

    /// It asks where the game would not, and leaves the flutes that ask alone.
    #[test]
    fn the_flute_asks_where_the_games_does_not() {
        assert_eq!(blown(&["on"], false), [Action::AskGrunty]);
        assert_eq!(blown(&["on"], true), []);
        assert_eq!(blown(&["on", "choose off"], false), []);
        assert_eq!(blown(&[], false), []);
    }
}
