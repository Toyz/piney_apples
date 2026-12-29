//! Not the game's: a rule's menus, its rows in the START button's menu and its
//! lines, on the desktop and The World's title page (docs/port/menus.md), by the
//! buttons, on three discs. `PINEY_SHOTS=DIR` keeps a picture of each.

use std::sync::Once;

use piney_desktop::event::dtmenu::{DtMenu, MENU_OWN, MENU_SYSTEM};
use piney_fieldui::ctrl::MenuCtrl;
use piney_input::Buttons;
use piney_rules::hook::{HookKind, MenuAnswered};
use piney_rules::menu::{Icon, List, Menu, Row, Speech};
use piney_rules::{Action, Cx, Hook, Json, Manifest, Note, Rule, State};
use serde_json::json;

use super::own_menus::shot;
use super::*;

const ASKER: &str = "desk_asker";
/// The rows it has in the game's list: more than the window shows.
const ROWS: usize = 6;

/// Asks something as the desktop is there, has rows in the START button's menu,
/// the second of them grey, and writes down each answer.
struct Asker;

static MANIFEST: Manifest = Manifest {
    id: ASKER,
    name: "Desk asker",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::DesktopEntered, HookKind::MenuOpened, HookKind::MenuAnswered],
    settings: &[],
};

fn row(n: usize) -> Row {
    Row {
        text: format!("Row {n} of the rule's"),
        right: format!("{n}0"),
        help: format!("The help of row {n}, which is long enough for a second line of the window."),
        icon: Some(Icon::Item(10)),
        grey: n == 1,
        value: Json::from(&json!(n)),
    }
}

fn list(name: &str) -> Menu {
    let rows = vec![Row { text: "Yes".into(), value: Json::from(&json!(true)), ..Row::default() }, row(3)];
    Menu { name: name.into(), title: "DESK".into(), text: "On the desktop.".into(), rows, ..Menu::default() }
}

type Said = Vec<(String, serde_json::Value)>;

