//! Not the game's: the skills a rule hears of and the healing they, an item
//! and time bring, how much of it a rule has there be, and the mod that has
//! healing spells tire (docs/port/healing.md).

use std::sync::Once;

use piney_rules::harm::Side;
use piney_rules::healing::{Origin, Pool, Share};
use piney_rules::hook::{Healed, HookKind, SkillPage, SkillUsed, Target};
use piney_rules::{Action, Cx, Hook, Manifest, Rule, State};

use super::no_cheese as nc;
use super::quick_slots::{down, plays, until};
use super::ride::new_game_in_field;
use super::*;

const GOBLIN: i32 = 130;
const KITE: Target = Target::Member(0);
/// Skills: a plain blow, the twin blades' first art and the weakest healing.
const BLOW: i32 = 1;
const SABER_DANCE: i32 = 6;
const REPTH: i32 = 150;
/// Items: 150 HP by the skill Repth, and 100 SP.
const HEALTH_DRINK: i32 = 0xa_0000;
const MAGES_SOUL: i32 = 0xa_0012;
/// `EntryAffect`'s kinds for a gain of HP and of SP.
const GAINS_HP: i16 = 9;
const GAINS_SP: i16 = 10;
/// What the rule gives Kite when he heals himself.
const TIP: i32 = 5;

/// Half of a healing spell's, twice an item's SP, nothing with time; and Kite
/// gets a tip.
struct Nurse;

static MANIFEST: Manifest = Manifest {
    id: "nurse",
    name: "Nurse",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn, HookKind::SkillUsed, HookKind::Healed],
    settings: &[],
};

type Told = (Vec<SkillUsed>, Vec<Healed>);

impl Rule for Nurse {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let mut told = state.saved::<Told>();
        let mut tip = Vec::new();
        match hook {
            Hook::ScreenDrawn(_) => {
                let share = |from, pool, percent| {
                    Action::ScaleHealing(Share { by: Side::Party, on: Side::Any, from: Some(from), pool, percent })
                };
                return vec![
                    share(Origin::Spell, None, 50),
                    share(Origin::Item, Some(Pool::Sp), 200),
                    share(Origin::Regeneration, None, 0),
                    share(Origin::Time, None, 0),
                ];
            }
            Hook::SkillUsed(u) => told.0.push(u.clone()),
            Hook::Healed(h) => {
                told.1.push(h.clone());
                tip.extend((h.from == Origin::Spell).then_some(Action::Heal { member: 0, hp: TIP, sp: 0 }));
            }
            _ => {}
        }
        state.set_saved(&told);
        tip
    }
}

fn nurse(s: &mut Session) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Nurse).expect("the toy rule"));
    s.console("rule nurse on");
}

fn told(s: &Session) -> Told {
    nc::world(s).state().rules.state(MANIFEST.id).map(State::saved).unwrap_or_default()
}

/// Kite's HP and SP.
fn has(s: &Session) -> [i32; 2] {
    let c = nc::world(s).combat();
    let ch = &c.scene.chars[c.kite.unwrap()];
    [ch.hp.into(), ch.sp.into()]
}

/// Kite with so much of the 500 HP and 400 SP he can have.
fn weaken(s: &mut Session, hp: i16, sp: i16) {
    let c = nc::world_mut(s).combat_mut();
    let k = c.kite.unwrap();
    let ch = &mut c.scene.chars[k];
    let p = ch.spc_mut().expect("one of the party");
    (p.max_hp, p.max_sp) = (500, 400);
    (ch.max_hp, ch.max_sp, ch.hp, ch.sp) = (500, 400, hp, sp);
}

fn drink(s: &mut Session, code: i32) {
    let w = nc::world_mut(s);
    let k = w.combat().kite.unwrap();
    for step in w.use_item(k, code, None) {
        w.item_step(&step, k, k);
    }
}

