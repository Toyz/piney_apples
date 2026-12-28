//! Not the game's: how a foe of a rule's own goes about things
//! (docs/port/foes.md): its pace and its sight, the spells it casts, also one
//! whose model has no gesture for them, and its blows.

use std::sync::Once;

use piney_battle::chara::Char;
use piney_battle::enemy::ai::{Enemy, SkillRef, act, anim_slots};
use piney_battle::enemy::entry::Kind as List;
use piney_battle::param::ty;
use piney_rules::hook::HookKind;
use piney_rules::put::{Element, Habits, Monster, Put, Spot, Traits};
use piney_rules::{Action, Cx, Hook, Manifest, Rule, State};

use super::no_cheese as nc;
use super::quick_slots::{down, plays, until};
use super::ride::new_game_in_field;
use super::*;

const DRILL: &str = "drill";
/// A Goblin, on every disc.
const GOBLIN: i32 = 130;
const GAN_DON: i32 = 193;
const OL_REPTH: i32 = 151;

/// Puts what the test has written down for it, and keeps Kite from harm.
struct Drill;

static MANIFEST: Manifest = Manifest {
    id: DRILL,
    name: "Drill",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn],
    settings: &[],
};

impl Rule for Drill {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, _: &Hook, state: &mut State) -> Vec<Action> {
        let all: Vec<Put> = state.saved();
        state.set_saved(&Vec::<Put>::new());
        let safe = Action::Unharmed { member: 0, on: true };
        all.into_iter().map(Action::Put).chain([safe]).collect()
    }
}

/// Those of `row` with these habits, `ahead` and `aside` of Kite, each called
/// by its place in the list.
type Wish = (i32, Habits, [i32; 2]);

pub(super) fn put(s: &mut Session, pad: &mut Pad, wishes: &[Wish]) {
    let one = |(n, (row, habits, [by, aside])): (usize, &Wish)| {
        let who = n.to_string();
        let own = Traits { who, sp: Some(200), hp: Some(2000), habits: habits.clone(), ..Traits::default() };
        Put { what: Monster { row: *row, own }.into(), at: Spot::Ahead { by: *by, aside: *aside } }
    };
    ask(s, &wishes.iter().enumerate().map(one).collect());
    until(s, pad, "they do not come", |s| (0..wishes.len()).all(|n| foe(s, n).is_some()));
}

/// All of `these` put there with the next frame.
pub(super) fn ask(s: &mut Session, these: &Vec<Put>) {
    nc::world_mut(s).state_mut().rules.state_mut(DRILL).set_saved(these);
}

/// The foe called `n`: its place in the scene, its character and itself.
pub(super) fn foe(s: &Session, n: usize) -> Option<(usize, &Char, &Enemy)> {
    let c = nc::world(s).combat();
    c.ctrl.list(List::Enemy).into_iter().find_map(|i| {
        let ch = &c.scene.chars[i];
        let own = ch.foe_state()?.own.as_deref()?;
        (own.rule == DRILL && own.who == n.to_string()).then_some((i, ch, c.foes[i].as_ref()?))
    })
}

/// All of them struck down.
pub(super) fn clear(s: &mut Session, pad: &mut Pad, n: usize) {
    let kite = nc::world(s).combat().who(0).expect("Kite");
    for t in 0..300 {
        let left: Vec<usize> = (0..n).filter_map(|k| Some(foe(s, k)?.0)).collect();
        if left.is_empty() {
            return;
        }
        // Again now and then: a middle boss is never below half its HP, and
        // falls once a Data Drain has made it what it was.
        for i in left.into_iter().filter(|_| t % 50 == 0) {
            let ch = &nc::world(s).combat().scene.chars[i];
            let (hp, kind) = (ch.hp, if ch.base().ty == ty::MIDDLE_BOSS { 13 } else { 1 });
            if hp > 0 {
                nc::world_mut(s).entry_affect(i, Some(kite), kind, [9999, 0, 0]);
            }
        }
        down(s, pad, Buttons::NONE, 1);
    }
    let left = (0..n).filter_map(|k| foe(s, k)).map(|(_, ch, e)| (e.ene_id, ch.hp, e.act_num));
    panic!("they do not fall: {:?}", left.collect::<Vec<_>>());
}

pub(super) fn begin(disc: &str) -> Option<(Session, Pad)> {
    let (mut s, _) = new_game_in_field(disc)?;
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    drill(&mut s);
    Some((s, pad))
}

/// The rule on in `s`.
pub(super) fn drill(s: &mut Session) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Drill).expect("the toy rule"));
    s.console("rule drill on");
}

fn off(ch: &Char, from: [u32; 4]) -> f32 {
    let by = |k: usize| f32::from_bits(ch.pos[k]) - f32::from_bits(from[k]);
    by(0).hypot(by(1))
}

