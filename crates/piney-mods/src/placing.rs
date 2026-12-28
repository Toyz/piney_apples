//! What a script puts in the world: `put_foe`, `put_chest`, `put_portal`,
//! `put_person` and `put_spot`, each with the thing and then the place, `{ x, y }` or
//! `{ ahead, aside }`; and where it sends people of its own.

use piney_rules::Action;
use piney_rules::put::{Errand, Likeness, Person, Point, Put, Site, Spot, What};
use serde::Deserialize;
use serde::de::{DeserializeOwned, Error as _};
use serde_json::{Error, Value};

use crate::foes::monster;
use crate::menus::Says;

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

fn put<T: DeserializeOwned>(given: Value, what: impl Fn(T) -> Result<What, Error>) -> Result<Action, Error> {
    let (thing, at): (T, Value) = serde_json::from_value(given)?;
    Ok(Action::Put(Put { what: what(thing)?, at: spot(at)? }))
}

pub(crate) fn foe(given: Value) -> Result<Action, Error> {
    put(given, |foe| monster(foe).map(What::from))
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
    put(given, |c: Chest| Ok(What::Chest { item: c.item, trapped: c.trapped }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Portal {
    #[serde(default)]
    foes: Option<Vec<Value>>,
}

pub(crate) fn portal(given: Value) -> Result<Action, Error> {
    put(given, |p: Portal| {
        let foes = p.foes.map(|all| all.into_iter().map(monster).collect::<Result<_, _>>());
        Ok(What::Portal(foes.transpose()?))
    })
}

#[derive(Deserialize)]
#[serde(untagged, expecting = "a look is a row of battle.npcs, or { member = n }")]
enum Looks {
    Row(i32),
    Of(OfMember),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfMember {
    member: i32,
}

impl From<Looks> for Likeness {
    fn from(given: Looks) -> Likeness {
        match given {
            Looks::Row(row) => Likeness::Row(row),
            Looks::Of(OfMember { member }) => Likeness::Member(member),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Someone {
    who: String,
    #[serde(default)]
    name: String,
    look: Looks,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    says: Says,
    #[serde(default)]
    arrives: bool,
    #[serde(default)]
    radius: i32,
}

pub(crate) fn person(given: Value) -> Result<Action, Error> {
    let (p, at): (Someone, Value) = serde_json::from_value(given)?;
    if p.who.is_empty() {
        return Err(Error::custom("a person needs a `who` to be known by"));
    }
    let Someone { who, name, look, model, says, arrives, radius } = p;
    let person = Person { who, name, look: look.into(), model, says: says.texts()?, arrives, radius };
    Ok(Action::Put(Put { what: What::Person(person), at: spot(at)? }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Somewhere {
    who: String,
    #[serde(default)]
    radius: i32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    says: Says,
}

pub(crate) fn site(given: Value) -> Result<Action, Error> {
    let (s, at): (Somewhere, Value) = serde_json::from_value(given)?;
    if s.who.is_empty() {
        return Err(Error::custom("a spot needs a `who` to be known by"));
    }
    if s.radius <= 0 && s.name.is_empty() {
        return Err(Error::custom("a spot has a radius, a name or both"));
    }
    let site = Site { who: s.who, radius: s.radius, name: s.name, says: s.says.texts()? };
    Ok(Action::Put(Put { what: What::Spot(site), at: spot(at)? }))
}

/// `who` sent to a place, as `errand` has it.
fn send(given: Value, errand: impl Fn(Spot) -> Errand) -> Result<Action, Error> {
    let (who, at) = serde_json::from_value(given)?;
    Ok(Action::Send { who, errand: errand(spot(at)?) })
}

pub(crate) fn walk(given: Value) -> Result<Action, Error> {
    send(given, Errand::Walk)
}

pub(crate) fn run(given: Value) -> Result<Action, Error> {
    send(given, Errand::Run)
}

pub(crate) fn send_away(given: Value) -> Result<Action, Error> {
    let (who,) = serde_json::from_value(given)?;
    Ok(Action::Send { who, errand: Errand::Leave })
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

    #[test]
    fn a_look_is_a_townsmans_or_a_members() {
        let look = |look: Value| match person(json!([{ "who": "a", "look": look }, { "ahead": 1 }])) {
            Ok(Action::Put(Put { what: What::Person(p), .. })) => Ok(p.look),
            Ok(a) => panic!("{a:?}"),
            Err(e) => Err(e.to_string()),
        };
        assert_eq!(look(json!(41)), Ok(Likeness::Row(41)));
        assert_eq!(look(json!({ "member": 15 })), Ok(Likeness::Member(15)));
        assert_eq!(look(json!("BlackRose")), Err("a look is a row of battle.npcs, or { member = n }".into()));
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
