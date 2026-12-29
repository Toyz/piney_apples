//! What a script can do: a function for each of the rules' actions, the same
//! in both languages, called with plain values. The action is noted down and
//! handed over once the hook's function is done, so one that fails halfway
//! does nothing. What it can ask is in [`crate::questions`].

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use piney_rules::hook::Carried;
use piney_rules::{Action, Breakable, Drawn, Look, MailText, Note, Order, Paint, Reply, Way};
use serde::Deserialize;
use serde::de::{DeserializeOwned, Error as _};
use serde_json::Value;

use crate::air;
use crate::areas;
use crate::counters;
use crate::drawing;
use crate::foes;
use crate::harm;
use crate::healing;
use crate::limits;
use crate::menus::{self, Picked};
use crate::moves;
use crate::orders::order;
use crate::placing;
use crate::questions::Known;
use crate::ranch;
use crate::room::Room;
use crate::rules;
use crate::signs;
use crate::sounds;
use crate::town_map;
use crate::view::variant;
use crate::walkers;

/// How many actions a call may ask for.
const MOST: usize = 4096;

/// What the call under way has asked for.
#[derive(Clone, Default)]
pub(crate) struct Noted(Arc<Mutex<Asked>>);

#[derive(Default)]
pub(crate) struct Asked {
    actions: Vec<Action>,
    /// What it may still hand over.
    pub room: Room,
    /// What it may ask about; None while no hook's function runs.
    pub known: Option<Arc<Known>>,
}

impl Noted {
    /// A call begins, which may ask about this.
    pub fn begin(&self, known: Arc<Known>) {
        *self.held() = Asked { known: Some(known), ..Asked::default() };
    }

    /// Held while a value is turned into a plain one, which runs nothing of
    /// the script.
    pub fn held(&self) -> MutexGuard<'_, Asked> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The call's actions, and all as before a call.
    pub fn take(&self) -> Vec<Action> {
        std::mem::take(&mut *self.held()).actions
    }

    pub fn add(&self, a: Action) -> Result<(), String> {
        let actions = &mut self.held().actions;
        if actions.len() == MOST {
            return Err(format!("more than {MOST} actions"));
        }
        actions.push(a);
        Ok(())
    }
}

/// A script's function for an action.
pub(crate) struct Function {
    pub name: &'static str,
    /// How many values it takes.
    pub takes: usize,
    /// The first is a place in a list of the view, counted as the language
    /// counts: from 1 in Lua.
    pub place: bool,
    action: fn(Value) -> Result<Action, serde_json::Error>,
}

impl Function {
    /// The function called with `given`: its action noted.
    pub fn call(&self, noted: &Noted, given: Vec<Value>) -> Result<(), String> {
        let action = (self.action)(Value::Array(given)).map_err(|e| format!("{}: {e}", self.name))?;
        noted.add(action)
    }
}

/// `given` as what the function takes.
fn of<T: DeserializeOwned>(given: Value) -> Result<T, serde_json::Error> {
    serde_json::from_value(given)
}

/// Whose music, as `e.music` is or with its kind for a name:
/// `{ Town = { .. } }`.
fn music(given: Value) -> Result<Action, serde_json::Error> {
    let (whose,): (Value,) = of(given)?;
    of(variant(whose)).map(Action::Music)
}

fn signal(given: Value) -> Result<Action, serde_json::Error> {
    let (name, value) = of(given)?;
    Ok(Action::Signal { name, value })
}

/// One number, or a list of them.
#[derive(Deserialize)]
#[serde(untagged, expecting = "a number or a list of them")]
enum Numbers {
    One(usize),
    All(Vec<usize>),
}

fn all_of(n: Numbers) -> Vec<usize> {
    match n {
        Numbers::One(n) => vec![n],
        Numbers::All(all) => all,
    }
}

/// The most values a function or a question takes.
pub(crate) const VALUES: usize = 4;

