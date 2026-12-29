//! Not the game's: the pad's buttons shown as a rule has them
//! (docs/port/buttons.md), in the texts and in the windows. `PINEY_SHOTS=DIR`
//! keeps pictures.

use std::sync::Once;

use piney_input::Buttons;
use piney_render::Cmd;
use piney_rules::hook::{Button, HookKind};
use piney_rules::sign::{Hands, Shown, Used};
use piney_rules::{Action, Cx, Hook, Manifest, Rule, State};

use super::no_cheese as nc;
use super::own_menus::shot;
use super::quick_slots::{down, menus, plays, until};
use super::revive::field_with_mia_and_elk;
use super::ride::new_game_in_field;
use super::town06::area_mut;
use super::*;

const LABELS: &str = "labels";
/// The page of a character's equipment and numbers, with the help that says
/// "△ button" and both of the shoulder buttons.
const STATUS: i16 = 8;

/// The keys while the keyboard is played with, but one button that has a word
/// whatever is.
struct Labels;

static MANIFEST: Manifest = Manifest {
    id: LABELS,
    name: "Labels",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::Draw],
    settings: &[],
};

impl Rule for Labels {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, _: &Hook, _: &mut State) -> Vec<Action> {
        let key = Shown { key: true, with: Some(Used::Keyboard), ..Shown::default() };
        let act = Shown { text: Some("Act".into()), ..Shown::default() };
        let all =
            Button::ALL.map(|b| Action::ShowButton(b, if b == Button::Square { act.clone() } else { key.clone() }));
        all.into()
    }
}

fn hands(used: Used) -> Hands {
    let keys = ["Q", "W", "1", "2", "S", "X", "Enter", "A"].map(|k| Some(k.to_string()));
    Hands { used, keys }
}

/// What the page says of `button`.
fn told(s: &Session, button: Button) -> Option<Vec<u8>> {
    nc::world(s).state().signs.get(button).map(|sign| sign.text.clone())
}

/// The dark faces of caps in the next frame.
fn caps(s: &mut Session) -> usize {
    let f = s.step(&Pad::default());
    let face = |c: &&Cmd| matches!(c, Cmd::Prim(p) if p.verts.len() == 4 && p.verts[0].rgba.0[..3] == [28, 30, 44]);
    f.cmds.iter().filter(face).count()
}

fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Labels).expect("the toy rule"));
}

/// The status page of one of three has the shoulder buttons too.
#[test]
fn a_page_s_buttons_are_caps() {
    register();
    let Some(mut s) = field_with_mia_and_elk() else { return };
    let mut pad = Pad::default();
    s.set_hands(&hands(Used::Keyboard));
    area_mut(&mut s).ui_mut().open_menu(STATUS);
    area_mut(&mut s).world_mut().wait_for_menu();
    until(&mut s, &mut pad, "no page", |s| menus(s).menu == STATUS && menus(s).menu_status == 2);
    down(&mut s, &mut pad, Buttons::NONE, 40);
    assert_eq!(caps(&mut s), 0);
    s.console("rule labels on");
    down(&mut s, &mut pad, Buttons::NONE, 2);
    assert_eq!(caps(&mut s), 3);
    shot(&mut s, "party-signs-keys");
    s.set_hands(&hands(Used::Pad));
    down(&mut s, &mut pad, Buttons::NONE, 1);
    assert_eq!(caps(&mut s), 1);
}

#[test]
fn buttons_are_shown_as_a_rule_has_them() {
    register();
    for disc in ["infection", "infection-jp", "outbreak", "quarantine-jp"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        let v = volume_of(&s.env.iso);
        let words = |t: &str| Some(piney_desktop::draw::kanji::written::own_line(v, t));
        let mut pad = Pad::default();
        s.set_hands(&hands(Used::Keyboard));
        until(&mut s, &mut pad, "not in play", plays);
        area_mut(&mut s).ui_mut().open_menu(STATUS);
        area_mut(&mut s).world_mut().wait_for_menu();
        until(&mut s, &mut pad, "no page", |s| menus(s).menu == STATUS && menus(s).menu_status == 2);
        down(&mut s, &mut pad, Buttons::NONE, 40);
        assert!(Button::ALL.iter().all(|&b| told(&s, b).is_none()), "{disc}: the game's own");
        shot(&mut s, &format!("{disc}-signs-game"));

        s.console("rule labels on");
        down(&mut s, &mut pad, Buttons::NONE, 2);
        assert_eq!(
            [Button::Triangle, Button::Cross, Button::Square].map(|b| told(&s, b)),
            ["S", "Enter", "Act"].map(words)
        );
        shot(&mut s, &format!("{disc}-signs-keys"));
        s.set_hands(&hands(Used::Pad));
        down(&mut s, &mut pad, Buttons::NONE, 1);
        assert_eq!(
            [Button::Triangle, Button::Square].map(|b| told(&s, b)),
            [None, words("Act")],
            "{disc}: a pad again"
        );

        // A save state has what the rule asked, and nothing of the player's
        // keys; the session restored has the rule off.
        s.set_hands(&hands(Used::Keyboard));
        let mut s = nc::through_a_state_file(&s.env.iso.clone(), s, &format!("signs-{disc}"));
        assert!(nc::world(&s).state().rules.sign(Button::L1, &hands(Used::Keyboard)).is_some(), "{disc}");
        assert_eq!(told(&s, Button::Triangle), None, "{disc}");
        down(&mut s, &mut pad, Buttons::NONE, 2);
        assert!(nc::world(&s).state().rules.sign(Button::Square, &hands(Used::Pad)).is_none(), "{disc}: off");
    }
}
