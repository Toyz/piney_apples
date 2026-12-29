//! Not the game's: the player characters of a town over ways of a rule's own
//! (docs/port/walkers.md).

use std::collections::BTreeSet;
use std::sync::{Mutex, Once};

use piney_data::save::by_id;
use piney_rules::hook::{Carried, HookKind};
use piney_rules::walkers::{Does, Stop, Walkers};
use piney_rules::{Action, Cx, Hook, Manifest, Point, Rule, State};
use piney_world::area::kind;
use piney_world::chara::navi::NaviMap;
use piney_world::town::pc::RtownPc;

use super::no_cheese as nc;
use super::ride::new_game_in_field;
use super::town06::{area_mut, arrive};
use super::*;

const GUIDE: &str = "guide";
/// Mac Anu's mark before its gate.
const GATE: usize = 44;

/// Has [`ASKED`] walk, once for each number it is asked with.
struct Guide;

static ASKED: Mutex<Option<(u32, Walkers)>> = Mutex::new(None);

static MANIFEST: Manifest = Manifest {
    id: GUIDE,
    name: "Guide",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn],
    settings: &[],
};

impl Rule for Guide {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, _: &Hook, state: &mut State) -> Vec<Action> {
        let Some((asked, walkers)) = ASKED.lock().unwrap().clone() else { return Vec::new() };
        if state.saved::<Option<u32>>() == Some(asked) {
            return Vec::new();
        }
        state.set_saved(&Some(asked));
        vec![Action::Walkers(walkers)]
    }
}

/// In Mac Anu, out of a field, with no scene of the story under way.
pub(super) fn in_mac_anu(v: Volume) -> Option<Session> {
    let (mut s, _) = new_game_in_field(v.dir())?;
    // The beginning of the story bars the gate's lines.
    area_mut(&mut s).world_mut().state_mut().operate = 0;
    wait(&mut s, 60);
    area_mut(&mut s).world_mut().change_area(kind::TOWN, 0);
    arrive(&mut s, &mut Pad::default(), (kind::TOWN, 0, 0));
    Some(s)
}

fn walking(s: &Session) -> Vec<RtownPc> {
    town_cast(nc::world(s)).npcs().walkers().cloned().collect()
}

pub(super) fn wait(s: &mut Session, n: u32) {
    let pad = Pad::default();
    for _ in 0..n {
        s.step(&pad);
        s.take_events();
    }
}

/// Some of the town's own marks from the gate on, and the ways between them.
fn about_the_gate(map: &NaviMap) -> Walkers {
    let mut marks = vec![GATE];
    let mut ways = Vec::new();
    let mut k = 0;
    while k < marks.len() {
        for to in map.marks[marks[k]].link.iter().filter_map(|&l| usize::try_from(l).ok()).filter(|&l| l > 0) {
            if marks.len() < 9 && !marks.contains(&to) {
                ways.push([k, marks.len()]);
                marks.push(to);
            }
        }
        k += 1;
    }
    let stop = |(n, &mark): (usize, &usize)| {
        let [x, y, ..] = map.marks[mark].pos.map(|c| f32::from_bits(c) as i32);
        Stop { at: Point::on(x, y), does: if n == 0 { Does::Leaves } else { Does::Turns } }
    };
    Walkers { count: 12, places: marks.iter().enumerate().map(stop).collect(), ways, ..Walkers::default() }
}

/// How far `at` is from the nearest of the ways.
fn off_the_ways(asked: &Walkers, at: [u32; 4]) -> f32 {
    let at = glam::Vec4::from(at.map(f32::from_bits)).truncate().truncate();
    let of = |k: usize| glam::Vec2::new(asked.places[k].at.x as f32, asked.places[k].at.y as f32);
    let away = |&[a, b]: &[usize; 2]| {
        let (a, along) = (of(a), of(b) - of(a));
        let t = ((at - a).dot(along) / along.length_squared()).clamp(0.0, 1.0);
        (at - a - along * t).length()
    };
    asked.ways.iter().map(away).fold(f32::INFINITY, f32::min)
}