pub(crate) const FUNCTIONS: [Function; 103] = [
    Function { name: "signal", takes: 2, place: false, action: signal },
    Function { name: "menu", takes: 1, place: false, action: menus::menu },
    Function { name: "say", takes: 2, place: false, action: menus::say },
    Function { name: "shop", takes: 1, place: false, action: counters::shop },
    Function { name: "trade", takes: 1, place: false, action: counters::trade },
    Function { name: "open_page", takes: 1, place: false, action: counters::open_page },
    Function { name: "add_row", takes: 1, place: false, action: menus::add_row },
    Function { name: "put_foe", takes: 2, place: false, action: placing::foe },
    Function { name: "put_chest", takes: 2, place: false, action: placing::chest },
    Function { name: "put_portal", takes: 2, place: false, action: placing::portal },
    Function { name: "put_person", takes: 2, place: false, action: placing::person },
    Function { name: "put_spot", takes: 2, place: false, action: placing::site },
    Function { name: "walk_to", takes: 2, place: false, action: placing::walk },
    Function { name: "run_to", takes: 2, place: false, action: placing::run },
    Function { name: "send_away", takes: 1, place: false, action: placing::send_away },
    Function { name: "walkers", takes: 1, place: false, action: walkers::walkers },
    Function { name: "ranch", takes: 1, place: false, action: ranch::ranch },
    Function { name: "town_map", takes: 1, place: false, action: town_map::town_map },
    Function { name: "bring", takes: 1, place: false, action: foes::bring },
    Function { name: "make_foe", takes: 1, place: false, action: foes::make },
    Function { name: "scale_foe", takes: 1, place: false, action: foes::scale },
    Function { name: "scale_harm", takes: 1, place: false, action: harm::scale },
    Function { name: "scale_pace", takes: 1, place: false, action: harm::pace },
    Function { name: "harm", takes: 2, place: false, action: harm::harm },
    Function { name: "scale_healing", takes: 1, place: false, action: healing::scale },
    Function { name: "carry_limit", takes: 1, place: false, action: limits::limit },
    Function { name: "air", takes: 1, place: false, action: air::air },
    Function {
        name: "clear_scenery",
        takes: 2,
        place: false,
        action: |v| of(v).map(|(which, gone)| Action::ClearScenery { which: all_of(which), gone }),
    },
    Function { name: "play_music", takes: 1, place: false, action: sounds::play_music },
    Function { name: "play_sound", takes: 1, place: false, action: sounds::play_sound },
    Function { name: "stop_sound", takes: 1, place: false, action: |v| of(v).map(|(name,)| Action::StopSound(name)) },
    Function { name: "show_button", takes: 2, place: false, action: signs::show_button },
    Function { name: "make_area", takes: 1, place: false, action: areas::make },
    Function { name: "foes", takes: 1, place: false, action: |v| of(v).map(|(rows,)| Action::Foes(rows)) },
    Function { name: "instead", takes: 2, place: false, action: |v| of(v).map(Action::Instead) },
    Function { name: "remove", takes: 1, place: false, action: |v| of(v).map(|(handle,)| Action::Remove(handle)) },
    Function {
        name: "breakables",
        takes: 1,
        place: false,
        action: |v| {
            let (all,): (Vec<Stand>,) = of(v)?;
            Ok(Action::Breakables(all.into_iter().map(Breakable::from).collect()))
        },
    },
    Function {
        name: "deliver",
        takes: 2,
        place: false,
        action: |v| {
            let (key, m): (String, Mail) = of(v)?;
            let (photo, picture) = match m.photo {
                Photo::Game(n) if PHOTOS.contains(&n) => (n, None),
                Photo::Game(n) => {
                    return Err(serde_json::Error::custom(format!("no photo {n}: they are 0 to 29")));
                }
                Photo::Own(name) => (NOBODY, Some(name)),
            };
            if m.replies.len() > 2 {
                return Err(serde_json::Error::custom(format!("{} replies: a mail has at most 2", m.replies.len())));
            }
            let replies = m.replies.into_iter().map(|r| Reply { title: r.title, from: r.from, lines: lines(&r.text) });
            let mail = MailText {
                title: m.title,
                from: m.from,
                photo,
                picture,
                lines: lines(&m.text),
                replies: replies.collect(),
            };
            Ok(Action::Deliver { key, mail, read: m.read, order: m.order.into() })
        },
    },
    Function { name: "mark_read", takes: 1, place: false, action: |v| of(v).map(|(key,)| Action::MarkRead { key }) },
    Function {
        name: "use_item",
        takes: 2,
        place: false,
        action: |v| of(v).map(|(cat, id)| Action::UseItem { cat, id }),
    },
    Function {
        name: "fade",
        takes: 2,
        place: false,
        action: |v| of::<(Drawn, _)>(v).map(|(drawn, colour)| Action::Look(Look::Fog { drawn, colour })),
    },
    Function {
        name: "picture",
        takes: 2,
        place: false,
        action: |v| of::<(_, Paint)>(v).map(|(name, paint)| Action::Look(Look::Picture { name, paint })),
    },
    Function {
        name: "model",
        takes: 2,
        place: false,
        action: |v| {
            let (name, instead) = of::<(_, Instead)>(v)?;
            Ok(Action::Look(Look::Model { name, instead: instead.shape()? }))
        },
    },
    Function {
        name: "wear",
        takes: 2,
        place: false,
        action: |v| of(v).map(|(name, shape)| Action::Look(Look::Beside { name, shape })),
    },
    Function { name: "colour", takes: 1, place: false, action: |v| of(v).map(|(c,)| Action::Colour(c)) },
    Function { name: "icon", takes: 1, place: false, action: |v| of::<(Picked,)>(v)?.0.icon().map(Action::Icon) },
    Function { name: "reveal", takes: 1, place: true, action: |v| of(v).map(|(place,)| Action::Reveal(place)) },
    Function { name: "infection", takes: 1, place: false, action: |v| of(v).map(|(n,)| Action::Infection(n)) },
    Function { name: "experience", takes: 1, place: false, action: |v| of(v).map(|(n,)| Action::Experience(n)) },
    Function { name: "pass", takes: 0, place: false, action: |_| Ok(Action::Pass) },
    Function { name: "push", takes: 1, place: false, action: |v| of(v).map(|(pushed,)| Action::Push(pushed)) },
    Function { name: "list_area", takes: 1, place: false, action: |v| of(v).map(|(n,)| Action::ListArea(n)) },
    Function { name: "sells", takes: 1, place: false, action: |v| of(v).map(|(all,)| Action::Sells(all)) },
    Function { name: "towns", takes: 1, place: false, action: |v| of(v).map(|(all,)| Action::Towns(all)) },
    Function { name: "lead", takes: 1, place: false, action: |v| of(v).map(|(id,)| Action::Lead(id)) },
    Function {
        name: "heal",
        takes: 3,
        place: false,
        action: |v| of(v).map(|(member, hp, sp)| Action::Heal { member, hp, sp }),
    },
    Function {
        name: "give_item",
        takes: 4,
        place: false,
        action: |v| of(v).map(|(member, cat, id, count)| Action::GiveItem { member, item: Carried { cat, id, count } }),
    },
    Function {
        name: "take_item",
        takes: 4,
        place: false,
        action: |v| of(v).map(|(member, cat, id, count)| Action::TakeItem { member, item: Carried { cat, id, count } }),
    },
    Function { name: "give_gold", takes: 1, place: false, action: |v| of(v).map(|(n,)| Action::Gold(n)) },
    Function {
        name: "raise",
        takes: 3,
        place: false,
        action: |v| of(v).map(|(member, stat, by)| Action::Raise { member, stat, by }),
    },
    Function { name: "give_word", takes: 1, place: false, action: |v| of(v).map(|(n,)| Action::GiveWord(n)) },
    Function { name: "revive", takes: 1, place: false, action: |v| of(v).map(|(id,)| Action::Revive(id)) },
    Function {
        name: "unharmed",
        takes: 2,
        place: false,
        action: |v| of(v).map(|(member, on)| Action::Unharmed { member, on }),
    },
    Function { name: "move_as", takes: 2, place: false, action: moves::move_as },
    Function {
        name: "set_class",
        takes: 3,
        place: false,
        action: |v| of(v).map(|(member, class, weapon)| Action::SetClass { member, class, weapon }),
    },
    Function {
        name: "give_experience",
        takes: 2,
        place: false,
        action: |v| of(v).map(|(member, by)| Action::GiveExperience { member, by }),
    },
    Function { name: "give_address", takes: 1, place: false, action: |v| of(v).map(|(id,)| Action::GiveAddress(id)) },
    Function { name: "join", takes: 1, place: false, action: |v| of(v).map(|(id,)| Action::Join(id)) },
    Function { name: "part", takes: 1, place: false, action: |v| of(v).map(|(id,)| Action::Part(id)) },
    Function { name: "harm_foes", takes: 1, place: false, action: |v| of(v).map(|(hp,)| Action::HarmFoes(hp)) },
    Function { name: "break_protects", takes: 0, place: false, action: |_| Ok(Action::BreakProtects) },
    Function { name: "go_town", takes: 1, place: false, action: |v| of(v).map(|(n,)| Action::Go(Way::Town(n))) },
    Function { name: "go_area", takes: 3, place: false, action: |v| of(v).map(|w| Action::Go(Way::Area(w))) },
    Function { name: "switch_rule", takes: 2, place: false, action: rules::switch },
    Function { name: "set_rule", takes: 3, place: false, action: rules::set },
    Function { name: "music", takes: 1, place: false, action: music },
    Function { name: "room", takes: 1, place: false, action: |v| of(v).map(|(kinds,)| Action::Room(kinds)) },
    Function { name: "skills", takes: 1, place: false, action: |v| of(v).map(|(all,)| Action::Skills(all)) },
    Function { name: "ask_grunty", takes: 0, place: false, action: |_| Ok(Action::AskGrunty) },
    Function { name: "call_grunty", takes: 1, place: false, action: |v| of(v).map(|(kind,)| Action::Grunty(kind)) },
    Function { name: "search", takes: 1, place: false, action: |v| of(v).map(|(what,)| Action::Search(what)) },
    Function { name: "note", takes: 1, place: false, action: |v| of(v).map(|(text,)| Action::Note(Note::Text(text))) },
    Function {
        name: "note_icon",
        takes: 2,
        place: false,
        action: |v| {
            let (icon, text): (Picked, String) = of(v)?;
            Ok(Action::Note(Note::Pictured { icon: icon.icon()?, text }))
        },
    },
    Function {
        name: "note_item",
        takes: 3,
        place: false,
        action: |v| of(v).map(|(cat, id, count)| Action::Note(Note::Item(Carried { cat, id, count }))),
    },
    Function { name: "note_skill", takes: 1, place: false, action: |v| of(v).map(|(n,)| Action::Note(Note::Skill(n))) },
    Function {
        name: "note_order",
        takes: 1,
        place: false,
        action: |v| of(v).and_then(|(o,)| order(o)).map(|o| Action::Note(Note::Order(o))),
    },
    Function { name: "no_window", takes: 0, place: false, action: |_| Ok(Action::NoWindow) },
    Function { name: "taken", takes: 0, place: false, action: |_| Ok(Action::Taken) },
    Function { name: "use_skill", takes: 1, place: false, action: |v| of(v).map(|(n,)| Action::UseSkill(n)) },
    Function {
        name: "order_party",
        takes: 1,
        place: false,
        action: |v| of(v).and_then(|(o,)| order(o)).map(Action::OrderParty),
    },
    Function { name: "unasked", takes: 0, place: false, action: |_| Ok(Action::Unasked) },
    Function {
        name: "offer",
        takes: 2,
        place: false,
        action: |v| of(v).map(|(press, text)| Action::Offer { press, what: Note::Text(text) }),
    },
    Function {
        name: "offer_item",
        takes: 3,
        place: false,
        action: |v| {
            of(v).map(|(press, cat, id)| Action::Offer { press, what: Note::Item(Carried { cat, id, count: 1 }) })
        },
    },
    Function {
        name: "offer_skill",
        takes: 2,
        place: false,
        action: |v| of(v).map(|(press, n)| Action::Offer { press, what: Note::Skill(n) }),
    },
    Function {
        name: "offer_order",
        takes: 2,
        place: false,
        action: |v| {
            let (press, given) = of(v)?;
            Ok(Action::Offer { press, what: Note::Order(order(given)?) })
        },
    },
    Function { name: "draw_text", takes: 1, place: false, action: drawing::text },
    Function { name: "draw_box", takes: 1, place: false, action: drawing::flat },
    Function { name: "draw_window", takes: 1, place: false, action: drawing::window },
    Function { name: "draw_icon", takes: 1, place: false, action: drawing::icon },
    Function { name: "draw_picture", takes: 1, place: false, action: drawing::picture },
    Function { name: "hide_piece", takes: 1, place: false, action: |v| of(v).map(|(p,)| Action::HidePiece(p)) },
    Function {
        name: "move_piece",
        takes: 3,
        place: false,
        action: |v| of(v).map(|(piece, dx, dy)| Action::MovePiece { piece, by: [dx, dy] }),
    },
    Function { name: "size_piece", takes: 2, place: false, action: drawing::size },
];

