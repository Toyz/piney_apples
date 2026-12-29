//! A foe as a script gives it: the number of its row in `battle.enemies`, or a
//! table with that and what is its own about it (docs/port/foes.md).

use piney_rules::Action;
use piney_rules::put::{Element, Habits, Might, Monster, Powers, Prefers, Tint, Traits};
use serde::Deserialize;
use serde::de::Error as _;
use serde_json::{Error, Value};

use crate::drawing::Near;

/// How much of a colour there is where the script does not say.
const DEPTH: i32 = 40;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    #[serde(default)]
    row: Option<i32>,
    #[serde(default)]
    who: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    size: Option<Near>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default, alias = "color")]
    colour: Option<[Near; 3]>,
    #[serde(default)]
    depth: Option<Near>,
    #[serde(default)]
    level: Option<Near>,
    #[serde(default)]
    hp: Option<Near>,
    #[serde(default)]
    sp: Option<Near>,
    #[serde(default)]
    protect: Option<Near>,
    #[serde(default)]
    physical: Four,
    #[serde(default)]
    magical: Four,
    #[serde(default)]
    elements: Option<[Near; 6]>,
    #[serde(default)]
    mind: Option<Near>,
    #[serde(default)]
    body: Option<Near>,
    #[serde(default)]
    gives: Vec<[i32; 2]>,
    #[serde(default)]
    speed: Option<Near>,
    #[serde(default)]
    sees: Option<Near>,
    #[serde(default)]
    roams: Option<Near>,
    #[serde(default)]
    stands: Option<Near>,
    #[serde(default)]
    pause: Option<Near>,
    #[serde(default)]
    prefers: Option<Prefers>,
    #[serde(default)]
    spells: Option<Vec<i32>>,
    #[serde(default)]
    blows: Blows,
}

/// The same words, each in percent of what the foe has.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Shares {
    level: Option<Near>,
    hp: Option<Near>,
    sp: Option<Near>,
    protect: Option<Near>,
    physical: Four,
    magical: Four,
    mind: Option<Near>,
    body: Option<Near>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Blows {
    power: Option<Near>,
    accuracy: Option<Near>,
    element: Option<Element>,
}

/// The same four words as an item's `adds` have.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Four {
    attack: Option<Near>,
    defence: Option<Near>,
    accuracy: Option<Near>,
    evasion: Option<Near>,
}

fn whole(n: Option<Near>) -> Option<i32> {
    n.map(|n| n.0)
}

impl From<Four> for Powers {
    fn from(f: Four) -> Powers {
        let [attack, defence, accuracy, evasion] = [f.attack, f.defence, f.accuracy, f.evasion].map(whole);
        Powers { attack, defence, accuracy, evasion }
    }
}

impl Given {
    fn traits(self) -> Result<Traits, Error> {
        if self.gives.len() > 3 {
            return Err(Error::custom(format!("gives {} items: a foe has at most 3", self.gives.len())));
        }
        if self.depth.is_some() && self.colour.is_none() {
            return Err(Error::custom("a depth without a colour"));
        }
        if let Some(n) = self.spells.as_ref().map(Vec::len).filter(|&n| n > 2) {
            return Err(Error::custom(format!("{n} spells: a foe has at most 2")));
        }
        let depth = whole(self.depth).unwrap_or(DEPTH);
        let habits = Habits {
            speed: whole(self.speed),
            sees: whole(self.sees),
            roams: whole(self.roams),
            stands: whole(self.stands),
            pause: whole(self.pause),
            prefers: self.prefers,
            spells: self.spells,
            power: whole(self.blows.power),
            accuracy: whole(self.blows.accuracy),
            element: self.blows.element,
        };
        Ok(Traits {
            rule: String::new(),
            who: self.who,
            name: self.name,
            size: whole(self.size),
            model: self.model,
            tint: self.colour.map(|c| Tint { colour: c.map(Near::byte), depth }),
            level: whole(self.level),
            hp: whole(self.hp),
            sp: whole(self.sp),
            protect: whole(self.protect),
            physical: self.physical.into(),
            magical: self.magical.into(),
            elements: self.elements.map(|e| e.map(|n| n.0)),
            mind: whole(self.mind),
            body: whole(self.body),
            gives: self.gives,
            habits,
        })
    }
}

