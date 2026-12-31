//! Not the game's: a foe's Protect as the rules are told of it (`Seen`,
//! docs/port/screen.md) and the bundled rule that draws it, over goblins in a
//! field. `PINEY_SHOTS=DIR` keeps pictures.

use piney_battle::boss::defs;
use piney_battle::chara::Param;
use piney_render::Prim;
use piney_rules::hook::{Protect, Seen, Target};
use piney_rules::put::Habits;

use super::arena;
use super::foe_habits::{drill, foe, put};
use super::no_cheese as nc;
use super::quick_slots::{plays, until};
use super::revive::step;
use super::ride::field_with_party;
use super::screen_drawn::{differ, frame, keep, painter, told};
use super::*;

const GOBLIN: i32 = 130;

/// A field with Kite alone and a goblin at each of these places ahead of him
/// and aside, in which the toy rule writes down what it is told.
fn field(disc: &str, habits: &Habits, places: &[[i32; 2]]) -> Option<Session> {
    let (mut s, _) = field_with_party(disc, &[])?;
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    painter(&mut s);
    drill(&mut s);
    bracelet(&mut s, true);
    put(&mut s, &mut pad, &places.iter().map(|&at| (GOBLIN, habits.clone(), at)).collect::<Vec<_>>());
    step(&mut s, 40);
    Some(s)
}

/// Whether Kite has the bracelet yet (`plcol`).
fn bracelet(s: &mut Session, on: bool) {
    nc::world_mut(s).state_mut().save.set_u8(offset::PLCOL, on.into());
}

/// Goblins that stand where they are.
fn blind() -> Habits {
    Habits { sees: Some(0), ..Habits::default() }
}

/// Goblin `n`'s gauge, and the most it has.
fn gauge(s: &mut Session, n: usize) -> (&mut Param, i16) {
    let (me, ch, _) = foe(s, n).expect("the goblin");
    let most = ch.foe_state().expect("a foe").row.max_pp;
    (nc::world_mut(s).combat_mut().scene.param_mut(me).expect("its gauge"), most)
}

/// Goblin `n` as the rules were told of it.
fn seen(s: &mut Session, n: usize) -> Seen {
    let is = |p: &Seen| matches!(&p.who, Target::Foe { who: Some(who), .. } if *who == n.to_string());
    told(s).seen.into_iter().find(is).expect("told of the goblin")
}

/// Whole, worn, broken by a blow of Kite's for 300 frames, and back at half.
#[test]
fn a_foes_protect_is_told_through_its_break() {
    for disc in ["infection", "quarantine", "infection-jp"] {
        let Some(mut s) = field(disc, &Habits::default(), &[[200, 0]]) else { continue };
        let max_pp = gauge(&mut s, 0).1;
        let most = i32::from(max_pp);
        assert!(most > 5, "{disc}");
        for worn in [0, 5, max_pp - 1] {
            gauge(&mut s, 0).0.pp = worn;
            frame(&mut s);
            let left = most - i32::from(worn);
            assert_eq!(seen(&mut s, 0).protect, Some(Protect { left, most, broken: 0 }), "{disc}");
        }

        // Before Kite has the bracelet no blow wears it.
        bracelet(&mut s, false);
        frame(&mut s);
        assert_eq!(seen(&mut s, 0).protect, None, "{disc}");
        bracelet(&mut s, true);

        let mut breaks: Vec<Protect> = Vec::new();
        let back = (0..2000).find_map(|_| {
            let c = nc::world(&s).combat();
            let swings = c.scene.chars[c.who(0).expect("Kite")].spc_char.act_num >= 5;
            let me = foe(&s, 0).expect("the goblin").0;
            // No blow fells it.
            let ch = &mut nc::world_mut(&mut s).combat_mut().scene.chars[me];
            ch.foe_state_mut().expect("a foe").row.max_hp = 30_000;
            ch.hp = 30_000;
            if !swings {
                nc::world_mut(&mut s).player_skill_request(Some(me), 1);
            }
            step(&mut s, 1);
            let now = seen(&mut s, 0).protect.expect("it has one");
            if now.broken > 0 {
                breaks.push(now);
            }
            (now.broken == 0 && !breaks.is_empty()).then_some(now)
        });
        let back = back.unwrap_or_else(|| panic!("{disc}: {} frames broken", breaks.len()));
        assert!((299..=300).contains(&breaks[0].broken), "{disc}: {:?}", breaks[0]);
        assert!(breaks.iter().all(|p| p.left == 0 && p.most == most), "{disc}");
        assert!(breaks.windows(2).all(|w| w[1].broken == w[0].broken - 1), "{disc}: {breaks:?}");
        assert_eq!((back.left, back.most), (most - most / 2, most), "{disc}");
        println!("{disc}: {most} most, {} frames broken, back at {}", breaks.len(), back.left);
    }
}

