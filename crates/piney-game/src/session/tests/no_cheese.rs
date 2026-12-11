//! Not the game's: the no-cheese dungeon mode (docs/port/no-cheese.md).
//! One walk through a random dungeon with a Gott statue, on each disc
//! whose image is here: a chest opened, a breakable broken, a portal
//! opened and its enemies felled, out by floor 0's stairs and back in
//! from the field (`ChangeArea(2, 0)`, as the entrance asks it).

use std::path::{Path, PathBuf};

use piney_battle::entry::{Kind, Obj};
use piney_world::area::{Scene, WorldMan, kind};
use piney_world::dungeon::DungeonArea;

use super::*;

/// The discs, by their folder under `work/`.
const DISCS: [&str; 4] = ["infection", "mutation", "outbreak", "quarantine"];

/// The Gott statues' gimmick rows (`SetIDOL` by the field's attribute;
/// 44 is the Zeit statue).
const GOTT: std::ops::RangeInclusive<i32> = 38..=43;

/// The first `n` word triples, in the tables' order (the first word
/// fastest), that make a random area on Δ (server 0) with a field.
fn candidates(iso: &Path, n: usize) -> Vec<[i32; 3]> {
    let Ok(mut disc) = Iso::open(iso) else { return Vec::new() };
    let t = crate::area::area_tables(&mut disc).unwrap();
    let words = |slot: usize| t.words.iter().filter(|w| w.slot == slot).map(|w| w.id).collect::<Vec<_>>();
    let (a, b, c) = (words(0), words(1), words(2));
    let mut out = Vec::new();
    for &z in &c {
        for &y in &b {
            for &x in &a {
                let Some(code) = piney_data::area::sim_generate_code(t, x, y, z, 0, false) else { continue };
                if code.event == 0 && code.attrs.field_type != 4 {
                    out.push([x, y, z]);
                    if out.len() == n {
                        return out;
                    }
                }
            }
        }
    }
    out
}