pub(crate) fn monster(given: Value) -> Result<Monster, Error> {
    if given.is_number() {
        return serde_json::from_value(given).map(|row: i32| Monster::from(row));
    }
    let given: Given = serde_json::from_value(given)?;
    let row = given.row.ok_or_else(|| Error::custom("a foe needs its `row` of battle.enemies"))?;
    Ok(Monster { row, own: given.traits()? })
}

pub(crate) fn bring(given: Value) -> Result<Action, Error> {
    let (all,): (Vec<Value>,) = serde_json::from_value(given)?;
    all.into_iter().map(monster).collect::<Result<_, _>>().map(Action::Bring)
}

pub(crate) fn make(given: Value) -> Result<Action, Error> {
    let (given,): (Given,) = serde_json::from_value(given)?;
    if given.row.is_some() {
        return Err(Error::custom("the foe that has come keeps its row"));
    }
    given.traits().map(Action::Make)
}

pub(crate) fn scale(given: Value) -> Result<Action, Error> {
    let (s,): (Shares,) = serde_json::from_value(given)?;
    let [level, hp, sp, protect, mind, body] = [s.level, s.hp, s.sp, s.protect, s.mind, s.body].map(whole);
    let (physical, magical) = (s.physical.into(), s.magical.into());
    Ok(Action::Scale(Might { level, hp, sp, protect, physical, magical, mind, body }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_foe_is_a_number_or_a_table() {
        assert_eq!(monster(json!(130)).unwrap(), Monster::from(130));
        let old = monster(json!({
            "row": 130, "who": "old", "name": "Old Goblin", "size": 150, "model": "old", "colour": [200, 40.4, 300],
            "hp": 900.5, "physical": { "attack": 90 }, "gives": [[10, 5]], "speed": 150, "sees": 0,
            "prefers": "LeastHp", "spells": [193], "blows": { "power": 80, "element": "Fire" },
        }));
        let habits = Habits {
            speed: Some(150),
            sees: Some(0),
            prefers: Some(Prefers::LeastHp),
            spells: Some(vec![193]),
            power: Some(80),
            element: Some(Element::Fire),
            ..Habits::default()
        };
        let own = Traits {
            who: "old".into(),
            name: Some("Old Goblin".into()),
            size: Some(150),
            model: Some("old".into()),
            tint: Some(Tint { colour: [200, 40, 255], depth: DEPTH }),
            hp: Some(901),
            physical: Powers { attack: Some(90), ..Powers::default() },
            gives: vec![[10, 5]],
            habits,
            ..Traits::default()
        };
        assert_eq!(old.unwrap(), Monster { row: 130, own });
    }

    #[test]
    fn what_is_wrong_with_a_foe_is_said() {
        let why = |given: Value| monster(given).unwrap_err().to_string();
        assert_eq!(why(json!({ "name": "Old Goblin" })), "a foe needs its `row` of battle.enemies");
        assert!(why(json!({ "row": 1, "hpp": 1 })).starts_with("unknown field `hpp`"));
        assert_eq!(
            why(json!({ "row": 1, "gives": [[1, 1], [1, 1], [1, 1], [1, 1]] })),
            "gives 4 items: a foe has at most 3"
        );
        assert_eq!(why(json!({ "row": 1, "depth": 50 })), "a depth without a colour");
        assert_eq!(why(json!({ "row": 1, "spells": [193, 150, 156] })), "3 spells: a foe has at most 2");
        assert!(why(json!({ "row": 1, "blows": { "element": "Ice" } })).starts_with("unknown variant `Ice`"));
        assert_eq!(make(json!([{ "row": 1 }])).unwrap_err().to_string(), "the foe that has come keeps its row");
    }
}
