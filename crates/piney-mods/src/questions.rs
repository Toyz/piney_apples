//! What a script can ask at any hook, beside what the hook tells: a function
//! for each question, answered with a plain value from the player's save as it
//! was when the hook's function began. What the call itself has asked for is
//! done once it is over, and no answer has it yet.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use piney_data::area::AreaTables;
use piney_data::edits::{self, Node};
use piney_data::save::{EVENT_DONE, EVENT_FLAGS, bag};
use piney_data::store::{self, Table};
use piney_data::words::Step;
use piney_rules::carry::{self, Limit};
use piney_rules::chance::{self, Dice};
use piney_rules::hook::{Carried, Idol, Place};
use piney_rules::scenery::{self, Landmark};
use piney_rules::{Action, Character, Config, Cx, Manifest, Met, Others, Point, SaveData, Stand, Volume};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::actions::Noted;
use crate::again;
use crate::room::VALUES;
use crate::rules;
use crate::view::view;

/// What the answers are from.
pub(crate) struct Known {
    /// The rule that asks, and whether it is on.
    pub rule: &'static Manifest,
    pub on: bool,
    pub volume: Volume,
    pub save: SaveData,
    pub frame: u32,
    pub party: Vec<i32>,
    pub stands: Vec<Stand>,
    /// Where the people the rules have put here stand.
    pub people: Vec<Met>,
    pub place: Option<Place>,
    pub entrance: Option<Point>,
    pub idol: Option<Idol>,
    pub scenery: Arc<[Landmark]>,
    pub limits: Vec<(String, Limit)>,
    pub config: Config,
    pub others: Arc<Others>,
    /// What other rules have done as it called them, not yet among its own
    /// actions.
    pub done: Mutex<Vec<Action>>,
    /// The rule's own, thrown on as it asks.
    pub dice: Mutex<Dice>,
}

/// Whose place is asked for: one of the party, or someone of the rule's own.
#[derive(Deserialize)]
#[serde(untagged, expecting = "a member's number or a person's name")]
enum Whose {
    Member(i32),
    Person(String),
}

/// What a number goes with ([`chance::of_text`]): a text, or a number as it is
/// written.
#[derive(Deserialize)]
#[serde(untagged, expecting = "a text or a whole number first")]
enum Key {
    Number(i64),
    Text(String),
}

/// A [`Landmark`] and how far it is.
#[derive(Serialize)]
struct Near<'a> {
    id: usize,
    kind: scenery::Kind,
    at: Point,
    model: &'a str,
    away: f64,
}

/// A script's function for a question.
pub(crate) struct Question {
    pub name: &'static str,
    /// How many values it takes.
    pub takes: usize,
    answer: fn(&Known, Value) -> Result<Value, serde_json::Error>,
}

impl Question {
    /// Asked in the call of `noted` with `given`.
    pub fn ask(&self, noted: &Noted, given: Vec<Value>) -> Result<Value, String> {
        let known = noted.held().known.clone();
        let known = known.ok_or_else(|| format!("{} can only be asked in a hook's function", self.name))?;
        let answer = (self.answer)(&known, Value::Array(given)).map_err(|e| format!("{}: {e}", self.name))?;
        let done = std::mem::take(&mut *known.done.lock().unwrap_or_else(PoisonError::into_inner));
        done.into_iter().try_for_each(|a| noted.add(a))?;
        Ok(answer)
    }
}

