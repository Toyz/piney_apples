//! Not the game's: where a dungeon's statue is, told to the rules
//! (docs/port/encounters.md), and the example mod `mods/guardian` played:
//! a foe before the statue, which stays shut until that falls.
//! `PINEY_SHOTS=DIR` keeps the pictures.

use piney_battle::chara::Char;
use piney_battle::enemy::entry::Kind;
use piney_event::host::PcCommand;
use piney_rules::hook::{Idol, ObjectKind, Statue, Target};

use super::no_cheese as nc;
use super::own_menus::shot;
use super::quick_slots::{down, plays, until};
use super::*;

/// How far before it and beside it the mod has its foe and its chests.
const BEFORE: f32 = 900.0;
const BESIDE: f32 = 500.0;
/// Within it Kite reaches it on every disc: Japan's Vols. 1 and 2 have 250.
const REACH: f32 = 230.0;

fn idol(s: &Session) -> Option<Idol> {
    nc::world(s).state().rules.idol
}

/// So far before the statue, and to its left.
fn by(it: &Idol, before: f32, left: f32) -> [f32; 2] {
    let (sin, cos) = (it.turn as f32).to_radians().sin_cos();
    [it.at.x as f32 + before * sin + left * cos, it.at.y as f32 - before * cos + left * sin]
}

/// The guardians in the room, and where they stand.
fn guardians(s: &Session) -> Vec<[f32; 2]> {
    let c = nc::world(s).combat();
    let own = |ch: &Char| ch.foe_state().is_some_and(|f| f.own.as_ref().is_some_and(|o| o.rule == "guardian"));
    let foes = c.ctrl.list(Kind::Enemy).into_iter().map(|i| &c.scene.chars[i]);
    foes.filter(|ch| !ch.dead() && own(ch)).map(|ch| [0, 1].map(|k| f32::from_bits(ch.pos[k]))).collect()
}

/// The boxes of a rule's own in the room.
fn chests(s: &Session) -> Vec<[f32; 2]> {
    let c = nc::world(s).combat();
    let put = |&i: &usize| c.ctrl.entry_obj(i).is_some_and(|o| o.ent.ent_root == 2 && o.gim_id == 0);
    let at = |i: usize| c.ctrl.entry_obj(i).unwrap().ent.pos;
    c.ctrl.list(Kind::Gimmick).into_iter().filter(put).map(|i| [0, 1].map(|k| f32::from_bits(at(i)[k]))).collect()
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) < 2.0
}

/// Whether the room `it` is in has a floor at `at`.
fn in_the_room(s: &Session, it: &Idol, at: [f32; 2]) -> bool {
    let d = nc::dungeon_at(s, 0).expect("a dungeon");
    let [x, y] = at.map(|n| (n / 750.0) as usize);
    i32::from(d.floors[it.floor as usize].map.cells()[x * 80 + y].here) == it.block
}

/// Kite put before the statue, his face to it, and the action button pushed:
/// whether it opens.
fn opens(s: &mut Session, pad: &mut Pad, it: &Idol) -> bool {
    let v = volume_of(&s.env.iso);
    let [x, y] = by(it, REACH, 0.0).map(|n| (n / 10.0) as i16);
    let world = nc::world_mut(s);
    let z = (f32::from_bits(world.player().pos()[2]) / 10.0) as i16;
    let dirc = ((it.turn + 180) * 65_536 / 360) as i16;
    world.pc_command(PcCommand::Put { pc: 0, x, y, z });
    world.pc_command(PcCommand::Turn { pc: 0, dirc, chg: 0 });
    until(s, pad, "the statue is not the target", |s| {
        let id = nc::world(s).command_target_id();
        id.is_some_and(|id| matches!(nc::world(s).rules_target(id), Target::Object { kind: ObjectKind::Statue, .. }))
    });
    down(s, pad, confirm(v), 1);
    down(s, pad, Buttons::NONE, 60);
    idol(s).is_some_and(|it| it.opened)
}

/// On every disc: the statue is told from another floor, in its own room the
/// guardian stands before it once, however often one comes; shut until that
/// falls, then two boxes, and it opens.
#[test]
fn a_guardian_keeps_the_statue_shut() {
    crate::test_mods::load();
    for volume in Volume::PLAYED {
        let Some(iso) = crate::testing::check_disc(volume) else { continue };
        let found = nc::candidates(&iso, 12).into_iter().find_map(|words| {
            let mut s = nc::in_dungeon(&iso, words);
            s.console("god");
            s.console("rule guardian on");
            let mut drive = nc::Drive::new(&s);
            assert!(drive.until(&mut s, 900, |s| nc::dungeon_at(s, 30).is_some()), "{volume}: {words:?}");
            let it = idol(&s).filter(|it| it.kind == Statue::Gott)?;
            Some((words, s, drive, it))
        });
        let (words, mut s, mut drive, it) = found.expect("a dungeon with a Gott statue");
        let floors = nc::dungeon_at(&s, 0).unwrap().floors.iter().filter(|f| !f.rooms.is_empty()).count();
        assert_eq!((it.floor as usize, it.opened), (floors - 1, false), "{volume}: {words:?}: {it:?}");
        assert!(guardians(&s).is_empty(), "{volume}");

        let room = (it.floor, it.block);
        let before = by(&it, BEFORE, 0.0);
        for _ in 0..2 {
            nc::go_to(&mut drive, &mut s, room);
            let all = guardians(&s);
            assert_eq!(all.len(), 1, "{volume}: {all:?}");
            assert_eq!(idol(&s), Some(it));
            assert!(in_the_room(&s, &it, before), "{volume}: {it:?} looks at a wall");
            nc::go_to(&mut drive, &mut s, (0, 0));
            assert!(guardians(&s).is_empty(), "{volume}: it came along");
        }

        nc::go_to(&mut drive, &mut s, room);
        let mut pad = Pad::default();
        assert!(!opens(&mut s, &mut pad, &it), "{volume}: open");
        shot(&mut s, &format!("statue-{}-shut", volume.dir()));
        s.console("kill");
        until(&mut s, &mut pad, "no boxes", |s| chests(s).len() == 2);
        let sides = [BESIDE, -BESIDE].map(|left| by(&it, 0.0, left));
        assert!(chests(&s).iter().zip(sides).all(|(a, b)| near(*a, b)), "{volume}: {:?} {sides:?}", chests(&s));
        assert!(sides.iter().all(|&at| in_the_room(&s, &it, at)), "{volume}: a box in a wall");
        down(&mut s, &mut pad, Buttons::NONE, 150);
        assert!(guardians(&s).is_empty() && plays(&s), "{volume}");
        assert!(opens(&mut s, &mut pad, &it), "{volume}: still shut");
        shot(&mut s, &format!("statue-{}-open", volume.dir()));
        // What it holds is shown.
        for _ in 0..30 {
            down(&mut s, &mut pad, confirm(volume), 1);
            down(&mut s, &mut pad, Buttons::NONE, 20);
        }
        until(&mut s, &mut pad, "its window stays", plays);
        let opened = Some(Idol { opened: true, ..it });
        assert_eq!(idol(&s), opened, "{volume}");
        nc::go_to(&mut drive, &mut s, (0, 0));
        assert_eq!(idol(&s), opened, "{volume}: from another floor");
        nc::go_to(&mut drive, &mut s, room);
        assert!(idol(&s) == opened && guardians(&s).is_empty(), "{volume}: come back");
        println!("{volume}: {words:?}: {it:?}, {floors} floors");
    }
}
