//! Not the game's: spots of a rule's own (docs/port/spots.md): the player
//! coming into a circle and out of it, one that goes with a person, and a
//! thing examined by the buttons. `PINEY_SHOTS=DIR` keeps a picture.

use std::sync::Once;

use piney_event::host::PcCommand;
use piney_input::Buttons;
use piney_rules::hook::{HookKind, Operate, Target};
use piney_rules::put::{Errand, Person, Put, Site, Spot, What};
use piney_rules::{Action, Cx, Hook, Manifest, Point, Rule, State};

use super::no_cheese as nc;
use super::own_menus::shot;
use super::people::read;
use super::quick_slots::{down, menus, plays, until};
use super::ride::new_game_in_field;
use super::ryu_book_covers::town;
use super::*;

const KEEPER: &str = "keeper";
/// How far before Kite the stone stands, and the middle of the well.
const STONE: i32 = 130;
const WELL: i32 = 700;

/// A well to come to, a stone to look at and someone who runs up as the well
/// is reached. Writes down what it is told.
struct Keeper;

static MANIFEST: Manifest = Manifest {
    id: KEEPER,
    name: "Keeper",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn, HookKind::SpotEntered, HookKind::SpotLeft, HookKind::Operate],
    settings: &[],
};

impl Rule for Keeper {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let mut told: Option<Vec<String>> = state.saved();
        let put = |what, by, aside| Action::Put(Put { what, at: Spot::Ahead { by, aside } });
        let (word, actions) = match hook {
            Hook::ScreenDrawn(s) if told.is_none() && !s.menu && !s.event => {
                let well = Site { who: "well".into(), radius: 250, ..Site::default() };
                let says = vec!["It is cold.".into()];
                let stone = Site { who: "stone".into(), name: "Old stone".into(), says, ..Site::default() };
                let runner = Person { who: "runner".into(), look: 41.into(), radius: 150, ..Person::default() };
                state.set_saved(&Vec::<String>::new());
                return vec![
                    put(What::Spot(well), WELL, 0),
                    put(What::Spot(stone), STONE, 0),
                    put(What::Person(runner), STONE, 500),
                ];
            }
            // A foe that comes by takes the button's target.
            Hook::ScreenDrawn(s) if s.in_battle => return vec![Action::HarmFoes(9999)],
            Hook::SpotEntered(e) => {
                assert!(e.at.is_some());
                let run = Action::Send { who: "runner".into(), errand: Errand::Run(Spot::Ahead { by: 0, aside: 60 }) };
                (format!("in {}", e.who), if e.who == "well" { vec![run] } else { Vec::new() })
            }
            Hook::SpotLeft(e) => (format!("out {}", e.who), Vec::new()),
            Hook::Operate(Operate { target: Target::Spot { rule, who }, menu: 0 }) => {
                assert_eq!(rule, KEEPER);
                (format!("on {who}"), Vec::new())
            }
            _ => return Vec::new(),
        };
        told.get_or_insert_default().push(word);
        state.set_saved(&told);
        actions
    }
}

fn told(s: &Session) -> Vec<String> {
    nc::world(s).state().rules.state(KEEPER).and_then(State::saved).unwrap_or_default()
}

fn at(s: &Session, who: &str) -> Option<Point> {
    nc::world(s).state().rules.people.iter().find(|p| p.who == who).map(|p| p.at)
}

/// Kite put so far on along the way he looked at first.
struct Way {
    from: [f32; 3],
    along: [f32; 2],
}

impl Way {
    fn of(s: &Session) -> Way {
        let from = [0, 1, 2].map(|k| f32::from_bits(nc::world(s).player().pos()[k]));
        let stone = at(s, "stone").expect("the stone");
        let along = [(stone.x as f32 - from[0]) / STONE as f32, (stone.y as f32 - from[1]) / STONE as f32];
        Way { from, along }
    }

    fn go(&self, s: &mut Session, pad: &mut Pad, by: i32) {
        let [x, y] = [0, 1].map(|k| ((self.from[k] + self.along[k] * by as f32) / 10.0) as i16);
        nc::world_mut(s).pc_command(PcCommand::Put { pc: 0, x, y, z: (self.from[2] / 10.0) as i16 });
        down(s, pad, Buttons::NONE, 5);
    }
}

fn a_walk(s: &mut Session, disc: &str) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Keeper).expect("the toy rule"));
    let v = volume_of(&s.env.iso);
    let mut pad = Pad::default();
    until(s, &mut pad, "not in play", plays);
    s.console("rule keeper on");
    until(s, &mut pad, "no stone", |s| at(s, "stone").is_some());
    let way = Way::of(s);

    // The stone is the button's, is looked at, and nobody stands there.
    until(s, &mut pad, "the stone is not the target", |s| {
        let id = nc::world(s).command_target_id();
        id.is_some_and(|id| matches!(nc::world(s).rules_target(id), Target::Spot { .. }))
    });
    down(s, &mut pad, Buttons::NONE, 40);
    shot(s, &format!("{disc}-stone"));
    down(s, &mut pad, confirm(v), 1);
    until(s, &mut pad, "nothing to read", |s| menus(s).msg.window_status != 0);
    down(s, &mut pad, Buttons::NONE, 60);
    shot(s, &format!("{disc}-reads"));
    assert_eq!(told(s), ["on stone"], "{disc}");
    read(s, &mut pad, disc);
    until(s, &mut pad, "it stays up", plays);

    // Into the well's circle: the runner's comes along with them.
    let before = told(s).len();
    way.go(s, &mut pad, WELL - 300);
    assert_eq!(told(s).len(), before, "{disc}: not there yet");
    way.go(s, &mut pad, WELL - 200);
    assert_eq!(told(s)[before..], ["in well"], "{disc}");
    until(s, &mut pad, "the runner does not come", |s| told(s).len() == before + 2);
    assert_eq!(told(s)[before + 1], "in runner", "{disc}");
    way.go(s, &mut pad, 0);
    let mut out = told(s).split_off(before + 2);
    out.sort();
    assert_eq!(out, ["out runner", "out well"], "{disc}");

    // Switched off, the stone and the circles are gone with the runner.
    s.console("rule keeper off");
    down(s, &mut pad, Buttons::NONE, 3);
    assert_eq!(at(s, "stone"), None, "{disc}");
    until(s, &mut pad, "the runner stays", |s| at(s, "runner").is_none());
    s.console("rule keeper on");
    let n = told(s).len();
    way.go(s, &mut pad, WELL);
    assert_eq!(told(s).len(), n, "{disc}: a circle is left");
}

#[test]
fn a_spot_is_come_to_and_looked_at() {
    for v in [Volume::Inf, Volume::OutJp] {
        let Some(mut s) = town(v) else { continue };
        a_walk(&mut s, &format!("{}-town", v.dir()));
    }
    for disc in ["infection-jp", "quarantine"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        a_walk(&mut s, &format!("{disc}-field"));
    }
}