pub(crate) const QUESTIONS: [Question; 24] = [
    Question { name: "bag", takes: 1, answer: |k, v| on(v, |(member,)| bag_of(k, member)) },
    Question {
        name: "item_count",
        takes: 3,
        answer: |k, v| {
            on(v, |(member, cat, id)| if k.has(member) { bag::get_item_num(&k.save, member, cat, id) } else { 0 })
        },
    },
    Question {
        name: "room_for",
        takes: 3,
        answer: |k, v| {
            on(
                v,
                |(member, cat, id)| {
                    if k.has(member) { carry::room(&k.limits, &k.save, (member, cat, id)).left.max(0) } else { 0 }
                },
            )
        },
    },
    Question {
        name: "character",
        takes: 1,
        answer: |k, v| on(v, |(member,)| Character::of(k.volume, &k.save, member)),
    },
    Question { name: "gold", takes: 0, answer: |k, _| Ok(Character::of(k.volume, &k.save, 0).map(|c| c.gold).into()) },
    // In seconds; the save counts sixtieths.
    Question { name: "play_time", takes: 0, answer: |k, _| Ok((f64::from(k.save.play_time()) / 60.0).into()) },
    Question { name: "party", takes: 0, answer: |k, _| serde_json::to_value(&k.party) },
    Question { name: "rules", takes: 0, answer: |k, _| serde_json::to_value(rules::rules(&k.config)) },
    Question { name: "mods", takes: 0, answer: |_, _| serde_json::to_value(again::mods()) },
    Question {
        name: "offers",
        takes: 2,
        answer: |k, v| on(v, |(rule, name): (String, String)| Others::offers(&k.cx(), &rule, &name)),
    },
    Question {
        name: "call_rule",
        takes: 3,
        answer: |k, v| {
            let (rule, name, given): (String, String, Value) = serde_json::from_value(v)?;
            let called = k.others.call(&k.cx(), &rule, &name, &given);
            let (answer, does) = called.map_err(serde::de::Error::custom)?;
            k.done.lock().unwrap_or_else(PoisonError::into_inner).push(does);
            Ok(answer)
        },
    },
    Question {
        name: "position",
        takes: 1,
        answer: |k, v| {
            on(v, |(whose,)| match whose {
                Whose::Member(m) => k.stands.iter().find(|s| s.member == m).map(|s| s.at),
                Whose::Person(who) => k.people.iter().find(|p| p.rule == k.rule.id && p.who == who).map(|p| p.at),
            })
        },
    },
    Question { name: "place", takes: 0, answer: |k, _| view(&k.place) },
    Question { name: "entrance", takes: 0, answer: |k, _| serde_json::to_value(k.entrance) },
    Question { name: "statue", takes: 0, answer: |k, _| serde_json::to_value(k.idol) },
    Question {
        name: "scenery",
        takes: 2,
        answer: |k, v| {
            on(v, |(at, within)| {
                let near = scenery::near(&k.scenery, at, within);
                near.into_iter()
                    .map(|(away, &Landmark { id, kind, at, ref model })| Near { id, kind, at, model, away })
                    .collect::<Vec<_>>()
            })
        },
    },
    Question {
        name: "has_word",
        takes: 1,
        answer: |k, v| on(v, |(n,): (i32,)| usize::try_from(n).is_ok_and(|n| k.save.word(n))),
    },
    Question {
        name: "word",
        takes: 1,
        answer: |k, v| {
            on(v, |(text,): (String,)| AreaTables::of(k.volume).words.iter().find(|w| w.text == text).map(|w| w.id))
        },
    },
    Question {
        name: "word_text",
        takes: 1,
        answer: |k, v| on(v, |(n,): (i32,)| AreaTables::of(k.volume).words.iter().find(|w| w.id == n).map(|w| w.text)),
    },
    Question {
        name: "game_table",
        takes: 1,
        answer: |k, v| {
            let (place,): (String,) = serde_json::from_value(v)?;
            table(k.volume, &place).map_err(serde::de::Error::custom)
        },
    },
    Question {
        name: "row",
        takes: 1,
        answer: |k, v| on(v, |(place,): (String,)| edits::names(k.volume).get(&place).copied()),
    },
    Question {
        name: "event_over",
        takes: 1,
        answer: |k, v| on(v, |(n,): (usize,)| n < EVENT_FLAGS && k.save.event_flag(n) & EVENT_DONE != 0),
    },
    Question {
        name: "random",
        takes: 2,
        answer: |k, v| {
            let (from, to) = serde_json::from_value(v)?;
            let mut dice = k.dice.lock().unwrap_or_else(PoisonError::into_inner);
            thrown(dice.throw(k.rule.id, k.frame, from..=to), from, to)
        },
    },
    Question {
        name: "random_for",
        takes: 3,
        answer: |_, v| {
            let (key, from, to) = serde_json::from_value(v)?;
            let key = match key {
                Key::Number(n) => n.to_string(),
                Key::Text(text) => text,
            };
            thrown(chance::of_text(&key, from..=to), from, to)
        },
    },
];

/// What came up of the numbers `from` to `to`.
fn thrown(n: Option<i64>, from: i64, to: i64) -> Result<Value, serde_json::Error> {
    n.map(Value::from).ok_or_else(|| serde::de::Error::custom(format!("there is no number from {from} to {to}")))
}

/// What stands at `place` of the game's tables as they are in play, the mods'
/// changes in them; past a `*`, what stands there in each row. None for a
/// place there is not.
fn table(v: Volume, place: &str) -> Result<Value, String> {
    let place = &edits::numbered(v, place);
    let (group, place) = place.split_once('.').unwrap_or((place.as_str(), ""));
    let Some(all) = group_of(v, group)? else { return Ok(Value::Null) };
    let keys: Vec<&str> = place.split('.').filter(|k| !k.is_empty()).collect();
    let mut room = VALUES;
    below(all, &keys, &mut room).ok_or_else(|| format!("more than {VALUES} values at once"))
}

