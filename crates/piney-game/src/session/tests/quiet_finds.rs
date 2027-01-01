//! Not the game's: the rules' `ItemShown` hook (docs/port/rules.md) at a
//! chest's item, by the bundled rule Quiet finds and by the Randomizer, a mod.

use piney_battle::enemy::entry::Kind;
use piney_data::save::bag;
use piney_fieldui::MenuCtrl;
use piney_input::Buttons;
use piney_rules::Note;
use piney_rules::hook::Carried;

use super::no_cheese as nc;
use super::ride::{area, raw};
use super::*;

/// The menu of a chest being opened, and of the item it gives.
const CHEST: i16 = 32;
const GOT: i16 = 29;

fn menus(s: &Session) -> &MenuCtrl {
    &area(s).ui().ctrl
}

/// Beside a chest of a dungeon on `disc` with `lines` said, up to its lid
/// opening; None without the disc.
fn at_a_chest(disc: &str, lines: &[&str]) -> Option<(Session, Pad)> {
    let iso = crate::check_image(disc);
    if !iso.exists() || !piney_data::store::has_tables(volume_of(&iso)) {
        eprintln!("{disc}.iso or its tables not present; skipped");
        return None;
    }
    nc::candidates(&iso, 12).into_iter().find_map(|words| {
        let mut s = nc::in_dungeon(&iso, words);
        for l in ["god"].iter().chain(lines) {
            s.console(l);
        }
        let mut drive = nc::Drive::new(&s);
        assert!(drive.until(&mut s, 1500, |s| nc::dungeon_at(s, 60).is_some()), "{disc}: not in the dungeon");
        let chest = |t: &nc::Thing| t.kind == Kind::Gimmick && t.id == 0;
        let room = nc::things(&s).iter().find(|t| chest(t))?.room;
        nc::go_to(&mut drive, &mut s, room);
        let mut pad = Pad::default();
        opening(&mut s, &mut pad).then_some((s, pad))
    })
}

/// Kite run at the room's chest until it is his target, and the button
/// pressed: whether the plain chest's menu opened.
fn opening(s: &mut Session, pad: &mut Pad) -> bool {
    let button = volume_of(&s.env.iso).region().pick(Buttons::CROSS, Buttons::CIRCLE);
    for f in 0..500 {
        if f % 60 == 0 {
            s.console("kill");
        }
        let w = nc::world(s);
        let c = w.combat();
        let here = |&g: &usize| c.ctrl.entry_obj(g).is_some_and(|o| o.obj_flag && o.gim_id == 0 && o.act_num == 0);
        let Some(chest) = c.ctrl.list(Kind::Gimmick).into_iter().find(here) else { return false };
        let at = c.scene.chars[chest].pos.map(f32::from_bits);
        let kite = c.scene.chars[c.kite.unwrap()].pos.map(f32::from_bits);
        let toward = stick_toward(f32::from_bits(w.camera().list.rot()[2]), (at[0] - kite[0]).atan2(kite[1] - at[1]));
        let aimed = w.command_target() == Some(chest);
        pad.read(&match (aimed, f % 2) {
            (true, 0) => raw(button, 128),
            (true, _) => raw(Buttons::NONE, 128),
            _ => toward,
        });
        s.step(pad);
        s.take_events();
        match menus(s).menu {
            CHEST => return true,
            -1 => {}
            _ => return false,
        }
    }
    false
}

/// What the opening of a chest came to in 200 frames with the button left
/// alone.
#[derive(Debug, Default)]
struct Found {
    /// Frames on which the world stood still, and on which a window was up.
    still: u32,
    window: u32,
    /// The item, how many of it he has more, and whether a menu is still up.
    item: i32,
    more: i32,
    waits: bool,
    /// The lines at the side, as they were last seen.
    lines: Vec<Vec<u8>>,
}

fn found(s: &mut Session, pad: &mut Pad) -> Found {
    let mut f = Found::default();
    let before = s.save_copy().expect("a save");
    for _ in 0..100 {
        pad.read(&raw(Buttons::NONE, 128));
        s.step(pad);
        s.take_events();
        let m = menus(s);
        f.still += u32::from(m.still != 0);
        f.window += u32::from(m.msg.is_up());
        if m.menu == GOT {
            f.item = m.item_num;
        }
        if !m.notes.is_empty() {
            f.lines = m.notes.iter().map(|l| l.text.clone()).collect();
        }
    }
    f.waits = menus(s).menu != -1;
    let (cat, id) = (f.item >> 16, f.item & 0xffff);
    let cat = if cat == 15 { bag::IMPORTANT } else { cat };
    let count = |save| bag::get_item_num(save, 0, cat, id);
    f.more = count(&s.save_copy().expect("a save")) - count(&before);
    f
}

fn name(s: &Session, item: i32) -> Vec<u8> {
    area(s).ui().texts().items.item_name(item >> 16, item & 0xffff)
}