#[test]
fn healing_is_shared_and_told() {
    for disc in ["infection", "quarantine", "infection-jp", "outbreak-jp"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        let mut pad = Pad::default();
        until(&mut s, &mut pad, "not in play", plays);
        nurse(&mut s);
        down(&mut s, &mut pad, Buttons::NONE, 3);
        let kite = nc::world(&s).combat().kite;
        let repth = |s: &mut Session, pad: &mut Pad| {
            nc::world_mut(s).player_skill_request(kite, REPTH);
            down(s, pad, Buttons::NONE, 120);
        };
        weaken(&mut s, 100, 100);
        repth(&mut s, &mut pad);
        assert_eq!(has(&s), [100 + 75 + TIP, 90], "{disc}: a spell");
        weaken(&mut s, 100, 100);
        drink(&mut s, HEALTH_DRINK);
        down(&mut s, &mut pad, Buttons::NONE, 5);
        assert_eq!(has(&s), [250, 100], "{disc}: the same skill by an item");
        drink(&mut s, MAGES_SOUL);
        down(&mut s, &mut pad, Buttons::NONE, 5);
        assert_eq!(has(&s), [250, 300], "{disc}: SP by an item");
        for kind in [GAINS_HP, GAINS_SP] {
            nc::world_mut(&mut s).entry_affect(kite.unwrap(), kite, kind, [7, 0, 0]);
        }
        down(&mut s, &mut pad, Buttons::NONE, 3);
        assert_eq!(has(&s), [250, 300], "{disc}: nothing with time");

        let (used, healed) = told(&s);
        let [
            SkillUsed {
                by: KITE, on: Some(KITE), skill: REPTH, page: SkillPage::Recovery, heals: true, cost: 10, ..
            },
        ] = &used[..]
        else {
            panic!("{disc}: {used:?}")
        };
        let short = |h: &Healed| {
            assert_eq!((&h.by, &h.on, h.at.is_some()), (&Some(KITE), &KITE, true), "{disc}: {h:?}");
            (h.from, h.skill, h.pool, h.amount, [h.had, h.most])
        };
        let (hp, sp) = (Pool::Hp, Pool::Sp);
        assert_eq!(
            healed.iter().map(short).collect::<Vec<_>>(),
            [
                (Origin::Spell, Some(REPTH), hp, 75, [100, 500]),
                (Origin::Item, Some(REPTH), hp, 150, [100, 500]),
                (Origin::Item, None, sp, 200, [100, 400]),
                (Origin::Regeneration, None, hp, 0, [250, 500]),
                (Origin::Regeneration, None, sp, 0, [300, 400]),
            ],
            "{disc}"
        );
        // Off, all is as in the game.
        s.console("rule nurse off");
        down(&mut s, &mut pad, Buttons::NONE, 3);
        weaken(&mut s, 100, 100);
        repth(&mut s, &mut pad);
        let [hp, sp] = has(&s);
        assert!(hp == 250 && sp > 90, "{disc}: {hp} HP, and {sp} SP, of which some comes back");
        let c = nc::world(&s).combat();
        assert_eq!((c.scene.care.healings.is_none(), c.scene.uses.is_none()), (true, true));
    }
}

/// An art and a foe's skills are told, a plain blow is not.
#[test]
fn skills_are_told_with_their_page() {
    let Some((mut s, _)) = new_game_in_field("infection") else { return };
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    nurse(&mut s);
    let w = nc::world_mut(&mut s);
    let mut at = w.kite().pos();
    at[0] = (f32::from_bits(at[0]) + 200.0).to_bits();
    let foe = w.put_enemy(GOBLIN, at, 0);
    down(&mut s, &mut pad, Buttons::NONE, 3);
    for skill in [BLOW, SABER_DANCE] {
        weaken(&mut s, 500, 100);
        nc::world_mut(&mut s).player_skill_request(foe, skill);
        down(&mut s, &mut pad, Buttons::NONE, 90);
    }
    let ours: Vec<_> = told(&s).0.into_iter().filter(|u| u.by == KITE).collect();
    let [
        SkillUsed {
            on: Some(Target::Foe { row: GOBLIN, .. }), skill: SABER_DANCE, page, heals: false, cost: 10, ..
        },
    ] = &ours[..]
    else {
        panic!("{ours:?}")
    };
    assert_eq!(*page, SkillPage::Attack);
}

/// The example mod: each Repth in the field gives less than the one before.
#[test]
fn healing_spells_tire() {
    let Some((mut s, _)) = new_game_in_field("infection") else { return };
    crate::test_mods::load();
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    s.console("rule weary_healing on");
    s.console("rule weary_healing step 20");
    down(&mut s, &mut pad, Buttons::NONE, 3);
    let kite = nc::world(&s).combat().kite;
    let gave = [150, 120, 90].map(|want| {
        weaken(&mut s, 100, 100);
        nc::world_mut(&mut s).player_skill_request(kite, REPTH);
        down(&mut s, &mut pad, Buttons::NONE, 120);
        (has(&s)[0] - 100, want)
    });
    assert!(gave.iter().all(|(got, want)| got == want), "{gave:?}");
}
