//! Not the game's: foes of a rule's own (docs/port/foes.md): another name,
//! size, colour and other numbers, put in a field, out of a portal and as one
//! of the game's comes; known by name as they fall or are drained; and what one
//! leaves behind. `PINEY_SHOTS=DIR` keeps a picture.

use std::sync::Once;

use piney_battle::chara::Char;
use piney_battle::enemy::entry::Kind as List;
use piney_battle::enemy::own::Own;
use piney_rules::hook::{Foe, FoeDrained, FoeFelled, FoeMet, HookKind};
use piney_rules::put::{Monster, Powers, Put, Spot, Tint, Traits, What};
use piney_rules::{Action, Cx, Hook, Manifest, Rule, State};

use super::no_cheese as nc;
use super::own_menus::shot;
use super::quick_slots::{down, plays, until};
use super::ride::new_game_in_field;
use super::*;

const HUNT: &str = "hunt";
/// A Goblin, on every disc.
const GOBLIN: i32 = 130;
const PRIZE: [i32; 2] = [10, 5];
const RED: [u8; 3] = [224, 32, 16];

/// The old one stands before the player, two come out of a portal, and any
/// Goblin that comes nameless is given a name. A prize lies where the old one
/// fell.
struct Hunt;

static MANIFEST: Manifest = Manifest {
    id: HUNT,
    name: "Hunt",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn, HookKind::FoeMet, HookKind::FoeFelled, HookKind::FoeDrained],
    settings: &[],
};

fn old() -> Monster {
    let own = Traits {
        who: "old".into(),
        name: Some("Old Goblin".into()),
        size: Some(200),
        tint: Some(Tint { colour: RED, depth: 50 }),
        level: Some(12),
        hp: Some(900),
        physical: Powers { attack: Some(77), ..Powers::default() },
        gives: vec![PRIZE],
        ..Traits::default()
    };
    Monster { row: GOBLIN, own }
}

impl Rule for Hunt {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let mut told: Option<Vec<(String, Foe)>> = state.saved();
        let put = |what, at| Action::Put(Put { what, at });
        let ahead = |by, aside| Spot::Ahead { by, aside };
        let (word, foe, actions) = match hook {
            Hook::ScreenDrawn(s) if told.is_none() && !s.menu && !s.event => {
                state.set_saved(&Vec::<(String, Foe)>::new());
                let own = Traits { who: "young".into(), size: Some(50), ..Traits::default() };
                let two = vec![Monster { row: GOBLIN, own }, GOBLIN.into()];
                return vec![
                    Action::Unharmed { member: 0, on: true },
                    put(What::Foe(old()), ahead(600, 0)),
                    put(What::Portal(Some(two)), ahead(700, -500)),
                ];
            }
            Hook::FoeMet(FoeMet { foe, .. }) if foe.row == GOBLIN => {
                let made = Traits { name: Some("Thief".into()), who: "thief".into(), ..Traits::default() };
                ("met", foe, if foe.who.is_none() { vec![Action::Make(made)] } else { Vec::new() })
            }
            Hook::FoeFelled(FoeFelled { foe, .. }) if foe.who.as_deref() == Some("old") => {
                let chest = What::Chest { item: Some(PRIZE), trapped: false };
                ("felled", foe, vec![put(chest, Spot::At(foe.pos.expect("a place")))])
            }
            Hook::FoeDrained(FoeDrained { foe, .. }) => ("drained", foe, Vec::new()),
            _ => return Vec::new(),
        };
        told.get_or_insert_default().push((word.into(), foe.clone()));
        state.set_saved(&told);
        actions
    }
}

fn told(s: &Session) -> Vec<(String, Foe)> {
    nc::world(s).state().rules.state(HUNT).and_then(State::saved).unwrap_or_default()
}

/// The foe the rule calls `who`: its place in the scene and itself.
fn foe<'s>(s: &'s Session, who: &str) -> Option<(usize, &'s Char, &'s Own)> {
    let c = nc::world(s).combat();
    c.ctrl.list(List::Enemy).into_iter().find_map(|i| {
        let ch = &c.scene.chars[i];
        let own = ch.foe_state()?.own.as_deref().filter(|o| o.rule == HUNT && o.who == who)?;
        Some((i, ch, own))
    })
}

fn size(ch: &Char) -> [f32; 2] {
    [ch.base().height, ch.base().width].map(f32::from_bits)
}