/// A new game on `iso` put in the first dungeon of `words`' area, from
/// Mac Anu's gate (Δ) as the field's entrance leaves it.
fn in_dungeon(iso: &Path, words: [i32; 3]) -> Session {
    let mut d = Iso::open(iso).unwrap();
    let archive = Arc::new(Archive::new(d.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let mut state = crate::world::new_game_state(&mut d).unwrap();
    state.save.set_u8(offset::LAST_TOWN, 0);
    let mut scene = Scene::first_log_in(volume_of(iso), &mut state.save);
    let tables = crate::area::area_tables(&mut d).unwrap();
    let (wm, _) = WorldMan::set_generate_code(tables, words, scene.server, &state.save).expect("the words");
    scene.change_scene(1, 0, 0, -1, -1, -1, &mut state.save);
    scene.change_area(kind::DUNGEON, 0, &mut state.save);
    Session::in_world(iso.to_path_buf(), archive, None, state, None, scene, Some(wm)).unwrap()
}

/// The dungeon, once its scene has played `n` frames.
fn dungeon_at(s: &Session, n: u32) -> Option<&DungeonArea> {
    let Stage::Area(a) = &s.stage else { return None };
    if a.in_town() {
        return None;
    }
    let w = a.world();
    let playing = matches!(w.phase(), piney_world::Phase::Play(k) if k >= n);
    match w.area().kind() {
        MapKind::Dungeon(d) if playing && w.scene().area == kind::DUNGEON => Some(d),
        _ => None,
    }
}

/// The field, once its scene has played `n` frames.
fn in_field(s: &Session, n: u32) -> bool {
    match &s.stage {
        Stage::Area(a) if !a.in_town() => {
            let w = a.world();
            matches!(w.area().kind(), MapKind::Field(_)) && matches!(w.phase(), piney_world::Phase::Play(k) if k >= n)
        }
        _ => false,
    }
}

/// The world of a field or dungeon.
fn world_mut(s: &mut Session) -> &mut piney_world::world::World {
    let title = Mode::title(s);
    match &mut s.stage {
        Stage::Area(a) if !a.in_town() => a.world_mut(),
        _ => panic!("not in a field or dungeon: {title}"),
    }
}

fn world(s: &Session) -> &piney_world::world::World {
    match &s.stage {
        Stage::Area(a) if !a.in_town() => a.world(),
        _ => panic!("not in a field or dungeon: {}", Mode::title(s)),
    }
}

/// One object of the dungeon's lists: its list, row, room and place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Thing {
    pub kind: Kind,
    pub id: i32,
    pub room: (i32, i32),
    pub at: [u32; 4],
    /// `actNum`, and whether the entry control has it on (its room).
    pub act: i32,
    pub on: bool,
}

/// Every circle and gimmick on the entry control's lists, in list order.
pub(super) fn things(s: &Session) -> Vec<Thing> {
    let c = world(s).combat();
    let mut out = Vec::new();
    for kind in [Kind::Circle, Kind::Gimmick] {
        for who in c.ctrl.list(kind) {
            let Some(o) = c.ctrl.entry_obj(who) else { continue };
            out.push(Thing {
                kind,
                id: o.ent.id,
                room: (o.ent.floor, o.ent.block),
                at: o.ent.pos,
                act: o.act_num,
                on: o.obj_flag,
            });
        }
    }
    out
}

/// What the walk is after: a chest, a portal and the statue, by their
/// first entry's place and room.
#[derive(Clone, Copy, Debug)]
pub(super) struct Targets {
    pub chest: Thing,
    pub portal: Thing,
    pub statue: Thing,
    pub up: usize,
}

fn targets(s: &Session) -> Option<Targets> {
    let all = things(s);
    let d = dungeon_at(s, 0)?;
    let chest = *all.iter().find(|t| t.kind == Kind::Gimmick && t.id == 0 && t.room.0 == 0)?;
    let portal = *all.iter().find(|t| t.kind == Kind::Circle && t.room.0 == 0 && t.room != chest.room)?;
    let statue = *all.iter().find(|t| t.kind == Kind::Gimmick && GOTT.contains(&t.id))?;
    Some(Targets { chest, portal, statue, up: d.floors[0].up })
}

/// A frame driver: the pad still, every event routed to the sound from
/// the session's first frame, each frame's print (the title, the events,
/// the frame drawn, the save, the generators and the sound) into the
/// current hundred's hash.
pub(super) struct Drive {
    pad: Pad,
    audio: Option<piney_audio::Audio>,
    buf: Vec<i16>,
    pub frames: u32,
    hundred: blake3::Hasher,
    pub prints: Vec<String>,
}

impl Drive {
    pub fn new(s: &Session) -> Drive {
        Drive {
            pad: Pad::default(),
            audio: Some(piney_audio::Audio::headless(&s.iso).expect("the sound")),
            buf: vec![0i16; 2 * 800],
            frames: 0,
            hundred: blake3::Hasher::new(),
            prints: Vec::new(),
        }
    }

    pub fn step(&mut self, s: &mut Session) {
        self.pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
        let frame = s.step(&self.pad);
        let events = s.take_events();
        let h = &mut self.hundred;
        h.update(Mode::title(s).as_bytes());
        h.update(format!("{events:?}").as_bytes());
        h.update(format!("{frame:?}").as_bytes());
        if let Some(save) = s.save_copy() {
            h.update(save.record());
        }
        if let Stage::Area(a) = &s.stage {
            let m = &a.world().state().main;
            h.update(format!("{:?} {:?}", m.gens, m.field_rand).as_bytes());
        }
        if let Some(audio) = &self.audio {
            crate::handle(events, Some(audio));
            audio.frame();
            audio.render(&mut self.buf);
            for x in &self.buf {
                h.update(&x.to_le_bytes());
            }
        }
        self.frames += 1;
        if self.frames.is_multiple_of(100) {
            self.seal();
        }
    }

    fn seal(&mut self) {
        let h = std::mem::replace(&mut self.hundred, blake3::Hasher::new());
        self.prints.push(format!("{} {}", self.frames, h.finalize().to_hex()));
    }

    /// Frames until `done`, at most `max`: whether it came.
    pub fn until(&mut self, s: &mut Session, max: u32, done: impl Fn(&Session) -> bool) -> bool {
        for _ in 0..max {
            self.step(s);
            if done(s) {
                return true;
            }
        }
        false
    }

    pub fn wait(&mut self, s: &mut Session, n: u32) {
        for _ in 0..n {
            self.step(s);
        }
    }

    /// The prints with the last part-hundred sealed.
    pub fn finish(mut self) -> Vec<String> {
        if !self.frames.is_multiple_of(100) {
            self.seal();
        }
        self.prints
    }
}

/// `WORLD_MAN::RoomSelect` to `room` and frames until it plays there.
fn go_to(drive: &mut Drive, s: &mut Session, room: (i32, i32)) {
    if dungeon_at(s, 30).is_some_and(|d| d.room_at == Some((room.0 as usize, room.1 as usize))) {
        return;
    }
    assert!(world_mut(s).room_select(room.0, room.1), "the room {room:?}");
    assert!(drive.until(s, 600, |s| dungeon_at(s, 0).is_none()), "the change to {room:?}");
    let at = |s: &Session| {
        dungeon_at(s, 30).is_some_and(|d| d.room_at == Some((room.0 as usize, room.1 as usize)))
            && (world(s).scene().floor, world(s).scene().block) == room
    };
    assert!(drive.until(s, 900, at), "not playing in {room:?}: {}", Mode::title(s));
}

/// An object of the lists on and at rest in this room, by its row and
/// place: its scene index.
fn object_here(s: &Session, kind: Kind, want: impl Fn(&piney_battle::entry::EntryObj) -> bool) -> Option<usize> {
    let c = world(s).combat();
    c.ctrl.list(kind).into_iter().find(|&who| c.ctrl.entry_obj(who).is_some_and(|o| o.obj_flag && want(o)))
}

/// A box or breakable opened as its menu's `EntryAffect(.., 11)` leaves
/// it: a box to act 2 (the lid), a breakable to act 1 (broken).
fn open(s: &mut Session, who: usize) {
    let c = world_mut(s).combat_mut();
    if let Some(Obj::Gimmick(o)) = c.ctrl.objs.get_mut(who) {
        o.act_num = if o.gim_id <= 1 { 2 } else { 1 };
        o.act_cnt = 0;
    }
}

/// The Gott statue opened as `ItemIdolMenu`'s `EntryAffect(.., 11)`
/// leaves it (act 1).
fn open_statue(s: &mut Session, who: usize) {
    let c = world_mut(s).combat_mut();
    if let Some(Obj::Gimmick(o)) = c.ctrl.objs.get_mut(who) {
        o.act_num = 1;
        o.act_cnt = 0;
    }
}

/// Kite put on floor 0's stairs of `room` and `WORLD_MAN::Enter` asked,
/// as the stairs' ground asks it.
fn take_stairs(s: &mut Session, room: usize) {
    let w = world_mut(s);
    let MapKind::Dungeon(d) = w.area().kind() else { panic!("not in a dungeon") };
    let fl = &d.floors[0];
    let cell = (0..6400usize)
        .find(|&i| {
            let c = fl.map.cells()[i];
            usize::from(c.here) == room && c.next == piney_data::dungeon::NO_ROOM
        })
        .expect("the stairs' cell");
    let at = |k: usize| ((k as f32 * 750.0 + 375.0) / 10.0) as i16;
    w.pc_command(piney_event::host::PcCommand::Put { pc: 0, x: at(cell / 80), y: at(cell % 80), z: 0 });
    w.combat_mut().enter = true;
}

/// What the walk did and left to look at once back in.
#[derive(Clone, Debug, Default)]
pub(super) struct Back {
    /// The objects on the lists once back in (in the chest's room).
    pub things: Vec<Thing>,
    /// The room of floor 0 whose breakable was broken, and how many stood
    /// there before and once back in.
    pub broke: Option<(i32, i32)>,
    pub breakables: (usize, usize),
    /// The most enemies on the list while the portal's group was out.
    pub foes: usize,
}

/// Which way the walk ends its visit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Visit {
    /// The chest, a breakable and the portal, then out and back in.
    Plain,
    /// The same, and the statue opened before leaving.
    Statue,
}

