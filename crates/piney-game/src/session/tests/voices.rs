//! Not the game's: what people say, as rules are told of it and as the sound
//! is asked for a mod's recording of it (docs/port/voices.md): a
//! shopkeeper's greeting, a passer-by's talk and the party's balloons, each
//! under a name the list of lines has; not where the game has a voice.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Once;

use piney_event::host::PcCommand;
use piney_rules::hook::LineSaid;
use piney_rules::sound::{REACH, Sound, Source};
use piney_rules::{Action, Cx, Hook, HookKind, Manifest, Rule, State};
use piney_sound::brought::{Order, Voice};
use piney_world::world::CharId;

use super::no_cheese as nc;
use super::party_call::{mac_anu_with, party_call};
use super::ride::raw;
use super::*;
use crate::extra::lines;

const EAR: &str = "ear";
/// `charTbl` row 15, a member on every disc.
const BLACK_ROSE: i32 = 15;

thread_local! {
    static HEARD: RefCell<Vec<LineSaid>> = const { RefCell::new(Vec::new()) };
}

/// Keeps what is said, and has a chime for what a member says in the window.
struct Ear;

static MANIFEST: Manifest = Manifest {
    id: EAR,
    name: "Ear",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::LineSaid],
    settings: &[],
};

impl Rule for Ear {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, _: &mut State) -> Vec<Action> {
        let Hook::LineSaid(line) = hook else { return Vec::new() };
        HEARD.with_borrow_mut(|h| h.push(line.clone()));
        let chime = Sound {
            what: Source::Own("chime".into()),
            volume: 100,
            from: None,
            reach: REACH,
            loops: false,
            voice: true,
        };
        if line.voiced && !line.balloon { vec![Action::PlaySound(chime)] } else { Vec::new() }
    }
}

/// `buttons` for a frame, then `n` at rest: what is said over them, and what
/// of it the sound is asked for.
fn over(s: &mut Session, pad: &mut Pad, buttons: Buttons, n: u32) -> (Vec<LineSaid>, Vec<Order>) {
    let mut orders = Vec::new();
    for k in 0..=n {
        pad.read(&raw(if k == 0 { buttons } else { Buttons::NONE }, 128));
        s.step(pad);
        orders.extend(s.take_events().into_iter().filter_map(|e| match e {
            Event::Brought(order @ Order::Voice { .. }) => Some(order),
            _ => None,
        }));
    }
    (HEARD.take(), orders)
}

/// The sums of a line's order: in the window, or from somewhere.
fn sums(order: &Order) -> ([u32; 2], bool) {
    match order {
        Order::Voice { what: Voice::Line(sums), window, .. } => (*sums, *window),
        _ => panic!("{order:?}"),
    }
}

/// Kite before `who` until the action button speaks to them; asked again each
/// frame, for they may walk on.
fn face(s: &mut Session, pad: &mut Pad, disc: &str, who: impl Fn(&World) -> Option<CharId>) {
    for _ in 0..3000 {
        let to = who(nc::world(s));
        if to.is_some() && nc::world(s).command_target_id() == to {
            HEARD.take();
            return;
        }
        if let Some((pos, _)) = to.and_then(|id| nc::world(s).char_place(id)) {
            let [x, y, z] = [0, 1, 2].map(|k| (f32::from_bits(pos[k]) / 10.0) as i16);
            let world = nc::world_mut(s);
            world.pc_command(PcCommand::Put { pc: 0, x, y: y - 12, z });
            world.pc_command(PcCommand::Turn { pc: 0, dirc: -32768, chg: 0 });
        }
        over(s, pad, Buttons::NONE, 0);
    }
    let w = nc::world(s);
    panic!("{disc}: {:?} is not aimed at but {:?}", who(w), w.command_target_id());
}

/// Mac Anu on `disc` with BlackRose, the rule on, and the list of the disc's
/// lines by their sums.
fn mac_anu(disc: &str) -> Option<(Session, Pad, HashMap<u32, lines::Line>)> {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Ear).unwrap());
    let mut s = mac_anu_with(disc, &[BLACK_ROSE])?;
    s.console("rule ear on");
    let events = piney_event::official::read_events(&mut Iso::open(&s.env.iso).unwrap()).unwrap();
    let lines = lines::of(volume_of(&s.env.iso), &events, true).unwrap();
    Some((s, Pad::default(), lines.into_iter().map(|l| (l.sum(), l)).collect()))
}

/// The menu that is up, -1 for none.
fn menu(s: &Session) -> i32 {
    match &s.stage {
        Stage::Area(w) => w.ui().menu_type(),
        _ => panic!("left the town: {}", Mode::title(s)),
    }
}

