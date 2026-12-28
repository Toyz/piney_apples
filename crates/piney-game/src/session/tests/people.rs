//! Not the game's: people of a rule's own (docs/port/people.md), met in a
//! town, a field and a dungeon by the buttons. `PINEY_SHOTS=DIR` keeps a
//! picture of each meeting.

use std::sync::Once;

use piney_fieldui::menus::own::MENUS;
use piney_input::Buttons;
use piney_rules::hook::{HookKind, MenuAnswered, Operate, Target};
use piney_rules::menu::{Menu, Row, Speech};
use piney_rules::put::{Errand, Person, Put, Spot, What};
use piney_rules::{Action, Cx, Hook, Json, Manifest, Point, Rule, State};
use piney_world::world::CharId;
use serde_json::json;

use super::no_cheese as nc;
use super::own_menus::{push, shot, up};
use super::quick_slots::{down, menus, plays, until};
use super::ride::new_game_in_field;
use super::ryu_book_covers::town;
use super::*;

const HOST: &str = "host";
const WHO: &str = "teller";
const NEAR: Spot = Spot::Ahead { by: 130, aside: 0 };

/// Puts someone before Kite; has them say their own on the first meeting, and
/// asks what they are to do on each after it.
struct Host;

static MANIFEST: Manifest = Manifest {
    id: HOST,
    name: "Host",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn, HookKind::Operate, HookKind::MenuAnswered],
    settings: &[],
};

fn person(arrives: bool) -> Person {
    let long = "A text that is a good deal longer than the three lines a window of the game has room for, \
                so that it goes on in the one that comes after it, where the rest of it is to be read.";
    let says = vec![long.to_string(), "That is all.".into()];
    Person { who: WHO.into(), name: "Rena".into(), look: 41.into(), says, arrives, ..Person::default() }
}

fn row(text: &str) -> Row {
    Row { text: text.into(), value: Json::from(&json!(text)), ..Row::default() }
}

impl Rule for Host {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let put = |arrives| Action::Put(Put { what: What::Person(person(arrives)), at: NEAR });
        let send = |errand| Action::Send { who: WHO.into(), errand };
        let met: Option<i32> = state.saved();
        match hook {
            Hook::ScreenDrawn(s) if met.is_none() && !s.menu && !s.event => {
                state.set_saved(&Some(0));
                vec![put(false)]
            }
            // A foe that comes by takes the button's target.
            Hook::ScreenDrawn(s) if s.in_battle => vec![Action::HarmFoes(9999)],
            Hook::Operate(Operate { target: Target::Person { rule, who }, menu: 0 }) => {
                assert_eq!((rule.as_str(), who.as_str()), (HOST, WHO));
                state.set_saved(&met.map(|n| n + 1));
                if met == Some(0) {
                    return Vec::new();
                }
                let speech = Speech { speaker: "Rena".into(), says: vec!["Well, #0?".into()] };
                let rows = ["Walk", "Run", "Come", "Leave"].map(row).to_vec();
                vec![Action::Menu(Menu { name: "ask".into(), rows, speech, ..Menu::default() })]
            }
            Hook::MenuAnswered(MenuAnswered { menu, value, .. }) => {
                assert_eq!(menu, "ask", "a speech alone is not answered");
                match value.as_str() {
                    Some("Walk") => vec![send(Errand::Walk(Spot::Ahead { by: 130, aside: 200 }))],
                    Some("Run") => vec![send(Errand::Run(Spot::Ahead { by: 130, aside: 200 }))],
                    Some("Come") => vec![put(true)],
                    Some("Leave") => vec![send(Errand::Leave)],
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }
}

fn host() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Host).expect("the toy rule"));
}

/// Where they stand on the map, as the rules are told, and None where nobody
/// is. How high is left out: one who comes settles on the ground.
fn at(s: &Session) -> Option<Point> {
    let people = &nc::world(s).state().rules.people;
    assert!(people.len() < 2 && people.iter().all(|p| (p.rule.as_str(), p.who.as_str()) == (HOST, WHO)));
    people.first().map(|p| Point::on(p.at.x, p.at.y))
}

