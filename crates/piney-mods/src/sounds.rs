//! The sounds a script plays (docs/port/music.md).

use piney_rules::Action;
use piney_rules::put::Point;
use piney_rules::sound::{Origin, REACH, Sound, Source, Tune};
use serde::Deserialize;
use serde::de::Error as _;
use serde_json::{Error, Value};

use crate::drawing::Near;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Tunes {
    place: Option<String>,
    battle: Option<String>,
}

/// One recording all through, or one for each.
#[derive(Deserialize)]
#[serde(untagged)]
enum Music {
    Through(String),
    Each(Value),
}

pub(crate) fn play_music(given: Value) -> Result<Action, Error> {
    let tune = match serde_json::from_value(given)? {
        (Music::Through(name),) => Tune { place: Some(name.clone()), battle: Some(name) },
        (Music::Each(given),) => {
            let Tunes { place, battle } = serde_json::from_value(given)?;
            Tune { place, battle }
        }
    };
    Ok(Action::PlayMusic(tune))
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Named {
    Own(String),
    Game(Near),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum From {
    With(String),
    At {
        x: Near,
        y: Near,
        #[serde(default)]
        z: Option<Near>,
    },
}

fn as_it_is() -> Near {
    Near(100)
}

fn reach() -> Near {
    Near(REACH)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    sound: Named,
    #[serde(default = "as_it_is")]
    volume: Near,
    #[serde(default)]
    at: Option<From>,
    #[serde(default = "reach")]
    reach: Near,
    #[serde(default)]
    loops: bool,
    #[serde(default)]
    voice: bool,
}

pub(crate) fn play_sound(given: Value) -> Result<Action, Error> {
    let (given,): (Value,) = serde_json::from_value(given)?;
    let given = if given.is_object() { given } else { serde_json::json!({ "sound": given }) };
    let Given { sound, volume, at, reach, loops, voice } = serde_json::from_value(given)?;
    let what = match sound {
        _ if voice && loops => return Err(Error::custom("a voice speaks once")),
        Named::Own(name) => Source::Own(name),
        Named::Game(_) if voice => return Err(Error::custom("a sound effect of the game's is no voice")),
        Named::Game(_) if loops => return Err(Error::custom("a sound effect of the game's plays once")),
        Named::Game(n) => Source::Game(n.0),
    };
    let from = at.map(|at| match at {
        From::With(who) => Origin::With(who),
        From::At { x, y, z } => Origin::At(Point { x: x.0, y: y.0, z: z.map(|z| z.0) }),
    });
    let (volume, reach) = (volume.0.clamp(0, 200), reach.0.max(1));
    Ok(Action::PlaySound(Sound { what, volume, from, reach, loops, voice }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn music_is_for_all_or_for_each() {
        let tune = |place: Option<&str>, battle: Option<&str>| {
            Action::PlayMusic(Tune { place: place.map(Into::into), battle: battle.map(Into::into) })
        };
        assert_eq!(play_music(json!(["cave"])).unwrap(), tune(Some("cave"), Some("cave")));
        assert_eq!(play_music(json!([{ "battle": "drums" }])).unwrap(), tune(None, Some("drums")));
        assert_eq!(play_music(json!([{}])).unwrap(), tune(None, None));
        let why = play_music(json!([{ "town": "cave" }])).unwrap_err().to_string();
        assert!(why.starts_with("unknown field `town`"), "{why}");
    }

    #[test]
    fn a_sound_is_a_name_or_a_table() {
        let bell = Sound {
            what: Source::Own("bell".into()),
            volume: 100,
            from: None,
            reach: 3000,
            loops: false,
            voice: false,
        };
        assert_eq!(play_sound(json!(["bell"])).unwrap(), Action::PlaySound(bell.clone()));
        assert_eq!(
            play_sound(json!([12])).unwrap(),
            Action::PlaySound(Sound { what: Source::Game(12), ..bell.clone() })
        );
        let from = |at: Value| {
            let given = json!([{ "sound": "bell", "at": at, "volume": 50.2, "reach": 800, "loops": true }]);
            play_sound(given).unwrap()
        };
        let far = Sound { volume: 50, reach: 800, loops: true, ..bell };
        for (z, at) in [(json!(null), Point::on(10, -4)), (json!(300), Point { z: Some(300), ..Point::on(10, -4) })] {
            let sound = Sound { from: Some(Origin::At(at)), ..far.clone() };
            assert_eq!(from(json!({ "x": 10.4, "y": -4, "z": z })), Action::PlaySound(sound));
        }
        let with = Some(Origin::With("rena".into()));
        assert_eq!(from(json!("rena")), Action::PlaySound(Sound { from: with, ..far.clone() }));
        let voice = Action::PlaySound(Sound { voice: true, loops: false, volume: 100, reach: 3000, ..far });
        assert_eq!(play_sound(json!([{ "sound": "bell", "voice": true }])).unwrap(), voice);
        for wrong in [json!({ "sound": 12, "voice": true }), json!({ "sound": "bell", "voice": true, "loops": true })] {
            assert!(play_sound(json!([wrong])).is_err());
        }
        assert!(play_sound(json!([{ "sound": 12, "loops": true }])).is_err());
        assert!(play_sound(json!([{ "sound": "bell", "loud": 3 }])).is_err());
    }
}
