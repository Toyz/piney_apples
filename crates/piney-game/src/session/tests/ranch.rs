//! Not the game's: a ranch of a rule's own (docs/port/ranches.md).

use std::sync::{Mutex, Once};

use piney_data::save::Growth;
use piney_input::Buttons;
use piney_rules::hook::{GruntyFed, HookKind, RanchId};
use piney_rules::ranch::{Herd, Ranch, Stall};
use piney_rules::{Action, Cx, Hook, Manifest, Point, Rule, State};
use piney_world::area::kind;
use piney_world::camera::CamId;

use super::dun_loireag::{grunties, open_grunty, still};
use super::no_cheese as nc;
use super::ride::{blow_flute_for, new_game_in_field};
use super::town06::{area_mut, arrive};
use super::walkers::{in_mac_anu, wait};
use super::*;

const BREEDER: &str = "breeder";
const YARD: &str = "yard";

/// Has [`ASKED`], once for each number it is asked with, and writes down the
/// meals.
struct Breeder;

static ASKED: Mutex<Option<(u32, Ranch)>> = Mutex::new(None);

static MANIFEST: Manifest = Manifest {
    id: BREEDER,
    name: "Breeder",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn, HookKind::GruntyFed],
    settings: &[],
};

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Heard {
    asked: u32,
    meals: Vec<GruntyFed>,
}

impl Rule for Breeder {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let mut heard = state.saved::<Heard>();
        let mut does = Vec::new();
        match hook {
            Hook::GruntyFed(fed) => heard.meals.push(fed.clone()),
            _ => match ASKED.lock().unwrap().clone() {
                Some((n, ranch)) if n != heard.asked => {
                    heard.asked = n;
                    does.push(Action::Ranch(Box::new(ranch)));
                }
                _ => return does,
            },
        }
        state.set_saved(&heard);
        does
    }
}

fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Breeder).expect("the toy rule"));
}

/// A ranch like Dun Loireag's about Kite, who stands at the gate.
fn about_kite(s: &Session) -> Ranch {
    let [x, y, ..] = nc::world(s).player().pos().map(|c| f32::from_bits(c) as i32);
    let at = |dx, dy| Point::on(x + dx, y + dy);
    let stall = |dx| Stall { at: at(dx, 300), turn: 90 };
    Ranch {
        who: YARD.into(),
        like: 1,
        route: vec![at(-150, -200), at(150, -200), at(0, -400)],
        stalls: [stall(-150), stall(0), stall(150)],
        feeding: Stall { at: at(0, -200), turn: 0 },
        runs: None,
    }
}

fn herd(s: &Session) -> Herd {
    *nc::world(s).state().rules.herd(BREEDER, YARD).expect("the herd")
}

fn meals(s: &Session) -> Vec<GruntyFed> {
    nc::world(s).state().rules.state(BREEDER).expect("its state").saved::<Heard>().meals
}

/// `most` of the first food given to the young one `code`, which is spoken to
/// first, and its menu shut again.
fn feed(s: &mut Session, code: i32, most: i16) {
    let mut pad = Pad::default();
    area_mut(s).world_mut().state_mut().save.set_u8(0x0cfc + 26, most as u8);
    open_grunty(s, &mut pad, code, 46).expect("its menu");
    let ok = Buttons(u32::from(nc::world(s).state().save.assign_pad_ok()));
    let cancel = if ok == Buttons::CROSS { Buttons::CIRCLE } else { Buttons::CROSS };
    let (mut given, mut seen) = (false, false);
    for f in 0..6000u32 {
        let a = area_mut(s);
        let c = &a.ui().ctrl;
        let (menu, step, had) = (a.ui().menu_type(), c.proccess, c.wait_count);
        let eats = grunties(s).iter().any(|g| g.0 == code && matches!(g.2, 6 | 7));
        given |= eats;
        seen |= nc::world(s).camera().list.id() == CamId::Event;
        if given && menu == -1 {
            assert!(seen, "not the fixed camera");
            return;
        }
        let b = match (menu, step) {
            _ if !f.is_multiple_of(12) => Buttons::NONE,
            (46, 5) if given => cancel,
            (46, 5) if a_row(s) == 0 => Buttons::DOWN,
            (56, 2) if had < most => Buttons::UP,
            _ => ok,
        };
        pad.read(&still(b));
        s.step(&pad);
        s.take_events();
    }
    panic!("it was not fed");
}

fn a_row(s: &mut Session) -> i16 {
    area_mut(s).ui().ctrl.list().select
}

