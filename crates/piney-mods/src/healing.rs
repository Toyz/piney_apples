//! The healing done in a fight as a script has it (docs/port/healing.md).

use piney_rules::Action;
use piney_rules::healing::{Origin, Pool, Share};
use serde::Deserialize;
use serde_json::{Error, Value};

use crate::drawing::Near;
use crate::harm::{percent, side};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    #[serde(default)]
    by: Value,
    #[serde(default)]
    on: Value,
    from: Option<Origin>,
    pool: Option<Pool>,
    percent: Near,
}

pub(crate) fn scale(given: Value) -> Result<Action, Error> {
    let (g,): (Given,) = serde_json::from_value(given)?;
    let (by, on) = (side("by", g.by, false)?, side("on", g.on, false)?);
    Ok(Action::ScaleHealing(Share { by, on, from: g.from, pool: g.pool, percent: percent(g.percent)? }))
}

#[cfg(test)]
mod tests {
    use piney_rules::harm::Side;
    use serde_json::json;

    use super::*;

    #[test]
    fn a_share_of_healing_says_whose_and_where_it_is_from() {
        let scaled = |g: Value| scale(json!([g])).map_err(|e| e.to_string());
        let all = Share { by: Side::Any, on: Side::Any, from: None, pool: None, percent: 99 };
        assert_eq!(scaled(json!({ "percent": 98.6 })), Ok(Action::ScaleHealing(all)));
        let given = json!({ "by": 1, "on": "Party", "from": "Spell", "pool": "Hp", "percent": 0 });
        let (from, pool) = (Some(Origin::Spell), Some(Pool::Hp));
        let mias = Share { by: Side::Member(1), on: Side::Party, from, pool, percent: 0 };
        assert_eq!(scaled(given), Ok(Action::ScaleHealing(mias)));
        let why = |g| scaled(g).unwrap_err();
        assert_eq!(
            why(json!({ "by": "Poison", "percent": 50 })),
            "`by` is \"Poison\": it is \"Party\", \"Foes\" or a character's number"
        );
        assert!(why(json!({ "from": "Prayer", "percent": 50 })).contains("unknown variant `Prayer`"));
        assert_eq!(why(json!({ "percent": -1 })), "-1 per cent: it is 0 to 1000");
    }
}
