//! `town_map`: the map of a Root Town, a picture of a mod's own and the signs
//! on it.

use piney_rules::Action;
use piney_rules::town_map::{Known, Shows, Side, Sign, TownMap};
use serde::Deserialize;
use serde::de::{Error as _, IgnoredAny};
use serde_json::{Error, Value};

use crate::drawing::Near;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    picture: String,
    #[serde(default = "tall")]
    height: Near,
    scale: f64,
    middle: [Near; 2],
    #[serde(default)]
    signs: Vec<At>,
}

/// As the towns' own are.
fn tall() -> Near {
    Near(256)
}

/// A sign, its place one a script has for something else too: how high it is
/// does not count.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct At {
    x: Near,
    y: Near,
    #[serde(default, rename = "z")]
    _up: IgnoredAny,
    shows: Option<Known>,
    picture: Option<String>,
    #[serde(default)]
    below: bool,
    side: Option<Side>,
}

impl TryFrom<At> for Sign {
    type Error = Error;

    fn try_from(At { x, y, shows, picture, below, side, .. }: At) -> Result<Sign, Error> {
        let shows = match (shows, picture) {
            (Some(known), None) => Shows::Games(known),
            (None, Some(name)) => Shows::Own(name),
            _ => return Err(Error::custom("a sign has either `shows` or a `picture` of your own")),
        };
        Ok(Sign { at: [x.0, y.0], shows, below, side })
    }
}

/// The table; an empty one is the town's own map.
pub(crate) fn town_map(given: Value) -> Result<Action, Error> {
    let (given,): (Value,) = serde_json::from_value(given)?;
    if given.as_object().is_some_and(serde_json::Map::is_empty) || given.as_array().is_some_and(Vec::is_empty) {
        return Ok(Action::TownMap(None));
    }
    let Given { picture, height: Near(height), scale, middle, signs } = serde_json::from_value(given)?;
    if !(TownMap::VIEW..=1024).contains(&height) {
        return Err(Error::custom(format!("`height` {height}: it is {} to 1024", TownMap::VIEW)));
    }
    if !(0.01..=100.0).contains(&scale) {
        return Err(Error::custom(format!("`scale` {scale}: it is 0.01 to 100")));
    }
    if signs.len() > TownMap::SIGNS {
        return Err(Error::custom(format!("a map has at most {} `signs`, not {}", TownMap::SIGNS, signs.len())));
    }
    let signs = signs.into_iter().map(Sign::try_from).collect::<Result<_, _>>()?;
    let (scale, middle) = ((scale * 1000.0).round() as i32, middle.map(|n| n.0));
    Ok(Action::TownMap(Some(Box::new(TownMap { picture, height, scale, middle, signs }))))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_map_is_a_picture_and_its_signs() {
        let whole = json!({
            "picture": "maps/isle", "scale": 1.0999, "middle": [70, 99.6],
            "signs": [
                { "x": 10, "y": -20.4, "z": 60, "shows": "Gate" },
                { "x": 0, "y": 0, "picture": "pig", "below": true, "side": "Right" },
            ],
        });
        let Ok(Action::TownMap(Some(map))) = town_map(json!([whole])) else { panic!("no map") };
        assert_eq!((&map.picture[..], map.height, map.scale, map.middle), ("maps/isle", 256, 1100, [70, 100]));
        let gate = Sign { at: [10, -20], shows: Shows::Games(Known::Gate), below: false, side: None };
        let pig = Sign { at: [0, 0], shows: Shows::Own("pig".into()), below: true, side: Some(Side::Right) };
        assert_eq!(map.signs, [gate, pig]);

        let but = |field: &str, value: Value| {
            let mut given = whole.clone();
            given[field] = value;
            town_map(json!([given])).unwrap_err().to_string()
        };
        assert_eq!(but("height", json!(100)), "`height` 100: it is 160 to 1024");
        assert_eq!(but("scale", json!(0)), "`scale` 0: it is 0.01 to 100");
        let bare = json!({ "x": 0, "y": 0 });
        assert_eq!(but("signs", json!([bare])), "a sign has either `shows` or a `picture` of your own");
        let many = vec![json!({ "x": 0, "y": 0, "shows": "Items" }); 17];
        assert_eq!(but("signs", json!(many)), "a map has at most 16 `signs`, not 17");
        assert!(but("signs", json!([{ "x": 0, "y": 0, "shows": "Inn" }])).contains("`Weapons`"));
        for none in [json!([{}]), json!([[]])] {
            assert_eq!(town_map(none).unwrap(), Action::TownMap(None));
        }
    }
}
