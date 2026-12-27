//! What a script can ask at any hook, beside what the hook tells: a function
//! for each question, answered with a plain value from the player's save as it
//! was when the hook's function began. What the call itself has asked for is
//! done once it is over, and no answer has it yet.

use piney_data::area::AreaTables;
use piney_data::save::{EVENT_DONE, EVENT_FLAGS, bag};
use piney_data::store::Table;
use piney_rules::hook::Carried;
use piney_rules::{Character, SaveData, Volume};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// What the answers are from.
pub(crate) struct Known {
    pub volume: Volume,
    pub save: SaveData,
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

pub(crate) const QUESTIONS: [Question; 8] = [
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
        name: "event_over",
        takes: 1,
        answer: |k, v| on(v, |(n,): (usize,)| n < EVENT_FLAGS && k.save.event_flag(n) & EVENT_DONE != 0),
    },
];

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