impl Rule for Asker {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        match hook {
            Hook::DesktopEntered(_) => {
                let speech = Speech { speaker: "Helba".into(), says: vec!["Is this the desktop?".into()] };
                let line = Action::Note(Note::Text("Begun.".into()));
                vec![line, Action::Menu(Menu { speech, ..list("first") })]
            }
            Hook::MenuOpened(o) if o.menu == List::System.name() => {
                assert!(o.at.is_none());
                (0..ROWS).map(|n| Action::AddRow(row(n))).collect()
            }
            Hook::MenuAnswered(MenuAnswered { menu, value, at }) => {
                assert!(at.is_none());
                let mut said: Said = state.saved();
                said.push((menu.clone(), value.clone()));
                state.set_saved(&said);
                match (&menu[..], value.as_u64()) {
                    ("System", Some(0)) => vec![Action::Menu(list("second"))],
                    ("System", _) => vec![Action::Note(Note::Text("A line at the side.".into()))],
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }
}

fn state(s: &mut Session) -> &mut piney_desktop::SaveState {
    match &mut s.stage {
        Stage::Desktop(d) => d.save_state_mut().expect("its save"),
        Stage::TopPage(t) => t.state_mut().expect("its save"),
        _ => panic!("neither the desktop nor the board"),
    }
}

/// The answers since the last call.
fn said(s: &mut Session) -> Said {
    let rules = &mut state(s).rules;
    let said = rules.state(ASKER).map(State::saved::<Said>).unwrap_or_default();
    rules.state_mut(ASKER).set_saved(&Said::new());
    said
}

fn menu(s: &mut Session) -> &mut DtMenu {
    match &mut s.stage {
        Stage::Desktop(d) => d.rules_menus().expect("in play").0,
        Stage::TopPage(t) => t.rules_menus().expect("in play").0,
        _ => panic!("neither the desktop nor the board"),
    }
}

/// The field's menus beside it.
fn desk(s: &Session) -> &MenuCtrl {
    let desk = match &s.stage {
        Stage::Desktop(d) => d.rules_desk(),
        Stage::TopPage(t) => t.rules_desk(),
        _ => None,
    };
    desk.expect("something of a rule's").ctrl()
}

type Played = (Session, Pad);

/// Frames until `there`, no button down.
fn until(what: &str, (s, pad): &mut Played, there: impl Fn(&mut Session) -> bool) {
    for _ in 0..600 {
        if there(s) {
            // As long as a window takes to come.
            return run(s, pad, 0..24, &[]);
        }
        press(s, pad, Buttons::NONE);
    }
    panic!("{what}: {}", Mode::title(s));
}

fn push((s, pad): &mut Played, b: Buttons) {
    tap(s, pad, b);
    run(s, pad, 0..24, &[]);
}

fn free(s: &mut Session) -> bool {
    menu(s).closed()
}

fn own(s: &mut Session) -> bool {
    menu(s).check_menu_type() == i32::from(MENU_OWN)
}

fn listed(s: &mut Session) -> bool {
    menu(s).check_menu_type() == i32::from(MENU_SYSTEM)
}

/// A new game from the title, as far as the desktop's first frame.
fn to_desktop((s, pad): &mut Played, ok: Buttons) {
    to_menu(s, pad, drop);
    run(s, pad, 0..40, &[(10, Buttons::UP), (20, ok)]);
    while title(s).is_some() {
        press(s, pad, Buttons::NONE);
    }
    settle(s, pad);
}

#[test]
fn a_rules_menus_come_up_on_the_desktop() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Asker).expect("the toy rule"));
    for disc in ["infection", "outbreak", "quarantine-jp"] {
        let Some(s) = session_on(disc, false, Some(empty_card())) else { continue };
        let mut s = (s, Pad::default());
        let volume = s.0.env.volume;
        let (ok, back) = (confirm(volume), cancel(volume));
        s.0.console(&format!("rule {ASKER} on"));
        to_desktop(&mut s, ok);

        // Asked as the desktop was entered, it comes with the first picture that
        // is not the opening's: someone speaks, then there is the list.
        until("no menu", &mut s, own);
        run(&mut s.0, &mut s.1, 0..260, &[]);
        shot(&mut s.0, &format!("{disc}-desk-speaks"));
        // What is said stays until it is read, though the menu has a text too.
        assert_eq!((desk(&s.0).msg.window_status, desk(&s.0).msg.mode), (2, 7), "{disc}: it is gone");
        push(&mut s, ok);
        shot(&mut s.0, &format!("{disc}-desk-first"));
        assert_eq!(desk(&s.0).own_up().map(|(m, on)| (&m.name[..], on)), Some(("first", 0)), "{disc}");
        assert!(own(&mut s.0) && said(&mut s.0).is_empty(), "{disc}");
        push(&mut s, Buttons::START);
        assert!(own(&mut s.0), "{disc}: START has gone past it");
        push(&mut s, ok);
        until("it stays", &mut s, free);
        assert_eq!(said(&mut s.0), [("first".into(), json!(true))], "{disc}");
        // A line of the same moment has waited for the opening and the menu.
        assert_eq!(desk(&s.0).notes.len(), 1, "{disc}");
        run(&mut s.0, &mut s.1, 0..260, &[]);
        assert!(desk(&s.0).notes.is_empty(), "{disc}: it stays");

        for page in ["desk", "page"] {
            if page == "page" {
                push(&mut s, Buttons::UP);
                tap(&mut s.0, &mut s.1, ok);
                until("no title page", &mut s, |s| matches!(s.stage, Stage::TopPage(_)));
                push(&mut s, back);
                push(&mut s, Buttons::NONE);
            }
            let at = format!("{disc}, {page}");
            // The START button's menu, theirs below the game's.
            push(&mut s, Buttons::START);
            assert!(listed(&mut s.0), "{at}: no list");
            push(&mut s, Buttons::UP);
            shot(&mut s.0, &format!("{disc}-{page}-last"));
            // Up over the others to the grey one, and to the first.
            for _ in 0..ROWS - 2 {
                push(&mut s, Buttons::UP);
            }
            shot(&mut s.0, &format!("{disc}-{page}-grey"));
            push(&mut s, ok);
            assert!(listed(&mut s.0) && said(&mut s.0).is_empty(), "{at}: a grey row was taken");
            push(&mut s, Buttons::UP);
            push(&mut s, ok);
            until("no second menu", &mut s, own);
            shot(&mut s.0, &format!("{disc}-{page}-second"));
            assert_eq!(said(&mut s.0), [("System".into(), json!(0))], "{at}");
            // Back is to the list, and from there out.
            push(&mut s, back);
            until("not back in the list", &mut s, listed);
            assert_eq!(said(&mut s.0), [("second".into(), json!(null))], "{at}");
            push(&mut s, Buttons::DOWN);
            push(&mut s, Buttons::DOWN);
            push(&mut s, ok);
            until("it stays", &mut s, free);
            shot(&mut s.0, &format!("{disc}-{page}-line"));
            assert_eq!(said(&mut s.0), [("System".into(), json!(2))], "{at}");
            assert!(!state(&mut s.0).rules.has_notes(), "{at}: the line waits");

            // Off, the list is the game's again.
            s.0.console(&format!("rule {ASKER} off"));
            run(&mut s.0, &mut s.1, 0..260, &[]);
            push(&mut s, Buttons::START);
            assert!(listed(&mut s.0) && menu(&mut s.0).listed().is_none(), "{at}");
            push(&mut s, back);
            until("it stays", &mut s, free);
            s.0.console(&format!("rule {ASKER} on"));
        }
    }
}

