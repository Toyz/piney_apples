//! An order to those with Kite as a script writes one: `{ to = 1, order =
//! "Skills" }`, `{ to = 1, skill = 30 }`, all of them where `to` is left out.
//! A row of the CHAT menu is one as it comes in the view.

use piney_rules::hook::{Command, PartyOrder};
use serde::Deserialize;
use serde::de::Error as _;
use serde_json::{Error, Value};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    /// A view's row says what it is.
    #[serde(default, rename = "what")]
    _row: Option<String>,
    to: Option<i32>,
    order: Option<Value>,
    skill: Option<i32>,
}

/// A skill's order in a view.
#[derive(Deserialize)]
struct Viewed {
    value: i32,
}

pub(crate) fn order(given: Value) -> Result<PartyOrder, Error> {
    let Given { to, order, skill, .. } = serde_json::from_value(given)?;
    let order = match (order, skill) {
        (None, Some(n)) => Command::Skill(n),
        (Some(name @ Value::String(_)), None) => serde_json::from_value(name)?,
        (Some(row), None) => Command::Skill(serde_json::from_value::<Viewed>(row)?.value),
        _ => return Err(Error::custom("either the name of an `order` or the number of a `skill`")),
    };
    Ok(PartyOrder { to, order })
}