#[test]
fn a_foe_goes_about_things_as_a_rule_has_it() {
    for disc in ["infection", "quarantine", "infection-jp", "outbreak-jp"] {
        let Some((mut s, mut pad)) = begin(disc) else { continue };
        let (s, pad) = (&mut s, &mut pad);

        // One that sees nobody, one like the others, and one three times as
        // fast.
        let blind = Habits { sees: Some(0), ..Habits::default() };
        let fast = Habits { speed: Some(300), ..Habits::default() };
        put(
            s,
            pad,
            &[(GOBLIN, blind, [500, 0]), (GOBLIN, Habits::default(), [2500, 500]), (GOBLIN, fast, [2500, -500])],
        );
        let from = [1, 2].map(|n| foe(s, n).unwrap().1.pos);
        let blind = foe(s, 0).unwrap().0;
        let kite = nc::world(s).combat().who(0).expect("Kite");
        nc::world_mut(s).entry_affect(blind, Some(kite), 1, [1, 0, 0]);
        let mut gone = [0f32; 2];
        for _ in 0..70 {
            down(s, pad, Buttons::NONE, 1);
            assert!(!foe(s, 0).unwrap().2.target_flag, "{disc}: it sees him");
            for k in 0..2 {
                gone[k] = gone[k].max(off(foe(s, k + 1).unwrap().1, from[k]));
            }
        }
        assert!(gone[0] > 100.0 && gone[1] > 1.8 * gone[0], "{disc}: {gone:?}");
        clear(s, pad, 3);

        // One that casts, one that heals, and one for it to heal.
        let far = |spells: Vec<i32>| Habits { spells: Some(spells), stands: Some(1500), ..Habits::default() };
        let fire = Habits { power: Some(80), element: Some(Element::Fire), ..Habits::default() };
        put(
            s,
            pad,
            &[
                (GOBLIN, far(vec![GAN_DON]), [1200, 0]),
                (GOBLIN, far(vec![OL_REPTH]), [1300, 600]),
                (GOBLIN, fire, [900, 700]),
            ],
        );
        let (hurt, _, e) = foe(s, 2).unwrap();
        let t = &nc::world(s).combat().data.t;
        let blow = SkillRef::Row(0).get(t, e).unwrap();
        assert_eq!((blow.atk, blow.attr, blow.ty & 0xff), (80, [0, 0, 10, 0, 0, 0], 0x11), "{disc}");
        nc::world_mut(s).entry_affect(hurt, Some(kite), 1, [1900, 0, 0]);
        let mut cast = [false; 2];
        for _ in 0..900 {
            down(s, pad, Buttons::NONE, 1);
            for (k, spell) in [GAN_DON, OL_REPTH].into_iter().enumerate() {
                let (_, ch, e) = foe(s, k).unwrap();
                let clips = anim_slots(&nc::world(s).combat().data.t.enemies[e.ene_id as usize]).unwrap();
                let gesture = e.anm_num == if clips[2] { 2 } else { 0 };
                cast[k] |= e.act_num == act::ATTACK && e.skill_id == spell && ch.sp < 200 && gesture;
            }
            if cast == [true; 2] && foe(s, 2).unwrap().1.hp > 1000 {
                break;
            }
        }
        let healed = foe(s, 2).unwrap().1.hp;
        assert!(cast == [true; 2] && healed > 1000, "{disc}: {cast:?} {healed}");
    }
}

/// The rows whose models have no gesture for a spell cast it with their blow.
#[test]
fn every_foe_can_cast() {
    for disc in ["infection", "infection-jp"] {
        let Some((mut s, mut pad)) = begin(disc) else { continue };
        let (s, pad) = (&mut s, &mut pad);
        let rows = (0..).zip(&nc::world(s).combat().data.t.enemies);
        let mute = |(row, r): (i32, _)| anim_slots(r).filter(|clips| clips[0] && !clips[2]).map(|_| row);
        let rows: Vec<i32> = rows.filter_map(mute).collect();
        assert!(rows.len() > 50, "{disc}: {rows:?}");
        let casts = Habits { spells: Some(vec![GAN_DON]), stands: Some(1500), pause: Some(10), ..Habits::default() };
        // Where they attack from, on both sides of him: none has to back away
        // into another.
        for some in rows.chunks(8) {
            let at = |n: usize| [[-1, 1][n % 2] * (1300 - 60 * (n as i32 / 2)), 400 * (n as i32 / 2) - 600];
            let wishes: Vec<Wish> = some.iter().enumerate().map(|(n, &row)| (row, casts.clone(), at(n))).collect();
            put(s, pad, &wishes);
            // Goblin Tag's do nothing but run on Japan's Vol. 1.
            let runs = |n| disc == "infection-jp" && foe(s, n).unwrap().2.gold.flag;
            let mut did: Vec<i32> = (0..some.len()).map(|n| if runs(n) { 3 } else { 0 }).collect();
            for _ in 0..900 {
                down(s, pad, Buttons::NONE, 1);
                for (n, did) in did.iter_mut().enumerate() {
                    let Some((_, ch, e)) = foe(s, n) else { continue };
                    // SP comes back a few at a time, and a Gan Don costs ten.
                    let paid = e.act_num == act::ATTACK && ch.sp < 200;
                    *did |= i32::from(paid) | i32::from(*did == 1 && e.act_num != act::ATTACK) << 1;
                }
                if did.iter().all(|&d| d == 3) {
                    break;
                }
            }
            let not: Vec<_> = some.iter().zip(&did).filter(|(_, d)| **d != 3).collect();
            assert!(not.is_empty(), "{disc}: {not:?}");
            clear(s, pad, some.len());
        }
    }
}
