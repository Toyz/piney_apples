//! "Infection limit" (issue #93): Data Drain raises the infection as ever
//! but never past a limit, 99 % unless the player sets another. At 100 %,
//! and at nothing less, one side effect in sixteen is SYSTEM ERROR, the end
//! of the game; the other side effects, the drops and the infection's fall
//! with each foe felled stay the game's.

use crate::action::Action;
use crate::book::State;
use crate::hook::{Hook, HookKind, InfectedBy, InfectionMoved};
use crate::{Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "infection_limit";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Infection limit",
    about: "Data Drain never brings the infection to 100 %, so SYSTEM ERROR never ends the game",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::InfectionMoved],
    settings: &[Setting {
        name: "most",
        label: "Highest infection",
        help: "the milder side effects are those of a lower infection: they change at 25, 50, 75 and 100 %",
        kind: Kind::Number { default: 99, from: 0, to: 99, step: 1 },
    }],
};

pub struct InfectionLimit;

impl Rule for InfectionLimit {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        let most = cx.number("most") as i32;
        match hook {
            Hook::InfectionMoved(InfectionMoved { to, by: InfectedBy::Drain { .. }, .. }) if cx.on && *to > most => {
                vec![Action::Infection(most)]
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Book, Config, Volume};

    const DRAIN: InfectedBy = InfectedBy::Drain { skill: 2 };

    fn moved(lines: &[&str], from: i32, to: i32, by: InfectedBy) -> Vec<Action> {
        let (mut book, mut config) = (Book::default(), Config::default());
        for l in lines {
            config.apply_line(&format!("rule infection_limit {l}")).unwrap();
        }
        book.configure(&config);
        assert_eq!(book.listening(HookKind::InfectionMoved), lines.contains(&"on"), "off by default");
        let hook = Hook::InfectionMoved(InfectionMoved { from, to, by });
        book.hook(Volume::Inf, &hook, &mut piney_data::save::SaveData::new())
    }

    #[test]
    fn a_drain_stops_at_the_limit() {
        assert_eq!(moved(&["on"], 96, 100, DRAIN), [Action::Infection(99)]);
        assert_eq!(moved(&["on"], 100, 100, DRAIN), [Action::Infection(99)], "full before the rule was on");
        assert_eq!(moved(&["on"], 90, 99, DRAIN), []);
        assert_eq!(moved(&["on", "most 24"], 20, 30, DRAIN), [Action::Infection(24)]);
        assert_eq!(moved(&[], 96, 100, DRAIN), []);
    }

    #[test]
    fn a_foe_felled_lowers_it_as_ever() {
        assert_eq!(moved(&["on", "most 24"], 60, 57, InfectedBy::Felled), []);
    }
}