/// With the rule a chest's item goes in with nothing stopped and a line at
/// the side naming it; without it the game's window waits for the button.
#[test]
fn a_chest_stops_nothing() {
    for disc in ["infection", "infection-jp", "outbreak", "quarantine-jp"] {
        let Some((mut s, mut pad)) = at_a_chest(disc, &["rule quiet_finds on"]) else { continue };
        let f = found(&mut s, &mut pad);
        assert_eq!((f.still, f.window, f.more, f.waits), (0, 0, 1, false), "{disc}: {f:?}");
        assert_eq!(f.lines, [name(&s, f.item)], "{disc}");
        // Gone again a while after.
        for _ in 0..100 {
            pad.read(&raw(Buttons::NONE, 128));
            s.step(&pad);
            s.take_events();
        }
        assert!(menus(&s).notes.is_empty(), "{disc}: the line stays");

        let (mut s, mut pad) = at_a_chest(disc, &[]).unwrap();
        let f = found(&mut s, &mut pad);
        assert!(f.still > 50 && f.window > 50 && f.waits, "{disc}: {f:?}");
        assert_eq!((f.more, f.lines.len()), (0, 0), "{disc}: {f:?}");
    }
}

/// With no place in the bag for it the game's window asks, the rule on or
/// not, and the world stands still under it.
#[test]
fn a_full_bag_still_asks() {
    let Some((mut s, mut pad)) = at_a_chest("infection", &["rule quiet_finds on"]) else { return };
    let order = area(&s).ui().texts().pers.category_order;
    let save = &mut nc::world_mut(&mut s).state_mut().save;
    for id in 0..100 {
        bag::add_item(save, &order, 0, 0, id, 1);
    }
    assert!(bag::get_item_slot(save, 0) < 0, "the bag has a place left");
    let f = found(&mut s, &mut pad);
    assert!(f.still > 50 && f.window > 50 && f.waits, "{f:?}");
    assert_eq!((f.more, f.lines.len()), (0, 0), "{f:?}");
}

/// The example mod `mods/randomizer` at a chest: with one seed it holds the same
/// each time, of the kind the game has in it. Without one the game gets its own,
/// and the same again when it is played the same.
#[test]
fn a_seed_says_what_a_chest_holds() {
    crate::test_mods::load();
    for disc in ["infection", "outbreak-jp"] {
        let holds = |lines: &[&str]| {
            let (mut s, mut pad) = at_a_chest(disc, lines)?;
            let item = found(&mut s, &mut pad).item;
            let rules = &nc::world(&s).state().rules;
            assert!(rules.frame > 0);
            let seed = rules.state("randomizer").map(|s| s.saved::<serde_json::Value>()["seed"].clone());
            Some((item, seed.and_then(|seed| seed.as_i64())))
        };
        let Some((games, None)) = holds(&[]) else { continue };
        let of = |seed: i64| holds(&["rule randomizer on", &format!("rule randomizer seed {seed}")]).unwrap().0;
        let items = [1, 2, 3, 4].map(of);
        assert!(items.iter().all(|i| i >> 16 == games >> 16), "{disc}: {items:x?}, {games:x}");
        assert!(items.iter().any(|i| *i != games), "{disc}: {items:x?}");
        assert_eq!(items[0], of(1), "{disc}");
        let own = holds(&["rule randomizer on"]).unwrap();
        assert_eq!(own, holds(&["rule randomizer on"]).unwrap(), "{disc}");
        assert_eq!(own.0, of(own.1.expect("a seed of its own")), "{disc}");
    }
}

/// Pictures of three lines at the side after a chest, for the eye:
/// `$PINEY_SHOTS/quiet-DISC.png`.
#[test]
#[ignore]
fn lines_at_the_side_shots() {
    let dir = std::env::var("PINEY_SHOTS").expect("PINEY_SHOTS");
    for disc in ["infection", "infection-jp"] {
        let Some((mut s, mut pad)) = at_a_chest(disc, &["rule quiet_finds on", "rule upgrade_hints on"]) else {
            continue;
        };
        found(&mut s, &mut pad);
        let rules = &mut nc::world_mut(&mut s).state_mut().rules;
        for (cat, id, count) in [(0, 20, 1), (13, 2, 3)] {
            rules.write(Note::Item(Carried { cat, id, count }));
        }
        rules.write(Note::Text("A line of a mod's own, 100 %".into()));
        let mut gs = crate::render::headless(s.env.archive.clone()).unwrap();
        for _ in 0..12 {
            pad.read(&raw(Buttons::NONE, 128));
            let frame = s.step(&pad);
            s.take_events();
            gs.set_overlay(Mode::archive(&s));
            gs.render(&frame);
        }
        let (w, h) = gs.target_size();
        std::fs::write(format!("{dir}/quiet-{disc}.png"), piney_data::png::encode(w, h, &gs.read_back())).unwrap();
    }
}
