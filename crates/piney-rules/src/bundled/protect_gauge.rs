//! "Protect gauge" (issue #126): a foe's Protect as a bar of its own over its
//! life bar, and once it is broken the time until it is back. The game counts
//! it and shows the break alone. Off, the display is the game's.

use crate::action::Action;
use crate::book::State;
use crate::hook::{Hook, HookKind, Protect, Seen, Target};
use crate::screen::{Align, Drawing, Figure};
use crate::{Choice, Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "protect_gauge";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Protect gauge",
    about: "what is left of a foe's Protect is shown over its life bar, and how long a Protect Break lasts",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn],
    settings: &[
        Setting {
            name: "foes",
            label: "On which foes",
            help: "every foe with a life bar on the screen, or the one the action button is on",
            kind: Kind::Choice(&[
                Choice { name: "every", label: "Every foe" },
                Choice { name: "target", label: "The target" },
            ]),
        },
        Setting {
            name: "numbers",
            label: "Numbers",
            help: "what is left of it and the most it has, over the bar",
            kind: Kind::Switch(false),
        },
    ],
};

/// The life bar's length, and how far left of its foe it begins
/// (`piney_fieldui::disp::enemy_bars`).
const LONG: i32 = 50;
const LEFT: i32 = 20;
/// The gauge's height, and how far over the life bar it begins.
const HIGH: i32 = 3;
const OVER: i32 = 5;
/// Frames a break lasts.
const BREAK: i32 = 300;

const WHOLE: [u8; 3] = [96, 176, 255];
const BROKEN: [u8; 3] = [255, 176, 48];
const EMPTY: [u8; 3] = [24, 24, 32];
const TEXT: [u8; 3] = [128; 3];

pub struct ProtectGauge;

impl Rule for ProtectGauge {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        let Hook::ScreenDrawn(s) = hook else { return Vec::new() };
        // Under a menu the life bars stay, and so does this.
        if !cx.on || s.event {
            return Vec::new();
        }
        let foes = if cx.choice("foes") == "target" { s.target.as_slice() } else { &s.seen };
        // The nearest last, and so on top.
        foes.iter().rev().flat_map(|foe| gauge(foe, cx.switch("numbers"))).map(Action::Show).collect()
    }
}

/// What is drawn over `foe`: nothing without a Protect, out of sight or down.
fn gauge(foe: &Seen, numbers: bool) -> Vec<Drawing> {
    let (Target::Foe { .. }, Some([x, y]), Some(p)) = (&foe.who, foe.over, foe.protect) else { return Vec::new() };
    if foe.hp <= 0 {
        return Vec::new();
    }
    let Protect { left, most, broken } = p;
    let (part, colour) = if broken > 0 { (share(broken, BREAK), BROKEN) } else { (share(left, most), WHOLE) };
    let alpha = fades(foe.distance);
    let (x, y) = (x - LEFT, y - OVER);
    let of = |at, colour, what| Drawing { at, colour, alpha, behind: true, what };
    let bar = |from, long, colour| of([x + from, y], colour, Figure::Box([long, HIGH]));
    let mut all = vec![bar(0, part, colour), bar(part, LONG - part, EMPTY)];
    all.retain(|d| !matches!(d.what, Figure::Box([0, _])));
    if numbers && broken == 0 {
        let text = Figure::Text { text: format!("{left}/{most}"), align: Align::Centre, large: false };
        all.push(of([x + LONG / 2, y - 17], TEXT, text));
    }
    all
}

/// How much of the bar `n` of `most` is. What is there at all is to be seen.
fn share(n: i32, most: i32) -> i32 {
    (n * LONG / most.max(1)).clamp(i32::from(n > 0), LONG)
}

