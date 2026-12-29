//! Not the game's: a rule's own menus and its rows in PERSONAL
//! (docs/port/menus.md), by the buttons, on four discs. `PINEY_SHOTS=DIR`
//! keeps a picture of each.

use std::sync::Once;

use piney_fieldui::ctrl::{MENU_PERSONAL_FIELD, MenuCtrl};
use piney_fieldui::menus::own::MENUS;
use piney_input::Buttons;
use piney_rules::hook::{HookKind, MenuAnswered};
use piney_rules::menu::{Icon, List, Menu, Row};
use piney_rules::{Action, Cx, Hook, Json, Manifest, Rule, State};
use serde_json::json;

use super::no_cheese as nc;
use super::own_icons::{FLASK, flasks, icons};
use super::quick_slots::{down, menus, plays, until};
use super::ride::new_game_in_field;
use super::*;

const ASKER: &str = "asker";

/// Asks for its first menu once play begins, for the second on the first's
/// `more`, and from its row in PERSONAL; writes down each answer.
struct Asker;

static MANIFEST: Manifest = Manifest {
    id: ASKER,
    name: "Asker",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn, HookKind::MenuOpened, HookKind::MenuAnswered],
    settings: &[],
};

fn row(text: &str, value: impl Into<serde_json::Value>) -> Row {
    Row { text: text.into(), value: Json::from(&value.into()), ..Row::default() }
}

/// Twelve rows, two more than the window has room for.
fn first() -> Menu {
    let mut rows: Vec<Row> = (0..12).map(|n| row(&format!("Row {n}"), n)).collect();
    rows[1] = Row { grey: true, right: "50%".into(), icon: Some(Icon::Item(10)), ..rows[1].clone() };
    rows[2].value = Json::from(&json!("more"));
    let text = "A text that is too long for a line of the window at the foot of the screen.";
    Menu {
        name: "first".into(),
        title: "FIRST 1".into(),
        text: text.into(),
        rows,
        select: Json::from(&json!(0)),
        ..Menu::default()
    }
}

/// Two rows, a picture of a mod's own before the first and one of the game's
/// before the other.
fn second() -> Menu {
    let mut rows = vec![row("Yes", true), row("No", false)];
    rows[0].icon = Some(Icon::Picture(FLASK.into()));
    rows[1].icon = Some(Icon::Item(10));
    Menu { name: "second".into(), rows, ..Menu::default() }
}

type Said = Vec<(String, serde_json::Value)>;

impl Rule for Asker {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        match hook {
            Hook::ScreenDrawn(s) if state.saved::<Said>().is_empty() && !s.menu && !s.event => {
                state.set_saved(&vec![("asked", ())]);
                vec![Action::Menu(first())]
            }
            Hook::MenuOpened(o) if o.menu == List::Personal.name() => {
                let row = row("Ask, in more than 16 letters", "ask");
                vec![Action::AddRow(Row {
                    help: "The test's.".into(),
                    icon: Some(Icon::Item(10)),
                    right: "9".into(),
                    ..row
                })]
            }
            Hook::MenuAnswered(MenuAnswered { menu, value, at }) => {
                assert!(at.is_some());
                let mut said: Said = state.saved();
                said.push((menu.clone(), value.clone()));
                state.set_saved(&said);
                let more = value == "more" || menu == "Personal";
                if more { vec![Action::Menu(second())] } else { Vec::new() }
            }
            _ => Vec::new(),
        }
    }
}

/// The answers so far.
fn said(s: &Session) -> Said {
    nc::world(s).state().rules.state(ASKER).map(State::saved::<Said>).unwrap_or_default().split_off(1)
}

/// Pushed for a frame, and what it began over.
pub(super) fn push(s: &mut Session, pad: &mut Pad, b: Buttons) {
    down(s, pad, b, 1);
    down(s, pad, Buttons::NONE, 12);
}

pub(super) fn up(s: &Session, menu: i16) -> bool {
    let m: &MenuCtrl = menus(s);
    (m.menu, m.menu_next, m.menu_status) == (menu, menu, 2)
}

/// The texts of a frame, each its picture.
fn texts(s: &mut Session) -> Vec<Vec<u8>> {
    s.step(&Pad::default()).uploads.iter().map(|u| u.pixels.clone()).collect()
}