/// The walk on `iso`: in the dungeon of the first candidate area with a
/// Gott statue, `before` run on the session once it is set up; the
/// chest opened, a breakable broken, the portal opened and its enemies
/// felled (with `visit` Statue, the statue opened too), out by the
/// stairs and back in, then a look at the chest's room. The words, the
/// targets, what was seen back in, and the driver's prints.
pub(super) fn walk(
    iso: &Path,
    visit: Visit,
    before: impl Fn(&mut Session),
) -> Option<([i32; 3], Targets, Back, Vec<String>)> {
    for words in candidates(iso, 8) {
        let mut s = in_dungeon(iso, words);
        before(&mut s);
        let mut drive = Drive::new(&s);
        s.console("god");
        assert!(drive.until(&mut s, 900, |s| dungeon_at(s, 30).is_some()), "{words:?}: the dungeon");
        let Some(t) = targets(&s) else {
            eprintln!("{words:?}: no chest, portal and Gott statue on the first floor; the next area");
            continue;
        };
        let back = run(&mut drive, &mut s, &t, visit);
        return Some((words, t, back, drive.finish()));
    }
    None
}

/// The breakables standing in the room (`EntryBreakObject`'s, entRoot 2).
fn breakables(s: &Session) -> usize {
    let c = world(s).combat();
    c.ctrl.list(Kind::Gimmick).into_iter().filter(|&g| c.ctrl.entry_obj(g).is_some_and(|o| o.ent.ent_root == 2)).count()
}