fn a_hunt(s: Session, disc: &str) {
    let mut s = s;
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    s.console("rule hunt on");
    until(&mut s, &mut pad, "no old goblin", |s| foe(s, "old").is_some());
    down(&mut s, &mut pad, Buttons::NONE, 20);
    until(&mut s, &mut pad, "nothing out of the portal", |s| foe(s, "young").is_some() && foe(s, "thief").is_some());

    // Each is what the rule has made of the one row.
    let t = &nc::world(&s).combat().data.t;
    let row = t.enemies[GOBLIN as usize].param.clone();
    let [h, w] = [row.base.height, row.base.width].map(f32::from_bits);
    let name = |ch: &Char| String::from_utf8(ch.shown_name()).unwrap_or_default();
    let (i, ch, own) = foe(&s, "old").unwrap();
    assert_eq!((name(ch).as_str(), size(ch), ch.level()), ("Old Goblin", [2.0 * h, 2.0 * w], 12), "{disc}");
    assert_eq!((ch.max_hp, ch.real()[0], own.tint.map(|t| t.colour)), (900, 77, Some(0x0010_20e0)), "{disc}");
    assert_eq!(ch.foe_state().unwrap().row.item, [PRIZE[0] << 16 | PRIZE[1]; 3], "{disc}");
    let actor = &nc::world(&s).combat().cast.actors[&i];
    let along = actor.matrix.expect("drawn")[0].map(f32::from_bits);
    let long = along[..3].iter().map(|x| x * x).sum::<f32>().sqrt();
    assert!((long - 2.0).abs() < 1e-3, "{disc}: {along:?}");
    let (_, young, _) = foe(&s, "young").unwrap();
    assert_eq!(
        (size(young), young.max_hp, name(young)),
        ([h / 2.0, w / 2.0], row.max_hp, name(&Char::foe(row.clone())))
    );
    let (_, thief, _) = foe(&s, "thief").unwrap();
    assert_eq!((name(thief).as_str(), size(thief), thief.max_hp), ("Thief", [h, w], row.max_hp), "{disc}");
    shot(&mut s, &format!("{disc}-foes"));

    // The game's own Goblins of the field have been told of too, and all
    // those put there with their names.
    let met = told(&s).into_iter().filter(|(word, _)| word == "met").map(|(_, f)| f.who).collect::<Vec<_>>();
    for who in [Some("old"), Some("young"), None] {
        assert!(met.iter().any(|m| m.as_deref() == who), "{disc}: {met:?}");
    }

    // A save state has them as they are.
    let iso = s.env.iso.clone();
    let mut s = nc::through_a_state_file(&iso, s, &format!("own-foes-{disc}"));
    s.console("rule hunt on");
    let (i, ch, _) = foe(&s, "old").expect("still there");
    assert_eq!((name(ch).as_str(), size(ch)), ("Old Goblin", [2.0 * h, 2.0 * w]), "{disc}");

    // Drained, the young one is another, and the rule still knows it.
    let kite = nc::world(&s).combat().who(0).expect("Kite");
    let (y, ..) = foe(&s, "young").unwrap();
    nc::world_mut(&mut s).entry_affect(y, Some(kite), 13, [0, 0, 0]);
    until(&mut s, &mut pad, "not drained", |s| foe(s, "young").is_some_and(|(i, ..)| i != y));
    let (_, young, _) = foe(&s, "young").unwrap();
    assert!(size(young) != [h / 2.0, w / 2.0] && young.id() != GOBLIN as i16 || volume_of(&iso).early(), "{disc}");

    // The old one falls, is told of with its name and place, and the prize is
    // there.
    let at = nc::world(&s).combat().scene.chars[i].pos;
    let boxes = nc::world(&s).combat().ctrl.list(List::Gimmick).len();
    nc::world_mut(&mut s).entry_affect(i, Some(kite), 1, [9999, 0, 0]);
    until(&mut s, &mut pad, "it does not fall", |s| told(s).iter().any(|(word, _)| word == "felled"));
    let (_, fell) = told(&s).into_iter().find(|(word, _)| word == "felled").unwrap();
    assert_eq!((fell.row, fell.rule.as_deref(), fell.boss), (GOBLIN, Some(HUNT), false), "{disc}");
    let [x, y] = [0, 1].map(|k| f32::from_bits(at[k]));
    let pos = fell.pos.unwrap();
    assert!((pos.x as f32 - x).abs() < 400.0 && (pos.y as f32 - y).abs() < 400.0, "{disc}: {pos:?} {x} {y}");
    down(&mut s, &mut pad, Buttons::NONE, 5);
    let c = nc::world(&s).combat();
    let all = c.ctrl.list(List::Gimmick);
    assert_eq!(all.len(), boxes + 1, "{disc}");
    let prize = c.ctrl.entry_obj(*all.last().unwrap()).unwrap();
    assert_eq!(prize.ent.param[1], PRIZE[0] << 16 | PRIZE[1], "{disc}");
}

#[test]
fn a_foe_of_a_rules_own() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Hunt).expect("the toy rule"));
    for disc in ["infection", "quarantine", "infection-jp", "outbreak-jp"] {
        let Some((s, _)) = new_game_in_field(disc) else { continue };
        a_hunt(s, disc);
    }
}
