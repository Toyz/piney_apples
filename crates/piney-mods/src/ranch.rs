//! `ranch`: a young Grunty to raise in a town that has none.

use piney_rules::Action;
use piney_rules::put::Point;
use piney_rules::ranch::{Ranch, Stall};
use serde::Deserialize;
use serde::de::Error as _;
use serde_json::{Error, Value};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    #[serde(default = "named")]
    who: String,
    #[serde(default = "first")]
    like: i32,
    route: Vec<At>,
    stalls: Vec<Looking>,
    feeding: Looking,
    runs: Option<At>,
}

fn named() -> String {
    "ranch".into()
}

fn first() -> i32 {
    1
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct At {
    x: f64,
    y: f64,
    z: Option<f64>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Looking {
    x: f64,
    y: f64,
    z: Option<f64>,
    #[serde(default)]
    turn: f64,
}

fn whole(n: f64) -> i32 {
    n.round() as i32
}

impl From<At> for Point {
    fn from(At { x, y, z }: At) -> Point {
        Point { x: whole(x), y: whole(y), z: z.map(whole) }
    }
}

impl From<Looking> for Stall {
    fn from(Looking { x, y, z, turn }: Looking) -> Stall {
        Stall { at: At { x, y, z }.into(), turn: whole(turn) }
    }
}

pub(crate) fn ranch(given: Value) -> Result<Action, Error> {
    let (Given { who, like, route, stalls, feeding, runs },) = serde_json::from_value(given)?;
    if !(1..=4).contains(&like) {
        return Err(Error::custom(format!("`like` {like}: the towns with a ranch are 1 to 4")));
    }
    let most = Ranch::ROUTE;
    if !(2..=most).contains(&route.len()) {
        return Err(Error::custom(format!("a `route` has from 2 to {most} places, not {}", route.len())));
    }
    let stalls: Vec<Stall> = stalls.into_iter().map(Stall::from).collect();
    let stalls =
        stalls.try_into().map_err(|s: Vec<_>| Error::custom(format!("a ranch has 3 `stalls`, not {}", s.len())))?;
    let route = route.into_iter().map(Point::from).collect();
    let runs = runs.map(Point::from);
    Ok(Action::Ranch(Box::new(Ranch { who, like, route, stalls, feeding: feeding.into(), runs })))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_ranch_has_a_way_three_stalls_and_a_place_to_eat() {
        let stall = json!({ "x": 10, "y": 20.4, "turn": 90 });
        let whole = json!({
            "route": [{ "x": 0, "y": 0 }, { "x": 100, "y": 0, "z": 5 }],
            "stalls": [stall, stall, stall],
            "feeding": { "x": 50, "y": 50 },
        });
        let Ok(Action::Ranch(made)) = ranch(json!([whole])) else { panic!("no ranch") };
        assert_eq!((&made.who[..], made.like, made.route.len(), made.runs), ("ranch", 1, 2, None));
        assert_eq!(made.stalls[2], Stall { at: Point::on(10, 20), turn: 90 });
        let but = |key: &str, value: Value| {
            let mut given = whole.clone();
            given[key] = value;
            ranch(json!([given])).unwrap_err().to_string()
        };
        assert_eq!(but("like", json!(5)), "`like` 5: the towns with a ranch are 1 to 4");
        assert_eq!(but("stalls", json!([stall])), "a ranch has 3 `stalls`, not 1");
        assert_eq!(but("route", json!([])), "a `route` has from 2 to 16 places, not 0");
    }
}
