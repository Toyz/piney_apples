//! The harm done in a fight as a script has it (docs/port/blows.md).

use std::ops::RangeInclusive;

use piney_rules::Action;
use piney_rules::harm::{Fighter, Pace, Share, Side};
use serde::Deserialize;
use serde::de::Error as _;
use serde_json::{Error, Value};

use crate::drawing::Near;

/// How much of the game's harm there can be, in per cent.
const MOST: i32 = 1000;
/// And how fast it can be done.
const PACES: RangeInclusive<i32> = 25..=400;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    #[serde(default)]
    by: Value,
    #[serde(default)]
    on: Value,
    percent: Near,
}

/// A character's number, one of the names, or nothing for anybody; a poison's
/// where it may be one.
pub(crate) fn side(field: &str, given: Value, may_poison: bool) -> Result<Side, Error> {
    match given {
        Value::Null => Ok(Side::Any),
        Value::Number(_) => serde_json::from_value(given).map(|n: Near| Side::Member(n.0)),
        given => match given.as_str() {
            Some("Party") => Ok(Side::Party),
            Some("Foes") => Ok(Side::Foes),
            Some("Poison") if may_poison => Ok(Side::Poison),
            _ => {
                let poison = if may_poison { ", \"Poison\"" } else { "" };
                let known = format!("\"Party\", \"Foes\"{poison} or a character's number");
                Err(Error::custom(format!("`{field}` is {given}: it is {known}")))
            }
        },
    }
}

pub(crate) fn percent(given: Near) -> Result<i32, Error> {
    let percent = given.0;
    if !(0..=MOST).contains(&percent) {
        return Err(Error::custom(format!("{percent} per cent: it is 0 to {MOST}")));
    }
    Ok(percent)
}

pub(crate) fn scale(given: Value) -> Result<Action, Error> {
    let (g,): (Given,) = serde_json::from_value(given)?;
    let (by, on) = (side("by", g.by, true)?, side("on", g.on, false)?);
    Ok(Action::ScaleHarm(Share { by, on, percent: percent(g.percent)? }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Paced {
    #[serde(default)]
    who: Value,
    percent: Near,
}

pub(crate) fn pace(given: Value) -> Result<Action, Error> {
    let (Paced { who, percent },) = serde_json::from_value(given)?;
    if !PACES.contains(&percent.0) {
        let (from, to) = (PACES.start(), PACES.end());
        return Err(Error::custom(format!("{} per cent: a pace is {from} to {to}", percent.0)));
    }
    Ok(Action::ScalePace(Pace { who: side("who", who, false)?, percent: percent.0 }))
}

pub(crate) fn harm(given: Value) -> Result<Action, Error> {
    let (whom, hp): (Fighter, Near) = serde_json::from_value(given)?;
    Ok(Action::Harm { whom, hp: hp.0 })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_side_is_a_name_or_a_number() {
        let scaled = |g: Value| scale(json!([g])).map_err(|e| e.to_string());
        let share = |by, on, percent| Ok(Action::ScaleHarm(Share { by, on, percent }));
        assert_eq!(scaled(json!({ "percent": 150.4 })), share(Side::Any, Side::Any, 150));
        assert_eq!(scaled(json!({ "by": "Foes", "on": 0, "percent": 0 })), share(Side::Foes, Side::Member(0), 0));
        assert_eq!(scaled(json!({ "by": "Poison", "percent": 50 })), share(Side::Poison, Side::Any, 50));
        let paced = |g: Value| pace(json!([g])).map_err(|e| e.to_string());
        let asked = json!({ "who": "Party", "percent": 125 });
        assert_eq!(paced(asked), Ok(Action::ScalePace(Pace { who: Side::Party, percent: 125 })));
        assert_eq!(paced(json!({ "percent": 0 })).unwrap_err(), "0 per cent: a pace is 25 to 400");
        let why = |g| scaled(g).unwrap_err();
        assert_eq!(
            why(json!({ "on": "Poison", "percent": 50 })),
            "`on` is \"Poison\": it is \"Party\", \"Foes\" or a character's number"
        );
        assert_eq!(
            why(json!({ "by": "Kite", "percent": 50 })),
            "`by` is \"Kite\": it is \"Party\", \"Foes\", \"Poison\" or a character's number"
        );
        assert_eq!(why(json!({ "percent": 1001 })), "1001 per cent: it is 0 to 1000");
        assert!(why(json!({ "by": "Party" })).contains("percent"));
    }
}
