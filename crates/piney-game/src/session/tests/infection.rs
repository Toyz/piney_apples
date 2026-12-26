//! Not the game's: the rules' `InfectionMoved` hook (docs/port/rules.md) at a
//! Data Drain and at a foe's fall, and the bundled rule Infection limit on it.
//! A toy rule writes the moves down in its state.

use std::sync::Once;

use piney_rules::hook::{Hook, HookKind, InfectedBy, InfectionMoved};
use piney_rules::{Action, Config, Cx, Manifest, Rule, State};

use super::*;

const MOVES: &str = "infection_moves";

static MANIFEST: Manifest = Manifest {
    id: MOVES,
    name: "Infection moves",
    about: "a test's: every move of the infection written down",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::InfectionMoved],
    settings: &[],
};

struct Moves;

impl Rule for Moves {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        if let Hook::InfectionMoved(m) = hook {
            let mut told = state.saved::<Vec<InfectionMoved>>();
            told.push(*m);
            state.set_saved(&told);
        }
        Vec::new()
    }
}

/// The toy rule in the registry (once for every test of the run), and on.
fn watch(s: &mut Session) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Moves).expect("the toy rule"));
    s.console(&Config::line(MOVES, true));
}

fn state(s: &Session) -> &piney_desktop::SaveState {
    let Stage::Area(a) = &s.stage else { panic!("not in The World") };
    a.world().state()
}

fn moves(s: &Session) -> Vec<InfectionMoved> {
    state(s).rules.state(MOVES).map(|r| r.saved()).unwrap_or_default()
}

fn infection(s: &Session) -> i16 {
    state(s).save.i16(piney_battle::rules::exp::SAVE_EROSION)
}

/// A goblin drained at 99 %: the highest infection from then on, the moves
/// told and what the drain gave.
fn drained_at_99(limit: bool) -> Option<(i16, Vec<InfectionMoved>, String)> {
    let mut most = 0;
    let s = drain_in_a_fight(false, |s, i, _| {
        if i == 0 {
            watch(s);
            s.console("infection 99");
            if limit {
                s.console("rule infection_limit on");
            }
        }
        most = most.max(infection(s));
    })?;
    let Stage::Area(a) = &s.stage else { unreachable!() };
    let gave = a.calls().iter().find(|c| c.1.starts_with("data_drain")).expect("the drain").1.clone();
    Some((most, moves(&s), gave))
}

/// The infection stops at the limit, and the drain is the game's otherwise.
#[test]
fn a_drain_at_99_does_not_fill_the_infection() {
    let Some((most, told, gave)) = drained_at_99(false) else { return };
    let drain = InfectionMoved { from: 99, to: 100, by: InfectedBy::Drain { skill: 2 } };
    assert_eq!((most, told.first()), (100, Some(&drain)));
    let (most, told, same) = drained_at_99(true).unwrap();
    assert_eq!((most, told.first()), (99, Some(&drain)));
    assert_eq!(gave, same, "the drops");
}

/// The foes felled on one frame are one move, 2 to 4 % down for each.
#[test]
fn foes_felled_lower_the_infection() {
    let Some((mut s, mut f)) = story_to_field(0) else { return };
    story_until(&mut s, &mut f, "menu_ban false", 60, &mut Vec::new());
    watch(&mut s);
    let mut pad = Pad::default();
    let n = to_the_goblins(&mut s, &mut pad) as i32;
    s.console("infection 80");
    let felled = s.console("kill");
    pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
    // A foe's experience is given out 91 frames into its fall.
    for _ in 0..150 {
        s.step(&pad);
        s.take_events();
    }
    let told = moves(&s);
    assert_eq!(felled, format!("{n} felled"));
    assert!(!told.is_empty() && told.iter().all(|m| m.by == InfectedBy::Felled), "{felled}: {told:?}");
    let fell: i32 = told.iter().map(|m| m.from - m.to).sum();
    assert!((2 * n..=4 * n).contains(&fell), "{felled}: {told:?}");
    assert_eq!(i32::from(infection(&s)), 80 - fell);
}
