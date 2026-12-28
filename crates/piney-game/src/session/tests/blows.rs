//! Not the game's: the blows a rule hears of, how much harm it has them do and
//! what it does about one (docs/port/blows.md): between Kite and a Goblin, of
//! a poison, of a chest's trap and of a boss.

use std::sync::Once;
use std::sync::atomic::{AtomicI32, Ordering};

use piney_battle::boss::defs;
use piney_battle::enemy::ai::act;
use piney_battle::party::kite::act as swing;
use piney_rules::harm::{Fighter, Pace, Share, Side};
use piney_rules::hook::{BlowLanded, HookKind, ObjectKind, Target, Trap};
use piney_rules::put::Habits;
use piney_rules::{Action, Cx, Hook, Manifest, Rule, State};

use super::arena;
use super::foe_habits::{drill, foe, put};
use super::no_cheese as nc;
use super::quick_slots::{down, plays, until};
use super::ride::{field_with_party, new_game_in_field};
use super::*;

const GOBLIN: i32 = 130;
const KITE: i32 = 0;
/// `EntryAffect`'s kinds for a blow and for what a poison takes.
const BLOW: i16 = 1;
const POISON: i16 = 3;
/// What a foe loses for hitting Kite.
const BACK: i32 = 7;

/// The party does half the harm to foes and the foes twice as much to Kite, a
/// poison none; and a foe that hits Kite is hurt.
struct Umpire;

static MANIFEST: Manifest = Manifest {
    id: "umpire",
    name: "Umpire",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn, HookKind::BlowLanded],
    settings: &[],
};

impl Rule for Umpire {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        match hook {
            Hook::ScreenDrawn(_) => {
                let share = |by, on, percent| Action::ScaleHarm(Share { by, on, percent });
                vec![
                    share(Side::Party, Side::Foes, 50),
                    share(Side::Foes, Side::Member(KITE), 200),
                    share(Side::Poison, Side::Any, 0),
                ]
            }
            Hook::BlowLanded(b) => {
                let mut told = state.saved::<Vec<BlowLanded>>();
                told.push(b.clone());
                state.set_saved(&told);
                let foes = matches!(b.by, Some(Target::Foe { .. })) && b.on == Target::Member(KITE);
                let back = foes && b.amount.is_some();
                back.then_some(Action::Harm { whom: Fighter::By, hp: BACK }).into_iter().collect()
            }
            _ => Vec::new(),
        }
    }
}

fn umpire(s: &mut Session) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Umpire).expect("the toy rule"));
    s.console("rule umpire on");
}

fn told(s: &Session) -> Vec<BlowLanded> {
    nc::world(s).state().rules.state(MANIFEST.id).map(State::saved).unwrap_or_default()
}

fn hp(s: &Session, i: usize) -> i32 {
    nc::world(s).combat().scene.chars[i].hp.into()
}

#[test]
fn a_blow_is_shared_and_told_and_answered() {
    for disc in ["infection", "quarantine", "infection-jp", "outbreak-jp"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        let mut pad = Pad::default();
        until(&mut s, &mut pad, "not in play", plays);
        umpire(&mut s);
        down(&mut s, &mut pad, Buttons::NONE, 3);
        let w = nc::world_mut(&mut s);
        let mut at = w.kite().pos();
        at[0] = (f32::from_bits(at[0]) + 1500.0).to_bits();
        let foe = w.put_enemy(GOBLIN, at, 0).expect("the goblin");
        let kite = w.combat().kite.unwrap();
        down(&mut s, &mut pad, Buttons::NONE, 2);
        let full = [hp(&s, foe), hp(&s, kite)];
        let mut lost = Vec::new();
        for (on, by, kind, n) in
            [(foe, kite, BLOW, 40), (foe, kite, BLOW, -1), (kite, foe, BLOW, 5), (kite, kite, POISON, 9)]
        {
            nc::world_mut(&mut s).entry_affect(on, Some(by), kind, [n, 1, 0]);
            down(&mut s, &mut pad, Buttons::NONE, 3);
            lost.push([full[0] - hp(&s, foe), full[1] - hp(&s, kite)]);
        }
        // The foe pays for its blow, and that is told nobody.
        assert_eq!(lost, [[20, 0], [20, 0], [20 + BACK, 10], [20 + BACK, 10]], "{disc}");
        let goblin = || Target::Foe { boss: false, row: GOBLIN, rule: None, who: None };
        let kite = || Target::Member(KITE);
        let short = |b: BlowLanded| {
            assert!(b.at.is_some() && b.max_hp >= b.hp, "{disc}: {b:?}");
            (b.by, b.on, b.poison, b.amount, b.hp)
        };
        assert_eq!(
            told(&s).into_iter().map(short).collect::<Vec<_>>(),
            [
                (Some(kite()), goblin(), false, Some(20), full[0]),
                (Some(kite()), goblin(), false, None, full[0] - 20),
                (Some(goblin()), kite(), false, Some(10), full[1]),
                (None, kite(), true, Some(0), full[1] - 10),
            ],
            "{disc}"
        );
        // Off, all is as in the game.
        s.console("rule umpire off");
        down(&mut s, &mut pad, Buttons::NONE, 3);
        let (foe_had, kite) = (hp(&s, foe), nc::world(&s).combat().kite);
        nc::world_mut(&mut s).entry_affect(foe, kite, BLOW, [16, 1, 0]);
        down(&mut s, &mut pad, Buttons::NONE, 3);
        assert_eq!((foe_had - hp(&s, foe), told(&s).len()), (16, 4), "{disc}");
    }
}

