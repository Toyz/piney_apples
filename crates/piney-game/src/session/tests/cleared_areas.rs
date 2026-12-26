//! Not the game's: what the rule Cleared areas hears of a visit
//! (docs/port/rules.md, `DungeonLeft` and `FieldLeft`). In an area made of
//! keywords what is set out lies in the same places on every visit, so that
//! what was opened on one and what was opened on another add up.

use piney_battle::enemy::entry::{Kind, Obj};
use piney_data::volume::Volume;
use piney_rules::bundled::cleared_areas::{Area, ID, Memory};
use piney_rules::hook::{Object, Thing};
use piney_world::area::kind;

use super::no_cheese::{self as nc, Drive};
use super::*;

/// What the rule has of the area.
fn known(s: &Session, words: [i32; 3]) -> Area {
    let Stage::Area(a) = &s.stage else { panic!("not in The World: {}", Mode::title(s)) };
    let memory: Memory = a.world().state().rules.state(ID).map(|r| r.saved()).unwrap_or_default();
    let [area] = &memory.areas[..] else { panic!("one area: {memory:?}") };
    assert_eq!((area.server, area.words), (0, words));
    area.clone()
}

/// The chests and the portals of `things`.
fn count(things: &[Thing]) -> [usize; 2] {
    [Object::Gimmick, Object::Portal].map(|o| things.iter().filter(|t| t.object == o).count())
}

/// The chests on the lists, the whole dungeon's, shut or not.
fn chests(s: &Session) -> Vec<usize> {
    let ctrl = &nc::world(s).combat().ctrl;
    let chest = |&who: &usize| ctrl.entry_obj(who).is_some_and(|o| o.ent.id <= 1 && matches!(o.ent.ent_root, -1 | 0));
    ctrl.list(Kind::Gimmick).into_iter().filter(chest).collect()
}

/// Out into the field by floor 0's stairs, chests `open` (by their order)
/// opened first as `ItemBoxMenu` leaves them, till the player can act there.
fn out(drive: &mut Drive, s: &mut Session, open: std::ops::Range<usize>) {
    let up = nc::dungeon_at(s, 0).expect("the dungeon").floors[0].up;
    nc::go_to(drive, s, (0, up as i32));
    for who in chests(s)[open].to_vec() {
        if let Some(Obj::Gimmick(o)) = nc::world_mut(s).combat_mut().ctrl.objs.get_mut(who) {
            (o.act_num, o.act_cnt) = (2, 0);
        }
    }
    nc::take_stairs(s, up);
    assert!(drive.until(s, 1500, |s| nc::in_field(s, 200)), "not in the field: {}", Mode::title(s));
}

#[test]
fn what_was_opened_on_two_visits_adds_up() {
    for volume in Volume::PLAYED {
        let disc = volume.dir();
        let iso = crate::check_image(disc);
        if !iso.exists() || !piney_data::store::has_tables(volume_of(&iso)) {
            eprintln!("{disc}.iso or its tables not present; skipped");
            continue;
        }
        let (words, mut s, mut drive) = nc::candidates(&iso, 12)
            .into_iter()
            .find_map(|words| {
                let mut s = nc::in_dungeon(&iso, words);
                s.console(&piney_rules::Config::line(ID, true));
                s.console("god");
                let mut drive = Drive::new(&s);
                assert!(drive.until(&mut s, 900, |s| nc::dungeon_at(s, 30).is_some()), "{disc} {words:?}: the dungeon");
                (chests(&s).len() > 1).then_some((words, s, drive))
            })
            .expect("a dungeon of two chests");
        let all = chests(&s).len();

        // All but the first, then only the first: none was left both times.
        out(&mut drive, &mut s, 1..all);
        let first = known(&s, words);
        let [left, portals] = count(&first.dungeons[0].things);
        assert_eq!((left, first.fields.len()), (1, 0), "{disc} {words:?}: {first:?}");
        nc::world_mut(&mut s).change_area(kind::DUNGEON, 0);
        assert!(drive.until(&mut s, 900, |s| nc::dungeon_at(s, 30).is_some()), "not back in: {}", Mode::title(&s));
        assert_eq!(chests(&s).len(), all, "{disc} {words:?}: the game sets them all out again");
        let field = known(&s, words).fields[0].clone();
        assert!(field.place == 0 && count(&field.things)[1] > 0, "{disc} {words:?}: a field's portals: {field:?}");
        out(&mut drive, &mut s, 0..1);
        assert_eq!(count(&known(&s, words).dungeons[0].things), [0, portals], "{disc} {words:?}");

        // The field's portals stand where they stood.
        nc::world_mut(&mut s).gate_out();
        let in_town = |s: &Session| matches!(&s.stage, Stage::Area(a) if a.in_town());
        assert!(drive.until(&mut s, 900, in_town), "not in town: {}", Mode::title(&s));
        assert_eq!(known(&s, words).fields, [field], "{disc} {words:?}");
        eprintln!("{disc} {words:?}: {all} chests, {portals} portals");
    }
}