/// With the rule on a box stands over the goblin's life bar, two where its
/// Protect is worn, and nothing else on the screen is another.
#[test]
fn the_gauge_is_all_that_is_new() {
    let one = || field("infection", &blind(), &[[300, 0]]);
    let (Some(mut plain), Some(mut s)) = (one(), one()) else { return };
    s.console("rule protect_gauge on");
    for (worn, boxes) in [(false, 1), (true, 2)] {
        for s in [&mut plain, &mut s] {
            let (gauge, most) = gauge(s, 0);
            gauge.pp = if worn { most / 2 } else { 0 };
        }
        let (a, b) = (frame(&mut plain), frame(&mut s));
        let [gone, new] = differ(&a, &b);
        let [x, y] = seen(&mut s, 0).over.expect("in sight");
        let begins = |p: &Prim| [p.verts[0].x.round() as i32, p.verts[0].y.round() as i32];
        let at: Vec<_> = new.iter().map(|p| begins(p.0)).collect();
        assert_eq!((gone.len(), &at[..]), (0, &[[x - 20, y - 5], [x + 5, y - 5]][..boxes]));
    }
    s.console("rule protect_gauge off");
    let [gone, new] = differ(&frame(&mut plain), &frame(&mut s)).map(|d| d.len());
    assert_eq!([gone, new], [0, 0]);
}

/// Not a check: goblins with their Protect whole, worn and broken, kept as
/// `protect_gauge.png` and, with its numbers, `protect_numbers.png` in the
/// folder `PINEY_SHOTS` names.
#[test]
#[ignore = "a picture to look at, of PINEY_SHOTS"]
fn protect_gauges_in_a_field() {
    if std::env::var("PINEY_SHOTS").is_err() {
        return;
    }
    let places = [[330, -190], [480, -50], [360, 90], [600, 300]];
    let Some(mut s) = field("infection", &blind(), &places) else { return };
    s.console("rule protect_gauge on");
    // The banner of the fight is over.
    step(&mut s, 110);
    for n in 0..places.len() {
        let me = foe(&s, n).expect("the goblin").0;
        let ch = &mut nc::world_mut(&mut s).combat_mut().scene.chars[me];
        ch.hp = ch.max_hp / 5 * (5 - n as i16);
        let (gauge, most) = gauge(&mut s, n);
        (gauge.pp, gauge.pp_count) = [(0, 0), (most / 3, 0), (0, 200), (most * 3 / 4, 0)][n];
    }
    let f = frame(&mut s);
    keep(&s, &f, "protect_gauge");
    s.console("rule protect_gauge numbers on");
    let f = frame(&mut s);
    keep(&s, &f, "protect_numbers");
}

/// Not a check: Tarvos under the party's blows, every ten seconds, kept as
/// `protect_boss_0.png` and on in the folder `PINEY_SHOTS` names.
#[test]
#[ignore = "a picture to look at, of PINEY_SHOTS"]
fn a_bosss_protect_gauge() {
    if std::env::var("PINEY_SHOTS").is_err() {
        return;
    }
    let Some(mut s) = arena::arena_session(&arena::EVENT_310, &[15, 6]) else { return };
    for line in ["god", "rule protect_gauge on", "rule protect_gauge numbers on"] {
        s.console(line);
    }
    let (mut fought, is) = (0, |b: &piney_battle::boss::Boss| std::ptr::eq(b.def, &defs::TARVOS));
    arena::play(&mut s, arena::EVENT_310.event, is, 40_000, |s, frame, _| {
        s.take_events();
        let Stage::Area(a) = &s.stage else { return };
        if a.in_town() || a.world().combat().boss_char().is_none() {
            return;
        }
        fought += 1;
        if fought % 300 == 0 && fought <= 1800 {
            keep(s, frame, &format!("protect_boss_{}", fought / 300 - 1));
        }
    });
}