/// A breakable as a script says it: `"game"`, `"broken"` or the row it
/// stands with.
#[derive(Deserialize)]
#[serde(untagged, expecting = "a breakable is \"game\", \"broken\" or a row")]
enum Stand {
    Row(i32),
    Named(Named),
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Named {
    Game,
    Broken,
}

impl From<Stand> for Breakable {
    fn from(s: Stand) -> Breakable {
        match s {
            Stand::Row(row) => Breakable::Stands(row),
            Stand::Named(Named::Game) => Breakable::Game,
            Stand::Named(Named::Broken) => Breakable::Broken,
        }
    }
}

/// A mail as a script writes it: its text in one piece.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mail {
    title: String,
    from: String,
    text: String,
    #[serde(default)]
    photo: Photo,
    #[serde(default)]
    read: bool,
    #[serde(default)]
    order: Place,
    #[serde(default)]
    replies: Vec<Answer>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    title: String,
    from: String,
    text: String,
}

/// The senders' photos the desktop has (`CMP_xddphot01` to `30`).
const PHOTOS: std::ops::Range<i32> = 0..30;

/// The photo the games' anonymous mails have: that there is none.
const NOBODY: i32 = 18;

/// What a model of the game's is drawn as.
#[derive(Deserialize)]
#[serde(untagged, expecting = "a model is drawn as a shape of the mod's, by its name, or false for not at all")]
enum Instead {
    Shape(String),
    Drawn(bool),
}