pub(super) fn shot(s: &mut Session, name: &str) {
    let Ok(dir) = std::env::var("PINEY_SHOTS") else { return };
    let f = s.step(&Pad::default());
    let mut gs = crate::render::headless(s.env.archive.clone()).unwrap();
    gs.render(&f);
    let (w, h) = gs.target_size();
    let to = std::path::Path::new(&dir).join(format!("{name}.png"));
    std::fs::write(to, piney_data::png::encode(w, h, &gs.read_back())).unwrap();
}

#[test]
fn a_rules_menus_answer_and_its_row_is_in_personal() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Asker).expect("the toy rule"));
    for disc in ["infection", "infection-jp", "quarantine", "outbreak-jp"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        let v = volume_of(&s.env.iso);
        let mut pad = Pad::default();
        until(&mut s, &mut pad, "not in play", plays);
        let game = menus(&s).lists.clone();
        push(&mut s, &mut pad, Buttons::TRIANGLE);
        until(&mut s, &mut pad, "no PERSONAL", |s| up(s, MENU_PERSONAL_FIELD));
        let before = texts(&mut s);
        push(&mut s, &mut pad, cancel(v));
        until(&mut s, &mut pad, "it stays", plays);
        s.console("rule asker on");

        // The first: past the grey row, and on to the second.
        until(&mut s, &mut pad, "no menu", |s| up(s, MENUS[0]));
        assert_eq!(menus(&s).still, 1, "{disc}: the world goes on");
        shot(&mut s, &format!("{disc}-first"));
        push(&mut s, &mut pad, Buttons::DOWN);
        push(&mut s, &mut pad, confirm(v));
        assert!(up(&s, MENUS[0]) && said(&s).is_empty(), "{disc}: a grey row was taken");
        push(&mut s, &mut pad, Buttons::UP);
        push(&mut s, &mut pad, Buttons::UP);
        shot(&mut s, &format!("{disc}-end"));
        for _ in 0..3 {
            push(&mut s, &mut pad, Buttons::DOWN);
        }
        push(&mut s, &mut pad, confirm(v));
        until(&mut s, &mut pad, "no second menu", |s| up(s, MENUS[1]));
        assert_eq!(said(&s), [("first".into(), json!("more"))], "{disc}");
        shot(&mut s, &format!("{disc}-second"));
        let f = s.step(&Pad::default());
        let [own, below] = [flasks(&f)[0], icons(&f)[0]];
        assert_eq!([own[0], own[1] + 20, own[2], own[3] + 20], below, "{disc}: a row below");
        push(&mut s, &mut pad, cancel(v));
        until(&mut s, &mut pad, "it stays", plays);
        assert_eq!(said(&s)[1..], [("second".into(), json!(null))], "{disc}");

        // PERSONAL: its row is below the game's, and what it opens goes back
        // there.
        push(&mut s, &mut pad, Buttons::TRIANGLE);
        until(&mut s, &mut pad, "no PERSONAL", |s| up(s, MENU_PERSONAL_FIELD));
        let new = texts(&mut s).into_iter().filter(|t| !before.contains(t)).count();
        assert_eq!(new, 2, "{disc}: its row's texts");
        push(&mut s, &mut pad, Buttons::UP);
        shot(&mut s, &format!("{disc}-personal"));
        push(&mut s, &mut pad, confirm(v));
        until(&mut s, &mut pad, "its row opens nothing", |s| up(s, MENUS[0]));
        push(&mut s, &mut pad, cancel(v));
        until(&mut s, &mut pad, "not back in PERSONAL", |s| up(s, MENU_PERSONAL_FIELD));
        push(&mut s, &mut pad, confirm(v));
        until(&mut s, &mut pad, "its row opens nothing", |s| up(s, MENUS[0]));
        push(&mut s, &mut pad, confirm(v));
        until(&mut s, &mut pad, "it stays", plays);
        let told =
            [("Personal", json!("ask")), ("second", json!(null)), ("Personal", json!("ask")), ("second", json!(true))];
        assert_eq!(said(&s)[2..], told.map(|(m, v)| (m.to_string(), v)), "{disc}");

        // Off, the list is the game's again.
        s.console("rule asker off");
        push(&mut s, &mut pad, Buttons::TRIANGLE);
        until(&mut s, &mut pad, "no PERSONAL", |s| up(s, MENU_PERSONAL_FIELD));
        let k = MENU_PERSONAL_FIELD as usize;
        let size = |l: &piney_fieldui::tables::MenuList| (l.x, l.y, l.dy, l.my);
        assert_eq!(size(&menus(&s).lists[k]), size(&game[k]), "{disc}");
        push(&mut s, &mut pad, cancel(v));
        until(&mut s, &mut pad, "it stays", plays);
    }
}