/// A trapped chest opened as it is: the blow is the chest's, with its trap,
/// and neither the party's nor a foe's to change.
#[test]
fn a_trap_is_told_with_its_chest() {
    let Some((mut s, mut f, b)) = story_4_with_box(1) else { return };
    umpire(&mut s);
    let mut pad = Pad::default();
    for _ in 0..3000 {
        f += 1;
        pad.read(&at_box(&s, f, b, false));
        s.step(&pad);
        s.take_events();
        if !told(&s).is_empty() {
            break;
        }
    }
    let told = told(&s);
    let [BlowLanded { by: Some(Target::Object { kind, trap, .. }), on, poison: false, amount: Some(n), hp: had, .. }] =
        &told[..]
    else {
        panic!("{told:?}")
    };
    assert_eq!((*kind, trap.is_some(), on), (ObjectKind::TrappedBox, true, &Target::Member(KITE)));
    assert_eq!(hp(&s, nc::world(&s).combat().kite.unwrap()), had - n);
    let _: &Option<Trap> = trap;
}

/// Tarvos fought to its end with the party's blows at half: told are the
/// party's on it and its own on them, and nothing else.
/// `cargo test --release -p piney-game a_boss_is_struck -- --ignored`.
#[test]
#[ignore]
fn a_boss_is_struck_and_strikes_as_told() {
    let Some(mut s) = arena::arena_session(&arena::EVENT_310, &[15, 6]) else { return };
    s.console("god");
    umpire(&mut s);
    let (mut ours, mut its) = (0, 0);
    let is = |b: &piney_battle::boss::Boss| std::ptr::eq(b.def, &defs::TARVOS);
    let p = arena::play(&mut s, arena::EVENT_310.event, is, 90_000, |s, _, f| {
        s.take_events();
        if !matches!(s.stage, Stage::Area(_)) {
            return;
        }
        for b in std::mem::take(&mut told(s)).into_iter().skip(ours + its) {
            match (&b.by, &b.on) {
                (Some(Target::Member(_)), Target::Foe { .. }) => ours += 1,
                (Some(Target::Foe { boss: true, .. }), Target::Member(_)) => its += 1,
                _ => panic!("frame {f}: {b:?}"),
            }
        }
    });
    eprintln!("{} frames, {ours} blows of the party's, {its} of its own", p.frames);
    assert!(p.ended_at.is_some() && ours > 20 && its > 5, "{ours} and {its}");
}

/// Has everybody swing at [`BEAT`] per cent of the game's pace.
struct Metronome;

static BEAT: AtomicI32 = AtomicI32::new(100);

static METRONOME: Manifest = Manifest { id: "metronome", name: "Metronome", ..MANIFEST };

impl Rule for Metronome {
    fn manifest(&self) -> &'static Manifest {
        &METRONOME
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, _: &mut State) -> Vec<Action> {
        let Hook::ScreenDrawn(_) = hook else { return Vec::new() };
        let percent = BEAT.load(Ordering::Relaxed);
        vec![
            Action::ScalePace(Pace { who: Side::Any, percent }),
            // Nobody is to fall before the last swing.
            Action::ScaleHarm(Share { by: Side::Any, on: Side::Any, percent: 1 }),
        ]
    }
}

/// The frames Kite, Mia and a Goblin take over the longest of their swings.
fn swings(disc: &str, percent: i32) -> Option<[i32; 3]> {
    let (mut s, _) = field_with_party(disc, &[1])?;
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Metronome).expect("the toy rule"));
    BEAT.store(percent, Ordering::Relaxed);
    s.console("rule metronome on");
    drill(&mut s);
    put(&mut s, &mut pad, &[(GOBLIN, Habits::default(), [200, 0])]);
    let (mut run, mut most) = ([0; 3], [0; 3]);
    for _ in 0..1200 {
        // On Quarantine it falls before the time is up, little as it is harmed.
        let Some((who, ..)) = foe(&s, 0) else { break };
        let c = nc::world(&s).combat();
        let party = [0, 1].map(|id| c.scene.chars[c.who(id).expect("there")].spc_char.act_num);
        let blow = |a| matches!(a, swing::ATTACK1 | swing::ATTACK2).then_some(a);
        let at_it = [blow(party[0]), blow(party[1]), (foe(&s, 0)?.2.act_num == act::ATTACK).then_some(act::ATTACK)];
        for k in 0..3 {
            // The second swing follows the first in the same frame.
            run[k] = if at_it[k].is_some() { run[k] + 1 } else { 0 };
            most[k] = most[k].max(run[k]);
        }
        if party[0] < 5 {
            nc::world_mut(&mut s).player_skill_request(Some(who), 1);
        }
        down(&mut s, &mut pad, Buttons::NONE, 1);
    }
    s.console("rule metronome off");
    Some(most)
}

#[test]
fn attacks_are_swung_at_the_pace_of_a_rule() {
    for disc in ["infection", "quarantine", "infection-jp"] {
        let Some(own) = swings(disc, 100) else { continue };
        let fast = swings(disc, 200).unwrap();
        println!("{disc}: {own:?} frames as the game has it, {fast:?} at twice the pace");
        for (own, fast) in own.into_iter().zip(fast) {
            assert!(own > 10 && (2 * fast - own).abs() <= 6, "{disc}: {own} and {fast}");
        }
    }
}
