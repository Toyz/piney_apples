//! Not the game's: the rule hooks in the session (docs/port/rules.md). A
//! toy rule that takes every box away as a dungeon is set up shows a
//! rule's actions applied and its state going where the game's goes (a
//! save, a state file, the rewind, a pad log replayed); so does the same
//! rule as a mod, in each language. With no rule on the dungeon walk is
//! main's. The Old Worlds mail on each volume's new
//! game, carried Infection to Quarantine, and from 0.1.13's slot 511.

use std::path::Path;
use std::sync::Once;

use piney_battle::enemy::entry::Kind;
use piney_data::save::{MAIL_SLOTS, SaveData, offset};
use piney_data::volume::Volume;
use piney_rules::bundled::{dungeons_remember, old_worlds};
use piney_rules::hook::{DungeonKey, Hook, HookKind, MailSent, Object};
use piney_rules::mail::PORT_SLOTS;
use piney_rules::{Action, State};
use piney_rules::{Config, Cx, Manifest, Rule};

use super::convert::{convert_chosen, convert_list};
use super::no_cheese::{self as nc, Drive, Setup, Visit};
use super::*;
use crate::test_mods;

const NO_BOXES: &str = "no_boxes";

static MANIFEST: Manifest = Manifest {
    id: NO_BOXES,
    name: "No boxes",
    about: "a test's: every box of a dungeon goes as the dungeon is set up",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::DungeonEntered],
    settings: &[],
};

/// The toy rule: each fresh entry counted in its saved state, and every
/// box the setters placed removed.
struct NoBoxes;

impl Rule for NoBoxes {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let Hook::DungeonEntered(e) = hook else { return Vec::new() };
        let Some(fresh) = &e.fresh else { return Vec::new() };
        state.set_saved(&(state.saved::<u32>() + 1));
        let boxes = fresh.placed.iter().filter(|p| p.thing.object == Object::Gimmick && p.thing.row == 0);
        boxes.map(|p| Action::Remove(p.handle)).collect()
    }
}

/// The toy rule in the registry (once for every test of the run).
fn no_boxes() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&NoBoxes).expect("the toy rule"));
}

/// The boxes on the entry control's lists.
fn boxes(s: &Session) -> usize {
    nc::things(s).iter().filter(|t| t.kind == Kind::Gimmick && t.id == 0).count()
}

/// How many fresh entries the toy rule `id` counted in `state`.
fn entries(id: &str, state: &piney_desktop::SaveState) -> u32 {
    state.rules.state(id).map(|r| r.saved::<u32>()).unwrap_or_default()
}

/// A new game in the dungeon of `words` with the toy rule `id` on, or
/// none, played until the dungeon has run 30 frames.
fn entered(iso: &Path, words: [i32; 3], id: Option<&str>) -> Session {
    let mut s = nc::in_dungeon(iso, words);
    if let Some(id) = id {
        s.console(&Config::line(id, true));
    }
    let mut drive = Drive::new(&s);
    assert!(drive.until(&mut s, 900, |s| nc::dungeon_at(s, 30).is_some()), "{words:?}: the dungeon");
    s
}

/// Infection with its tables, else None (the test skipped).
fn infection() -> Option<std::path::PathBuf> {
    let iso = crate::check_image("infection");
    if !iso.exists() || !piney_data::store::has_tables(Volume::Inf) {
        eprintln!("infection.iso or its tables not present; skipped");
        return None;
    }
    Some(iso)
}

/// The toy rule `id` on: the dungeon set up without its boxes (off, the
/// same area has them), the entry counted. The count and the dungeon as
/// the rule left it come through a save and a load, a state file and the
/// rewind. The dungeon's words, and what was placed there with it on.
fn goes_with_the_game(id: &str) -> Option<([i32; 3], Vec<nc::Thing>)> {
    let iso = infection()?;
    let words = nc::candidates(&iso, 8)
        .into_iter()
        .find(|&w| boxes(&entered(&iso, w, None)) > 0)
        .expect("an area whose dungeon has a box");
    let off = entered(&iso, words, None);
    assert!(boxes(&off) > 0 && entries(id, nc::world(&off).state()) == 0, "off: the boxes made");
    let on = entered(&iso, words, Some(id));
    let placed = nc::things(&on);
    assert_eq!(boxes(&on), 0, "on: a box made");
    assert_eq!(entries(id, nc::world(&on).state()), 1, "on: the entry counted");

    let dir = nc::card_dir(id);
    let got = nc::saved_and_loaded(&iso, &dir, nc::world(&on).state());
    assert_eq!(entries(id, &got), 1, "the count through a save and a load");
    let _ = std::fs::remove_dir_all(&dir);

    let mut s = nc::through_a_state_file(&iso, on, id);
    s.console(&Config::line(id, true));
    assert_eq!((boxes(&s), entries(id, nc::world(&s).state())), (0, 1), "through a state file");
    let s = nc::through_the_rewind(&iso, s);
    assert_eq!((boxes(&s), entries(id, nc::world(&s).state())), (0, 1), "through the rewind");
    Some((words, placed))
}