impl Instead {
    fn shape(self) -> Result<Option<String>, serde_json::Error> {
        match self {
            Instead::Shape(name) => Ok(Some(name)),
            Instead::Drawn(false) => Ok(None),
            Instead::Drawn(true) => Err(serde_json::Error::custom("a model is drawn as it is without being asked")),
        }
    }
}

/// The sender's: one of the game's, or a picture of the mod's own.
#[derive(Deserialize)]
#[serde(untagged, expecting = "a photo is a number or a picture's name")]
enum Photo {
    Game(i32),
    Own(String),
}

impl Default for Photo {
    fn default() -> Photo {
        Photo::Game(NOBODY)
    }
}

/// Where in the box: `"last"`, `"first"`, `{ before = 5 }`, `{ after = 5 }`.
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Place {
    #[default]
    Last,
    First,
    Before(u16),
    After(u16),
}

impl From<Place> for Order {
    fn from(p: Place) -> Order {
        match p {
            Place::Last => Order::Last,
            Place::First => Order::First,
            Place::Before(n) => Order::Before(n),
            Place::After(n) => Order::After(n),
        }
    }
}

/// The widest line the mailer shows.
const WIDE: usize = 34;

/// A mail's text laid out as the game's are: a blank line first and last,
/// the lines the script broke kept and the longer ones broken at a space.
fn lines(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    for given in text.trim_matches('\n').split('\n') {
        let mut words = given.split(' ');
        let mut line = words.next().unwrap_or_default().to_string();
        for word in words {
            if wide(&line) + 1 + wide(word) > WIDE {
                out.push(std::mem::take(&mut line));
            } else {
                line.push(' ');
            }
            line.push_str(word);
        }
        out.push(line);
    }
    out.push(String::new());
    out
}

/// How many characters of it show: none for a colour's `#Y`, and as many as
/// a long name for `#0` and `#1`, the character's and the player's.
fn wide(s: &str) -> usize {
    const NAME: usize = 8;
    let mut n = 0;
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        n += match (c, if c == '#' { chars.next() } else { None }) {
            ('#', Some('0' | '1')) => NAME,
            ('#', _) => 0,
            _ => 1,
        };
    }
    n
}

#[cfg(test)]
mod tests {
    use piney_rules::Air;
    use piney_rules::area::Wish;
    use piney_rules::harm::{Fighter, Share, Side};
    use piney_rules::hook::{Button, Command, Music, PartyOrder, Row, Sought};
    use piney_rules::menu::{Icon, Menu, Page};
    use piney_rules::put::{Errand, Might, Monster, Person, Powers, Put, Site, Spot, Traits, What};
    use piney_rules::screen::{Drawing, Figure, Piece};
    use piney_rules::sign::Shown;
    use piney_rules::sound::{Sound, Source, Tune};
    use piney_rules::walkers::Walkers;
    use piney_rules::{Class, Stat, Value as Kept};
    use serde_json::json;

    use super::*;

