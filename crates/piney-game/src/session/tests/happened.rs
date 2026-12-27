//! Not the game's: the hooks made of what the game raises
//! (docs/port/rules.md, `piney_rules::happened`). A toy rule writes down what
//! it is told of Infection's event 3 fight and its Data Drain: what the
//! journal hears of it, in the same order, and the fight is the same one.

use std::sync::{Arc, Mutex, Once};

use piney_events::{Event as Raised, Frame as At, Observer, View};
use piney_rules::hook::{Foe, FoeDrained, FoeFelled, FoeMet, Hook, HookKind, ItemGot, Place, ProtectBroken, Source};
use piney_rules::{Action, Config, Cx, Manifest, Rule, State, happened};

use super::*;

const DIARY: &str = "diary";

static MANIFEST: Manifest = Manifest {
    id: DIARY,
    name: "Diary",
    about: "a test's: what happens written down",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &happened::HOOKS,
    settings: &[],
};

struct Diary;

impl Rule for Diary {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let mut told = state.saved::<Vec<Hook>>();
        told.push(hook.clone());
        state.set_saved(&told);
        Vec::new()
    }
}

/// What the journal would hear.
#[derive(Clone, Default)]
struct Heard(Arc<Mutex<Vec<Raised>>>);

impl Observer for Heard {
    fn event(&mut self, _: At, event: &Raised, _: &View<'_>) {
        self.0.lock().unwrap().push(event.clone());
    }
}

/// The hook without the party and the foe's place, which no event has.
fn bare(mut hook: Hook) -> Hook {
    match &mut hook {
        Hook::FightBegan(h) => h.party.clear(),
        Hook::FightEnded(h) => h.party.clear(),
        Hook::MemberFell(h) => {
            h.party.clear();
            h.by.iter_mut().for_each(|f| f.pos = None);
        }
        Hook::MemberRevived(h) => h.party.clear(),
        Hook::FoeMet(FoeMet { foe, .. })
        | Hook::FoeFelled(FoeFelled { foe, .. })
        | Hook::ProtectBroken(ProtectBroken { foe, .. })
        | Hook::FoeDrained(FoeDrained { foe, .. }) => assert!(foe.pos.take().is_some(), "{foe:?}"),
        _ => {}
    }
    hook
}

fn diary(s: &Session) -> Option<Vec<Hook>> {
    let Stage::Area(a) = &s.stage else { return None };
    a.world().state().rules.state(DIARY).map(State::saved)
}

/// The fight with the toy rule on or off, and an observer or none: each
/// frame's save, and the diary.
fn fight(rule: bool, observer: Option<&Heard>) -> Option<(Vec<Vec<u8>>, Vec<Hook>)> {
    let (mut frames, mut told) = (Vec::new(), Vec::new());
    super::drain_in_a_fight(false, |s, i, _| {
        if i == 0 {
            s.console(&Config::line(DIARY, rule));
            if let Some(o) = observer {
                s.listeners.attach(Box::new(o.clone()));
            }
        }
        if i % 16 == 0 {
            frames.push(s.save_copy().map(|save| save.record().to_vec()).unwrap_or_default());
        }
        told = diary(s).unwrap_or_default();
    })?;
    Some((frames, told))
}

#[test]
fn a_rule_is_told_what_the_journal_hears() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Diary).expect("the toy rule"));
    let heard = Heard::default();
    // With no one else listening the rule hears all the same.
    let (Some((with, told)), Some((watched, again))) = (fight(true, None), fight(true, Some(&heard))) else { return };
    let (without, none) = fight(false, None).expect("the fight");
    assert_eq!((none.len(), without.len()), (0, with.len()), "off, it is told nothing");
    assert!(with == without && with == watched, "a rule that only looks changes nothing");
    assert_eq!(told, again);

    let at = told.iter().find_map(|h| if let Hook::FoeMet(FoeMet { at, .. }) = h { Some(*at) } else { None });
    let Some(Some(at @ Place::Field { .. })) = at else { panic!("no foe met in the field: {told:?}") };
    let raised =
        heard.0.lock().unwrap().iter().filter_map(|e| happened::hook(e, Some(at), &[], None)).collect::<Vec<_>>();
    assert_eq!(told.iter().cloned().map(bare).collect::<Vec<_>>(), raised);

    let kinds: Vec<HookKind> = told.iter().map(Hook::kind).collect();
    let first = |k| kinds.iter().position(|&x| x == k);
    let (met, drained, got) = (first(HookKind::FoeMet), first(HookKind::FoeDrained), first(HookKind::ItemGot));
    assert!(met.is_some() && met < drained && drained < got, "{kinds:?}");
    let (Some(Hook::FoeDrained(FoeDrained { foe, got: gave, .. })), Some(Hook::ItemGot(ItemGot { item, from, .. }))) =
        (drained.map(|k| &told[k]), got.map(|k| &told[k]))
    else {
        unreachable!()
    };
    assert!(matches!(foe, Foe { boss: false, .. }) && gave.contains(item) && *from == Source::Drain, "{told:?}");
}