/// What `keys` lead to from `node`, None past the `room` there is.
fn below(node: &Node, keys: &[&str], room: &mut usize) -> Option<Value> {
    match (keys, node) {
        ([], _) => plain(node, room),
        (["*", rest @ ..], Node::Under(all)) => each(all, |n| below(n, rest, room)),
        ([key, rest @ ..], _) => node.at(key).map_or(Some(Value::Null), |n| below(n, rest, room)),
    }
}

/// `value` of each of `all`: a list for rows, else a table by their names.
fn each(all: &[(Step, Node)], mut value: impl FnMut(&Node) -> Option<Value>) -> Option<Value> {
    if all.iter().all(|(step, _)| matches!(step, Step::Row(_))) {
        all.iter().map(|(_, n)| value(n)).collect()
    } else {
        all.iter().map(|(k, n)| Some((k.to_string(), value(n)?))).collect::<Option<_>>().map(Value::Object)
    }
}

/// A group of volume `v` by its places, read at the first call.
fn group_of(v: Volume, name: &str) -> Result<Option<&'static Node>, String> {
    type Read = BTreeMap<(u32, String), Option<&'static Node>>;
    static READ: Mutex<Read> = Mutex::new(BTreeMap::new());
    let mut all = READ.lock().unwrap_or_else(PoisonError::into_inner);
    let key = (v.id(), name.to_string());
    if let Some(had) = all.get(&key) {
        return Ok(*had);
    }
    let read = store::seen(v, name, true).transpose().map_err(|e| e.to_string())?;
    let read = read.map(|node| &*Box::leak(Box::new(node)));
    // Whatever a script asks for that is not there is not kept.
    if read.is_some() {
        all.insert(key, read);
    }
    Ok(read)
}

fn plain(node: &Node, room: &mut usize) -> Option<Value> {
    *room = room.checked_sub(1)?;
    Some(match node {
        Node::Nothing => Value::Null,
        Node::Whole(n) => (*n).into(),
        // As it is written, not as the nearest of twice the size.
        Node::Fraction(n) => n.to_string().parse::<f64>().unwrap_or_default().into(),
        Node::Switch(on) => (*on).into(),
        Node::Text(t) | Node::Name(t) => (*t).into(),
        Node::Under(all) => each(all, |n| plain(n, room))?,
    })
}

/// The answer to `given`, taken as what `answer` takes.
fn on<T: DeserializeOwned, A: Serialize>(given: Value, answer: impl Fn(T) -> A) -> Result<Value, serde_json::Error> {
    serde_json::to_value(answer(serde_json::from_value(given)?))
}

impl Known {
    /// What the rule at `cx` may ask about, a copy of its own: a script may
    /// run on a thread beside.
    pub fn of(cx: &Cx<'_>, dice: Dice) -> Known {
        Known {
            rule: cx.manifest,
            on: cx.on,
            volume: cx.volume,
            save: cx.save.clone(),
            frame: cx.frame,
            party: cx.party.to_vec(),
            stands: cx.stands.to_vec(),
            people: cx.people.to_vec(),
            place: cx.place,
            entrance: cx.entrance,
            idol: cx.idol,
            scenery: Arc::clone(cx.scenery),
            limits: cx.limits.to_vec(),
            config: cx.config.clone(),
            others: Arc::clone(cx.others),
            done: Mutex::default(),
            dice: Mutex::new(dice),
        }
    }

    /// The same again, for a rule it calls.
    fn cx(&self) -> Cx<'_> {
        Cx {
            volume: self.volume,
            on: self.on,
            save: &self.save,
            frame: self.frame,
            party: &self.party,
            stands: &self.stands,
            people: &self.people,
            place: self.place,
            entrance: self.entrance,
            idol: self.idol,
            scenery: &self.scenery,
            limits: &self.limits,
            others: &self.others,
            manifest: self.rule,
            config: &self.config,
        }
    }

    fn has(&self, member: i32) -> bool {
        usize::try_from(member).is_ok_and(|m| m < self.volume.characters())
    }
}

/// What a character carries, key items aside.
fn bag_of(k: &Known, member: i32) -> Vec<Carried> {
    let Some(m) = usize::try_from(member).ok().filter(|_| k.has(member)) else { return Vec::new() };
    let carried =
        |h: piney_data::save::Held| Carried { cat: h.category.into(), id: h.id.into(), count: h.count.into() };
    k.save.stock(piney_data::save::Stock::Bag(m)).map(carried).collect()
}