#[test]
fn a_rule_s_actions_apply_and_its_state_goes_with_the_game() {
    no_boxes();
    goes_with_the_game(NO_BOXES);
}

/// The same rule as a mod leaves the dungeon as the one in Rust does.
fn a_mod_plays_as_the_rule_does(id: &str) {
    no_boxes();
    test_mods::load();
    let Some((words, placed)) = goes_with_the_game(id) else { return };
    let rust = entered(&crate::check_image("infection"), words, Some(NO_BOXES));
    assert_eq!(placed, nc::things(&rust), "{id}: what stands in the dungeon");
}

#[test]
fn a_mod_in_lua_plays_as_the_rule_does() {
    a_mod_plays_as_the_rule_does(test_mods::NO_BOXES[0]);
}

#[test]
fn a_mod_in_rhai_plays_as_the_rule_does() {
    a_mod_plays_as_the_rule_does(test_mods::NO_BOXES[1]);
}

/// A mod that answers every hook with nonsense: the game plays on. The
/// breakables of one room after another take each row of the gimmick table
/// in turn, and some before and past it.
#[test]
fn a_wild_mod_does_no_harm() {
    test_mods::load();
    let Some(iso) = infection() else { return };
    let rows = piney_data::tables::battle::of(Volume::Inf).gimmicks.len() as i32;
    let mut row = -4;
    for words in nc::candidates(&iso, 8) {
        let mut s = nc::in_dungeon(&iso, words);
        s.console(&Config::line(test_mods::WILD, true));
        s.console("god");
        let mut drive = Drive::new(&s);
        assert!(drive.until(&mut s, 900, |s| nc::dungeon_at(s, 30).is_some()), "{words:?}: the dungeon");
        let count = nc::dungeon_at(&s, 30).expect("in it").floors[0].rooms.len() as i32;
        // Through the floor, then on round its rooms that have breakables.
        let mut rooms: Vec<i32> = (1..count).collect();
        while rooms.len() > 1 && row <= rows {
            rooms.retain(|&room| {
                s.console(&format!("rule {} row {row}", test_mods::WILD));
                nc::go_to(&mut drive, &mut s, (0, room));
                let state = nc::world(&s).state().rules.state(test_mods::WILD).expect("told");
                let breakables = state.saved::<i32>();
                row += breakables;
                breakables > 0
            });
        }
        eprintln!(
            "{words:?}: {count} rooms, {} with breakables, up to row {row}, {} frames",
            rooms.len(),
            drive.frames
        );
        if row > rows {
            return;
        }
    }
    panic!("only up to row {row} of {rows}");
}

