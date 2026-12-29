//! Not the game's: what a rule may do in a field (docs/port/encounters.md):
//! choose the foes of the place, put a foe, a chest and a portal before the
//! player, and say what the portal brings out.

use std::sync::Once;

use piney_battle::enemy::entry::Kind as List;
use piney_rules::hook::{FoesChosen, PortalOpened};
use piney_rules::put::{Monster, Point, Put, Spot, What};
use piney_rules::{Action, Cx, Hook, HookKind, Manifest, Rule, State};
use piney_world::World;
use serde::{Deserialize, Serialize};

use super::ride::new_game_in_field;
use super::*;

const WILDS: &str = "wilds";
/// Goblins, on every disc, which are the area's; and what the portal brings.
const GOBLIN: i32 = 130;
const OUT: [i32; 3] = [131, 130, 131];
const DRINK: [i32; 2] = [10, 0];
const AHEAD: i32 = 700;

/// What it has been told, and has seen of the place.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Heard {
    foes: Option<FoesChosen>,
    portals: Vec<PortalOpened>,
    put: bool,
}

struct Wilds;

static MANIFEST: Manifest = Manifest {
    id: WILDS,
    name: "Wilds",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::FoesChosen, HookKind::PortalOpened, HookKind::MapDrawn],
    settings: &[],
};

impl Rule for Wilds {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let mut heard = state.saved::<Heard>();
        let actions = match hook {
            Hook::FoesChosen(f) => {
                heard = Heard { foes: Some(f.clone()), ..Heard::default() };
                vec![Action::Foes(vec![GOBLIN, 9999])]
            }
            Hook::PortalOpened(p) => {
                heard.portals.push(p.clone());
                vec![Action::Bring(OUT.map(Monster::from).to_vec())]
            }
            // The first frame that anyone stands there.
            Hook::MapDrawn(_) if !heard.put && !cx.stands.is_empty() => {
                heard.put = true;
                let Point { x, y, .. } = cx.stands[0].at;
                let put = |what, at| Action::Put(Put { what, at });
                vec![
                    put(Monster::from(GOBLIN).into(), Spot::Ahead { by: AHEAD, aside: 300 }),
                    put(What::Chest { item: Some(DRINK), trapped: false }, Spot::At(Point::on(x + 150, y))),
                    put(What::Portal(None), Spot::Ahead { by: AHEAD, aside: -300 }),
                ]
            }
            _ => Vec::new(),
        };
        state.set_saved(&heard);
        actions
    }
}

fn world(s: &Session) -> &World {
    match &s.stage {
        Stage::Area(a) if !a.in_town() => a.world(),
        _ => panic!("left the field"),
    }
}

/// The rows of the foes and their places.
fn foes(w: &World) -> Vec<(i32, [f32; 2])> {
    let c = w.combat();
    let of = |i: usize| {
        let c = &c.scene.chars[i];
        (i32::from(c.id()), [0, 1].map(|k| f32::from_bits(c.pos[k])))
    };
    c.ctrl.list(List::Enemy).into_iter().map(of).collect()
}

/// How far `at` is from the player, ahead of them and to their right as they
/// stood in `from`.
fn seen_from((pos, heading): ([f32; 2], f32), at: [f32; 2]) -> [f32; 2] {
    // The short way: a field goes round.
    let off = |i: usize| (at[i] - pos[i] + 24_000.0).rem_euclid(48_000.0) - 24_000.0;
    let (d, (sin, cos)) = ([off(0), off(1)], heading.sin_cos());
    [d[0] * sin - d[1] * cos, -d[0] * cos - d[1] * sin]
}

/// The stick let go, pushed up and pushed right.
const STILL: [u8; 2] = [128; 2];
const UP: [u8; 2] = [128, 0];
/// A step up from level: the game reads a level stick as down.
const RIGHT: [u8; 2] = [255, 127];

/// Frames with the stick so until `done`, at most `most`.
fn go(s: &mut Session, [lx, ly]: [u8; 2], most: u32, done: impl Fn(&Session) -> bool) -> bool {
    let mut pad = Pad::default();
    (0..most).any(|_| {
        pad.read(&Raw { analog: true, lx, ly, rx: 128, ry: 128, ..Raw::default() });
        s.step(&pad);
        s.take_events();
        done(s)
    })
}

fn playing(s: &Session) -> bool {
    matches!(&s.stage, Stage::Area(a) if !a.in_town() && matches!(a.world().phase(), piney_world::Phase::Play(n) if n > 4))
}

