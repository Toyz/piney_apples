//! The rules there are as a script sees them, its own and the port's: how each
//! is switched and set, and the functions that switch and set them.

use piney_rules::{Action, Config, Kind, Setting, Value};
use serde::{Deserialize, Serialize};
use serde_json::{Error, Value as Json};

/// A rule, for `rules`.
#[derive(Serialize)]
pub(crate) struct Listed {
    id: &'static str,
    name: &'static str,
    about: &'static str,
    cheat: bool,
    on: bool,
    settings: Vec<Set>,
    /// The functions it has for other rules.
    offers: Vec<String>,
}

/// A setting of a rule, and how it is set.
#[derive(Serialize)]
struct Set {
    name: &'static str,
    label: &'static str,
    help: &'static str,
    value: Plain,
    #[serde(flatten)]
    takes: Takes,
}

/// What a setting takes, `kind` its name.
#[derive(Serialize)]
#[serde(tag = "kind")]
enum Takes {
    Switch,
    Number { from: i64, to: i64, step: i64 },
    Choice { choices: Vec<Choice> },
}

#[derive(Serialize)]
struct Choice {
    name: &'static str,
    label: &'static str,
}

/// A setting's value as a script has it.
#[derive(Deserialize, Serialize)]
#[serde(untagged, expecting = "a setting is true, false, a whole number or a choice's name")]
enum Plain {
    Switch(bool),
    Number(i64),
    Name(String),
}

impl From<Value> for Plain {
    fn from(v: Value) -> Plain {
        match v {
            Value::Bool(on) => Plain::Switch(on),
            Value::Int(n) => Plain::Number(n),
            Value::Word(name) => Plain::Name(name),
        }
    }
}

impl From<Plain> for Value {
    fn from(p: Plain) -> Value {
        match p {
            Plain::Switch(on) => Value::Bool(on),
            Plain::Number(n) => Value::Int(n),
            Plain::Name(name) => Value::Word(name),
        }
    }
}

fn takes(s: &Setting) -> Takes {
    match s.kind {
        Kind::Switch(_) => Takes::Switch,
        Kind::Number { from, to, step, .. } => Takes::Number { from, to, step },
        Kind::Choice(all) => {
            Takes::Choice { choices: all.iter().map(|c| Choice { name: c.name, label: c.label }).collect() }
        }
    }
}

/// Every rule there is, set as in `config`.
pub(crate) fn rules(config: &Config) -> Vec<Listed> {
    let listed = |r: &dyn piney_rules::Rule| {
        let m = r.manifest();
        let set = |s: &'static Setting| Set {
            name: s.name,
            label: s.label,
            help: s.help,
            value: config.value(m, s).into(),
            takes: takes(s),
        };
        Listed {
            id: m.id,
            name: m.name,
            about: m.about,
            cheat: m.cheat,
            on: config.is_on(m),
            settings: m.settings.iter().map(set).collect(),
            offers: r.offers().to_vec(),
        }
    };
    piney_rules::all().into_iter().map(listed).collect()
}

pub(crate) fn switch(given: Json) -> Result<Action, Error> {
    let (id, on) = serde_json::from_value(given)?;
    Ok(Action::SetRule { id, setting: None, to: Value::Bool(on) })
}

pub(crate) fn set(given: Json) -> Result<Action, Error> {
    let (id, name, to): (String, String, Plain) = serde_json::from_value(given)?;
    Ok(Action::SetRule { id, setting: Some(name), to: to.into() })
}
