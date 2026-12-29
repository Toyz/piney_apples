//! How much of an item anyone can carry, as a script has it
//! (docs/port/carrying.md).

use piney_rules::Action;
use piney_rules::carry::{GAMES, Goods, Limit};
use serde::Deserialize;
use serde::de::Error as _;
use serde_json::{Error, Value};

use crate::drawing::Near;

/// The items' categories, and past them the key items.
const CATEGORIES: std::ops::Range<i32> = 0..15;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    member: Option<Near>,
    cat: Option<Near>,
    id: Option<Near>,
    /// Several categories, in the place of `cat`.
    cats: Option<Vec<Near>>,
    #[serde(default)]
    together: bool,
    most: Option<Near>,
}

pub(crate) fn limit(given: Value) -> Result<Action, Error> {
    let (g,): (Given,) = serde_json::from_value(given)?;
    let cats: Vec<i32> = match (g.cat, g.cats) {
        (Some(cat), None) => vec![cat.0],
        (None, Some(cats)) => cats.into_iter().map(|cat| cat.0).collect(),
        _ => return Err(Error::custom("it says either `cat`, one category, or `cats`, a list of them")),
    };
    if let Some(cat) = cats.iter().find(|cat| !CATEGORIES.contains(cat)) {
        return Err(Error::custom(format!("{cat} is no category an item can be kept out by: they are 0 to 14")));
    }
    let of = match (g.id, &cats[..]) {
        (Some(id), &[cat]) if !g.together => Goods::Item { cat, id: id.0 },
        (Some(_), _) => return Err(Error::custom("`id` is one item, with its `cat` and no more")),
        (None, _) if g.together => Goods::Together(cats),
        (None, _) => Goods::Each(cats),
    };
    let most = g.most.map(|most| most.0);
    let top = if g.together { i32::MAX } else { GAMES };
    if let Some(most) = most.filter(|most| !(0..=top).contains(most)) {
        let up_to = if g.together { "0 or more".into() } else { format!("0 to {GAMES}") };
        return Err(Error::custom(format!("`most` is {most}: it is {up_to}")));
    }
    Ok(Action::CarryLimit(Limit { member: g.member.map(|m| m.0), of, most }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_limit_says_what_it_counts() {
        let asked = |g: Value| match limit(json!([g])) {
            Ok(Action::CarryLimit(l)) => Ok(l),
            Ok(a) => panic!("{a:?}"),
            Err(e) => Err(e.to_string()),
        };
        let on = |member, of, most| Ok(Limit { member, of, most });
        assert_eq!(
            asked(json!({ "cat": 10, "id": 0, "most": 20 })),
            on(None, Goods::Item { cat: 10, id: 0 }, Some(20))
        );
        assert_eq!(asked(json!({ "member": 1, "cat": 10, "most": 5 })), on(Some(1), Goods::Each(vec![10]), Some(5)));
        let arms = json!({ "cats": [0, 1, 2], "together": true, "most": 120 });
        assert_eq!(asked(arms), on(None, Goods::Together(vec![0, 1, 2]), Some(120)));
        assert_eq!(asked(json!({ "cat": 10 })), on(None, Goods::Each(vec![10]), None), "taken back");

        let why = |g| asked(g).unwrap_err();
        assert!(why(json!({ "most": 5 })).contains("either `cat`"));
        assert!(why(json!({ "cat": 1, "cats": [2], "most": 5 })).contains("either `cat`"));
        assert!(why(json!({ "cats": [1, 2], "id": 5, "most": 5 })).contains("`id` is one item"));
        assert_eq!(
            why(json!({ "cat": 15, "most": 0 })),
            "15 is no category an item can be kept out by: they are 0 to 14"
        );
        assert_eq!(why(json!({ "cat": 10, "most": 100 })), "`most` is 100: it is 0 to 99");
        assert_eq!(why(json!({ "cat": 1, "together": true, "most": -1 })), "`most` is -1: it is 0 or more");
    }
}
