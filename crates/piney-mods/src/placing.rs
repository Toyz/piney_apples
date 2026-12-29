//! What a script puts in the world: `put_foe`, `put_chest`, `put_portal`,
//! `put_person` and `put_spot`, each with the thing and then the place, `{ x, y }` or
//! `{ ahead, aside }`; and where it sends people of its own.

use piney_rules::Action;
use piney_rules::put::{Errand, Lamp, Likeness, Person, Point, Put, Site, Solid, Spot, Thing, What};
use serde::Deserialize;
use serde::de::{DeserializeOwned, Error as _};
use serde_json::{Error, Value};

use crate::drawing::Near;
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
    z: Option<f64>,
    #[serde(default)]
    ahead: Option<f64>,
    #[serde(default)]
    aside: Option<f64>,
}

fn spot(given: Value) -> Result<Spot, Error> {
    let whole = |n: f64| n.round() as i32;
    match serde_json::from_value(given)? {
        Given { x: Some(x), y: Some(y), z, ahead: None, aside: None } => {
            Ok(Spot::At(Point { x: whole(x), y: whole(y), z: z.map(whole) }))
        }
        Given { x: None, y: None, z: None, ahead: Some(by), aside } => {
            Ok(Spot::Ahead { by: whole(by), aside: whole(aside.unwrap_or_default()) })
        }
        _ => Err(Error::custom("a place is { x, y }, { x, y, z } or { ahead, aside }")),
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
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    turn: Option<f64>,
    #[serde(default)]
    size: Option<f64>,
    #[serde(default)]
    unseen: bool,
    #[serde(default)]
    far: bool,
    #[serde(default)]
    solid: Option<InTheWay>,
    #[serde(default)]
    shines: Shines,
}

/// One lamp or a list of them.
#[derive(Default, Deserialize)]
#[serde(untagged, expecting = "`shines` is { colour, reach, x, y, up }, or a list of such")]
enum Shines {
    #[default]
    Nothing,
    One(Shining),
    All(Vec<Shining>),
}

impl Shines {
    fn lamps(self) -> Vec<Lamp> {
        match self {
            Shines::Nothing => Vec::new(),
            Shines::One(lamp) => vec![lamp.into()],
            Shines::All(lamps) => lamps.into_iter().map(Lamp::from).collect(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shining {
    #[serde(alias = "color")]
    colour: [Near; 3],
    #[serde(default)]
    reach: Option<Near>,
    #[serde(default)]
    x: Option<Near>,
    #[serde(default)]
    y: Option<Near>,
    #[serde(default)]
    up: Option<Near>,
}

impl From<Shining> for Lamp {
    fn from(given: Shining) -> Lamp {
        let colour = given.colour.map(|n| n.0.clamp(0, 255) as u8);
        let [x, y, up] = [given.x, given.y, given.up].map(|n| n.map_or(0, |n| n.0));
        Lamp { colour, reach: given.reach.map(|n| n.0), x, y, up }
    }
}

#[derive(Deserialize)]
#[serde(untagged, expecting = "`solid` is how far round it, or \"Shape\"")]
enum InTheWay {
    Round(f64),
    As(Its),
}

#[derive(Deserialize)]
enum Its {
    Shape,
}

pub(crate) fn site(given: Value) -> Result<Action, Error> {
    let (s, at): (Somewhere, Value) = serde_json::from_value(given)?;
    if s.who.is_empty() {
        return Err(Error::custom("a spot needs a `who` to be known by"));
    }
    let Somewhere { who, radius, name, says, model, turn, size, unseen, far, solid, shines } = s;
    let whole = |n: f64| n.round() as i32;
    let shines = shines.lamps();
    let solid = solid.and_then(|solid| match solid {
        InTheWay::Round(n) => Some(whole(n)).filter(|&n| n > 0).map(Solid::Round),
        InTheWay::As(Its::Shape) => Some(Solid::Shaped),
    });
    if model.is_none() && solid == Some(Solid::Shaped) {
        return Err(Error::custom("the shape that is solid is a `model`'s"));
    }
    if radius <= 0 && solid.is_none() && name.is_empty() && model.is_none() && shines.is_empty() {
        return Err(Error::custom("a spot has a radius, a name, a model, shines or is solid"));
    }
    if shines.iter().any(|lamp| lamp.reach.is_some_and(|reach| reach < 1)) {
        return Err(Error::custom("the `reach` of what shines is 1 and up, or left out for everywhere"));
    }
    if model.is_none() && (turn.is_some() || size.is_some() || unseen || far) {
        return Err(Error::custom("`turn`, `size`, `unseen` and `far` are a model's"));
    }
    if size.is_some_and(|size| size.is_nan() || size < 1.0) {
        return Err(Error::custom("a `size` is in per cent, 1 and up"));
    }
    let thing = |model| Thing { model, turn: turn.map(whole), size: size.map(whole), unseen, far };
    let site = Site { who, radius, name, says: says.texts()?, solid, thing: model.map(thing), shines };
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
        assert_eq!(spot(json!({ "x": 10.6, "y": -20 })).unwrap(), Spot::At(Point::on(11, -20)));
        let high = Point { z: Some(300), ..Point::on(1, 2) };
        assert_eq!(spot(json!({ "x": 1, "y": 2, "z": 299.7 })).unwrap(), Spot::At(high));
        assert_eq!(spot(json!({ "ahead": 300 })).unwrap(), Spot::Ahead { by: 300, aside: 0 });
        for bad in [json!({ "x": 1 }), json!({ "x": 1, "y": 1, "ahead": 1 }), json!({ "z": 1, "ahead": 1 }), json!([])]
        {
            assert_eq!(spot(bad).unwrap_err().to_string(), "a place is { x, y }, { x, y, z } or { ahead, aside }");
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

    #[test]
    fn a_spot_is_known_by_something() {
        let put = |s: Value| match site(json!([s, { "ahead": 1 }])) {
            Ok(Action::Put(Put { what: What::Spot(s), .. })) => Ok(s),
            Ok(a) => panic!("{a:?}"),
            Err(e) => Err(e.to_string()),
        };
        let thing = |turn, size| Some(Thing { model: "post".into(), turn, size, ..Thing::default() });
        let of = |s: Value| put(s).map(|s| (s.solid, s.thing));
        assert_eq!(of(json!({ "who": "a", "model": "post" })), Ok((None, thing(None, None))));
        let all = json!({ "who": "a", "model": "post", "turn": -90.4, "size": 149.6, "solid": 25 });
        assert_eq!(of(all), Ok((Some(Solid::Round(25)), thing(Some(-90), Some(150)))));
        let hill = json!({ "who": "a", "model": "hill", "solid": "Shape", "unseen": true });
        let unseen = Thing { model: "hill".into(), unseen: true, ..Thing::default() };
        assert_eq!(of(hill), Ok((Some(Solid::Shaped), Some(unseen))));
        let tower = Thing { model: "tower".into(), far: true, ..Thing::default() };
        assert_eq!(of(json!({ "who": "a", "model": "tower", "far": true })), Ok((None, Some(tower))));
        let moon = put(json!({ "who": "a", "shines": { "colour": [200, 220, 255], "up": 90 } }));
        let moonlight = Lamp { colour: [200, 220, 255], reach: None, x: 0, y: 0, up: 90 };
        assert_eq!(moon.unwrap().shines, [moonlight]);
        let two = json!([{ "color": [300, 0, 0], "reach": 80.4, "x": -50 }, { "colour": [200, 220, 255], "up": 90 }]);
        let red = Lamp { colour: [255, 0, 0], reach: Some(80), x: -50, y: 0, up: 0 };
        let street = json!({ "who": "a", "model": "street", "shines": two });
        assert_eq!(put(street).unwrap().shines, [red, moonlight]);
        assert_eq!(of(json!({ "who": "a", "radius": 5, "solid": 0 })), Ok((None, None)));
        assert_eq!(of(json!({ "who": "a", "solid": 80 })), Ok((Some(Solid::Round(80)), None)));
        for (bad, why) in [
            (json!({ "who": "a" }), "a spot has a radius, a name, a model, shines or is solid"),
            (json!({ "who": "a", "radius": 5, "turn": 9 }), "`turn`, `size`, `unseen` and `far` are a model's"),
            (json!({ "who": "a", "solid": "Shape" }), "the shape that is solid is a `model`'s"),
            (json!({ "who": "a", "solid": "Round" }), "`solid` is how far round it, or \"Shape\""),
            (json!({ "who": "a", "model": "post", "size": 0 }), "a `size` is in per cent, 1 and up"),
            (
                json!({ "who": "a", "shines": { "colour": [9, 9, 9], "reach": 0 } }),
                "the `reach` of what shines is 1 and up, or left out for everywhere",
            ),
            (json!({ "who": "a", "shines": 5 }), "`shines` is { colour, reach, x, y, up }, or a list of such"),
        ] {
            assert_eq!(of(bad).unwrap_err(), why);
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
