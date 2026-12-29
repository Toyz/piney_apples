//! The air of a place as a script gives it (docs/port/air.md).

use piney_rules::{Action, Air};
use serde::Deserialize;
use serde_json::{Error, Value};

use crate::drawing::Near;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Given {
    near: Option<Near>,
    far: Option<Near>,
    least: Option<Near>,
    most: Option<Near>,
    #[serde(alias = "color")]
    colour: Option<[Near; 3]>,
    sky: Option<Near>,
    light: Option<[Near; 3]>,
}

pub(crate) fn air(given: Value) -> Result<Action, Error> {
    let (g,): (Given,) = serde_json::from_value(given)?;
    let whole = |n: Option<Near>| n.map(|n| n.0);
    let rgb = |c: Option<[Near; 3]>| c.map(|c| c.map(|n| n.0.clamp(0, 255) as u8));
    Ok(Action::Air(Air {
        near: whole(g.near),
        far: whole(g.far),
        least: whole(g.least),
        most: whole(g.most),
        colour: rgb(g.colour),
        sky: whole(g.sky),
        light: rgb(g.light),
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn what_is_not_given_is_the_places() {
        let thick = Air { far: Some(2500), colour: Some([20, 0, 255]), ..Air::default() };
        assert_eq!(air(json!([{ "far": 2499.6, "color": [20, -4, 300] }])).unwrap(), Action::Air(thick));
        assert_eq!(air(json!([{}])).unwrap(), Action::Air(Air::default()));
        let why = air(json!([{ "fog": 1 }])).unwrap_err().to_string();
        assert!(why.starts_with("unknown field `fog`"), "{why}");
    }
}