fn the_townspeople(disc: &str) {
    const WEAPONS: u32 = 0x100;
    const TALK: i32 = 47;
    let Some((mut s, mut pad, list)) = mac_anu(disc) else { return };
    let ok = confirm(volume_of(&s.env.iso));

    // The shopkeeper has no voice: a mod's recording is asked for, by the
    // names the list has for it.
    let keeper = |w: &World| {
        let m = town_cast(w).npcs().merchants().find(|m| m.core.row.flags & WEAPONS != 0)?;
        Some(CharId::Npc(m.core.code()))
    };
    face(&mut s, &mut pad, disc, keeper);
    let (said, orders) = over(&mut s, &mut pad, ok, 40);
    let greeting = said.iter().find(|l| !l.balloon).unwrap_or_else(|| panic!("{disc}: {said:?}"));
    let ([own, whoever], _) = orders.iter().map(sums).find(|(_, window)| *window).expect("nothing asked for");
    assert_eq!((format!("{own:08x}"), greeting.voiced), (greeting.line.clone(), false), "{disc}");
    assert_eq!(whoever, piney_data::words::line_sum(None, &greeting.text), "{disc}");
    let listed = list.get(&own).unwrap_or_else(|| panic!("{disc}: {greeting:?} is not in the list"));
    assert_eq!((&listed.speaker, &listed.text, listed.voiced), (&greeting.speaker, &greeting.text, false), "{disc}");
    assert!(greeting.speaker.is_some(), "{disc}");
    let cancel = Buttons(nc::world(&s).state().cancel());
    for _ in 0..4 {
        over(&mut s, &mut pad, cancel, 30);
    }
    assert_eq!(menu(&s), -1, "{disc}: still in the shop");

    // Whoever walks by, spoken to and asked to talk: the one Kite has before
    // him, where that is another than the one he was put before.
    let walker = |w: &World| {
        let by = town_cast(w).npcs().walkers().filter(|n| n.think_type == 0 && n.core.entry.disp_sw);
        let ids: Vec<_> = by.map(|n| CharId::Npc(n.core.code())).collect();
        let aimed = w.command_target_id().filter(|id| ids.contains(id));
        aimed.or_else(|| ids.first().copied())
    };
    face(&mut s, &mut pad, disc, walker);
    let mut names = Vec::new();
    for _ in 0..2 {
        let (said, orders) = over(&mut s, &mut pad, ok, 60);
        let window = orders.iter().map(sums).filter(|(_, window)| *window);
        for (line, ([own, _], _)) in said.iter().filter(|l| !l.balloon).zip(window) {
            assert!(!line.voiced && list.contains_key(&own), "{disc}: {line:?} is not in the list");
            names.push(line.speaker.clone());
        }
    }
    assert_eq!((menu(&s), names.len()), (TALK, 2), "{disc}: {names:?}");
    assert!(names[0].is_some() && names[0] == names[1], "{disc}: {names:?}");
}

/// A shopkeeper and a passer-by, on American discs and on Japan's first.
#[test]
fn townspeople_ask_for_their_voices() {
    ["infection", "quarantine", "infection-jp"].into_iter().for_each(the_townspeople);
}

fn the_party(disc: &str) {
    let Some((mut s, mut pad, list)) = mac_anu(disc) else { return };
    HEARD.take();
    let call = party_call(&mut s, 0, |_, _, _| {});
    let asked: Vec<_> = call
        .events
        .iter()
        .filter_map(|e| match e {
            Event::Brought(order @ Order::Voice { .. }) => Some(sums(order)),
            _ => None,
        })
        .collect();
    let said = HEARD.take();
    assert!(said.iter().all(|l| l.balloon && !l.voiced), "{disc}: {said:?}");
    assert_eq!(
        asked.iter().map(|([own, _], _)| format!("{own:08x}")).collect::<Vec<_>>(),
        said.iter().map(|l| l.line.clone()).collect::<Vec<_>>(),
        "{disc}"
    );
    assert!(asked.iter().all(|(_, window)| !window), "{disc}");
    let hers = asked.iter().filter_map(|([own, _], _)| list.get(own)).find(|l| l.place.starts_with("party_chat."));
    assert!(hers.is_some_and(|l| l.speaker.is_some()), "{disc}: {said:?}");

    let ok = confirm(volume_of(&s.env.iso));
    face(&mut s, &mut pad, disc, |_| Some(CharId::Member(BLACK_ROSE)));
    let (said, orders) = over(&mut s, &mut pad, ok, 40);
    let line = said.iter().find(|l| !l.balloon).unwrap_or_else(|| panic!("{disc}: {said:?}"));
    assert!(line.voiced && line.speaker == hers.unwrap().speaker, "{disc}: {line:?}");
    let chime = Order::Voice { what: Voice::Named("chime".into()), sides: [256; 2], window: true };
    assert_eq!(
        orders.iter().filter(|o| matches!(o, Order::Voice { window: true, .. })).collect::<Vec<_>>(),
        [&chime],
        "{disc}"
    );
}

/// Called together, BlackRose answers in a balloon, which has no voice, by the
/// line her table has. Spoken to she has the game's, and a rule's beside it.
#[test]
fn the_party_has_voices_in_the_window_alone() {
    ["infection", "quarantine-jp"].into_iter().for_each(the_party);
}