/// `mods/travel-notes`: the areas out of the START button's menu, the second
/// one crossed out.
#[test]
fn travel_notes_are_read_and_crossed_out() {
    crate::test_mods::load();
    const MOD: &str = "travel_notes";
    for disc in ["infection", "quarantine-jp"] {
        let Some(s) = session_on(disc, false, Some(empty_card())) else { continue };
        let mut s = (s, Pad::default());
        let (ok, back) = (confirm(s.0.env.volume), cancel(s.0.env.volume));
        s.0.console(&format!("rule {MOD} on"));
        to_desktop(&mut s, ok);
        run(&mut s.0, &mut s.1, 0..460, &[]);
        let note = |a, visits| json!({"area": {"server": 0, "words": [a, 24, 31], "field": 0}, "visits": visits});
        state(&mut s.0).rules.state_mut(MOD).set_saved(&json!([note(10, 3), note(11, 1), note(12, 1)]));

        push(&mut s, Buttons::START);
        assert_eq!(menu(&mut s.0).listed().map(|l| l.rows.len()), Some(1), "{disc}");
        push(&mut s, Buttons::UP);
        shot(&mut s.0, &format!("{disc}-notes-row"));
        push(&mut s, ok);
        until("no notes", &mut s, own);
        push(&mut s, Buttons::DOWN);
        shot(&mut s.0, &format!("{disc}-notes-list"));
        push(&mut s, ok);
        push(&mut s, Buttons::DOWN);
        shot(&mut s.0, &format!("{disc}-notes-out"));
        push(&mut s, ok);
        let up = |s: &Session| desk(s).own_up().map(|(m, on)| (m.name.clone(), m.rows.len(), on));
        assert_eq!(up(&s.0), Some(("notes".into(), 2, 1)), "{disc}: the list again, the cursor where it was");
        let kept: serde_json::Value = state(&mut s.0).rules.state(MOD).unwrap().saved();
        assert_eq!(kept, json!([note(10, 3), note(12, 1)]), "{disc}");
        push(&mut s, back);
        until("not back in the list", &mut s, listed);
        push(&mut s, back);
        until("it stays", &mut s, free);
    }
}
