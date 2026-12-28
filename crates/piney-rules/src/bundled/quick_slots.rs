//! "Quick slots" (issue #87): sixteen places for an item, a skill or an order
//! to the party, one for each face button with each shoulder button held. A
//! place is filled over a row of the Items, the Skills or the CHAT pages and
//! used in play, both with the same two buttons.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::action::{Action, Note};
use crate::book::State;
use crate::hook::{Button, Carried, Hook, HookKind, PartyOrder, Row};
use crate::{Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "quick_slots";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Quick slots",
    about: "Items, skills and orders to the party on a shoulder button and a face button together",
    on_by_default: false,
    cheat: false,
    carries: true,
    hooks: &[HookKind::Chord, HookKind::ButtonHeld],
    settings: &[
        Setting {
            name: "ask",
            label: "Ask for the target",
            help: "off, it goes to the target the action button is on, or to the nearest it can go to",
            kind: Kind::Switch(true),
        },
        Setting {
            name: "show",
            label: "Show the slots",
            help: "in play, what a shoulder button's slots hold is shown at the side while it is held",
            kind: Kind::Switch(true),
        },
    ],
};

/// The face buttons from the top of the list down.
const FACES: [Button; 4] = [Button::Triangle, Button::Circle, Button::Cross, Button::Square];

/// What a slot holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Held {
    Item(i32, i32),
    Skill(i32),
    Order(PartyOrder),
}

/// The slots of each shoulder button, in the order of [`FACES`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
struct Slots(BTreeMap<Button, [Option<Held>; 4]>);

impl Slots {
    fn row(&self, hold: Button) -> [Option<Held>; 4] {
        self.0.get(&hold).copied().unwrap_or_default()
    }

    fn get(&self, hold: Button, press: Button) -> Option<Held> {
        FACES.iter().zip(self.row(hold)).find(|(f, _)| **f == press).and_then(|(_, h)| h)
    }

    /// The slot filled with `held`, or emptied where it holds that already.
    fn turn(&mut self, hold: Button, press: Button, held: Held) {
        let row = self.0.entry(hold).or_default();
        if let Some((_, slot)) = FACES.iter().zip(row).find(|(f, _)| **f == press) {
            *slot = if *slot == Some(held) { None } else { Some(held) };
        }
    }
}

pub struct QuickSlots;

