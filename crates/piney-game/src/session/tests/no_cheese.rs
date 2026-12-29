//! Not the game's: the no-cheese dungeon mode, the bundled rule
//! "Dungeons remember" (docs/port/no-cheese.md, docs/port/rules.md).
//! One walk through a random dungeon with a Gott statue, on each disc
//! whose image is here: a chest opened, a breakable broken, a portal
//! opened and its enemies felled, out by floor 0's stairs and back in
//! from the field (`ChangeArea(2, 0)`, as the entrance asks it).

use std::path::{Path, PathBuf};

use piney_battle::enemy::entry::{Kind, Obj};
use piney_rules::bundled::dungeons_remember::{ID, Memory};
use piney_rules::hook::DungeonKey;
use piney_world::area::SceneTarget;
use piney_world::area::{Scene, WorldMan, kind};
use piney_world::dungeon::DungeonArea;

use super::*;

/// The Gott statues' gimmick rows (`SetIDOL` by the field's attribute;
/// 44 is the Zeit statue).
const GOTT: std::ops::RangeInclusive<i32> = 38..=43;

/// The mode switched as the Settings row and the pad log switch it.
pub(super) fn set_mode(s: &mut Session, on: bool) {
    s.console(&piney_rules::Config::line(ID, on));
}

/// The rule's memory in `state`.
pub(super) fn memory_of(state: &piney_desktop::SaveState) -> Memory {
    state.rules.state(ID).map(|r| r.saved::<Memory>()).unwrap_or_default()
}

/// The visit under way in `s`'s World: the dungeon's key.
fn visit_of(s: &Session) -> Option<DungeonKey> {
    world(s).state().rules.state(ID).and_then(|r| r.run::<Option<DungeonKey>>())
}

