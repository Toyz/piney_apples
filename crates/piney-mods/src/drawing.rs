//! What a script draws on the screen: each `draw_` function takes one table,
//! whose places and sizes may be fractions, taken to the nearest whole.

use piney_rules::Action;
use piney_rules::screen::{Align, Drawing, Figure, Part, Picture, Piece};
use serde::Deserialize;
use serde::de::Error as _;
use serde_json::{Error, Value};

/// A number of the script's, whole or not.
#[derive(Clone, Copy, Deserialize)]
#[serde(from = "f64")]
pub(crate) struct Near(pub i32);

impl From<f64> for Near {
    fn from(n: f64) -> Near {
        Near(n.round() as i32)
    }
}

impl Near {
    pub(crate) fn byte(self) -> u8 {
        self.0.clamp(0, 255) as u8
    }
}

/// 128 of each: a text's white, a picture as it is.
fn plain() -> [Near; 3] {
    [Near(128); 3]
}

fn solid() -> Near {
    Near(128)
}

/// A function's table: what each of them takes, and what is its own.
macro_rules! table {
    ($name:ident { $($(#[$how:meta])* $field:ident: $of:ty),* $(,)? }) => {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct $name {
            x: Near,
            y: Near,
            #[serde(default = "plain", alias = "color")]
            colour: [Near; 3],
            #[serde(default = "solid")]
            alpha: Near,
            #[serde(default)]
            behind: bool,
            $($(#[$how])* $field: $of,)*
        }

        impl $name {
            fn of(given: Value) -> Result<$name, Error> {
                serde_json::from_value::<($name,)>(given).map(|t| t.0)
            }

            fn drawn(&self, what: Figure) -> Action {
                Action::Show(Drawing {
                    at: [self.x.0, self.y.0],
                    colour: self.colour.map(Near::byte),
                    alpha: self.alpha.0.clamp(0, 128) as u8,
                    behind: self.behind,
                    what,
                })
            }
        }
    };
}

table!(Text {
    text: String,
    #[serde(default)]
    align: Align,
    #[serde(default)]
    large: bool,
});
table!(Sized { w: Near, h: Near });
table!(Icon { cat: i32 });
table!(Shown {
    w: Near,
    h: Near,
    picture: String,
    #[serde(default)]
    part: Option<Cut>,
    #[serde(default)]
    turn: Option<Near>,
});

/// The part of a picture that is `of` so large.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    of: [Near; 2],
    x: Near,
    y: Near,
    w: Near,
    h: Near,
}

pub(crate) fn text(given: Value) -> Result<Action, Error> {
    let t = Text::of(given)?;
    Ok(t.drawn(Figure::Text { text: t.text.clone(), align: t.align, large: t.large }))
}

pub(crate) fn flat(given: Value) -> Result<Action, Error> {
    Sized::of(given).map(|t| t.drawn(Figure::Box([t.w.0, t.h.0])))
}

pub(crate) fn window(given: Value) -> Result<Action, Error> {
    Sized::of(given).map(|t| t.drawn(Figure::Window([t.w.0, t.h.0])))
}

pub(crate) fn icon(given: Value) -> Result<Action, Error> {
    Icon::of(given).map(|t| t.drawn(Figure::Icon(t.cat)))
}

pub(crate) fn picture(given: Value) -> Result<Action, Error> {
    let t = Shown::of(given)?;
    let part = t.part.as_ref().map(|c| Part { of: c.of.map(|n| n.0), at: [c.x.0, c.y.0], size: [c.w.0, c.h.0] });
    if part.is_some_and(|p| p.of.iter().any(|&n| n < 1)) {
        return Err(Error::custom("a part of a picture that has no size"));
    }
    let turn = t.turn.map_or(0, |n| n.0);
    Ok(t.drawn(Figure::Picture(Picture { name: t.picture.clone(), size: [t.w.0, t.h.0], part, turn })))
}

/// A part of the game's display smaller or larger.
pub(crate) fn size(given: Value) -> Result<Action, Error> {
    let (piece, Near(percent)): (Piece, Near) = serde_json::from_value(given)?;
    if !Piece::SIZED.contains(&piece) {
        let known = Piece::SIZED.map(|p| format!("{p:?}")).join(", ");
        return Err(Error::custom(format!("{piece:?} has no size to give: it is {known}")));
    }
    let [from, to] = Piece::SIZES;
    if !(from..=to).contains(&percent) {
        return Err(Error::custom(format!("{percent} per cent: it is {from} to {to}")));
    }
    Ok(Action::SizePiece { piece, percent })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn what_is_left_out_is_plain() {
        let Ok(Action::Show(d)) = text(json!([{ "x": 10.4, "y": 99.5, "text": "Hi" }])) else { panic!() };
        assert_eq!((d.at, d.colour, d.alpha, d.behind), ([10, 100], [128; 3], 128, false));
        assert_eq!(d.what, Figure::Text { text: "Hi".into(), align: Align::Left, large: false });
    }

    #[test]
    fn a_part_is_of_a_picture_so_large() {
        let part = json!({ "of": [100, 8], "x": 0, "y": 0, "w": 62.5, "h": 8 });
        let given = json!([{ "x": 1, "y": 2, "w": 50, "h": 4, "picture": "bar", "part": part, "turn": 90 }]);
        let Ok(Action::Show(Drawing { what: Figure::Picture(p), .. })) = picture(given) else { panic!() };
        assert_eq!(p.part, Some(Part { of: [100, 8], at: [0, 0], size: [63, 8] }));
        assert_eq!((p.name.as_str(), p.size, p.turn), ("bar", [50, 4], 90));
        let none = json!({ "of": [0, 8], "x": 0, "y": 0, "w": 1, "h": 8 });
        assert!(picture(json!([{ "x": 1, "y": 2, "w": 5, "h": 4, "picture": "bar", "part": none }])).is_err());
    }

    #[test]
    fn a_wrong_field_is_said() {
        let e = flat(json!([{ "x": 0, "y": 0, "w": 1, "h": 1, "tint": [0, 0, 0] }])).unwrap_err().to_string();
        assert!(e.starts_with("unknown field `tint`"), "{e}");
        let e = text(json!([{ "x": 0, "text": "" }])).unwrap_err().to_string();
        assert!(e.starts_with("missing field `y`"), "{e}");
    }
}
