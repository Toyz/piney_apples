//! `walkers`: the game's own player characters over ways a script lays
//! through a town, its places by names of the script's own.

use std::collections::BTreeMap;

use piney_rules::Action;
use piney_rules::hook::Carried;
use piney_rules::put::Point;
use piney_rules::walkers::{Does, Sells, Stop, Walkers};
use serde::Deserialize;
use serde::de::Error as _;
use serde_json::{Error, Value};

use crate::counters::Item;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Given {
    count: Option<usize>,
    who: Vec<i32>,
    places: BTreeMap<String, Place>,
    ways: Vec<Vec<String>>,
    offers: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    x: f64,
    y: f64,
    z: Option<f64>,
    #[serde(default)]
    does: What,
    /// Of a shop: which, and where it is from there.
    shop: Option<Shop>,
    looks: Option<At>,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum What {
    #[default]
    Turn,
    Pass,
    Gate,
    Talk,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Shop {
    Weapons,
    Magic,
    Items,
    Storage,
    Records,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct At {
    x: f64,
    y: f64,
}

impl From<Shop> for Sells {
    fn from(s: Shop) -> Sells {
        match s {
            Shop::Weapons => Sells::Weapons,
            Shop::Magic => Sells::Magic,
            Shop::Items => Sells::Items,
            Shop::Storage => Sells::Storage,
            Shop::Records => Sells::Records,
        }
    }
}

fn whole(n: f64) -> i32 {
    n.round() as i32
}

impl Place {
    fn stop(&self, name: &str) -> Result<Stop, Error> {
        let does = match (self.does, self.shop, self.looks) {
            (What::Turn, None, None) => Does::Turns,
            (What::Turn, Some(shop), Some(At { x, y })) => {
                Does::Shops { looks: Point::on(whole(x), whole(y)), sells: shop.into() }
            }
            (What::Pass, None, None) => Does::Passes,
            (What::Gate, None, None) => Does::Leaves,
            (What::Talk, None, None) => Does::Talks,
            _ => return Err(Error::custom(format!("{name}: a shop has shop, looks and no other does"))),
        };
        Ok(Stop { at: Point { x: whole(self.x), y: whole(self.y), z: self.z.map(whole) }, does })
    }
}

pub(crate) fn walkers(given: Value) -> Result<Action, Error> {
    let (Given { count, who, places, ways, offers },) = serde_json::from_value(given)?;
    let (most, room) = (Walkers::MOST, Walkers::PLACES);
    let count = count.unwrap_or(most);
    if count > most {
        return Err(Error::custom(format!("{count} walkers: a town has at most {most}")));
    }
    if places.len() > room {
        return Err(Error::custom(format!("{} places: at most {room}", places.len())));
    }
    let number = |name: &String| {
        places
            .keys()
            .position(|n| n == name)
            .ok_or_else(|| Error::custom(format!("a way to {name}, which is no place")))
    };
    let mut pairs = Vec::new();
    for way in &ways {
        if way.len() < 2 {
            return Err(Error::custom("a way is the names of two places or more, in a list"));
        }
        let along = way.iter().map(number).collect::<Result<Vec<_>, _>>()?;
        pairs.extend(along.windows(2).map(|w| [w[0], w[1]]));
    }
    let places: Vec<Stop> = places.iter().map(|(name, p)| p.stop(name)).collect::<Result<_, _>>()?;
    if places.iter().filter(|p| p.does == Does::Talks).count() > 1 {
        return Err(Error::custom("two places to talk: a town has one"));
    }
    let offers = offers.into_iter().map(Carried::from).collect();
    Ok(Action::Walkers(Walkers { count, who, places, ways: pairs, offers }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn said(given: &Value) -> String {
        walkers(json!([given])).unwrap_err().to_string()
    }

    #[test]
    fn places_are_known_by_name() {
        let given = json!([{
            "count": 6,
            "who": [41, 52],
            "places": {
                "gate": { "x": 0, "y": 312.4, "does": "gate" },
                "corner": { "x": 0, "y": -700, "does": "pass" },
                "market": { "x": 500, "y": -900, "z": 40, "shop": "items", "looks": { "x": 600, "y": -900 } },
            },
            "ways": [["gate", "corner", "market"]],
            "offers": [[0, 51], [10, 5, 3]],
        }]);
        let Ok(Action::Walkers(asked)) = walkers(given) else { panic!("no walkers") };
        let shop = Does::Shops { looks: Point::on(600, -900), sells: Sells::Items };
        assert_eq!((asked.count, &asked.who[..]), (6, &[41, 52][..]));
        // In the order of their names.
        assert_eq!(asked.places.iter().map(|p| p.does).collect::<Vec<_>>(), [Does::Passes, Does::Leaves, shop]);
        assert_eq!(asked.places[2].at, Point { x: 500, y: -900, z: Some(40) });
        assert_eq!(asked.places[1].at, Point::on(0, 312));
        assert_eq!(asked.ways, [[1, 0], [0, 2]]);
        let item = |cat, id, count| Carried { cat, id, count };
        assert_eq!(asked.offers, [item(0, 51, 1), item(10, 5, 3)]);
    }

    #[test]
    fn a_slip_is_told_in_words() {
        let at = json!({ "x": 0, "y": 0 });
        assert_eq!(said(&json!({ "count": 17 })), "17 walkers: a town has at most 16");
        let ways = |ways| json!({ "places": { "a": at, "b": at }, "ways": ways });
        assert_eq!(said(&ways(json!([["a", "c"]]))), "a way to c, which is no place");
        assert_eq!(said(&ways(json!([["a"]]))), "a way is the names of two places or more, in a list");
        let shop = json!({ "x": 0, "y": 0, "shop": "items" });
        assert_eq!(said(&json!({ "places": { "a": shop } })), "a: a shop has shop, looks and no other does");
        let talk = json!({ "x": 0, "y": 0, "does": "talk" });
        assert_eq!(said(&json!({ "places": { "a": talk, "b": talk } })), "two places to talk: a town has one");
        assert!(
            said(&json!({ "places": { "a": { "x": 0, "y": 0, "does": "fly" } } })).contains("unknown variant `fly`")
        );
    }
}
