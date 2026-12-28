//! "Kite's outfit" (issue #104): he wears the green he begins in, or the red
//! the bracelet gives him, whatever the story says, or either in another
//! colour. The disc has both, of his body and of his face in the menus, and
//! where they differ is his outfit: hair, skin and leather keep their own.

use crate::action::{Action, Look, Paint};
use crate::book::State;
use crate::hook::{Hook, HookKind};
use crate::{Choice, Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "kites_outfit";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Kite's outfit",
    about: "Kite wears the green he begins in, or the red one, all through the game, in any colour",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::Draw],
    settings: &[
        Setting {
            name: "outfit",
            label: "Outfit",
            help: "the green he begins in, the red that comes with the bracelet, or each in its time",
            kind: Kind::Choice(&[
                Choice { name: "green", label: "Green" },
                Choice { name: "red", label: "Red" },
                Choice { name: "story", label: "As the story has it" },
            ]),
        },
        Setting {
            name: "hue",
            label: "Turn its colour",
            help: "in degrees round the colour wheel: 120 makes red green and green blue, 240 red blue",
            kind: Kind::Number { default: 0, from: 0, to: 345, step: 15 },
        },
        Setting {
            name: "saturation",
            label: "Saturation",
            help: "in per cent of its own: the green is a dull one, and 200 makes it bright",
            kind: Kind::Number { default: 100, from: 0, to: 300, step: 10 },
        },
        Setting {
            name: "light",
            label: "Brightness",
            help: "in per cent of its own",
            kind: Kind::Number { default: 100, from: 50, to: 150, step: 10 },
        },
    ],
};

/// His pictures in red and in green, the same names on every disc: his body,
/// and his face in the menus.
const PICTURES: [[&str; 2]; 2] = [["TEX_ctu1body", "TEX_ctu1bodyc1"], ["TEX_xwin_f00", "TEX_xwin_f18"]];

/// Every hue but his hair's teal and his eyes' blue. On Japan's Infection the
/// face with the green cap is another drawing, with hair of another colour.
const OUTFIT: [i32; 2] = [250, 160];

pub struct KitesOutfit;

impl Rule for KitesOutfit {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        if !matches!(hook, Hook::Draw(_)) || !cx.on {
            return Vec::new();
        }
        let outfit = cx.choice("outfit");
        let (hue, saturation, light) =
            (cx.number("hue") as i32, cx.number("saturation") as u32, cx.number("light") as u32);
        let mut looks = Vec::new();
        for [red, green] in PICTURES {
            for name in [red, green] {
                let worn = match outfit.as_str() {
                    "green" => green,
                    "red" => red,
                    _ => name,
                };
                let other = if worn == red { green } else { red };
                let instead = (worn != name).then(|| worn.to_string());
                let paint =
                    Paint { instead, hue, saturation, light, unlike: Some(other.to_string()), hues: Some(OUTFIT) };
                looks.push(Action::Look(Look::Picture { name: name.to_string(), paint }));
            }
        }
        looks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{Draw, Stage};
    use crate::{Book, Config, Volume};

    /// What each picture is drawn as, and unlike which.
    fn worn(volume: Volume, lines: &[&str]) -> Vec<(String, String, String)> {
        let (mut book, mut config) = (Book::default(), Config::default());
        for l in lines {
            config.apply_line(&format!("rule kites_outfit {l}")).unwrap();
        }
        book.configure(&config);
        let looks = book.hook(
            volume,
            &Hook::Draw(Draw { stage: Stage::Area, at: None }),
            &mut piney_data::save::SaveData::new(),
        );
        let of = |a| {
            let Action::Look(Look::Picture { name, paint }) = a else { panic!("{a:?}") };
            assert_eq!((paint.hue, paint.saturation, paint.light), (0, 100, 100));
            (name.clone(), paint.instead.unwrap_or(name), paint.unlike.unwrap())
        };
        looks.into_iter().map(of).collect()
    }

    #[test]
    fn he_wears_one_outfit_or_each_in_its_time() {
        let all = |rows: [[&str; 3]; 4]| rows.map(|[a, b, c]| (a.into(), b.into(), c.into())).to_vec();
        let (red, green, face, first) = ("TEX_ctu1body", "TEX_ctu1bodyc1", "TEX_xwin_f00", "TEX_xwin_f18");
        assert_eq!(worn(Volume::Inf, &[]), [], "off by default");
        let want = [[red, green, red], [green, green, red], [face, first, face], [first, first, face]];
        assert_eq!(worn(Volume::Inf, &["on"]), all(want));
        let want = [[red, red, green], [green, red, green], [face, face, first], [first, face, first]];
        assert_eq!(worn(Volume::Inf, &["on", "outfit red"]), all(want));
        let want = [[red, red, green], [green, green, red], [face, face, first], [first, first, face]];
        assert_eq!(worn(Volume::Qua, &["on", "outfit story"]), all(want));
    }
}