impl Rule for QuickSlots {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        if !cx.on {
            return Vec::new();
        }
        let mut slots: Slots = state.saved();
        match hook {
            Hook::Chord(c) => match c.on {
                None => slots.get(c.hold, c.press).map_or_else(Vec::new, |held| {
                    let used = match held {
                        Held::Item(cat, id) => Action::UseItem { cat, id },
                        Held::Skill(n) => Action::UseSkill(n),
                        Held::Order(o) => Action::OrderParty(o),
                    };
                    let unasked = (!cx.switch("ask")).then_some(Action::Unasked);
                    std::iter::once(used).chain(unasked).collect()
                }),
                Some(row) => {
                    let held = match row {
                        Row::Item { item, usable: true } => Some(Held::Item(item.cat, item.id)),
                        Row::Item { usable: false, .. } => None,
                        Row::Skill(n) => Some(Held::Skill(n)),
                        Row::Order(o) => Some(Held::Order(o)),
                    };
                    if let Some(held) = held {
                        slots.turn(c.hold, c.press, held);
                        state.set_saved(&slots);
                    }
                    vec![Action::Taken]
                }
            },
            Hook::ButtonHeld(b) if b.on.is_some() || cx.switch("show") => {
                let offer = |(press, held): (&Button, Option<Held>)| {
                    let what = match held {
                        Some(Held::Item(cat, id)) => Note::Item(Carried { cat, id, count: 1 }),
                        Some(Held::Skill(n)) => Note::Skill(n),
                        Some(Held::Order(o)) => Note::Order(o),
                        // Over a page, where one is filled, the free are told too.
                        None if b.on.is_some() => Note::Text("-".into()),
                        None => return None,
                    };
                    Some(Action::Offer { press: *press, what })
                };
                FACES.iter().zip(slots.row(b.button)).filter_map(offer).collect()
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{ButtonHeld, Chord, Command};
    use crate::{Book, Config, Volume};
    use piney_data::save::SaveData;

    const DRINK: Carried = Carried { cat: 10, id: 0, count: 4 };

    fn book(lines: &[&str]) -> Book {
        let (mut book, mut config) = (Book::default(), Config::default());
        for l in ["on"].iter().chain(lines) {
            config.apply_line(&format!("rule quick_slots {l}")).unwrap();
        }
        book.configure(&config);
        book
    }

    fn chord(book: &mut Book, hold: Button, press: Button, on: Option<Row>) -> Vec<Action> {
        book.hook(Volume::Inf, &Hook::Chord(Chord { hold, press, on, party: Vec::new() }), &mut SaveData::new())
    }

    fn held(book: &mut Book, button: Button, on: Option<Row>) -> Vec<Action> {
        book.hook(Volume::Inf, &Hook::ButtonHeld(ButtonHeld { button, on, party: Vec::new() }), &mut SaveData::new())
    }

    #[test]
    fn a_slot_is_filled_over_a_page_and_used_in_play() {
        let (drink, spell) = (Row::Item { item: DRINK, usable: true }, Row::Skill(30));
        let mut b = book(&[]);
        assert_eq!(chord(&mut b, Button::L1, Button::Cross, None), [], "an empty slot is the game's");
        assert_eq!(chord(&mut b, Button::L1, Button::Cross, Some(drink)), [Action::Taken]);
        assert_eq!(chord(&mut b, Button::R2, Button::Cross, Some(spell)), [Action::Taken]);
        assert_eq!(chord(&mut b, Button::L1, Button::Cross, None), [Action::UseItem { cat: 10, id: 0 }]);
        assert_eq!(chord(&mut b, Button::R2, Button::Cross, None), [Action::UseSkill(30)]);
        // The same again empties it, another row takes its place.
        chord(&mut b, Button::L1, Button::Cross, Some(drink));
        assert_eq!(chord(&mut b, Button::L1, Button::Cross, None), []);
        chord(&mut b, Button::R2, Button::Cross, Some(drink));
        assert_eq!(chord(&mut b, Button::R2, Button::Cross, None), [Action::UseItem { cat: 10, id: 0 }]);
        // What the page would not use is not taken in.
        let sword = Row::Item { item: Carried { cat: 0, id: 1, count: 1 }, usable: false };
        assert_eq!(chord(&mut b, Button::R1, Button::Square, Some(sword)), [Action::Taken]);
        assert_eq!(chord(&mut b, Button::R1, Button::Square, None), []);
    }

    #[test]
    fn an_order_has_a_slot_as_an_item_has() {
        let mia = PartyOrder { to: Some(1), order: Command::Skill(30) };
        let all = PartyOrder { to: None, order: Command::Skills };
        let mut b = book(&["ask off"]);
        for (press, order) in [(Button::Cross, mia), (Button::Circle, all)] {
            assert_eq!(chord(&mut b, Button::R1, press, Some(Row::Order(order))), [Action::Taken]);
            assert_eq!(chord(&mut b, Button::R1, press, None), [Action::OrderParty(order), Action::Unasked]);
        }
        let offer = |press, order| Action::Offer { press, what: Note::Order(order) };
        assert_eq!(held(&mut b, Button::R1, None), [offer(Button::Circle, all), offer(Button::Cross, mia)]);
    }

    #[test]
    fn the_slots_are_shown_while_the_button_is_held() {
        let drink = Row::Item { item: DRINK, usable: true };
        let mut b = book(&[]);
        chord(&mut b, Button::L1, Button::Circle, Some(drink));
        let what = Note::Item(Carried { count: 1, ..DRINK });
        let full = Action::Offer { press: Button::Circle, what };
        assert_eq!(held(&mut b, Button::L1, None), std::slice::from_ref(&full));
        assert_eq!(held(&mut b, Button::R1, None), []);
        let free = |press| Action::Offer { press, what: Note::Text("-".into()) };
        let all = [free(Button::Triangle), full, free(Button::Cross), free(Button::Square)];
        assert_eq!(held(&mut b, Button::L1, Some(drink)), all);
    }

    #[test]
    fn its_settings_are_heard() {
        let mut b = book(&["ask off", "show off"]);
        chord(&mut b, Button::L1, Button::Cross, Some(Row::Skill(30)));
        assert_eq!(chord(&mut b, Button::L1, Button::Cross, None), [Action::UseSkill(30), Action::Unasked]);
        assert_eq!(held(&mut b, Button::L1, None), []);
        assert_eq!(held(&mut b, Button::L1, Some(Row::Skill(30))).len(), 4, "a page shows them all the same");
    }
}
