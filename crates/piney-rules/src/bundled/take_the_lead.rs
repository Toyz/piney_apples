//! "Take the lead" (issue #90): two buttons put the next of the party under
//! the pad, and Kite follows and fights on his own as they do.

use crate::action::{Action, Note};
use crate::book::State;
use crate::hook::{Button, Hook, HookKind, Member};
use crate::setting::Choice;
use crate::{Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "take_the_lead";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Take the lead",
    about: "Two buttons put the next of the party under the pad, and Kite fights on his own",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::Chord, HookKind::ButtonHeld],
    settings: &[
        Setting {
            name: "hold",
            label: "Hold",
            help: "the shoulder button held",
            kind: Kind::Choice(&[
                Choice { name: "l2", label: "L2" },
                Choice { name: "r2", label: "R2" },
                Choice { name: "l1", label: "L1" },
                Choice { name: "r1", label: "R1" },
            ]),
        },
        Setting {
            name: "press",
            label: "Press",
            help: "the button pressed with it",
            kind: Kind::Choice(&[
                Choice { name: "triangle", label: "Triangle" },
                Choice { name: "circle", label: "Circle" },
                Choice { name: "cross", label: "Cross" },
                Choice { name: "square", label: "Square" },
            ]),
        },
    ],
};

/// The two buttons, as they are set.
fn buttons(cx: &Cx<'_>) -> (Button, Button) {
    let hold = match cx.choice("hold").as_str() {
        "r2" => Button::R2,
        "l1" => Button::L1,
        "r1" => Button::R1,
        _ => Button::L2,
    };
    let press = match cx.choice("press").as_str() {
        "circle" => Button::Circle,
        "cross" => Button::Cross,
        "square" => Button::Square,
        _ => Button::Triangle,
    };
    (hold, press)
}

/// The next after the one who leads, round the party, of those who can.
fn next(party: &[Member]) -> Option<&Member> {
    let at = party.iter().position(|m| m.leads)?;
    let (before, after) = (&party[..at], &party[at + 1..]);
    after.iter().chain(before).find(|m| m.can_lead)
}

pub struct TakeTheLead;

impl Rule for TakeTheLead {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _: &mut State) -> Vec<Action> {
        let (hold, press) = buttons(cx);
        match hook {
            Hook::Chord(c) if c.on.is_none() && (c.hold, c.press) == (hold, press) => {
                next(&c.party).map_or_else(Vec::new, |m| vec![Action::Lead(m.id), Action::Taken])
            }
            Hook::ButtonHeld(b) if b.on.is_none() && b.button == hold => {
                next(&b.party).map(|m| Action::Offer { press, what: Note::Text(m.name.clone()) }).into_iter().collect()
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{ButtonHeld, Chord, Row};
    use crate::{Book, Config, Volume};
    use piney_data::save::SaveData;

    fn book(lines: &[&str]) -> (Book, Config) {
        let (mut book, mut config) = (Book::default(), Config::default());
        for l in ["on"].iter().chain(lines) {
            config.apply_line(&format!("rule {ID} {l}")).unwrap();
        }
        book.configure(&config);
        (book, config)
    }

    /// Kite, Mia and Elk: who leads, and who could.
    fn party(leads: usize, can: [bool; 3]) -> Vec<Member> {
        let who = [(0, "Kite"), (1, "Mia"), (10, "Elk")];
        let member = |(k, (id, name)): (usize, (i32, &str))| Member {
            id,
            name: name.into(),
            leads: k == leads,
            can_lead: can[k],
            hp: 50,
            max_hp: 50,
            sp: 10,
            max_sp: 10,
        };
        who.into_iter().enumerate().map(member).collect()
    }

    fn chord(book: &mut Book, hold: Button, press: Button, on: Option<Row>, party: Vec<Member>) -> Vec<Action> {
        book.hook(Volume::Inf, &Hook::Chord(Chord { hold, press, on, party }), &mut SaveData::new())
    }

    #[test]
    fn it_goes_round_those_who_can() {
        let (mut book, _) = book(&[]);
        for (leads, can, id) in [
            (0, [true; 3], Some(1)),
            (1, [true; 3], Some(10)),
            (2, [true; 3], Some(0)),
            (0, [true, false, true], Some(10)),
            (0, [true, false, false], None),
            (0, [false; 3], None),
        ] {
            let done = chord(&mut book, Button::L2, Button::Triangle, None, party(leads, can));
            assert_eq!((done.is_empty(), book.take_lead()), (id.is_none(), id), "{leads} {can:?}");
        }
    }

    #[test]
    fn its_buttons_are_set_and_only_in_play() {
        let (mut book, _) = book(&["hold r1", "press square"]);
        let all = || party(0, [true; 3]);
        assert!(chord(&mut book, Button::L2, Button::Triangle, None, all()).is_empty());
        assert!(chord(&mut book, Button::R1, Button::Square, Some(Row::Skill(30)), all()).is_empty());
        assert_eq!(chord(&mut book, Button::R1, Button::Square, None, all()), [Action::Taken]);
        let held = Hook::ButtonHeld(ButtonHeld { button: Button::R1, on: None, party: all() });
        let mia = Action::Offer { press: Button::Square, what: Note::Text("Mia".into()) };
        assert_eq!(book.hook(Volume::Inf, &held, &mut SaveData::new()), [mia]);
    }

    #[test]
    fn turned_off_it_gives_kite_back() {
        let (mut book, mut config) = book(&[]);
        chord(&mut book, Button::L2, Button::Triangle, None, party(0, [true; 3]));
        assert_eq!(book.take_lead(), Some(1));
        config.apply_line("rule quick_slots on").unwrap();
        book.configure(&config);
        assert_eq!(book.take_lead(), None, "another rule's switch is nothing to it");
        config.apply_line(&format!("rule {ID} off")).unwrap();
        book.configure(&config);
        assert_eq!(book.take_lead(), Some(0));
    }
}