/// The action button on them, and once more where a foe came by on that very
/// frame: nobody is a target while a fight is on.
pub(super) fn meet(s: &mut Session, pad: &mut Pad, disc: &str) {
    let v = volume_of(&s.env.iso);
    let fights = |s: &Session| nc::world(s).combat().battle.in_battle != 0;
    let there = |s: &Session| {
        let id = nc::world(s).command_target_id();
        id.is_some_and(|id| matches!(nc::world(s).rules_target(id), Target::Person { .. }))
    };
    until(s, pad, "they are not the target", there);
    down(s, pad, confirm(v), 1);
    if fights(s) {
        until(s, pad, "the fight goes on", |s| !fights(s) && there(s));
        down(s, pad, confirm(v), 1);
    }
    until(s, pad, disc, |s| menus(s).msg.window_status != 0);
}

/// What is said read to its end, a window after the other.
pub(super) fn read(s: &mut Session, pad: &mut Pad, disc: &str) {
    let v = volume_of(&s.env.iso);
    for _ in 0..60 {
        if menus(s).msg.window_status == 0 {
            return;
        }
        down(s, pad, confirm(v), 1);
        down(s, pad, Buttons::NONE, 15);
    }
    panic!("{disc}: they go on");
}

/// What they ask, answered by its row `n`.
fn answer(s: &mut Session, pad: &mut Pad, disc: &str, n: usize) {
    let v = volume_of(&s.env.iso);
    meet(s, pad, disc);
    read(s, pad, disc);
    until(s, pad, "no list", |s| MENUS.iter().any(|&m| up(s, m)) && menus(s).msg.window_status == 0);
    for _ in 0..n {
        push(s, pad, Buttons::DOWN);
    }
    if n == 0 {
        shot(s, &format!("{disc}-list"));
    }
    push(s, pad, confirm(v));
    until(s, pad, "the list stays", plays);
}

/// Met, sent about, called back and seen off.
fn a_meeting(s: &mut Session, disc: &str) {
    host();
    let mut pad = Pad::default();
    until(s, &mut pad, "not in play", plays);
    s.console("rule host on");
    until(s, &mut pad, "nobody came", |s| at(s).is_some());
    let first = at(s).unwrap();
    down(s, &mut pad, Buttons::NONE, 30);
    assert_eq!(at(s), Some(first), "{disc}: they do not stand");
    shot(s, &format!("{disc}-stands"));

    // Their own words, in windows of three lines, with the world going on.
    meet(s, &mut pad, disc);
    down(s, &mut pad, Buttons::NONE, 100);
    assert_eq!(menus(s).still, 0, "{disc}: the world stands still");
    shot(s, &format!("{disc}-says"));
    read(s, &mut pad, disc);
    until(s, &mut pad, "a list comes", plays);

    // On foot, running, and put there again in the place of the one before.
    for (n, most) in [(0, 200), (1, 100)] {
        answer(s, &mut pad, disc, n);
        until(s, &mut pad, "they stay", |s| at(s) != Some(first));
        down(s, &mut pad, Buttons::NONE, most);
        let there = at(s).unwrap();
        assert!((there.x - first.x).abs() + (there.y - first.y).abs() > 100, "{disc}: {first:?} {there:?}");
        down(s, &mut pad, Buttons::NONE, 10);
        assert_eq!(at(s), Some(there), "{disc}: they do not stop");
        s.console("rule host off");
        until(s, &mut pad, "they are still here", |s| at(s).is_none());
        nc::world_mut(s).state_mut().rules.state_mut(HOST).set_saved(&None::<i32>);
        s.console("rule host on");
        until(s, &mut pad, "nobody came again", |s| at(s).is_some());
        meet(s, &mut pad, disc);
        read(s, &mut pad, disc);
        until(s, &mut pad, "a list comes", plays);
    }
    answer(s, &mut pad, disc, 2);
    down(s, &mut pad, Buttons::NONE, 5);
    assert_eq!(at(s), Some(first), "{disc}");
    answer(s, &mut pad, disc, 3);
    until(s, &mut pad, "they do not leave", |s| at(s).is_none());
}

#[test]
fn someone_is_met_in_a_town() {
    for v in [Volume::Inf, Volume::MutJp, Volume::Qua] {
        let Some(mut s) = town(v) else { continue };
        a_meeting(&mut s, &format!("{}-town", v.dir()));
    }
}

#[test]
fn someone_is_met_in_a_field() {
    for disc in ["infection-jp", "mutation", "outbreak"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        a_meeting(&mut s, &format!("{disc}-field"));
    }
}

