//! "Keep attacking" (issue #91): Kite's blows follow each other without a
//! press for each, while the action button is held, or from one press to the
//! next. Only on a foe in his reach: he still walks to the next one, and
//! what else the button does, it does once a press.

use crate::action::Action;
use crate::book::State;
use crate::hook::{ActionButton, Hook, HookKind, Target};
use crate::{Choice, Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "keep_attacking";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Keep attacking",
    about: "Kite goes on attacking the foe in his reach without a press for every blow",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ActionButton],
    settings: &[Setting {
        name: "how",
        label: "How",
        help: "while the attack button is held, or from one press until the next or the end of the fight",
        kind: Kind::Choice(&[
            Choice { name: "hold", label: "Hold" },
            Choice { name: "press", label: "Press to start and stop" },
        ]),
    }],
};

pub struct KeepAttacking;

impl Rule for KeepAttacking {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let Hook::ActionButton(b) = hook else { return Vec::new() };
        let press = cx.on && cx.choice("how") == "press";
        if state.running() && !press {
            go(state, false);
        }
        let push = match (cx.on, press) {
            (false, _) => None,
            (true, false) => (b.held && next_blow(b)).then_some(true),
            (true, true) => pressed(b, state),
        };
        push.map(Action::Push).into_iter().collect()
    }
}

/// Attacking, from a press on, or no longer: the rule's state while the
/// game runs.
fn go(state: &mut State, on: bool) {
    state.set_run(&on.then_some(true));
}

fn foe(b: &ActionButton) -> bool {
    b.target.as_ref().is_some_and(|t| matches!(t.at, Target::Foe { .. }))
}

/// A blow can start, and the player has not asked for one.
fn next_blow(b: &ActionButton) -> bool {
    foe(b) && b.target.as_ref().is_some_and(|t| t.in_reach) && !b.busy && !b.pushed
}

/// A press on a foe starts it with the game's own blow, the next one ends it
/// and is no blow.
fn pressed(b: &ActionButton, state: &mut State) -> Option<bool> {
    let over = !b.in_battle && !foe(b);
    match (state.running(), b.pushed && foe(b)) {
        (false, true) => go(state, true),
        (true, true) => {
            go(state, false);
            return Some(false);
        }
        (true, false) if over => go(state, false),
        (true, false) if next_blow(b) => return Some(true),
        _ => {}
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{Aim, ObjectKind};
    use crate::{Book, Config, Volume};

    const FOE: Target = Target::Foe { boss: false, row: 3, rule: None, who: None };
    const NEAR: ActionButton = ActionButton {
        pushed: false,
        held: true,
        target: Some(Aim { at: FOE, in_reach: true }),
        busy: false,
        in_battle: true,
    };
    const PRESS: ActionButton = ActionButton { pushed: true, ..NEAR };
    const LET_GO: ActionButton = ActionButton { held: false, ..NEAR };

    /// What the rule says on each of `frames`.
    fn says(lines: &[&str], frames: &[ActionButton]) -> Vec<Option<bool>> {
        let (mut book, mut config) = (Book::default(), Config::default());
        for l in lines {
            config.apply_line(&format!("rule keep_attacking {l}")).unwrap();
        }
        book.configure(&config);
        assert_eq!(book.listening(HookKind::ActionButton), lines.contains(&"on"), "off by default");
        let mut save = piney_data::save::SaveData::new();
        let mut said = |b: &ActionButton| match book.hook(Volume::Inf, &Hook::ActionButton(b.clone()), &mut save)[..] {
            [] => None,
            [Action::Push(p)] => Some(p),
            ref a => panic!("{a:?}"),
        };
        frames.iter().map(&mut said).collect()
    }

    #[test]
    fn held_the_blows_follow_each_other() {
        let busy = ActionButton { busy: true, ..NEAR };
        assert_eq!(says(&["on"], &[PRESS, busy.clone(), NEAR, busy, LET_GO]), [None, None, Some(true), None, None]);
        assert_eq!(says(&[], &[PRESS, NEAR]), [None, None]);
        let far = ActionButton { target: Some(Aim { at: FOE, in_reach: false }), ..NEAR };
        let chest = Target::Object { kind: ObjectKind::Box, row: 0, trap: None };
        let chest = ActionButton { target: Some(Aim { at: chest, in_reach: true }), ..NEAR };
        assert_eq!(says(&["on"], &[far, chest, ActionButton { target: None, ..NEAR }]), [None; 3]);
    }

    #[test]
    fn a_press_starts_it_and_the_next_ends_it() {
        let busy = ActionButton { busy: true, ..LET_GO };
        let moving = ActionButton { target: None, ..LET_GO };
        let press = ["on", "how press"];
        assert_eq!(
            says(&press, &[LET_GO, PRESS, busy, LET_GO, moving, LET_GO]),
            [None, None, None, Some(true), None, Some(true)]
        );
        assert_eq!(says(&press, &[PRESS, LET_GO, PRESS, LET_GO]), [None, Some(true), Some(false), None]);
        let after = ActionButton { target: None, in_battle: false, ..LET_GO };
        assert_eq!(says(&press, &[PRESS, after, LET_GO]), [None; 3], "a fight's end is its end");
    }
}