fn run(drive: &mut Drive, s: &mut Session, t: &Targets, visit: Visit) -> Back {
    let mut back = Back::default();
    go_to(drive, s, t.chest.room);
    let chest = object_here(s, Kind::Gimmick, |o| o.gim_id == 0 && o.ent.pos[..2] == t.chest.at[..2] && o.act_num == 0)
        .expect("the chest");
    open(s, chest);
    drive.wait(s, 90);
    // The first room with a breakable, floor by floor.
    let rooms: Vec<(i32, i32)> = dungeon_at(s, 0)
        .map(|d| {
            let each = |(f, fl): (usize, &piney_world::dungeon::FloorLayout)| {
                (0..fl.rooms.len()).map(move |b| (f as i32, b as i32))
            };
            d.floors.iter().enumerate().flat_map(each).collect()
        })
        .unwrap_or_default();
    for room in rooms {
        go_to(drive, s, room);
        if let Some(b) = object_here(s, Kind::Gimmick, |o| o.ent.ent_root == 2 && o.act_num == 0) {
            back.breakables.0 = breakables(s);
            open(s, b);
            back.broke = Some(room);
            drive.wait(s, 60);
            break;
        }
    }
    go_to(drive, s, t.portal.room);
    let portal = object_here(s, Kind::Circle, |o| o.ent.pos[..2] == t.portal.at[..2]).expect("the portal");
    let at = world(s).combat().scene.chars[portal].pos;
    let tenth = |v: u32| (f32::from_bits(v) / 10.0).round() as i16;
    world_mut(s).pc_command(piney_event::host::PcCommand::Put {
        pc: 0,
        x: tenth(at[0]),
        y: tenth(at[1]),
        z: tenth(at[2]),
    });
    let gone =
        |s: &Session| world(s).combat().ctrl.entry_obj(portal).is_none_or(|o| o.ent.pos[..2] != t.portal.at[..2]);
    let foes = |s: &Session| world(s).combat().ctrl.list(Kind::Enemy).len();
    for _ in 0..400 {
        drive.step(s);
        back.foes = back.foes.max(foes(s));
        if gone(s) {
            break;
        }
    }
    assert!(gone(s), "the portal not opened");
    s.console("kill");
    drive.wait(s, 150);
    if visit == Visit::Statue {
        go_to(drive, s, t.statue.room);
        let statue = object_here(s, Kind::Gimmick, |o| GOTT.contains(&o.gim_id)).expect("the statue");
        open_statue(s, statue);
        drive.wait(s, 200);
    }
    go_to(drive, s, (0, t.up as i32));
    take_stairs(s, t.up);
    assert!(drive.until(s, 900, |s| in_field(s, 60)), "not in the field: {}", Mode::title(s));
    world_mut(s).change_area(kind::DUNGEON, 0);
    assert!(drive.until(s, 900, |s| dungeon_at(s, 30).is_some()), "not back in: {}", Mode::title(s));
    if let Some(room) = back.broke {
        go_to(drive, s, room);
        drive.wait(s, 30);
        back.breakables.1 = breakables(s);
    }
    go_to(drive, s, t.chest.room);
    drive.wait(s, 30);
    back.things = things(s);
    back
}