/// A pad log of the toy rule switched on (the line the window writes) and
/// the dungeon entered, replayed on a new session: frame for frame the
/// same, the dungeon without its boxes and the entry counted.
#[test]
fn a_rule_s_switch_replays_from_a_pad_log() {
    use crate::extra::padlog::{self, Record, Step};
    use crate::extra::states::tests as st;
    no_boxes();
    let Some(iso) = infection() else { return };
    let words = nc::candidates(&iso, 1)[0];
    let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    let log = st::state_dir().join(format!("rules-{}.log", std::process::id()));
    let mut record = Record::new(None);
    record.start(&log, "rule replay test").unwrap();
    let mut run = st::Run::new(Box::new(nc::in_dungeon(&iso, words)), None);
    let line = Config::line(NO_BOXES, true);
    record.console(&line);
    run.mode.console(&line);
    let mut prints = Vec::new();
    for f in 0..600 {
        record.pad(&still, || format!("{f} | {} |", crate::pad_bytes(&still)));
        prints.push(run.frame(&still).0);
    }
    record.stop();
    let mut again = st::Run::new(Box::new(nc::in_dungeon(&iso, words)), None);
    let mut replayed = Vec::new();
    for step in padlog::read(log.to_str().unwrap()).unwrap() {
        match step {
            Step::Console(l) => {
                again.mode.console(&l);
            }
            Step::Pad(raw) => replayed.push(again.frame(&raw).0),
        }
    }
    let _ = std::fs::remove_file(&log);
    assert_eq!(replayed, prints, "the replay is the run");
    let s = again.mode.session().expect("a session");
    assert!(nc::dungeon_at(s, 30).is_some(), "not in the dungeon: {}", Mode::title(s));
    assert_eq!((boxes(s), entries(NO_BOXES, nc::world(s).state())), (0, 1), "the replay's dungeon");
}

/// No rule on, the no-cheese walk on every disc here is main's: on
/// Infection (where the walk meets no port mail) the fixture main made
/// before the rules existed; on the later volumes the walk as the
/// fixtures have it (Old Worlds on), the port's mail slots left out of the
/// save's hash, Helba's mail being the only difference.
#[test]
fn no_rule_on_plays_as_main() {
    for disc in piney_data::volume::Volume::PLAYED.map(piney_data::volume::Volume::dir) {
        let iso = crate::check_image(disc);
        if !iso.exists() {
            eprintln!("{disc}.iso not present; skipped");
            continue;
        }
        let off = Setup { rules: Config::none_on(), blind: disc != "infection" };
        let lines = |s: &mut Session| {
            for r in piney_rules::all() {
                s.console(&Config::line(r.manifest().id, false));
            }
        };
        let (words, _, _, prints) = nc::walk_set(&iso, Visit::Plain, &off, lines, |s| s).expect("a walk");
        if disc == "infection" {
            let text = format!("words {} {} {}\n{}\n", words[0], words[1], words[2], prints.join("\n"));
            let want = std::fs::read_to_string(nc::fixture(disc)).unwrap();
            let first = text.lines().zip(want.lines()).position(|(a, b)| a != b);
            assert_eq!(first, None, "{disc}: the run left main's at line {first:?}");
            assert_eq!(text.lines().count(), want.lines().count(), "{disc}: the run's length");
            continue;
        }
        let main = Setup { rules: Config::default(), blind: true };
        let (main_words, _, _, main_prints) =
            nc::walk_set(&iso, Visit::Plain, &main, |s| nc::set_mode(s, false), |s| s).expect("a walk");
        assert_eq!(words, main_words, "{disc}: the area");
        let first = prints.iter().zip(&main_prints).position(|(a, b)| a != b);
        assert_eq!(first, None, "{disc}: no rule on left the fixtures' walk at hundred {first:?}");
        assert_eq!(prints.len(), main_prints.len(), "{disc}: the run's length");
    }
}

/// The port's slots the save uses.
fn port_used(save: &SaveData) -> Vec<u16> {
    PORT_SLOTS.filter(|&n| piney_rules::mail::used(save, n)).collect()
}

/// The order list up to its first empty place.
fn order(save: &SaveData) -> Vec<i16> {
    (0..MAIL_SLOTS).map(|i| save.mail_order(i)).take_while(|&m| m >= 0).collect()
}

/// Each later volume's new game (as `--mode world` makes it): with Old
/// Worlds on, Helba's mail in slot 511, read, last in the order (the box
/// is otherwise empty, so first as the game lists it); off, no port mail.
#[test]
fn a_later_volume_s_new_game_has_helba_s_mail_read() {
    for disc in ["mutation", "outbreak", "quarantine"] {
        let iso = crate::check_image(disc);
        if !iso.exists() {
            eprintln!("{disc}.iso not present; skipped");
            continue;
        }
        let count = piney_desktop::content::mail_count(volume_of(&iso));
        assert_eq!(count, 375, "{disc}: the volume's own mails, below the port's slots");
        let mut d = Iso::open(&iso).unwrap();
        let (on, _) = crate::mode::world::new_game_ruled(&mut d, &Config::default()).unwrap();
        assert_eq!(old_worlds::slot(&on.rules), Some(511), "{disc}: the slot");
        assert_eq!(on.save.mail(511), 4, "{disc}: read");
        assert_eq!(order(&on.save).last(), Some(&511), "{disc}: in the order");
        let (off, _) = crate::mode::world::new_game_ruled(&mut d, &Config::none_on()).unwrap();
        assert!(port_used(&off.save).is_empty() && off.rules.kept().is_empty(), "{disc}: port mail with it off");
        let mut blind = on.save;
        nc::without_port_mail(&mut blind);
        assert_eq!(blind, off.save, "{disc}: anything but the mail differs");
    }
}

