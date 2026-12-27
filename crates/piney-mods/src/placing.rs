//! What a script puts in the world: `put_foe`, `put_chest` and `put_portal`,
//! each with the thing and then the place, `{ x, y }` or `{ ahead, aside }`.

use piney_rules::Action;
use piney_rules::put::{Point, Put, Spot, What};
use serde::Deserialize;
use serde::de::{DeserializeOwned, Error as _};
use serde_json::{Error, Value};

/// Whole or not, as a script's sums come out.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    #[serde(default)]
    x: Option<f64>,
    #[serde(default)]
    y: Option<f64>,
    #[serde(default)]
    ahead: Option<f64>,
    #[serde(default)]
    aside: Option<f64>,
}

fn spot(given: Value) -> Result<Spot, Error> {
    let whole = |n: f64| n.round() as i32;
    match serde_json::from_value(given)? {
        Given { x: Some(x), y: Some(y), ahead: None, aside: None } => Ok(Spot::At(Point { x: whole(x), y: whole(y) })),
        Given { x: None, y: None, ahead: Some(by), aside } => {
            Ok(Spot::Ahead { by: whole(by), aside: whole(aside.unwrap_or_default()) })
        }
        _ => Err(Error::custom("a place is { x, y } or { ahead, aside }")),
    }
}

fn put<T: DeserializeOwned>(given: Value, what: impl Fn(T) -> What) -> Result<Action, Error> {
    let (thing, at): (T, Value) = serde_json::from_value(given)?;
    Ok(Action::Put(Put { what: what(thing), at: spot(at)? }))
}

pub(crate) fn foe(given: Value) -> Result<Action, Error> {
    put(given, What::Foe)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Chest {
    #[serde(default)]
    item: Option<[i32; 2]>,
    #[serde(default)]
    trapped: bool,
}

pub(crate) fn chest(given: Value) -> Result<Action, Error> {
    put(given, |c: Chest| What::Chest { item: c.item, trapped: c.trapped })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Portal {
    #[serde(default)]
    foes: Option<Vec<i32>>,
}

pub(crate) fn portal(given: Value) -> Result<Action, Error> {
    put(given, |p: Portal| What::Portal(p.foes))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_place_is_on_the_map_or_before_the_player() {
        assert_eq!(spot(json!({ "x": 10.6, "y": -20 })).unwrap(), Spot::At(Point { x: 11, y: -20 }));
        assert_eq!(spot(json!({ "ahead": 300 })).unwrap(), Spot::Ahead { by: 300, aside: 0 });
        for bad in [json!({ "x": 1 }), json!({ "x": 1, "y": 1, "ahead": 1 }), json!({ "aside": 5 }), json!([])] {
            assert_eq!(spot(bad).unwrap_err().to_string(), "a place is { x, y } or { ahead, aside }");
        }
    }

    /// An empty table of a script's is an empty list here.
    #[test]
    fn a_chest_and_a_portal_may_say_nothing() {
        let at = json!({ "ahead": 100 });
        let what = |a: Result<Action, Error>| match a.unwrap() {
            Action::Put(p) => p.what,
            a => panic!("{a:?}"),
        };
        assert_eq!(what(chest(json!([[], at]))), What::Chest { item: None, trapped: false });
        assert_eq!(what(portal(json!([[], at]))), What::Portal(None));
        assert_eq!(what(portal(json!([{ "foes": [] }, at]))), What::Portal(Some(Vec::new())));
    }
}