/// Someone in a dungeon's room is in its save states, in the middle of a
/// speech too, and is not there once the room has been left.
#[test]
fn someone_stays_in_their_room() {
    let iso = crate::check_image("infection");
    if !iso.exists() || !piney_data::store::has_tables(volume_of(&iso)) {
        return eprintln!("infection.iso or its tables not present; skipped");
    }
    host();
    let rooms = |s: &Session| nc::dungeon_at(s, 0).map_or(0, |d| d.floors[0].rooms.len());
    let (mut s, mut drive) = (nc::candidates(&iso, 12).into_iter())
        .find_map(|words| {
            let mut s = nc::in_dungeon(&iso, words);
            let mut drive = nc::Drive::new(&s);
            assert!(drive.until(&mut s, 900, |s| nc::dungeon_at(s, 0).is_some()), "{words:?}");
            (rooms(&s) > 1).then_some((s, drive))
        })
        .expect("a dungeon of two rooms");
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    s.console("rule host on");
    until(&mut s, &mut pad, "nobody came", |s| at(s).is_some());
    let first = at(&s);
    meet(&mut s, &mut pad, "dungeon");
    down(&mut s, &mut pad, Buttons::NONE, 30);

    let mut s = nc::through_a_state_file(&iso, s, "people");
    down(&mut s, &mut pad, Buttons::NONE, 5);
    assert_eq!((at(&s), menus(&s).msg.window_status != 0), (first, true));
    read(&mut s, &mut pad, "dungeon");
    until(&mut s, &mut pad, "a list comes", plays);

    let here = nc::dungeon_at(&s, 0).and_then(|d| d.room_at).expect("a room").1;
    let beside = (0..rooms(&s)).find(|&b| b != here).expect("another room");
    for to in [beside, here] {
        nc::go_to(&mut drive, &mut s, (0, to as i32));
        drive.wait(&mut s, 60);
        assert_eq!(at(&s), None, "they are in room {to}");
    }
}

/// The name over the game's own people is written as the disc's texts are.
#[test]
fn a_townsman_s_name_is_the_disc_s() {
    use piney_event::host::PcCommand;
    for v in [Volume::InfJp, Volume::Inf, Volume::MutJp] {
        let Some(mut s) = town(v) else { continue };
        let mut pad = Pad::default();
        let aimed = |s: &Session| nc::world(s).command_target_id().filter(|id| matches!(id, CharId::Npc(_)));
        for _ in 0..3000 {
            if aimed(&s).is_some() {
                break;
            }
            let walker = town_cast(nc::world(&s)).npcs().walkers().find(|n| n.think_type == 0 && n.core.acts.num == 3);
            if let Some([x, y, z]) = walker.map(|n| [0, 1, 2].map(|k| (f32::from_bits(n.core.ch.pos[k]) / 10.0) as i16))
            {
                let world = nc::world_mut(&mut s);
                world.pc_command(PcCommand::Put { pc: 0, x, y: y - 12, z });
                world.pc_command(PcCommand::Turn { pc: 0, dirc: -32768, chg: 0 });
            }
            down(&mut s, &mut pad, Buttons::NONE, 1);
        }
        let id = aimed(&s).expect("nobody walks by");
        down(&mut s, &mut pad, Buttons::NONE, 4);
        shot(&mut s, &format!("{}-townsman", v.dir()));
        let CharId::Npc(code) = id else { unreachable!() };
        let npc = town_cast(nc::world(&s)).npcs().get(code);
        let shown = nc::world(&s).char_info(id).expect("the townsman").name;
        let name = npc.map(|n| n.core().row.name.clone());
        assert_eq!(Some(piney_data::tables::sjis::decode(&shown)), name, "{v:?}");
    }
}

/// The scout's own word of how far it has gone.
fn gone_so_far(s: &Session) -> Option<String> {
    nc::world(s).state().rules.state("scout").and_then(State::saved)
}

fn scout(s: &Session) -> Option<Point> {
    nc::world(s).state().rules.people.iter().find(|p| p.who == "scout").map(|p| p.at)
}

