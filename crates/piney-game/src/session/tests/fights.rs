//! Not the game's: what the rules hear of a fight and of the party in it, and
//! the healing they can ask for (docs/port/rules.md), in story area 14's field
//! with Mia and Elk.

use std::sync::Once;

use piney_battle::param::cond;
use piney_rules::hook::{FightEnded, HookKind, MemberFell, MemberRevived};
use piney_rules::{Action, Cx, Hook, Manifest, Rule, State};

use super::revive::{area, field_with_mia_and_elk, step};
use super::*;

const MEDIC: &str = "medic";
const MIA: i32 = 1;
/// `charTbl`'s Goblin.
const GOBLIN: i32 = 0;

/// Raises whoever falls, and gives Kite 10 HP and 3 SP after a fight.
struct Medic;

static MANIFEST: Manifest = Manifest {
    id: MEDIC,
    name: "Medic",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::FightBegan, HookKind::FightEnded, HookKind::MemberFell, HookKind::MemberRevived],
    settings: &[],
};

impl Rule for Medic {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let mut told = state.saved::<Vec<Hook>>();
        told.push(hook.clone());
        state.set_saved(&told);
        match hook {
            Hook::MemberFell(f) => vec![Action::Revive(f.member)],
            Hook::FightEnded(_) => vec![Action::Heal { member: 0, hp: 10, sp: 3 }],
            _ => Vec::new(),
        }
    }
}

fn with_medic() -> Option<Session> {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Medic).expect("the toy rule"));
    let mut s = field_with_mia_and_elk()?;
    s.console("rule medic on");
    step(&mut s, 1);
    Some(s)
}

fn told(s: &mut Session) -> Vec<Hook> {
    area(s).world().state().rules.state(MEDIC).map(State::saved).unwrap_or_default()
}

/// Kite's HP and SP.
fn kite(s: &mut Session) -> (i16, i16) {
    let c = area(s).world().combat();
    let k = &c.scene.chars[c.kite.unwrap()];
    (k.hp, k.sp)
}

/// A goblin beside them, felled at once: the fight is told as it begins and as
/// it ends, with the party as it is then, and the healing comes after it.
#[test]
fn a_fight_is_told_and_healed_after() {
    let Some(mut s) = with_medic() else { return };
    let w = area(&mut s).world_mut();
    let mut at = w.kite().pos();
    at[0] = (f32::from_bits(at[0]) + 400.0).to_bits();
    let foe = w.put_enemy(GOBLIN, at, 0).expect("the goblin");
    for _ in 0..200 {
        step(&mut s, 1);
        if !told(&mut s).is_empty() {
            break;
        }
    }
    assert!(matches!(&told(&mut s)[..], [Hook::FightBegan(f)] if f.party.len() == 3 && f.at.is_some()));
    let w = area(&mut s).world_mut();
    let k = w.combat().kite.unwrap();
    let kite_char = &mut w.combat_mut().scene.chars[k];
    (kite_char.hp, kite_char.sp) = (20, 1);
    w.entry_affect(foe, Some(k), 1, [9999, 1, 0]);
    let mut before = (0, 0);
    for _ in 0..600 {
        before = kite(&mut s);
        step(&mut s, 1);
        if told(&mut s).len() > 1 {
            break;
        }
    }
    let Some(Hook::FightEnded(FightEnded { party, .. })) = told(&mut s).pop() else { panic!("{:?}", told(&mut s)) };
    assert_eq!((party[0].id, party[1].id, party[0].max_hp > 0), (0, MIA, true));
    step(&mut s, 1);
    let after = kite(&mut s);
    assert!(
        (10..=11).contains(&(after.0 - before.0)) && (3..=4).contains(&(after.1 - before.1)),
        "{before:?} {after:?}"
    );
}

/// Mia felled by a goblin's blow is told with the goblin, and is up again by
/// the rule's word, which is told too.
#[test]
fn the_fallen_are_told_and_raised() {
    let Some(mut s) = with_medic() else { return };
    let w = area(&mut s).world_mut();
    let mut at = w.kite().pos();
    at[0] = (f32::from_bits(at[0]) + 1500.0).to_bits();
    let foe = w.put_enemy(GOBLIN, at, 0).expect("the goblin");
    let mia = w.combat().who(MIA).unwrap();
    // Raised in a frame of the session, as a blow is.
    let hub = s.listeners.listen(true);
    area(&mut s).world_mut().entry_affect(mia, Some(foe), 1, [9999, 1, 0]);
    let raised = hub.finish();
    assert_eq!(raised.len(), 1, "{raised:?}");
    s.tell_rules(&raised);
    let is_down = |s: &mut Session| area(s).world().combat().scene.chars[mia].cond[cond::DEAD];
    assert_eq!(is_down(&mut s), 2);
    step(&mut s, 2);
    assert_eq!(is_down(&mut s), 5);
    let told = told(&mut s);
    let fell = told.iter().find_map(|h| if let Hook::MemberFell(f) = h { Some(f) } else { None });
    let Some(MemberFell { member: MIA, by: Some(by), party, .. }) = fell else { panic!("{told:?}") };
    assert_eq!((by.boss, by.row, by.pos.is_some(), party[1].hp), (false, GOBLIN, true, 0));
    assert!(told.iter().any(|h| matches!(h, Hook::MemberRevived(MemberRevived { member: MIA, .. }))), "{told:?}");
}