/// The first `n` word triples, in the tables' order (the first word
/// fastest), that make a random area on Δ (server 0) with a field.
pub(super) fn candidates(iso: &Path, n: usize) -> Vec<[i32; 3]> {
    let Ok(mut disc) = Iso::open(iso) else { return Vec::new() };
    let t = crate::mode::area::area_tables(&mut disc).unwrap();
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

/// How a walk is set up: the rules as the new game has them (the
/// session's switches are `before`'s), and whether the prints are blind
/// to the port's mail slots.
#[derive(Clone, Debug, Default)]
pub(super) struct Setup {
    pub rules: piney_rules::Config,
    pub blind: bool,
}

/// `save` as it would be with no port mail: the port's slots empty and out
/// of the order list (what follows them moved up).
pub(super) fn without_port_mail(save: &mut piney_data::save::SaveData) {
    use piney_data::save::MAIL_SLOTS;
    let port = |m: i16| u16::try_from(m).is_ok_and(|m| piney_rules::mail::PORT_SLOTS.contains(&m));
    for n in piney_rules::mail::PORT_SLOTS {
        save.set_mail(usize::from(n), 0);
    }
    let order: Vec<i16> = (0..MAIL_SLOTS).map(|i| save.mail_order(i)).filter(|&m| !port(m)).collect();
    for i in 0..MAIL_SLOTS {
        save.set_mail_order(i, order.get(i).copied().unwrap_or(-1));
    }
}

/// A new game on `iso` put in the first dungeon of `words`' area, from
/// Mac Anu's gate (Δ) as the field's entrance leaves it.
pub(super) fn in_dungeon(iso: &Path, words: [i32; 3]) -> Session {
    in_dungeon_ruled(iso, words, &piney_rules::Config::default())
}

/// [`in_dungeon`] with the new game's rules as `rules` has them.
pub(super) fn in_dungeon_ruled(iso: &Path, words: [i32; 3], rules: &piney_rules::Config) -> Session {
    let mut d = Iso::open(iso).unwrap();
    let archive = Arc::new(Archive::new(d.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let (mut state, _) = crate::mode::world::new_game_ruled(&mut d, rules).unwrap();
    state.save.set_u8(offset::LAST_TOWN, 0);
    let mut scene = Scene::first_log_in(volume_of(iso), &mut state.save);
    let tables = crate::mode::area::area_tables(&mut d).unwrap();
    let (wm, _) = WorldMan::set_generate_code(tables, words, scene.server, &state.save).expect("the words");
    scene.change_scene(SceneTarget::field(0, 0), &mut state.save);
    scene.change_area(kind::DUNGEON, 0, &mut state.save);
    Session::in_world(iso.to_path_buf(), archive, None, state, None, scene, Some(wm)).unwrap()
}

/// The dungeon, once its scene has played `n` frames.
pub(super) fn dungeon_at(s: &Session, n: u32) -> Option<&DungeonArea> {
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
pub(super) fn in_field(s: &Session, n: u32) -> bool {
    match &s.stage {
        Stage::Area(a) if !a.in_town() => {
            let w = a.world();
            matches!(w.area().kind(), MapKind::Field(_)) && matches!(w.phase(), piney_world::Phase::Play(k) if k >= n)
        }
        _ => false,
    }
}

/// The world of the place the session is in.
pub(super) fn world_mut(s: &mut Session) -> &mut piney_world::world::World {
    let title = Mode::title(s);
    match &mut s.stage {
        Stage::Area(a) => a.world_mut(),
        _ => panic!("not in The World: {title}"),
    }
}

pub(super) fn world(s: &Session) -> &piney_world::world::World {
    match &s.stage {
        Stage::Area(a) => a.world(),
        _ => panic!("not in The World: {}", Mode::title(s)),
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

/// The frame as the fixtures hash it: its `Debug` text, without the fields a
/// renderer was given since that are not the game's.
fn drawn(frame: &piney_render::Frame) -> String {
    let text =
        format!("{frame:?}").replace(", finer: None", "").replace(", shape: None", "").replace(", text: Text", "");
    // The last field of a model, which a weapon has.
    let mut parts = text.split(", item: ");
    let first = parts.next().unwrap_or_default().to_string();
    parts.fold(first, |all, part| all + part.find(" }").map_or(part, |end| &part[end..]))
}

/// A frame driver: the pad still, every event routed to the sound from
/// the session's first frame, each frame's print (the title, the events,
/// the frame drawn, the save, the generators and the sound) into the
/// current hundred's hash.
pub(super) struct Drive {
    pad: Pad,
    audio: Option<crate::sound::Audio>,
    buf: Vec<i16>,
    pub frames: u32,
    hundred: blake3::Hasher,
    pub prints: Vec<String>,
    /// The save hashed without the port's mail ([`without_port_mail`]).
    pub blind: bool,
}

impl Drive {
    pub fn new(s: &Session) -> Drive {
        Drive {
            pad: Pad::default(),
            audio: Some(crate::sound::Audio::headless(&s.env.iso).expect("the sound")),
            buf: vec![0i16; 2 * 800],
            frames: 0,
            hundred: blake3::Hasher::new(),
            prints: Vec::new(),
            blind: false,
        }
    }

    pub fn step(&mut self, s: &mut Session) {
        self.pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
        let frame = s.step(&self.pad);
        let mut events = s.take_events();
        // The recording of a line, asked for whether a mod has one or not.
        events.retain(|e| !matches!(e, Event::Brought(piney_sound::brought::Order::Voice { .. })));
        let h = &mut self.hundred;
        h.update(Mode::title(s).as_bytes());
        h.update(format!("{events:?}").as_bytes());
        h.update(drawn(&frame).as_bytes());
        if let Some(mut save) = s.save_copy() {
            if self.blind {
                without_port_mail(&mut save);
            }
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
pub(super) fn go_to(drive: &mut Drive, s: &mut Session, room: (i32, i32)) {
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
fn object_here(s: &Session, kind: Kind, want: impl Fn(&piney_battle::enemy::entry::EntryObj) -> bool) -> Option<usize> {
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
pub(super) fn take_stairs(s: &mut Session, room: usize) {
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
    /// The memory once back in: each dungeon's standing objects (None
    /// while its first visit lasts), and the memory whole.
    pub memory: Vec<Option<usize>>,
    pub kept: Memory,
}

/// Which way the walk goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Visit {
    /// The chest, a breakable and the portal, then out and back in.
    Plain,
    /// The same, and the statue opened before leaving.
    Statue,
    /// Only a look at the chest's room as the party comes in.
    Look,
}

/// The walk on `iso`: in the dungeon of the first candidate area with a
/// Gott statue, `before` run on the session once it is set up; the
/// chest opened, a breakable broken, the portal opened and its enemies
/// felled (with `visit` Statue, the statue opened too), the session handed
/// to `between` (which may give another), out by the stairs and back in,
/// then a look at the chest's room. The words, the targets, what was seen,
/// and the driver's prints.
pub(super) fn walk(
    iso: &Path,
    visit: Visit,
    before: impl Fn(&mut Session),
    between: impl FnOnce(Session) -> Session,
) -> Option<([i32; 3], Targets, Back, Vec<String>)> {
    walk_set(iso, visit, &Setup::default(), before, between)
}

/// [`walk`] set up as `setup` asks.
pub(super) fn walk_set(
    iso: &Path,
    visit: Visit,
    setup: &Setup,
    before: impl Fn(&mut Session),
    between: impl FnOnce(Session) -> Session,
) -> Option<([i32; 3], Targets, Back, Vec<String>)> {
    for words in candidates(iso, 8) {
        let mut s = in_dungeon_ruled(iso, words, &setup.rules);
        before(&mut s);
        let mut drive = Drive::new(&s);
        drive.blind = setup.blind;
        s.console("god");
        assert!(drive.until(&mut s, 900, |s| dungeon_at(s, 30).is_some()), "{words:?}: the dungeon");
        let Some(t) = targets(&s) else {
            eprintln!("{words:?}: no chest, portal and Gott statue on the first floor; the next area");
            continue;
        };
        let mut back = Back::default();
        if visit != Visit::Look {
            play(&mut drive, &mut s, &t, visit, &mut back);
            s = between(s);
            out_and_back(&mut drive, &mut s, &t, &mut back);
        }
        look(&mut drive, &mut s, &t, &mut back);
        return Some((words, t, back, drive.finish()));
    }
    None
}

/// The plain walk with the mode off or on.
pub(super) fn walk_with(iso: &Path, on: bool) -> ([i32; 3], Targets, Back, Vec<String>) {
    walk(iso, Visit::Plain, |s| set_mode(s, on), |s| s).expect("an area with a Gott statue")
}

/// The breakables standing in the room (`EntryBreakObject`'s, entRoot 2).
fn breakables(s: &Session) -> usize {
    let c = world(s).combat();
    c.ctrl.list(Kind::Gimmick).into_iter().filter(|&g| c.ctrl.entry_obj(g).is_some_and(|o| o.ent.ent_root == 2)).count()
}

/// The chest opened, the first breakable broken, the portal opened and
/// its group felled; with `visit` Statue, the statue opened.
fn play(drive: &mut Drive, s: &mut Session, t: &Targets, visit: Visit, back: &mut Back) {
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
}

/// Out by floor 0's stairs, back in from the field, and the broken
/// breakable's room counted.
fn out_and_back(drive: &mut Drive, s: &mut Session, t: &Targets, back: &mut Back) {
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
}

/// The chest's room: what the lists hold, and the memory.
fn look(drive: &mut Drive, s: &mut Session, t: &Targets, back: &mut Back) {
    go_to(drive, s, t.chest.room);
    drive.wait(s, 30);
    back.things = things(s);
    let kept = memory_of(world(s).state());
    back.memory = kept.dungeons.iter().map(|d| d.standing.as_ref().map(Vec::len)).collect();
    back.kept = kept;
}

/// The prints' fixture of `disc` with the mode off: made by main
/// (3102667f) before the mode existed, Japan's on the day each joined
/// (worklog 749). Written again for one known difference at a time: the
/// "ENEMY" tag (737), the field's crisis (755), Helba's mail on Japan's
/// Vol. 2 (756), the fog's arithmetic and Japan's Vol. 1's distance blocks
/// (759).
pub(super) fn fixture(disc: &str) -> PathBuf {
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
    for disc in piney_data::volume::Volume::PLAYED.map(piney_data::volume::Volume::dir) {
        let iso = crate::check_image(disc);
        if !iso.exists() {
            eprintln!("{disc}.iso not present; skipped");
            continue;
        }
        let (words, _, back, prints) = walk_with(&iso, false);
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
    for disc in piney_data::volume::Volume::PLAYED.map(piney_data::volume::Volume::dir) {
        let iso = crate::check_image(disc);
        if !iso.exists() {
            eprintln!("{disc}.iso not present; skipped");
            continue;
        }
        let (_, t, off, _) = walk_with(&iso, false);
        let (_, _, on, _) = walk_with(&iso, true);
        let broke = off.broke.expect("a breakable");
        assert!(holds(&off, &t.chest) && holds(&off, &t.portal), "{disc}: off, the chest and portal made again");
        assert_eq!(off.breakables.1, off.breakables.0, "{disc}: off, the breakables of {broke:?} made again");
        assert!(!holds(&on, &t.chest), "{disc}: on, the opened chest made again");
        assert!(!holds(&on, &t.portal), "{disc}: on, the cleared portal made again");
        assert_eq!(on.breakables.1 + 1, on.breakables.0, "{disc}: on, the broken one in {broke:?} made again");
        assert!(holds(&on, &t.statue), "{disc}: on, the statue gone");
        assert!(matches!(on.memory[..], [Some(_)]) && off.memory.is_empty(), "{disc}: the memory {:?}", on.memory);
    }
}

/// The statue opened before leaving: the dungeon is the game's again, and
/// the next entry makes it all anew (its memory begun again, empty).
#[test]
fn the_statue_opened_forgets_the_dungeon() {
    for disc in piney_data::volume::Volume::PLAYED.map(piney_data::volume::Volume::dir) {
        let iso = crate::check_image(disc);
        if !iso.exists() {
            eprintln!("{disc}.iso not present; skipped");
            continue;
        }
        let (_, t, on, _) = walk(&iso, Visit::Statue, |s| set_mode(s, true), |s| s).unwrap();
        assert!(holds(&on, &t.chest) && holds(&on, &t.portal), "{disc}: the chest and portal not made again");
        assert_eq!(on.breakables.1, on.breakables.0, "{disc}: the breakables not made again");
        assert_eq!(on.memory, vec![None], "{disc}: the memory not begun again");
    }
}

/// A card folder of the test's own under the target folder.
pub(super) fn card_dir(name: &str) -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let dir = exe.parent().unwrap().join("piney-no-cheese-tests").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `state` saved into slot 3 of a card as the game's save writes it, then
/// the game quit and the slot loaded at the title into a new state: what
/// the load gave.
pub(super) fn saved_and_loaded(iso: &Path, dir: &Path, state: &piney_desktop::SaveState) -> piney_desktop::SaveState {
    saved(iso, dir, state);
    loaded(iso, dir)
}

/// `state` saved into slot 3 of the card `dir` as the game's save writes it.
pub(super) fn saved(iso: &Path, dir: &Path, state: &piney_desktop::SaveState) {
    use piney_desktop::card::savesys::{SaveSys, code};
    let volume = volume_of(iso);
    let mut card = piney_desktop::card::FilesCard::slot1(volume, dir);
    if card.check_port(0) != piney_desktop::card::PortState::Ready {
        assert!(card.make_dir(0).is_ok());
    }
    let mut sys = SaveSys::new(volume);
    sys.info.copy_from_slice(&card.read_index(0, volume.number()).unwrap());
    (sys.file_num, sys.proccess, sys.result) = (3, 12, code::WORKING);
    sys.main_proccess(&mut card, state);
    assert_eq!(sys.result, 0x101c, "{volume}'s save");
}

/// Slot 3 of the card `dir` loaded at the title into a new state.
pub(super) fn loaded(iso: &Path, dir: &Path) -> piney_desktop::SaveState {
    use piney_desktop::card::savesys::{OPERATE_TITLE, SaveSys, code, load_done};
    let volume = volume_of(iso);
    let mut card = piney_desktop::card::FilesCard::slot1(volume, dir);
    let mut sys = SaveSys::new(volume);
    let mut got = piney_desktop::SaveState::new(piney_data::save::SaveData::new());
    sys.start_req(OPERATE_TITLE);
    sys.load_info_req(0);
    sys.main_proccess_load(&mut card, &mut got);
    sys.load_data_req(3);
    for _ in 0..4 {
        if sys.result == load_done(volume) {
            break;
        }
        if sys.result & code::QUESTION != 0 {
            sys.next_proccess(1);
        }
        sys.main_proccess_load(&mut card, &mut got);
    }
    assert_eq!(sys.result, load_done(volume), "{volume}'s load");
    got
}

/// The memory saved beside the slot, the game quit and the slot loaded:
/// the dungeon entered again is as it was left. Saved over with nothing
/// remembered, the sidecar goes; a slot written by anything else gives
/// none.
#[test]
fn the_memory_survives_a_save_and_a_load() {
    for disc in piney_data::volume::Volume::PLAYED.map(piney_data::volume::Volume::dir) {
        let iso = crate::check_image(disc);
        if !iso.exists() || !piney_data::store::has_tables(volume_of(&iso)) {
            eprintln!("{disc}.iso or its tables not present; skipped");
            continue;
        }
        let (_, t, on, _) = walk_with(&iso, true);
        let dir = card_dir(disc);
        let mut state = crate::mode::world::new_game_state(&mut Iso::open(&iso).unwrap()).unwrap();
        state.rules.state_mut(ID).set_saved(&on.kept);
        let got = saved_and_loaded(&iso, &dir, &state);
        assert_eq!(memory_of(&got), on.kept, "{disc}: the memory loaded");
        let side = dir.join(piney_desktop::card::own_dir_name(volume_of(&iso))).join("dhdata04.rules");
        assert!(side.is_file(), "{disc}: no sidecar");

        let memory = memory_of(&got);
        let (_, _, back, _) = walk(
            &iso,
            Visit::Look,
            |s| {
                set_mode(s, true);
                if let Stage::Area(a) = &mut s.stage {
                    a.world_mut().state_mut().rules.state_mut(ID).set_saved(&memory);
                }
            },
            |s| s,
        )
        .unwrap();
        assert!(!holds(&back, &t.chest) && !holds(&back, &t.portal), "{disc}: loaded, the chest or portal made again");
        assert!(holds(&back, &t.statue), "{disc}: loaded, the statue gone");

        // The slot written by something else: its sidecar is not its.
        let slot = side.with_extension("");
        let mut bytes = std::fs::read(&slot).unwrap();
        bytes[0x100] ^= 1;
        std::fs::write(&slot, &bytes).unwrap();
        let mut card = piney_desktop::card::FilesCard::slot1(volume_of(&iso), &dir);
        let read = card.read_beside(0, 3, volume_of(&iso).number()).unwrap();
        assert!(piney_rules::sidecar::read(&read, &bytes).is_none(), "{disc}: another slot's sidecar");

        // Saved with nothing remembered: nothing of the rule's beside the
        // slot (the later volumes' sidecar still holds Helba's mail).
        state.rules.state_mut(ID).set_saved(&None::<Memory>);
        let got = saved_and_loaded(&iso, &dir, &state);
        assert!(memory_of(&got).dungeons.is_empty(), "{disc}: the memory left");
        assert_eq!(side.exists(), !state.rules.kept().is_empty(), "{disc}: the sidecar");
        assert!(got.rules.state(ID).is_none_or(|r| r.saved::<Option<Memory>>().is_none()), "{disc}: kept");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The game's state written to a state file and loaded into a new run
/// (`crate::extra::states`): the session that comes out of it.
pub(super) fn through_a_state_file(iso: &Path, s: Session, name: &str) -> Session {
    through_a_state_into(iso, s, name, crate::extra::states::tests::archive_of(iso))
}

/// [`through_a_state_file`] into a run that has `archive`.
pub(super) fn through_a_state_into(iso: &Path, s: Session, name: &str, archive: Arc<Archive>) -> Session {
    use crate::extra::states::{file, tests as st};
    let mut r = st::Run::new(Box::new(s), None);
    r.frame(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
    let snap = r.snapshot();
    let here = file::Here::of(iso).unwrap();
    let path = st::state_dir().join(format!("{name}.state"));
    file::save(&path, &snap, &here).unwrap();
    drop(r);
    let mut fresh = st::Run::new(st::mode(iso, &archive, "game", false), None);
    fresh.restore(file::load(&path, &here, st::into(archive.clone(), iso)).unwrap());
    let s = fresh.mode.session().expect("a session");
    std::mem::replace(s, Session::bare(iso.to_path_buf(), archive, false, None, false))
}

/// 64 frames played with the ring keeping states as the window keeps
/// them, then landed on frame 32's: the session that comes out of it.
pub(super) fn through_the_rewind(iso: &Path, s: Session) -> Session {
    use crate::extra::states::tests as st;
    let archive = s.env.archive.clone();
    let mut r = st::Run::new(Box::new(s), None);
    let (mut ring, config) = (crate::extra::rewind::Ring::default(), crate::extra::rewind::tests::defaults());
    let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    for _ in 0..64 {
        crate::extra::rewind::tests::frame(&mut r, &mut ring, &config, &still);
    }
    let against = piney_data::keyed::Against {
        archive: archive.clone(),
        volume: volume_of(iso),
        disc: Some(iso.to_path_buf()),
        card: None,
    };
    r.restore(ring.land_at(32, against).unwrap());
    let s = r.mode.session().expect("a session");
    std::mem::replace(s, Session::bare(iso.to_path_buf(), archive, false, None, false))
}

/// A state taken inside the visit (the chest opened, the breakable broken,
/// the portal cleared), written to disk and loaded into a new run: the
/// visit and the memory come with it, and the dungeon left and entered
/// again is as it was left.
#[test]
fn a_state_keeps_the_visit_and_the_memory() {
    let iso = crate::check_image("infection");
    if !iso.exists() || !piney_data::store::has_tables(volume_of(&iso)) {
        eprintln!("infection.iso or its tables not present; skipped");
        return;
    }
    let (_, t, on, _) = walk_with(&iso, true);
    let (_, _, loaded, _) = walk(
        &iso,
        Visit::Plain,
        |s| set_mode(s, true),
        |s| {
            let visit = visit_of(&s);
            assert!(visit.is_some(), "no visit");
            let mut s = through_a_state_file(&iso, s, "no-cheese");
            assert_eq!(visit_of(&s), visit, "the visit");
            set_mode(&mut s, true);
            s
        },
    )
    .unwrap();
    assert!(!holds(&loaded, &t.chest) && !holds(&loaded, &t.portal), "the chest or portal made again");
    assert_eq!(loaded.breakables.1 + 1, loaded.breakables.0, "the broken one made again");
    assert_eq!(loaded.kept, on.kept, "the memory after the state");
}

/// The rewind inside the visit: 64 frames played with the ring keeping
/// states as the window keeps them, then landed on frame 32's. The visit
/// and the memory come back with it, and the dungeon left and entered
/// again is as it was left.
#[test]
fn the_rewind_keeps_the_visit_and_the_memory() {
    let iso = crate::check_image("infection");
    if !iso.exists() || !piney_data::store::has_tables(volume_of(&iso)) {
        eprintln!("infection.iso or its tables not present; skipped");
        return;
    }
    let (_, t, on, _) = walk_with(&iso, true);
    let (_, _, rewound, _) = walk(
        &iso,
        Visit::Plain,
        |s| set_mode(s, true),
        |s| {
            let visit = visit_of(&s);
            let mut s = through_the_rewind(&iso, s);
            assert_eq!(visit_of(&s), visit, "the visit");
            set_mode(&mut s, true);
            s
        },
    )
    .unwrap();
    assert!(!holds(&rewound, &t.chest) && !holds(&rewound, &t.portal), "the chest or portal made again");
    assert_eq!(rewound.breakables.1 + 1, rewound.breakables.0, "the broken one made again");
    assert_eq!(rewound.kept, on.kept, "the memory after the rewind");
}