/// Kite put before what stands at `to`, looking at it.
pub(super) fn step_up(s: &mut Session, pad: &mut Pad, to: Point) {
    use piney_event::host::PcCommand;
    let world = nc::world_mut(s);
    let z = (f32::from_bits(world.player().pos()[2]) / 10.0) as i16;
    let [x, y] = [to.x, to.y].map(|n| (n / 10) as i16);
    world.pc_command(PcCommand::Put { pc: 0, x, y: y - 12, z });
    world.pc_command(PcCommand::Turn { pc: 0, dirc: -32768, chg: 0 });
    down(s, pad, Buttons::NONE, 30);
}

/// The example mod `mods/scout`, played: asked in Mac Anu, followed to the
/// box in a field, and gone with what it holds in the bag.
#[test]
fn the_scout_shows_the_way() {
    use super::area15::{hold, start};
    use super::ryu_book_covers::in_town;
    use piney_battle::enemy::entry::Kind;
    use piney_data::save::bag;
    crate::test_mods::load();
    let Some(iso) = crate::testing::check_disc(Volume::Inf) else { return };
    let mut d = Iso::open(&iso).unwrap();
    let archive = Arc::new(Archive::new(d.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let mut s = start(&iso, &archive, None);
    let mut pad = Pad::default();
    s.console("rule scout on");
    hold(&mut s, 128, 128, 900, in_town);
    until(&mut s, &mut pad, "no scout in Mac Anu", |s| scout(s).is_some());
    down(&mut s, &mut pad, Buttons::NONE, 40);
    shot(&mut s, "scout-town");
    let at = scout(&s).unwrap();
    step_up(&mut s, &mut pad, at);
    meet(&mut s, &mut pad, "scout");
    read(&mut s, &mut pad, "scout");
    until(&mut s, &mut pad, "no question", |s| MENUS.iter().any(|&m| up(s, m)));
    shot(&mut s, "scout-asks");
    push(&mut s, &mut pad, confirm(Volume::Inf));
    until(&mut s, &mut pad, "no word", |s| menus(s).msg.window_status != 0);
    assert_eq!(gone_so_far(&s).as_deref(), Some("asked"));
    read(&mut s, &mut pad, "scout");
    until(&mut s, &mut pad, "the scout stays", |s| scout(s).is_none());

    let (mut s, _) = new_game_in_field("infection").expect("the disc");
    s.console("rule scout on");
    let gone = |s: &mut Session, to: &str| nc::world_mut(s).state_mut().rules.state_mut("scout").set_saved(&to);
    gone(&mut s, "asked");
    until(&mut s, &mut pad, "not in play", plays);
    until(&mut s, &mut pad, "no scout in the field", |s| scout(s).is_some());
    let at = scout(&s).unwrap();
    step_up(&mut s, &mut pad, at);
    meet(&mut s, &mut pad, "scout");
    read(&mut s, &mut pad, "scout");
    until(&mut s, &mut pad, "the scout stands", |s| scout(s) != Some(at));
    down(&mut s, &mut pad, Buttons::NONE, 60);
    shot(&mut s, "scout-runs");
    down(&mut s, &mut pad, Buttons::NONE, 100);
    let there = scout(&s).unwrap();
    let c = nc::world(&s).combat();
    let off = |p: Point| (p.x - there.x).abs() + (p.y - there.y).abs();
    let place = |who: usize| c.scene.chars[who].pos.map(|v| f32::from_bits(v) as i32);
    let boxes = c.ctrl.list(Kind::Gimmick).into_iter().map(place).map(|[x, y, ..]| Point::on(x, y));
    let chest = boxes.min_by_key(|&p| off(p)).expect("a box");
    assert!(off(chest) < 400, "{chest:?}, the scout at {there:?}");
    step_up(&mut s, &mut pad, chest);
    shot(&mut s, "scout-chest");
    let had = |s: &Session| bag::get_item_num(&nc::world(s).state().save, 0, 10, 5);
    let before = had(&s);
    for _ in 0..40 {
        if gone_so_far(&s).as_deref() == Some("done") {
            break;
        }
        push(&mut s, &mut pad, confirm(Volume::Inf));
    }
    assert_eq!((gone_so_far(&s).as_deref(), had(&s)), (Some("done"), before + 1));
    for _ in 0..40 {
        push(&mut s, &mut pad, confirm(Volume::Inf));
        if scout(&s).is_none() {
            break;
        }
    }
    until(&mut s, &mut pad, "the scout is still here", |s| scout(s).is_none() && plays(s));
}
