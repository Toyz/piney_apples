//! What a script can ask at any hook, beside what the hook tells: a function
//! for each question, answered with a plain value from the player's save as it
//! was when the hook's function began. What the call itself has asked for is
//! done once it is over, and no answer has it yet.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use piney_data::area::AreaTables;
use piney_data::edits::Node;
use piney_data::save::{EVENT_DONE, EVENT_FLAGS, bag};
use piney_data::store::{self, Table};
use piney_data::words::Step;
use piney_rules::hook::Carried;
use piney_rules::{Character, SaveData, Stand, Volume};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::room::VALUES;

/// What the answers are from.
pub(crate) struct Known {
    pub volume: Volume,
    pub save: SaveData,
    pub stands: Vec<Stand>,
}

/// A script's function for a question.
pub(crate) struct Question {
    pub name: &'static str,
    /// How many values it takes.
    pub takes: usize,
    answer: fn(&Known, Value) -> Result<Value, serde_json::Error>,
}

impl Question {
    pub fn ask(&self, known: Option<&Known>, given: Vec<Value>) -> Result<Value, String> {
        let known = known.ok_or_else(|| format!("{} can only be asked in a hook's function", self.name))?;
        (self.answer)(known, Value::Array(given)).map_err(|e| format!("{}: {e}", self.name))
    }
}

pub(crate) const QUESTIONS: [Question; 10] = [
    Question { name: "bag", takes: 1, answer: |k, v| on(v, |(member,)| bag_of(k, member)) },
    Question {
        name: "item_count",
        takes: 3,
        answer: |k, v| {
            on(v, |(member, cat, id)| if k.has(member) { bag::get_item_num(&k.save, member, cat, id) } else { 0 })
        },
    },
    Question {
        name: "character",
        takes: 1,
        answer: |k, v| on(v, |(member,)| Character::of(k.volume, &k.save, member)),
    },
    Question { name: "gold", takes: 0, answer: |k, _| Ok(Character::of(k.volume, &k.save, 0).map(|c| c.gold).into()) },
    Question {
        name: "position",
        takes: 1,
        answer: |k, v| on(v, |(member,): (i32,)| k.stands.iter().find(|s| s.member == member).map(|s| s.at)),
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
        name: "event_over",
        takes: 1,
        answer: |k, v| on(v, |(n,): (usize,)| n < EVENT_FLAGS && k.save.event_flag(n) & EVENT_DONE != 0),
    },
];

/// What stands at `place` of the game's tables as they are in play, the mods'
/// changes in them. None for a place there is not.
fn table(v: Volume, place: &str) -> Result<Value, String> {
    let (group, place) = place.split_once('.').unwrap_or((place, ""));
    let Some(mut at) = group_of(v, group)? else { return Ok(Value::Null) };
    for key in place.split('.').filter(|k| !k.is_empty()) {
        let Some(below) = at.at(key) else { return Ok(Value::Null) };
        at = below;
    }
    let mut room = VALUES;
    plain(at, &mut room).ok_or_else(|| format!("more than {VALUES} values at once"))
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
        Node::Under(all) if all.iter().all(|(step, _)| matches!(step, Step::Row(_))) => {
            all.iter().map(|(_, n)| plain(n, room)).collect::<Option<_>>()?
        }
        Node::Under(all) => {
            Value::Object(all.iter().map(|(k, n)| Some((k.to_string(), plain(n, room)?))).collect::<Option<_>>()?)
        }
    })
}

/// The answer to `given`, taken as what `answer` takes.
fn on<T: DeserializeOwned, A: Serialize>(given: Value, answer: impl Fn(T) -> A) -> Result<Value, serde_json::Error> {
    serde_json::to_value(answer(serde_json::from_value(given)?))
}

impl Known {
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