    /// The function that does an action: a new action without one does not
    /// build here.
    fn name_of(a: &Action) -> Option<&'static str> {
        Some(match a {
            Action::Remove(_) => "remove",
            Action::Breakables(_) => "breakables",
            Action::Deliver { .. } => "deliver",
            Action::MarkRead { .. } => "mark_read",
            Action::UseItem { .. } => "use_item",
            Action::Look(Look::Fog { .. }) => "fade",
            Action::Look(Look::Picture { .. }) => "picture",
            Action::Look(Look::Model { .. }) => "model",
            Action::Look(Look::Beside { .. }) => "wear",
            Action::Colour(_) => "colour",
            Action::Icon(_) => "icon",
            Action::Reveal(_) => "reveal",
            Action::Infection(_) => "infection",
            Action::Experience(_) => "experience",
            Action::Push(_) => "push",
            Action::Pass => "pass",
            Action::Skills(_) => "skills",
            Action::Room(_) => "room",
            Action::Sells(_) => "sells",
            Action::Towns(_) => "towns",
            Action::Music(_) => "music",
            Action::ListArea(_) => "list_area",
            Action::AskGrunty => "ask_grunty",
            Action::Grunty(_) => "call_grunty",
            Action::Search(_) => "search",
            Action::Note(Note::Text(_)) => "note",
            Action::Note(Note::Pictured { .. }) => "note_icon",
            Action::Note(Note::Item(_)) => "note_item",
            Action::Note(Note::Skill(_)) => "note_skill",
            Action::Note(Note::Order(_)) => "note_order",
            Action::NoWindow => "no_window",
            Action::Taken => "taken",
            Action::UseSkill(_) => "use_skill",
            Action::OrderParty(_) => "order_party",
            Action::Unasked => "unasked",
            Action::Lead(_) => "lead",
            Action::Heal { .. } => "heal",
            Action::Revive(_) => "revive",
            Action::Unharmed { .. } => "unharmed",
            Action::MoveAs { .. } => "move_as",
            Action::SetClass { .. } => "set_class",
            Action::Air(_) => "air",
            Action::PlayMusic(_) => "play_music",
            Action::PlaySound(_) => "play_sound",
            Action::StopSound(_) => "stop_sound",
            Action::ClearScenery { .. } => "clear_scenery",
            Action::ShowButton(..) => "show_button",
            Action::GiveExperience { .. } => "give_experience",
            Action::GiveAddress(_) => "give_address",
            Action::Join(_) => "join",
            Action::Part(_) => "part",
            Action::HarmFoes(_) => "harm_foes",
            Action::BreakProtects => "break_protects",
            Action::Go(Way::Town(_)) => "go_town",
            Action::Go(Way::Area(_)) => "go_area",
            Action::SetRule { setting: None, .. } => "switch_rule",
            Action::SetRule { setting: Some(_), .. } => "set_rule",
            Action::GiveItem { .. } => "give_item",
            Action::TakeItem { .. } => "take_item",
            Action::Gold(_) => "give_gold",
            Action::Raise { .. } => "raise",
            Action::GiveWord(_) => "give_word",
            Action::Offer { what: Note::Text(_) | Note::Pictured { .. }, .. } => "offer",
            Action::Offer { what: Note::Item(_), .. } => "offer_item",
            Action::Offer { what: Note::Skill(_), .. } => "offer_skill",
            Action::Offer { what: Note::Order(_), .. } => "offer_order",
            Action::Show(d) => match &d.what {
                Figure::Text { .. } => "draw_text",
                Figure::Box(_) => "draw_box",
                Figure::Window(_) => "draw_window",
                Figure::Icon(_) => "draw_icon",
                Figure::Picture(_) => "draw_picture",
            },
            Action::HidePiece(_) => "hide_piece",
            Action::Menu(Menu { page: Page::Shop(_), .. }) => "shop",
            Action::Menu(Menu { page: Page::Trade(_), .. }) => "trade",
            Action::Menu(Menu { page: Page::Counter(_), .. }) => "open_page",
            Action::Menu(m) if m.name.is_empty() => "say",
            Action::Menu(_) => "menu",
            Action::AddRow(_) => "add_row",
            Action::MovePiece { .. } => "move_piece",
            Action::SizePiece { .. } => "size_piece",
            Action::Put(p) => match p.what {
                What::Foe(_) => "put_foe",
                What::Chest { .. } => "put_chest",
                What::Portal(_) => "put_portal",
                What::Person(_) => "put_person",
                What::Spot(_) => "put_spot",
            },
            Action::Send { errand, .. } => match errand {
                Errand::Walk(_) => "walk_to",
                Errand::Run(_) => "run_to",
                Errand::Leave => "send_away",
            },
            Action::Bring(_) => "bring",
            Action::Make(_) => "make_foe",
            Action::Scale(_) => "scale_foe",
            Action::ScaleHarm(_) => "scale_harm",
            Action::ScalePace(_) => "scale_pace",
            Action::Harm { .. } => "harm",
            Action::ScaleHealing(_) => "scale_healing",
            Action::CarryLimit(_) => "carry_limit",
            Action::Walkers(_) => "walkers",
            Action::Ranch(_) => "ranch",
            Action::TownMap(_) => "town_map",
            Action::Signal { .. } => "signal",
            Action::MakeArea(_) => "make_area",
            Action::Foes(_) => "foes",
            Action::Instead(_) => "instead",
            // A question's (`call_rule`), and a migration's, of the port's own
            // older data.
            Action::As { .. } | Action::Claim { .. } => return None,
        })
    }

    fn does(name: &str, given: Value) -> Result<Action, String> {
        let f = FUNCTIONS.iter().find(|f| f.name == name).expect(name);
        let Value::Array(given) = given else { panic!("a list") };
        assert_eq!(f.takes, given.len(), "{name}");
        let noted = Noted::default();
        f.call(&noted, given)?;
        let action = noted.take().pop().expect("noted");
        assert_eq!(name_of(&action), Some(name));
        Ok(action)
    }

    #[test]
    fn every_function_does_its_action() {
        assert_eq!(does("remove", json!([7])), Ok(Action::Remove(7)));
        let word = Action::Signal { name: "robbed".into(), value: json!({ "gold": 5 }) };
        assert_eq!(does("signal", json!(["robbed", { "gold": 5 }])), Ok(word));
        let all = vec![Breakable::Game, Breakable::Broken, Breakable::Stands(41)];
        assert_eq!(does("breakables", json!([["game", "broken", 41]])), Ok(Action::Breakables(all)));
        assert_eq!(does("mark_read", json!(["hello"])), Ok(Action::MarkRead { key: "hello".into() }));
        assert_eq!(does("use_item", json!([13, 2])), Ok(Action::UseItem { cat: 13, id: 2 }));
        let fog = Look::Fog { drawn: Drawn::Added, colour: [0, 0, 0] };
        assert_eq!(does("fade", json!(["Added", [0, 0, 0]])), Ok(Action::Look(fog)));
        let paint = Paint { hue: 120, unlike: Some("TEX_ctu1bodyc1".into()), ..Paint::default() };
        let picture = Look::Picture { name: "TEX_ctu1body".into(), paint };
        let given = json!(["TEX_ctu1body", { "hue": 120, "unlike": "TEX_ctu1bodyc1" }]);
        assert_eq!(does("picture", given), Ok(Action::Look(picture)));
        let model = |instead: Option<&str>| {
            let (name, instead) = ("ctu1body".into(), instead.map(String::from));
            Ok(Action::Look(Look::Model { name, instead }))
        };
        assert_eq!(does("model", json!(["ctu1body", "kite"])), model(Some("kite")));
        assert_eq!(does("model", json!(["ctu1body", false])), model(None));
        assert!(does("model", json!(["ctu1body", true])).is_err());
        let hat = Look::Beside { name: "ctu1body".into(), shape: "hat".into() };
        assert_eq!(does("wear", json!(["ctu1body", "hat"])), Ok(Action::Look(hat)));
        assert_eq!(does("colour", json!([[72, 128, 72]])), Ok(Action::Colour([72, 128, 72])));
        assert_eq!(does("icon", json!([12])), Ok(Action::Icon(Icon::Item(12))));
        assert_eq!(does("icon", json!(["blade"])), Ok(Action::Icon(Icon::Picture("blade".into()))));
        assert_eq!(does("reveal", json!([3])), Ok(Action::Reveal(3)));
        assert_eq!(does("infection", json!([99])), Ok(Action::Infection(99)));
        assert_eq!(does("experience", json!([260])), Ok(Action::Experience(260)));
        assert_eq!(does("push", json!([true])), Ok(Action::Push(true)));
        assert_eq!(does("pass", json!([])), Ok(Action::Pass));
        assert_eq!(does("list_area", json!([36])), Ok(Action::ListArea(36)));
        assert_eq!(does("no_window", json!([])), Ok(Action::NoWindow));
        assert_eq!(does("note", json!(["Hello"])), Ok(Action::Note(Note::Text("Hello".into()))));
        let letter = Note::Pictured { icon: Icon::Picture("letter".into()), text: "Mail".into() };
        assert_eq!(does("note_icon", json!(["letter", "Mail"])), Ok(Action::Note(letter)));
        let two = Carried { cat: 13, id: 4, count: 2 };
        assert_eq!(does("note_item", json!([13, 4, 2])), Ok(Action::Note(Note::Item(two))));
        assert_eq!(does("note_skill", json!([30])), Ok(Action::Note(Note::Skill(30))));
        assert_eq!(does("taken", json!([])), Ok(Action::Taken));
        assert_eq!(does("use_skill", json!([30])), Ok(Action::UseSkill(30)));
        assert_eq!(does("unasked", json!([])), Ok(Action::Unasked));
        let magic = PartyOrder { to: Some(1), order: Command::Skill(30) };
        let scatter = PartyOrder { to: None, order: Command::Scatter };
        assert_eq!(does("order_party", json!([{ "to": 1, "skill": 30 }])), Ok(Action::OrderParty(magic)));
        assert_eq!(does("order_party", json!([{ "order": "Scatter" }])), Ok(Action::OrderParty(scatter)));
        // A row of a page as a hook's view has it.
        for order in [magic, scatter] {
            let row = crate::view::view(&Row::Order(order)).unwrap();
            assert_eq!(does("order_party", json!([row])), Ok(Action::OrderParty(order)));
        }
        assert_eq!(does("note_order", json!([{ "order": "Scatter" }])), Ok(Action::Note(Note::Order(scatter))));
        for (wrong, why) in [
            (json!([{ "to": 1 }]), "either the name"),
            (json!([{ "order": "Scatter", "skill": 30 }]), "either the name"),
            (json!([{ "order": "Run" }]), "unknown variant `Run`"),
            (json!([{ "whom": 1, "order": "Scatter" }]), "unknown field `whom`"),
        ] {
            let e = does("order_party", wrong).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
        assert_eq!(does("lead", json!([3])), Ok(Action::Lead(3)));
        let potion = Carried { cat: 10, id: 0, count: 3 };
        assert_eq!(does("give_item", json!([2, 10, 0, 3])), Ok(Action::GiveItem { member: 2, item: potion }));
        assert_eq!(does("take_item", json!([0, 10, 0, 3])), Ok(Action::TakeItem { member: 0, item: potion }));
        assert_eq!(does("give_gold", json!([-500])), Ok(Action::Gold(-500)));
        let raised = Action::Raise { member: 1, stat: Stat::PhysicalAttack, by: 10 };
        assert_eq!(does("raise", json!([1, "physical_attack", 10])), Ok(raised));
        assert!(does("raise", json!([1, "luck", 10])).unwrap_err().contains("unknown variant `luck`"));
        assert_eq!(does("give_word", json!([12])), Ok(Action::GiveWord(12)));
        assert_eq!(does("heal", json!([0, 30, 5])), Ok(Action::Heal { member: 0, hp: 30, sp: 5 }));
        assert_eq!(does("revive", json!([1])), Ok(Action::Revive(1)));
        assert_eq!(does("unharmed", json!([0, true])), Ok(Action::Unharmed { member: 0, on: true }));
        let sword = |set: Option<&str>| Ok(Action::MoveAs { member: 0, set: set.map(String::from) });
        assert_eq!(does("move_as", json!([0, "Sword"])), sword(Some("sword")), "as its folder is called");
        assert_eq!(does("move_as", json!([0, null])), sword(None));
        let axe = |weapon| Ok(Action::SetClass { member: 0, class: Class::HeavyAxeman, weapon });
        assert_eq!(does("set_class", json!([0, "heavy_axeman", null])), axe(None));
        assert_eq!(does("set_class", json!([0, "heavy_axeman", 12])), axe(Some(12)));
        assert!(does("set_class", json!([0, "dancer", null])).unwrap_err().contains("unknown variant `dancer`"));
        let foggy = Air { far: Some(900), ..Air::default() };
        assert_eq!(does("air", json!([{ "far": 900 }])), Ok(Action::Air(foggy)));
        let gone = |which: &[usize]| Ok(Action::ClearScenery { which: which.to_vec(), gone: true });
        assert_eq!(does("clear_scenery", json!([7, true])), gone(&[7]));
        assert_eq!(does("clear_scenery", json!([[7, 9], true])), gone(&[7, 9]));
        assert_eq!(does("clear_scenery", json!([[], true])), gone(&[]));
        let cave = Tune { place: Some("cave".into()), battle: None };
        assert_eq!(does("play_music", json!([{ "place": "cave" }])), Ok(Action::PlayMusic(cave)));
        let bell = Sound {
            what: Source::Own("bell".into()),
            volume: 100,
            from: None,
            reach: 3000,
            loops: false,
            voice: false,
        };
        assert_eq!(does("play_sound", json!(["bell"])), Ok(Action::PlaySound(bell)));
        assert_eq!(does("stop_sound", json!(["bell"])), Ok(Action::StopSound("bell".into())));
        let key = Shown { key: true, ..Shown::default() };
        assert_eq!(does("show_button", json!(["Cross", { "key": true }])), Ok(Action::ShowButton(Button::Cross, key)));
        assert_eq!(does("give_experience", json!([2, 1500])), Ok(Action::GiveExperience { member: 2, by: 1500 }));
        assert_eq!(does("give_address", json!([5])), Ok(Action::GiveAddress(5)));
        assert_eq!(does("join", json!([5])), Ok(Action::Join(5)));
        assert_eq!(does("part", json!([5])), Ok(Action::Part(5)));
        assert_eq!(does("harm_foes", json!([300])), Ok(Action::HarmFoes(300)));
        assert_eq!(does("break_protects", json!([])), Ok(Action::BreakProtects));
        assert_eq!(does("go_town", json!([2])), Ok(Action::Go(Way::Town(2))));
        assert_eq!(does("go_area", json!([1, 60, 200])), Ok(Action::Go(Way::Area([1, 60, 200]))));
        let set = |setting: Option<&str>, to| {
            Ok(Action::SetRule { id: "buy_back".into(), setting: setting.map(Into::into), to })
        };
        assert_eq!(does("switch_rule", json!(["buy_back", true])), set(None, Kept::Bool(true)));
        assert_eq!(does("set_rule", json!(["buy_back", "price", 50])), set(Some("price"), Kept::Int(50)));
        assert_eq!(does("set_rule", json!(["buy_back", "by", "luck"])), set(Some("by"), Kept::Word("luck".into())));
        assert!(does("set_rule", json!(["buy_back", "price", 1.5])).unwrap_err().ends_with("or a choice's name"));
        let offer = |press, what| Ok(Action::Offer { press, what });
        assert_eq!(does("offer", json!(["Cross", "Hi"])), offer(Button::Cross, Note::Text("Hi".into())));
        let one = Carried { count: 1, ..two };
        assert_eq!(does("offer_item", json!(["Square", 13, 4])), offer(Button::Square, Note::Item(one)));
        assert_eq!(does("offer_skill", json!(["Circle", 30])), offer(Button::Circle, Note::Skill(30)));
        let told = json!(["Circle", { "to": 1, "skill": 30 }]);
        assert_eq!(does("offer_order", told), offer(Button::Circle, Note::Order(magic)));
        assert_eq!(does("skills", json!([[2, 3]])), Ok(Action::Skills(vec![2, 3])));
        assert_eq!(does("room", json!([300])), Ok(Action::Room(300)));
        let ware = piney_rules::hook::Ware { cat: 1, id: 9, price: 500 };
        assert_eq!(does("sells", json!([[{"cat": 1, "id": 9, "price": 500}]])), Ok(Action::Sells(vec![ware])));
        assert_eq!(does("towns", json!([[4, 5]])), Ok(Action::Towns(vec![4, 5])));
        let net_slum = Music::Town { town: 4, crisis: false };
        let viewed = crate::view::view(&net_slum).unwrap();
        for whose in [json!({ "Town": { "town": 4, "crisis": false } }), viewed] {
            assert_eq!(does("music", json!([whose])), Ok(Action::Music(net_slum)));
        }
        assert_eq!(does("music", json!([{ "what": "Story", "value": 3 }])), Ok(Action::Music(Music::Story(3))));
        assert_eq!(does("ask_grunty", json!([])), Ok(Action::AskGrunty));
        assert_eq!(does("call_grunty", json!([4])), Ok(Action::Grunty(4)));
        assert_eq!(does("search", json!(["Portal"])), Ok(Action::Search(Sought::Portal)));
        let shown = |what, colour| Ok(Action::Show(Drawing { at: [5, 6], colour, alpha: 64, behind: true, what }));
        let given = |more: Value| {
            let mut all = json!({ "x": 5, "y": 6, "alpha": 64, "behind": true });
            all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            json!([all])
        };
        let sized = |more: Value| given(json!({ "w": 70, "h": 8, "colour": more }));
        assert_eq!(does("draw_box", sized(json!([1, 2, 3]))), shown(Figure::Box([70, 8]), [1, 2, 3]));
        assert_eq!(does("draw_window", sized(json!([1, 2, 3]))), shown(Figure::Window([70, 8]), [1, 2, 3]));
        assert_eq!(does("draw_icon", given(json!({ "cat": 10 }))), shown(Figure::Icon(10), [128; 3]));
        let text = given(json!({ "text": "Hi", "align": "Centre", "large": true }));
        assert!(matches!(does("draw_text", text), Ok(Action::Show(_))));
        assert!(matches!(does("draw_picture", given(json!({ "w": 1, "h": 1, "picture": "p" }))), Ok(Action::Show(_))));
        assert_eq!(does("hide_piece", json!(["FoeBars"])), Ok(Action::HidePiece(Piece::FoeBars)));
        assert!(matches!(does("menu", json!([{ "name": "a", "rows": ["Yes"] }])), Ok(Action::Menu(_))));
        assert!(matches!(does("add_row", json!([{ "text": "Ask" }])), Ok(Action::AddRow(_))));
        let ahead = |what| Ok(Action::Put(Put { what, at: Spot::Ahead { by: 300, aside: -40 } }));
        let at = json!({ "ahead": 300, "aside": -40 });
        assert_eq!(does("put_foe", json!([12, at])), ahead(Monster::from(12).into()));
        let chest = json!([{ "item": [10, 4], "trapped": true }, at]);
        assert_eq!(does("put_chest", chest), ahead(What::Chest { item: Some([10, 4]), trapped: true }));
        assert_eq!(
            does("put_portal", json!([{ "foes": [12, 12] }, at])),
            ahead(What::Portal(Some(vec![12.into(), 12.into()])))
        );
        let (who, model) = ("rena".to_string(), Some("own".to_string()));
        let rena = Person { who, look: 40.into(), model, says: vec!["Hi.".into()], ..Person::default() };
        let given = json!([{ "who": "rena", "look": 40, "model": "own", "says": "Hi." }, at]);
        assert_eq!(does("put_person", given), ahead(What::Person(rena)));
        let well = Site { who: "well".into(), radius: 200, ..Site::default() };
        assert_eq!(does("put_spot", json!([{ "who": "well", "radius": 200 }, at])), ahead(What::Spot(well)));
        let why = does("put_spot", json!([{ "who": "well" }, at])).unwrap_err();
        assert_eq!(why, "put_spot: a spot has a radius, a name, a model, shines or is solid");
        let send = |errand| Ok(Action::Send { who: "rena".into(), errand });
        let there = Spot::Ahead { by: 300, aside: -40 };
        assert_eq!(does("walk_to", json!(["rena", at])), send(Errand::Walk(there)));
        assert_eq!(does("run_to", json!(["rena", at])), send(Errand::Run(there)));
        assert_eq!(does("send_away", json!(["rena"])), send(Errand::Leave));
        assert!(matches!(does("say", json!(["Rena", ["Hi.", "Bye."]])), Ok(Action::Menu(_))));
        assert!(matches!(does("shop", json!([{ "sells": [[10, 5]] }])), Ok(Action::Menu(_))));
        assert!(matches!(does("trade", json!([{ "offers": [{ "gives": [10, 5] }] }])), Ok(Action::Menu(_))));
        assert!(matches!(does("open_page", json!([{ "page": "Save" }])), Ok(Action::Menu(_))));
        assert_eq!(does("bring", json!([[]])), Ok(Action::Bring(Vec::new())));
        let bigger = Traits { size: Some(200), ..Traits::default() };
        assert_eq!(does("make_foe", json!([{ "size": 200 }])), Ok(Action::Make(bigger)));
        let physical = Powers { attack: Some(80), ..Powers::default() };
        let weaker = Might { hp: Some(50), physical, ..Might::default() };
        assert_eq!(does("scale_foe", json!([{ "hp": 50, "physical": { "attack": 80 } }])), Ok(Action::Scale(weaker)));
        let half = Share { by: Side::Foes, on: Side::Member(0), percent: 50 };
        assert_eq!(does("scale_harm", json!([{ "by": "Foes", "on": 0, "percent": 50 }])), Ok(Action::ScaleHarm(half)));
        assert_eq!(does("harm", json!(["by", 12.6])), Ok(Action::Harm { whom: Fighter::By, hp: 13 }));
        assert!(matches!(does("scale_pace", json!([{ "percent": 50 }])), Ok(Action::ScalePace(_))));
        assert!(matches!(does("scale_healing", json!([{ "percent": 50 }])), Ok(Action::ScaleHealing(_))));
        assert_eq!(does("walkers", json!([{}])), Ok(Action::Walkers(Walkers { count: 16, ..Walkers::default() })));
        let pen = json!({ "x": 0, "y": 0 });
        let ranch = json!([{ "route": [pen, pen], "stalls": [pen, pen, pen], "feeding": pen }]);
        assert!(matches!(does("ranch", ranch), Ok(Action::Ranch(_))));
        let map = json!([{ "picture": "isle", "scale": 1, "middle": [70, 128] }]);
        assert!(matches!(does("town_map", map), Ok(Action::TownMap(Some(_)))));
        assert!(matches!(does("carry_limit", json!([{ "cat": 10, "most": 5 }])), Ok(Action::CarryLimit(_))));
        let higher = Wish { level: Some(5), ..Wish::default() };
        assert_eq!(does("make_area", json!([{ "level": 5 }])), Ok(Action::MakeArea(higher)));
        assert_eq!(does("foes", json!([[3, 4]])), Ok(Action::Foes(vec![3, 4])));
        assert_eq!(does("instead", json!([10, 4])), Ok(Action::Instead([10, 4])));
        let moved = Action::MovePiece { piece: Piece::Map, by: [0, 40] };
        assert_eq!(does("move_piece", json!(["Map", 0, 40])), Ok(moved));
        assert_eq!(does("size_piece", json!(["Map", 75])), Ok(Action::SizePiece { piece: Piece::Map, percent: 75 }));
        let why = does("size_piece", json!(["Names", 75])).unwrap_err();
        assert!(why.starts_with("size_piece: Names has no size to give: it is Party, Target,"), "{why}");
        assert_eq!(does("size_piece", json!(["Map", 5])).unwrap_err(), "size_piece: 5 per cent: it is 25 to 300");
        let mail = json!({ "title": "Hi", "from": "A", "text": "One", "order": { "before": 5 } });
        let Ok(Action::Deliver { key, mail, read, order }) = does("deliver", json!(["hello", mail])) else { panic!() };
        assert_eq!((key.as_str(), read, order), ("hello", false, Order::Before(5)));
        let lines = vec![String::new(), "One".into(), String::new()];
        assert_eq!((mail.title.as_str(), mail.photo, mail.lines), ("Hi", 18, lines));
    }

    #[test]
    fn a_wrong_value_is_said() {
        let e = does("use_item", json!(["orb", 2])).unwrap_err();
        assert!(e.starts_with("use_item: invalid type: string \"orb\", expected i32"), "{e}");
        let e = does("deliver", json!(["k", { "title": "", "from": "", "text": "", "colour": 1 }])).unwrap_err();
        assert!(e.starts_with("deliver: unknown field `colour`"), "{e}");
        let e = does("deliver", json!(["k", { "title": "", "from": "", "text": "", "photo": 30 }])).unwrap_err();
        assert_eq!(e, "deliver: no photo 30: they are 0 to 29");
        let reply = json!({ "title": "", "from": "", "text": "" });
        let mail = json!({ "title": "", "from": "", "text": "", "replies": [reply, reply, reply] });
        assert_eq!(does("deliver", json!(["k", mail])).unwrap_err(), "deliver: 3 replies: a mail has at most 2");
        let e = does("breakables", json!([["whole"]])).unwrap_err();
        assert!(e.ends_with("a breakable is \"game\", \"broken\" or a row"), "{e}");
    }

    #[test]
    fn a_mail_is_laid_out_as_the_games() {
        let text = "\nThe #Yquick brown fox#W jumps over the lazy dog.\n\n  Two spaces in";
        let want = ["", "The #Yquick brown fox#W jumps over the", "lazy dog.", "", "  Two spaces in", ""];
        assert_eq!(lines(text), want);
        assert_eq!((wide("The #Yquick brown fox#W jumps over the"), wide("Hi #0!")), (34, 12));
    }
}