#[test]
fn a_rule_peoples_a_field() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Wilds).unwrap());
    for disc in ["infection", "quarantine", "infection-jp", "outbreak-jp"] {
        let (Some((mut plain, _)), Some((mut s, _))) = (new_game_in_field(disc), new_game_in_field(disc)) else {
            continue;
        };
        s.console(&format!("rule {WILDS} on"));
        // Told as a field is made: the same one again, by its words.
        for s in [&mut plain, &mut s] {
            assert!(go(s, STILL, 900, playing), "{disc}: no field");
            let Some(piney_rules::hook::Place::Field { area }) = world(s).rules_place() else { panic!("no field") };
            let [a, b, c] = area.words;
            s.console(&format!("gate {a} {b} {c}"));
            assert!(go(s, STILL, 900, |s| !playing(s)) && go(s, STILL, 900, playing), "{disc}: no field again");
        }
        let heard = |s: &Session| world(s).state().rules.state(WILDS).map(|s| s.saved::<Heard>()).unwrap_or_default();
        let told = heard(&s).foes.unwrap_or_else(|| panic!("{disc}: not told of the foes"));

        // The area's own: each is one of those the rule is told of, and with
        // it a goblin, but for the story's own few.
        let rows = |s: &Session| foes(world(s)).into_iter().map(|f| f.0).collect::<Vec<_>>();
        let (game, ruled) = (rows(&plain), rows(&s));
        eprintln!("{disc}: {:?} of {:?}, then {ruled:?}", game, told.foes);
        assert!(!game.is_empty() && !told.foes.is_empty() && !told.foes.contains(&GOBLIN));
        for (was, is) in game.iter().zip(&ruled) {
            assert_eq!(*is, if told.foes.contains(was) { GOBLIN } else { *was }, "{disc}");
        }

        // What it puts there as play begins: a box and a portal more than there
        // were, and a foe, of which another row may have had fewer.
        let count = |s: &Session, k| world(s).combat().ctrl.list(k).len();
        let kinds = [List::Circle, List::Gimmick];
        let stood = {
            let k = world(&s).player();
            ([0, 1].map(|i| f32::from_bits(k.pos()[i])), f32::from_bits(k.dirc()[2]))
        };
        let more = kinds.map(|k| count(&plain, k) + 1);
        assert_eq!(kinds.map(|k| count(&s, k)), more, "{disc}");
        let (row, at) = *foes(world(&s)).last().unwrap();
        // It walks about from where it was put.
        let [ahead, aside] = seen_from(stood, at);
        let near = |a: f32, b: f32| (a - b).abs() < 80.0;
        assert!(row == GOBLIN && near(ahead, 700.0) && near(aside, 300.0), "{disc}: {ahead} {aside}");
        let c = world(&s).combat();
        let last = |k| *c.ctrl.list(k).last().unwrap();
        let chest = c.ctrl.entry_obj(last(List::Gimmick)).unwrap();
        assert_eq!((chest.gim_id, chest.ent.param[1]), (0, DRINK[0] << 16 | DRINK[1]), "{disc}");

        // The portal: open, since the player is near, with what the rule says.
        let before = count(&s, List::Enemy);
        assert!(go(&mut s, STILL, 300, |s| count(s, List::Enemy) >= before + OUT.len()), "{disc}: nothing came out");
        let out = rows(&s).split_off(before);
        assert!(out.chunks(OUT.len()).all(|o| o == OUT), "{disc}: {out:?}");
        // Those near the start open too: this is the one the rule has put.
        let portals = heard(&s).portals;
        let ours = |p: &&PortalOpened| {
            let at = seen_from(stood, [p.pos.x as f32, p.pos.y as f32]);
            (at[0] - 700.0).abs() < 8.0 && (at[1] + 300.0).abs() < 8.0
        };
        let portal = portals.iter().find(ours).unwrap_or_else(|| panic!("{disc}: {portals:?}"));
        eprintln!("{disc}: {portal:?} of {}", portals.len());

        // Ahead is the way one looks who walks, and right the pad's right of it.
        let standing = |s: &Session| {
            let k = world(s).player();
            ([0, 1].map(|i| f32::from_bits(k.pos()[i])), f32::from_bits(k.dirc()[2]))
        };
        let from = standing(&plain).0;
        go(&mut plain, UP, 20, |_| false);
        let up = standing(&plain);
        go(&mut plain, RIGHT, 20, |_| false);
        let ahead = seen_from((from, up.1), up.0);
        let right = seen_from(up, standing(&plain).0);
        assert!(ahead[0] > 100.0 && ahead[1].abs() < 50.0 && right[1] > 100.0, "{disc}: {ahead:?} {right:?}");
    }
}
