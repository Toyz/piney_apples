//! An area as a script wants it made (docs/port/areas.md).

use piney_rules::Action;
use piney_rules::area::{FieldKind, Time, Weather, Wish};
use serde::Deserialize;
use serde_json::{Error, Value};

use crate::drawing::Near;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Given {
    field: Option<FieldKind>,
    weather: Option<Weather>,
    time: Option<Time>,
    level: Option<Near>,
    foes: Option<Near>,
    items: Option<Near>,
    hills: Option<Near>,
    scenery: Option<Near>,
    circles: Option<Near>,
    floors: Option<Near>,
    rooms: Option<Near>,
    dungeon: Option<Near>,
    corrupted: Option<bool>,
    seed: Option<Near>,
}

pub(crate) fn make(given: Value) -> Result<Action, Error> {
    let (g,): (Given,) = serde_json::from_value(given)?;
    let whole = |n: Option<Near>| n.map(|n| n.0);
    Ok(Action::MakeArea(Wish {
        field: g.field,
        weather: g.weather,
        time: g.time,
        level: whole(g.level),
        foes: whole(g.foes),
        items: whole(g.items),
        hills: whole(g.hills),
        scenery: whole(g.scenery),
        circles: whole(g.circles),
        floors: whole(g.floors),
        rooms: whole(g.rooms),
        dungeon: whole(g.dungeon),
        corrupted: g.corrupted,
        seed: whole(g.seed),
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn only_what_is_given_is_asked_for() {
        let asked =
            make(json!([{ "field": "Snow", "weather": "HeavySnow", "level": 2.6, "corrupted": true }])).unwrap();
        let wish = Wish {
            field: Some(FieldKind::Snow),
            weather: Some(Weather::HeavySnow),
            level: Some(3),
            corrupted: Some(true),
            ..Wish::default()
        };
        assert_eq!(asked, Action::MakeArea(wish));
        let why = |given: Value| make(json!([given])).unwrap_err().to_string();
        assert!(why(json!({ "field": "Sea" })).starts_with("unknown variant `Sea`, expected one of `Lava`"));
        assert!(why(json!({ "sky": 1 })).starts_with("unknown field `sky`"));
    }
}