/// The life bars' own: whole within 400 of Kite, and an eighth from 2200 on.
fn fades(distance: i32) -> u8 {
    let near = (2200 - distance).clamp(0, 1800);
    ((near * 112 / 1800 + 16) * 4 / 5) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{ScreenDrawn, Stage};
    use crate::{Book, Config, Volume};

    fn foe(distance: i32, protect: Option<Protect>) -> Seen {
        let who = Target::Foe { boss: false, row: 3, rule: None, who: None };
        Seen { who, name: "Goblin".into(), hp: 80, max_hp: 90, over: Some([200, 150]), distance, protect }
    }

    fn holds(left: i32) -> Option<Protect> {
        Some(Protect { left, most: 200, broken: 0 })
    }

    /// What is drawn with `target` under the action button and `seen` about.
    fn drawn(lines: &[&str], target: Option<Seen>, seen: Vec<Seen>, menu: bool) -> Vec<Drawing> {
        let (mut book, mut config) = (Book::default(), Config::default());
        for l in lines {
            config.apply_line(&format!("rule protect_gauge {l}")).unwrap();
        }
        book.configure(&config);
        assert_eq!(book.listening(HookKind::ScreenDrawn), lines.contains(&"on"), "off by default");
        let hook = Hook::ScreenDrawn(ScreenDrawn {
            stage: Stage::Area,
            page: None,
            on: None,
            whose: None,
            at: None,
            margin: 0,
            scale: 100,
            menu,
            event: false,
            in_battle: true,
            party: Vec::new(),
            target,
            seen,
        });
        let all = book.hook(Volume::Inf, &hook, &mut piney_data::save::SaveData::new());
        all.into_iter().map(|a| if let Action::Show(d) = a { d } else { panic!("{a:?}") }).collect()
    }

    /// The boxes: from where, how long and in which colour.
    fn boxes(all: &[Drawing]) -> Vec<(i32, i32, [u8; 3])> {
        let one = |d: &Drawing| if let Figure::Box([w, _]) = d.what { Some((d.at[0], w, d.colour)) } else { None };
        all.iter().filter_map(one).collect()
    }

    #[test]
    fn the_bar_is_what_is_left() {
        let of = |p| boxes(&drawn(&["on"], None, vec![foe(0, p)], false));
        assert_eq!(of(holds(200)), [(180, 50, WHOLE)]);
        assert_eq!(of(holds(50)), [(180, 12, WHOLE), (192, 38, EMPTY)]);
        assert_eq!(of(holds(1)), [(180, 1, WHOLE), (181, 49, EMPTY)], "a little is still there");
        assert_eq!(of(None), [], "a foe without any");
        let broken = Some(Protect { left: 0, most: 200, broken: 150 });
        assert_eq!(of(broken), [(180, 25, BROKEN), (205, 25, EMPTY)], "half the break is over");
    }

    #[test]
    fn it_is_over_foes_in_play_alone() {
        let away = Seen { over: None, ..foe(0, holds(9)) };
        let down = Seen { hp: 0, ..foe(0, holds(9)) };
        assert_eq!(drawn(&["on"], None, vec![away, down], false), []);
        assert_eq!(drawn(&["on"], None, vec![foe(0, holds(200))], true).len(), 1, "a menu is up");
        assert_eq!(drawn(&[], None, vec![foe(0, holds(9))], false), [], "off");
    }

    #[test]
    fn the_target_alone_and_in_numbers() {
        let (near, far) = (foe(100, holds(120)), foe(2200, holds(40)));
        let seen = vec![near.clone(), far.clone()];
        let every = drawn(&["on"], Some(near.clone()), seen.clone(), false);
        assert_eq!(every.iter().map(|d| d.alpha).collect::<Vec<_>>(), [12, 12, 102, 102], "the nearest on top");
        let one = drawn(&["on", "foes target", "numbers on"], Some(near), seen, false);
        assert_eq!(one.len(), 3);
        assert!(matches!(&one[2].what, Figure::Text { text, .. } if text == "120/200"), "{:?}", one[2]);
        assert_eq!(drawn(&["on", "foes target"], None, vec![far], false), []);
    }
}