/// Infection with Old Worlds off: event 1's mail is the game's alone.
#[test]
fn infection_without_old_worlds_has_the_game_s_mail_alone() {
    let Some(mut s) = session(true) else { return };
    s.console(&Config::line(old_worlds::ID, false));
    let mut pad = Pad::default();
    new_game(&mut s, &mut pad);
    settle(&mut s, &mut pad);
    run(&mut s, &mut pad, 0..400, &[]);
    assert_eq!(piney_desktop::content::mail_count(Volume::Inf), 326, "Infection's own mails");
    let save = s.save_mut().expect("the desktop's save");
    assert_eq!(order(save), [4, 5, 320]);
    assert!(port_used(save).is_empty(), "port mail");
}

/// Infection's new game to the desktop with Helba's mail, then a state
/// file and the rewind: the mail and the rule's slot come back with them.
#[test]
fn helba_s_mail_goes_through_a_state_and_the_rewind() {
    let Some(mut s) = session(true) else { return };
    let iso = s.env.iso.clone();
    let mut pad = Pad::default();
    new_game(&mut s, &mut pad);
    settle(&mut s, &mut pad);
    run(&mut s, &mut pad, 0..400, &[]);
    let want = (order(s.save_mut().unwrap()), helba_slot(&s));
    let mut s = nc::through_a_state_file(&iso, s, "old-worlds");
    assert_eq!((order(s.save_mut().unwrap()), helba_slot(&s)), want, "through a state file");
    let mut s = nc::through_the_rewind(&iso, s);
    assert_eq!((order(s.save_mut().unwrap()), helba_slot(&s)), want, "through the rewind");
}

/// `state` into slot `file` of `volume`'s directory on the card `dir`, as
/// that volume's save menu writes it, the rules' sidecar with it.
fn save_state_to(dir: &Path, volume: Volume, file: i32, state: &piney_desktop::SaveState) {
    use piney_desktop::card::savesys::{SaveSys, code};
    use piney_desktop::card::{FilesCard, MemoryCard, PortState};
    let mut card = FilesCard::slot1(volume, dir);
    if card.check_port(0) != PortState::Ready {
        assert!(card.make_dir(0).is_ok());
    }
    let mut sys = SaveSys::new(volume);
    sys.info.copy_from_slice(&card.read_index(0, volume.number()).unwrap());
    (sys.file_num, sys.proccess, sys.result) = (file, 12, code::WORKING);
    sys.main_proccess(&mut card, state);
    assert_eq!(sys.result, 0x101c, "{volume}'s save");
}

/// The desktop's whole save state.
pub(super) fn desktop_state(s: &mut Session) -> piney_desktop::SaveState {
    let Stage::Desktop(d) = &mut s.stage else { panic!("not on the desktop: {}", Mode::title(s)) };
    d.save_state_mut().expect("the desktop's state").clone()
}

