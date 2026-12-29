//! Not the game's: how strong a rule has a foe be (docs/port/foes.md): an
//! enemy of the game's, one of a rule's own, and a boss with its parts through
//! all it turns into.

use std::sync::Once;

use piney_battle::boss::{self, defs};
use piney_battle::chara::Char;
use piney_battle::param::elm;
use piney_battle::tables::Tables;
use piney_rules::hook::{FoeMet, HookKind};
use piney_rules::put::{Might, Powers, Put, Spot, What};
use piney_rules::{Action, Cx, Hook, Manifest, Rule, State};

use super::arena::{self, Arena};
use super::no_cheese as nc;
use super::quick_slots::{plays, until};
use super::ride::new_game_in_field;
use super::*;

const GOBLIN: i32 = 130;
const HP: i32 = 50;
const PROTECT: i32 = 40;
const ATTACK: i32 = 70;

/// Every foe has half its HP, less Protect and a weaker attack; a Goblin
/// stands before the player.
struct Easy;

static MANIFEST: Manifest = Manifest {
    id: "easy",
    name: "Easy",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn, HookKind::FoeMet],
    settings: &[],
};

impl Rule for Easy {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        match hook {
            Hook::ScreenDrawn(s) if !s.menu && !s.event && !state.saved::<bool>() => {
                state.set_saved(&true);
                let ahead = Spot::Ahead { by: 600, aside: 0 };
                vec![Action::Put(Put { what: What::Foe(Box::new(GOBLIN.into())), at: ahead })]
            }
            Hook::FoeMet(FoeMet { .. }) => {
                let power = || Powers { attack: Some(ATTACK), ..Powers::default() };
                let (hp, protect) = (Some(HP), Some(PROTECT));
                vec![Action::Scale(Might { hp, protect, physical: power(), magical: power(), ..Might::default() })]
            }
            _ => Vec::new(),
        }
    }
}

fn easy(s: &mut Session) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Easy).expect("the toy rule"));
    s.console("rule easy on");
}

fn part(n: i16, percent: i32) -> i16 {
    if n > 0 { (i32::from(n) * percent / 100) as i16 } else { n }
}

/// Whether `ch` has a row of `rows` as the rule has it, but for its HP.
fn weaker(ch: &Char, rows: &[piney_battle::param::FoeRow]) -> bool {
    let row = &ch.foe_state().expect("a foe").row;
    rows.iter().any(|r| {
        let mut elm = r.elm;
        for i in [elm::P_ATK, elm::M_ATK] {
            elm[i] = part(elm[i], ATTACK);
        }
        (row.base.id, row.elm, row.max_pp) == (r.base.id, elm, part(r.max_pp, PROTECT))
    })
}

#[test]
fn every_foe_of_a_field_is_weaker() {
    for disc in ["infection", "quarantine", "infection-jp", "outbreak-jp"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        let mut pad = Pad::default();
        until(&mut s, &mut pad, "not in play", plays);
        easy(&mut s);
        let goblin = |s: &Session| {
            let c = nc::world(s).combat();
            c.scene.ene_list.iter().copied().find(|&i| i32::from(c.scene.chars[i].id()) == GOBLIN)
        };
        until(&mut s, &mut pad, "no goblin", |s| goblin(s).is_some());
        // The numbers of a foe are its row's again each frame.
        super::quick_slots::down(&mut s, &mut pad, Buttons::NONE, 10);
        let c = nc::world(&s).combat();
        let rows: Vec<_> = c.data.t.enemies.iter().map(|e| e.param.clone()).collect();
        let ch = &c.scene.chars[goblin(&s).unwrap()];
        assert!(weaker(ch, &rows), "{disc}: {:?}", ch.foe_state().unwrap().row);
        let hp = part(rows[GOBLIN as usize].max_hp, HP);
        assert_eq!((ch.hp, ch.max_hp), (hp, hp), "{disc}");
    }
}

/// The boss of the event of `a` fought for `frames` at most: every frame
/// whoever of it is there has a row as the rule has it. Whether that was the
/// end of it, and the most HP each form had, in the order they came.
fn fought(a: &Arena, is: fn(&boss::Boss) -> bool, frames: u32) -> Option<(bool, Vec<(usize, i16)>)> {
    let mut s = arena::arena_session(a, &[15, 6])?;
    s.console("god");
    easy(&mut s);
    let mut forms: Vec<(usize, i16)> = Vec::new();
    let p = arena::play(&mut s, a.event, is, frames, |s, _, f| {
        s.take_events();
        let Stage::Area(area) = &s.stage else { return };
        let c = area.world().combat();
        let t: &Tables = &c.data.t;
        for (i, ch) in c.scene.chars.iter().enumerate().filter(|(_, ch)| ch.is_boss()) {
            let Some(b) = ch.foe_state().and_then(|f| f.boss.as_ref()) else { continue };
            assert!(weaker(ch, &t.bosses), "frame {f}, character {i}: {:?}", ch.foe_state().unwrap().row);
            if let Some(form) = b.own_row().map(|row| (row, ch.max_hp)).filter(|now| !forms.contains(now)) {
                forms.push(form);
            }
        }
    });
    eprintln!("event {}: {} frames, {forms:?}", a.event, p.frames);
    Some((p.ended_at.is_some(), forms))
}

/// Tarvos before and after the drain, its guards among its rows.
/// `cargo test --release -p piney-game a_phase_is_weaker -- --ignored`.
#[test]
#[ignore]
fn a_phase_is_weaker_through_its_drain() {
    let Some((ended, forms)) = fought(&arena::EVENT_310, |b| std::ptr::eq(b.def, &defs::TARVOS), 60_000) else {
        return;
    };
    assert_eq!((ended, forms), (true, vec![(6, 15_000), (6, 3500)]));
}

/// Corbenik's three forms, each told of and each half of its own; the first
/// two leave with what a hit cannot take, a tenth.
/// `cargo test --release -p piney-game corbenik_is_weaker -- --ignored`.
#[test]
#[ignore]
fn corbenik_is_weaker_in_each_form() {
    let corbenik = |b: &boss::Boss| {
        [&defs::CORBENIK, &defs::CORBENIK_SECOND, &defs::CORBENIK_THIRD].iter().any(|d| std::ptr::eq(b.def, *d))
    };
    let Some((ended, forms)) = fought(&arena::EVENT_313, corbenik, 240_000) else { return };
    assert!(ended, "{forms:?}");
    let t = Tables::of(Volume::Qua);
    let first = |row: usize| forms.iter().find(|f| f.0 == row).expect("each form").1;
    for row in [7, 8, 9] {
        assert_eq!(first(row), part(t.bosses[row].max_hp, HP), "{forms:?}");
    }
}

/// Cubia's fourth body with its cores and Gomoras, for as long as the pilot,
/// who does not win this one, is given: a core comes back stronger each time.
/// `cargo test --release -p piney-game cubia_is_weaker -- --ignored`.
#[test]
#[ignore]
fn cubia_is_weaker_with_all_its_parts() {
    let fourth = |b: &boss::Boss| std::ptr::eq(b.def, &defs::KYVIA_FOURTH);
    let Some((_, forms)) = fought(&arena::EVENT_312, fourth, 20_000) else { return };
    let t = Tables::of(Volume::Qua);
    assert_eq!(forms[0].1, part(t.bosses[forms[0].0].max_hp, HP), "{forms:?}");
}