/// The prints' fixture of `disc` with the mode off: made by main
/// (3102667f) before the mode existed.
fn fixture(disc: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/no_cheese_off_{disc}.txt"))
}

/// The walk with the mode off, on every disc here, frame for frame as
/// main played it before the mode existed: the title, the events, the
/// frames drawn, the save, `rand()`, `ccRand`, `ccRandS`, `fieldrand`
/// and the sound, a hash a hundred frames. `PINEY_BLESS=1` writes the
/// fixtures instead (done once, on main's code).
#[test]
fn mode_off_plays_as_main_did() {
    let bless = std::env::var_os("PINEY_BLESS").is_some();
    for disc in DISCS {
        let iso = crate::check_image(disc);
        if !iso.exists() {
            eprintln!("{disc}.iso not present; skipped");
            continue;
        }
        let (words, _, back, prints) = walk(&iso, Visit::Plain, |_| {}).expect("an area with a Gott statue");
        assert!(back.broke.is_some() && back.foes > 0, "{disc}: the walk broke nothing or met no enemies: {back:?}");
        let text = format!("words {} {} {}\n{}\n", words[0], words[1], words[2], prints.join("\n"));
        let path = fixture(disc);
        if bless {
            std::fs::write(&path, &text).unwrap();
            eprintln!("{}: {} lines", path.display(), prints.len());
            continue;
        }
        let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let first = text.lines().zip(want.lines()).position(|(a, b)| a != b);
        assert_eq!(first, None, "{disc}: the run left main's at line {first:?}");
        assert_eq!(text.lines().count(), want.lines().count(), "{disc}: the run's length");
    }
}

/// Whether `back` holds `thing` (its list, row and room, its place within
/// a unit).
fn holds(back: &Back, thing: &Thing) -> bool {
    let near = |a: u32, b: u32| (f32::from_bits(a) - f32::from_bits(b)).abs() < 1.0;
    back.things.iter().any(|t| {
        (t.kind, t.id, t.room) == (thing.kind, thing.id, thing.room)
            && near(t.at[0], thing.at[0])
            && near(t.at[1], thing.at[1])
    })
}

/// The mode on: back in, the chest opened, the breakable broken and the
/// portal cleared stay so, and the statue stands; the same walk with the
/// mode off finds them all again (the check can fail).
#[test]
fn mode_on_leaves_the_dungeon_as_it_was_left() {
    for disc in DISCS {
        let iso = crate::check_image(disc);
        if !iso.exists() {
            eprintln!("{disc}.iso not present; skipped");
            continue;
        }
        let (_, t, off, _) = walk(&iso, Visit::Plain, |_| {}).unwrap();
        let (_, _, on, _) = walk(&iso, Visit::Plain, |s| s.set_no_cheese(true)).unwrap();
        let broke = off.broke.expect("a breakable");
        assert!(holds(&off, &t.chest) && holds(&off, &t.portal), "{disc}: off, the chest and portal made again");
        assert_eq!(off.breakables.1, off.breakables.0, "{disc}: off, the breakables of {broke:?} made again");
        assert!(!holds(&on, &t.chest), "{disc}: on, the opened chest made again");
        assert!(!holds(&on, &t.portal), "{disc}: on, the cleared portal made again");
        assert_eq!(on.breakables.1 + 1, on.breakables.0, "{disc}: on, the broken one in {broke:?} made again");
        assert!(holds(&on, &t.statue), "{disc}: on, the statue gone");
    }
}
