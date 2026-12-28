//! The harm done in a fight as a script has it (docs/port/blows.md).

use piney_rules::Action;
use piney_rules::harm::{Fighter, Share, Side};
use serde::Deserialize;
use serde::de::Error as _;
use serde_json::{Error, Value};

use crate::drawing::Near;

/// How much of the game's harm there can be, in per cent.
const MOST: i32 = 1000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    #[serde(default)]
    by: Value,
    #[serde(default)]
    on: Value,
    percent: Near,
}

/// A character's number, one of the names, or nothing for anybody.
fn side(field: &str, given: Value) -> Result<Side, Error> {
    match given {
        Value::Null => Ok(Side::Any),
        Value::Number(_) => serde_json::from_value(given).map(|n: Near| Side::Member(n.0)),
        given => match given.as_str() {
            Some("Party") => Ok(Side::Party),
            Some("Foes") => Ok(Side::Foes),
            Some("Poison") if field == "by" => Ok(Side::Poison),
            _ => {
                let poison = if field == "by" { ", \"Poison\"" } else { "" };
                let known = format!("\"Party\", \"Foes\"{poison} or a character's number");
                Err(Error::custom(format!("`{field}` is {given}: it is {known}")))
            }
        },
    }
}

pub(crate) fn scale(given: Value) -> Result<Action, Error> {
    let (g,): (Given,) = serde_json::from_value(given)?;
    let percent = g.percent.0;
    if !(0..=MOST).contains(&percent) {
        return Err(Error::custom(format!("{percent} per cent: it is 0 to {MOST}")));
    }
    Ok(Action::ScaleHarm(Share { by: side("by", g.by)?, on: side("on", g.on)?, percent }))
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