/// A young one walks where a rule says, eats, and what it has become is the
/// rule's and not the save's; grown up it has its stall when Kite comes again,
/// and another young one has the yard. Off, the rule has no ranch.
#[test]
fn a_young_one_grows_up_on_a_rules_ranch() {
    register();
    for (n, v) in (1..).step_by(3).zip(Volume::PLAYED) {
        *ASKED.lock().unwrap() = None;
        let Some(mut s) = in_mac_anu(v) else { continue };
        s.console(&format!("rule {BREEDER} on"));
        wait(&mut s, 30);
        assert!(grunties(&s).is_empty(), "{v:?}: Mac Anu has none");
        let records = |s: &Session| [0, 1, 2, 3, 4].map(|k| Growth::read(&nc::world(s).state().save, k));
        let before = records(&s);
        let ranch = about_kite(&s);
        *ASKED.lock().unwrap() = Some((n, ranch.clone()));
        wait(&mut s, 2);
        let there = grunties(&s);
        assert_eq!(there.iter().map(|g| (g.0, g.2)).collect::<Vec<_>>(), [(154, 3)], "{v:?}");
        wait(&mut s, 300);
        let now = grunties(&s)[0].1;
        assert!((now[0] - there[0].1[0]).hypot(now[1] - there[0].1[1]) > 50.0, "{v:?}: it does not walk");

        feed(&mut s, 154, 3);
        assert_eq!((herd(&s).server, herd(&s).growth.level, herd(&s).growth.size), (0, 1, 6), "{v:?}");
        assert_eq!(records(&s), before, "{v:?}: the save's own");
        let [fed] = &meals(&s)[..] else { panic!("{v:?}: {:?}", meals(&s)) };
        let id = RanchId { rule: BREEDER.into(), who: YARD.into() };
        assert_eq!((fed.ranch.as_ref(), fed.food, fed.count), (Some(&id), 26, 3), "{v:?}");
        assert_eq!((fed.level, fed.grew, fed.size, fed.kind), (1, true, 6, None), "{v:?}");
        assert_eq!(nc::world(&s).camera().list.id(), CamId::Field, "{v:?}");

        // One meal before it is grown up. While it is there it is the one that
        // knows what it has become.
        s.console(&format!("rule {BREEDER} off"));
        wait(&mut s, 2);
        assert!(grunties(&s).is_empty(), "{v:?}: off");
        let nearly = Growth { level: 3, size: 28, ..Growth::default() };
        let rules = &mut area_mut(&mut s).world_mut().state_mut().rules;
        rules.keep_herd(BREEDER, YARD, Herd { like: 1, server: 0, growth: nearly });
        s.console(&format!("rule {BREEDER} on"));
        *ASKED.lock().unwrap() = Some((n + 1, ranch.clone()));
        wait(&mut s, 3);
        assert_eq!(grunties(&s).iter().map(|g| g.0).collect::<Vec<_>>(), [157], "{v:?}");
        feed(&mut s, 157, 1);
        assert_eq!((herd(&s).growth.level, herd(&s).growth.ty), (4, [1, 0, 0]), "{v:?}");
        let last = meals(&s).pop().expect("a meal");
        assert_eq!((last.level, last.kind, last.runs), (4, Some(0), false), "{v:?}");
        assert_eq!(nc::world(&s).pg_adult(), [Some(0), None, None], "{v:?}");

        // Away and back.
        area_mut(&mut s).world_mut().change_area(kind::TOWN, 0);
        arrive(&mut s, &mut Pad::default(), (kind::TOWN, 0, 0));
        *ASKED.lock().unwrap() = Some((n + 2, ranch.clone()));
        wait(&mut s, 2);
        let there = grunties(&s);
        assert_eq!(there.iter().map(|g| g.0).collect::<Vec<_>>(), [145, 154], "{v:?}");
        let stall = ranch.stalls[0].at;
        assert_eq!([there[0].1[0], there[0].1[1]], [stall.x as f32, stall.y as f32], "{v:?}");

        s.console(&format!("rule {BREEDER} off"));
        wait(&mut s, 3);
        assert!(grunties(&s).is_empty(), "{v:?}: still there");
        assert_eq!(nc::world(&s).pg_adult(), [None; 3], "{v:?}");
    }
}

/// The Grunty Flute calls one that has grown up on a rule's ranch in the
/// fields of its server, beside the game's own.
#[test]
fn the_flute_calls_them_too() {
    register();
    let Some((mut s, server)) = new_game_in_field("mutation") else { return };
    let growth = Growth { ty: [1, 0, 1], ..Growth::default() };
    let rules = &mut area_mut(&mut s).world_mut().state_mut().rules;
    rules.keep_herd(BREEDER, YARD, Herd { like: 2, server, growth });
    assert_eq!(nc::world(&s).pg_adult(), [None, Some(1), None], "off");
    s.console(&format!("rule {BREEDER} on"));
    wait(&mut s, 2);
    assert_eq!(nc::world(&s).pg_adult(), [Some(0), Some(1), Some(4)]);
    blow_flute_for(&mut s, &mut Pad::default(), &mut Vec::new(), 2);
    let kind = |s: &Session| nc::world(s).combat().ride.obj.as_ref().map(|o| o.ride.kind);
    for _ in 0..300 {
        if kind(&s).is_some() {
            break;
        }
        wait(&mut s, 1);
    }
    assert_eq!(kind(&s), Some(4));
}