/// A cleared Infection save carried by CONVERT into Mutation, Mutation's
/// into Outbreak, Outbreak's into Quarantine. With Helba's mail (new, as
/// event 1 left it unread) it comes along as it was, in slot 511 on each;
/// a save from the PS2 without it gets it read, first in the order; with
/// Old Worlds off, the PS2's save has no port mail on any volume.
#[test]
fn helba_s_mail_is_carried_infection_to_quarantine() {
    if !Volume::AMERICAN.into_iter().all(piney_data::store::has_tables) {
        eprintln!("skipped: no tables");
        return;
    }
    for (case, with_helba, rules) in
        [("port", true, Config::default()), ("ps2", false, Config::default()), ("off", false, Config::none_on())]
    {
        let dir = nc::card_dir(&format!("carry-{case}"));
        let mut state = piney_desktop::SaveState::fresh();
        state.save.bytes_mut()[..5].copy_from_slice(b"Haru\0");
        for i in 0..MAIL_SLOTS {
            state.save.set_mail_order(i, -1);
        }
        state.save.new_mail(4);
        if with_helba {
            let sent = Hook::MailSent(MailSent { mail: 4, play: true });
            state.rules.tell(Volume::Inf, &sent, &mut state.save);
            assert_eq!(order(&state.save), [4, 511], "{case}: Infection's box");
        }
        let mut prev = Volume::Inf;
        for volume in [Volume::Mut, Volume::Out, Volume::Qua] {
            state.save.set_u8(offset::CLEAR_FLAG, prev.number() as u8);
            save_state_to(&dir, prev, 0, &state);
            let Some((mut s, mut pad)) = convert_list(&dir, volume, false) else { return };
            s.set_rules(&rules);
            convert_chosen(&mut s, &mut pad);
            state = desktop_state(&mut s);
            let save = &state.save;
            match case {
                "port" => {
                    assert_eq!(order(save), [4, 511], "{case} {volume}: as Infection left it");
                    assert_eq!(save.mail(511), 1, "{case} {volume}: still unread");
                }
                "ps2" => {
                    assert_eq!(order(save), [511, 4], "{case} {volume}: read, with the oldest");
                    assert_eq!(save.mail(511), 4, "{case} {volume}: read");
                }
                _ => assert!(port_used(save).is_empty(), "{case} {volume}: port mail"),
            }
            if case != "off" {
                assert_eq!(old_worlds::slot(&state.rules), Some(511), "{case} {volume}: the slot");
            }
            prev = volume;
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A 0.1.13 save: Helba's mail in slot 511 with nothing to say whose, and
/// a `.nocheese` beside it. Loaded, the mail is Old Worlds' again and the
/// dungeons are Dungeons remember's memory; saved, a `.rules` replaces the
/// `.nocheese`, and loaded again it is all there.
#[test]
fn a_0_1_13_save_loads_and_migrates() {
    use piney_rules::bundled::dungeons_remember::{Dungeon, Memory};
    for disc in ["infection", "mutation"] {
        let iso = crate::check_image(disc);
        if !iso.exists() || !piney_data::store::has_tables(volume_of(&iso)) {
            eprintln!("{disc}.iso or its tables not present; skipped");
            continue;
        }
        let dir = nc::card_dir(&format!("old-{disc}"));
        let mut state =
            crate::mode::world::new_game_ruled(&mut Iso::open(&iso).unwrap(), &Config::none_on()).unwrap().0;
        state.save.read_new_mail(511);
        nc::saved(&iso, &dir, &state);
        let folder = dir.join(piney_desktop::card::own_dir_name(volume_of(&iso)));
        let (slot, rules, old) =
            (folder.join("dhdata04"), folder.join("dhdata04.rules"), folder.join("dhdata04.nocheese"));
        assert!(!rules.exists(), "{disc}: a sidecar for a save with no rule's state");
        let key = DungeonKey { server: 0, words: [1, 2, 3], dungeon: 0, seed: 77 };
        let memory = Memory { dungeons: vec![Dungeon { key, standing: Some(Vec::new()), rooms: Vec::new() }] };
        let dungeons = serde_json::to_value(&memory.dungeons).unwrap();
        std::fs::write(&old, piney_rules::sidecar::legacy(dungeons, &std::fs::read(&slot).unwrap())).unwrap();

        let got = nc::loaded(&iso, &dir);
        assert_eq!(old_worlds::slot(&got.rules), Some(511), "{disc}: the mail claimed");
        assert!(got.rules.mail(511).is_some_and(|(_, m)| m.title == "Old Worlds"), "{disc}: its text");
        assert_eq!(nc::memory_of(&got), memory, "{disc}: the dungeons migrated");
        assert!(got.rules.state(dungeons_remember::ID).is_some(), "{disc}: the rule's state");

        nc::saved(&iso, &dir, &got);
        assert!(rules.is_file() && !old.exists(), "{disc}: the .rules replaces the .nocheese");
        let again = nc::loaded(&iso, &dir);
        assert_eq!(old_worlds::slot(&again.rules), Some(511), "{disc}: the mail kept");
        assert_eq!(nc::memory_of(&again), memory, "{disc}: the dungeons kept");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
