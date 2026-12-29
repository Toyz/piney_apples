//! What a script has the pad's buttons shown as (docs/port/buttons.md).

use piney_rules::Action;
use piney_rules::hook::Button;
use piney_rules::sign::{Face, Shown, Used};
use serde::Deserialize;
use serde_json::{Error, Value};

use crate::drawing::Near;

/// As large as the game's own sign of a round button.
fn size() -> Near {
    Near(16)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    #[serde(default)]
    key: bool,
    text: Option<String>,
    picture: Option<String>,
    #[serde(default = "size")]
    w: Near,
    #[serde(default = "size")]
    h: Near,
    with: Option<Used>,
}

pub(crate) fn show_button(given: Value) -> Result<Action, Error> {
    let (button, Given { key, text, picture, w, h, with }): (Button, _) = serde_json::from_value(given)?;
    let picture = picture.map(|name| Face { name, size: [w.0, h.0] });
    let shown = Shown { key, text, picture, with };
    // One that shows nothing is the game's own, whatever is played with.
    let nothing = Shown { with, ..Shown::default() };
    Ok(Action::ShowButton(button, if shown == nothing { Shown::default() } else { shown }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_button_is_a_key_words_or_a_picture() {
        let shown = |given| show_button(json!(["Cross", given])).map_err(|e| e.to_string());
        let is = |shown| Ok(Action::ShowButton(Button::Cross, shown));
        let key = Shown { key: true, with: Some(Used::Keyboard), ..Shown::default() };
        assert_eq!(shown(json!({ "key": true, "with": "Keyboard" })), is(key));
        assert_eq!(shown(json!({ "text": "A" })), is(Shown { text: Some("A".into()), ..Shown::default() }));
        let wide = Face { name: "key".into(), size: [24, 16] };
        let picture = Shown { picture: Some(wide), ..Shown::default() };
        assert_eq!(shown(json!({ "picture": "key", "w": 23.6 })), is(picture));
        for own in [json!({}), json!({ "with": "Pad" })] {
            assert_eq!(shown(own), is(Shown::default()));
        }
        assert!(shown(json!({ "keys": true })).unwrap_err().starts_with("unknown field `keys`"));
        assert!(show_button(json!(["Start", {}])).unwrap_err().to_string().starts_with("unknown variant `Start`"));
    }
}