/// They keep to the ways, leave by the gate and come back in by it, through a
/// save state too; others take their place when they are asked for, and they
/// are gone when the rule is off.
#[test]
fn players_walk_the_ways_of_a_rule() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Guide).expect("the toy rule"));
    for v in [Volume::Inf, Volume::Qua, Volume::InfJp] {
        *ASKED.lock().unwrap() = None;
        let Some(mut s) = in_mac_anu(v) else { continue };
        s.console(&format!("rule {GUIDE} on"));
        wait(&mut s, 30);
        let own = walking(&s);
        assert!(!own.is_empty(), "{v:?}: nobody of the game's");
        let asked = about_the_gate(&town_cast(nc::world(&s)).npcs().pcs().expect("the walking PCs").map);
        assert_eq!(asked.places.len(), 9, "{v:?}");
        *ASKED.lock().unwrap() = Some((1, asked.clone()));
        wait(&mut s, 2);
        let here = walking(&s);
        assert_eq!(here.len(), 12, "{v:?}");

        let (mut left, mut came, mut far) = (BTreeSet::new(), BTreeSet::new(), 0.0f32);
        for n in 0..4000 {
            wait(&mut s, 1);
            for pc in walking(&s) {
                match (pc.core.acts.num, pc.core.acts.process) {
                    (7, 2) => _ = left.insert(pc.core.row.id),
                    (7, 4) => _ = came.insert(pc.core.row.id),
                    (3, _) => far = far.max(off_the_ways(&asked, pc.core.ch.pos)),
                    _ => {}
                }
            }
            if n == 2000 {
                let iso = s.env.iso.clone();
                s = nc::through_a_state_file(&iso, s, "walkers");
                // Which rules are on is the player's setting, not the state's.
                s.console(&format!("rule {GUIDE} on"));
                assert_eq!(walking(&s).len(), here.len(), "{v:?}: after the state");
            }
        }
        println!("{v:?}: {} walk, {} left, {} came, {far:.0} off the ways at most", here.len(), left.len(), came.len());
        assert!(!left.is_empty() && !came.is_empty(), "{v:?}: nobody through the gate");
        assert!(far < 250.0, "{v:?}: {far} off the ways");

        // Whose looks they are to have, and fewer; then nobody; then none of the rule's.
        // What they have to trade is the one thing of these that can be traded.
        let item = |cat, id, count| Carried { cat, id, count };
        let offers = vec![item(10, 5, 3), item(10, 9999, 1), item(15, 0, 1)];
        let two = Walkers { count: 2, who: vec![41, 52, 60], offers, ..asked.clone() };
        *ASKED.lock().unwrap() = Some((2, two));
        wait(&mut s, 2);
        assert_eq!(walking(&s).iter().map(|p| p.core.row.row).collect::<Vec<_>>(), [41, 52], "{v:?}");
        let pick = |s: &Session, row: usize| {
            let (save, at) = (&nc::world(s).state().save, by_id::npc_trade_list(row - 30) + 4 * 15);
            (save.u8(at + 2), save.i16(at), save.u8(at + 3))
        };
        assert_eq!([41, 52].map(|row| pick(&s, row)), [(10, 5, 3); 2], "{v:?}");
        assert_ne!(pick(&s, 60), (10, 5, 3), "{v:?}: one who is not there");
        *ASKED.lock().unwrap() = Some((3, Walkers::default()));
        wait(&mut s, 2);
        assert!(walking(&s).is_empty(), "{v:?}: nobody was asked for");
        *ASKED.lock().unwrap() = Some((4, asked));
        wait(&mut s, 300);
        assert!(!walking(&s).is_empty(), "{v:?}");
        s.console(&format!("rule {GUIDE} off"));
        wait(&mut s, 2);
        assert!(walking(&s).is_empty(), "{v:?}: the rule is off");
        let state = town_cast(nc::world(&s)).npcs().pcs().expect("the walking PCs");
        assert_eq!((state.shown, state.ways.is_some()), (0, false), "{v:?}");
        wait(&mut s, 60);
    }
}
