//! A script's goods on the game's Buy and Trade pages, `shop` and `trade`, and
//! the game's other counters, `open_page`: a table each, with what someone says
//! before them as `menu` has it (docs/port/counters.md).

use piney_rules::hook::{Carried, Ware};
use piney_rules::menu::{Counter, Menu, Page, Speech, Swap};
use piney_rules::{Action, Json};
use serde::Deserialize;
use serde::de::Error as _;
use serde_json::{Error, Value};

use crate::menus::Says;

/// The goods a shop may have, and the trades the pages have room for.
const WARES: usize = 256;
const SWAPS: usize = 16;
/// What one trade may ask for.
const WANTS: usize = 3;

/// `{ cat, id }` or `{ cat, id, count }` as a list, or a table.
#[derive(Deserialize)]
#[serde(untagged, expecting = "an item is { cat, id }, with a count after it if there are more")]
pub(crate) enum Item {
    One([i32; 2]),
    Many([i32; 3]),
    Table(Carried),
}

impl From<Item> for Carried {
    fn from(given: Item) -> Carried {
        let (cat, id, count) = match given {
            Item::One([cat, id]) => (cat, id, 1),
            Item::Many([cat, id, count]) => (cat, id, count),
            Item::Table(Carried { cat, id, count }) => (cat, id, count),
        };
        Carried { cat, id, count: count.max(1) }
    }
}

#[derive(Deserialize)]
#[serde(untagged, expecting = "something to sell is { cat, id }, or a table with its price")]
enum Good {
    One([i32; 2]),
    Priced(Priced),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Priced {
    cat: i32,
    id: i32,
    price: Option<i32>,
}

impl From<Good> for Ware {
    fn from(given: Good) -> Ware {
        let (cat, id, price) = match given {
            Good::One([cat, id]) => (cat, id, None),
            Good::Priced(Priced { cat, id, price }) => (cat, id, price),
        };
        Ware { cat, id, price: price.map_or(-1, |p| p.max(0)) }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shop {
    #[serde(default)]
    name: String,
    #[serde(default)]
    speaker: String,
    #[serde(default)]
    says: Says,
    sells: Vec<Good>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Trade {
    #[serde(default)]
    name: String,
    #[serde(default)]
    speaker: String,
    #[serde(default)]
    says: Says,
    offers: Vec<Offer>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Open {
    page: Counter,
    #[serde(default)]
    name: String,
    #[serde(default)]
    speaker: String,
    #[serde(default)]
    says: Says,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Offer {
    gives: Item,
    #[serde(default)]
    wants: Vec<Item>,
    #[serde(default)]
    value: Value,
}

/// The offer; its value is its place in the list from 1, where it has none.
fn swap((n, given): (usize, Offer)) -> Result<Swap, Error> {
    if given.wants.len() > WANTS {
        return Err(Error::custom(format!("{} things wanted: a trade asks for at most {WANTS}", given.wants.len())));
    }
    let value = if given.value.is_null() { Value::from(n + 1) } else { given.value };
    let wants = given.wants.into_iter().map(Carried::from).collect();
    Ok(Swap { gives: given.gives.into(), wants, value: Json::from(&value) })
}

fn page(name: String, speaker: String, says: Says, page: Page) -> Result<Action, Error> {
    let speech = Speech { speaker, says: says.texts()? };
    Ok(Action::Menu(Menu { name, speech, page, ..Menu::default() }))
}

pub(crate) fn shop(given: Value) -> Result<Action, Error> {
    let (s,): (Shop,) = serde_json::from_value(given)?;
    match s.sells.len() {
        0 => return Err(Error::custom("a shop with nothing to sell")),
        n if n > WARES => return Err(Error::custom(format!("{n} things: a shop sells at most {WARES}"))),
        _ => {}
    }
    page(s.name, s.speaker, s.says, Page::Shop(s.sells.into_iter().map(Ware::from).collect()))
}

pub(crate) fn trade(given: Value) -> Result<Action, Error> {
    let (t,): (Trade,) = serde_json::from_value(given)?;
    match t.offers.len() {
        0 => return Err(Error::custom("a trade with nothing offered")),
        n if n > SWAPS => return Err(Error::custom(format!("{n} offers: the page has room for {SWAPS}"))),
        _ => {}
    }
    let offers = t.offers.into_iter().enumerate().map(swap).collect::<Result<_, _>>()?;
    page(t.name, t.speaker, t.says, Page::Trade(offers))
}

pub(crate) fn open_page(given: Value) -> Result<Action, Error> {
    let (o,): (Open,) = serde_json::from_value(given)?;
    page(o.name, o.speaker, o.says, Page::Counter(o.page))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn menu(a: Result<Action, Error>) -> Menu {
        match a.unwrap() {
            Action::Menu(m) => m,
            a => panic!("{a:?}"),
        }
    }

    #[test]
    fn a_shop_asks_its_own_price_or_the_games() {
        let sells = json!([[10, 5], { "cat": 11, "id": 3, "price": 40 }, { "cat": 1, "id": 2 }]);
        let m = menu(shop(json!([{ "name": "till", "speaker": "Rena", "says": "Well?", "sells": sells }])));
        assert_eq!((m.name.as_str(), m.speech.speaker.as_str(), m.speech.says.len()), ("till", "Rena", 1));
        let ware = |cat, id, price| Ware { cat, id, price };
        assert_eq!(m.page, Page::Shop(vec![ware(10, 5, -1), ware(11, 3, 40), ware(1, 2, -1)]));
        let why = |v: Value| shop(json!([v])).unwrap_err().to_string();
        assert_eq!(why(json!({ "sells": [] })), "a shop with nothing to sell");
        assert_eq!(why(json!({ "sells": [3] })), "something to sell is { cat, id }, or a table with its price");
    }

    #[test]
    fn a_trade_is_known_by_its_value_or_its_place() {
        let first = json!({ "gives": [10, 5], "wants": [[11, 3, 2], { "cat": 1, "id": 2, "count": 4 }] });
        let m = menu(trade(json!([{ "offers": [first, { "gives": [10, 6], "value": "gift" }] }])));
        let Page::Trade(swaps) = m.page else { panic!() };
        let item = |cat, id, count| Carried { cat, id, count };
        assert_eq!((swaps[0].gives, &swaps[0].wants[..]), (item(10, 5, 1), &[item(11, 3, 2), item(1, 2, 4)][..]));
        assert_eq!((swaps[0].value.text(), swaps[1].value.text()), ("1", "\"gift\""));
        let why = |v: Value| trade(json!([{ "offers": v }])).unwrap_err().to_string();
        assert_eq!(why(json!([])), "a trade with nothing offered");
        let four = json!([{ "gives": [10, 5], "wants": [[1, 1], [1, 2], [1, 3], [1, 4]] }]);
        assert_eq!(why(four), "4 things wanted: a trade asks for at most 3");
    }
}
