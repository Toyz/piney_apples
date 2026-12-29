//! Answers `tools/test_map_rs.py` (`map_probe ISO < requests`): the minimap
//! (`piney_world::map`) of Mac Anu and Dun Loireag, of a field and of a
//! dungeon, frame by frame, one JSON line a request. Requests: `town`,
//! `tframe`, `field`, `fframe`, `dungeon`, `droom`, `dframe`, `modes`,
//! `showmap`, `dshow`, `dset`, `dsquares`; numbers hex, floats their bits.
//! What was sent: `["send", spr, sub, packets]` (each packet's fields and the
//! corners `MakePacketStr` writes, null when culled) or `["text", spr, bytes,
//! dx, dy, rgba, transp]`.

use std::collections::BTreeSet;
use std::io::BufRead;

use std::sync::Arc;

#[path = "common/new_dungeon.rs"]
mod new_dungeon;
use new_dungeon::NewDungeon;

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_data::store::Table;
use piney_probe::{Arg, Command, Counted, Error, Radix, Words};
use piney_world::dungeon::DungeonArea;
use piney_world::ee::ONE;
use piney_world::field::area::FieldArea;
use piney_world::map::sprite::{Out, Place, corners};
use piney_world::map::{self, dungeon, field, town};

#[derive(Command)]
#[command(hex)]
enum Req {
    /// The town by its file (town01 .. town05, or the crisis one).
    Town(String),
    Tframe {
        mode: i32,
        alpha: u32,
        pos: [u32; 3],
        dirc: u32,
        race: Option<Race>,
    },
    Field {
        seed: u32,
        field_type: u32,
        weather: u32,
        ground: u32,
        object: u32,
        event: i32,
    },
    Fframe {
        mode: i32,
        alpha: u32,
        pos: [u32; 3],
        dirc: u32,
        event_area: i32,
        fountain: bool,
        map_flag: bool,
        circles: Counted<Circle>,
    },
    Dungeon(NewDungeon),
    Droom(usize, usize),
    Dframe {
        floor: usize,
        mode: i32,
        special_room: i32,
        alpha: u32,
        pos: [u32; 3],
        dirc: u32,
        map_hide: i32,
        event_hold: bool,
        circles: Counted<Ent>,
        gims: Counted<Ent>,
    },
    /// `modes CHANGE TOWN FIELD DUNGEON`.
    Modes(i32, i32, i32, i32),
    Showmap(i32),
    Dshow {
        level: usize,
        x: u32,
        y: u32,
    },
    Dset(usize, usize),
    Dsquares(usize),
}

/// While the flag race runs: `race`, then each racer as its x, y and fade
/// (`- - -` for none).
struct Race([Option<town::Racer>; 3]);

impl Arg for Race {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Race, Error> {
        match w.word("race")? {
            "race" => {}
            word => return Err(Error::Bad { what: "race", word: word.into() }),
        }
        let mut racers = [None; 3];
        for r in &mut racers {
            *r = if w.peek() == Some("-") {
                for _ in 0..3 {
                    match w.word("racer")? {
                        "-" => {}
                        word => return Err(Error::Bad { what: "a racer's -", word: word.into() }),
                    }
                }
                None
            } else {
                let [x, y, fade] = <[u32; 3]>::take(w, radix)?;
                Some(town::Racer { pos: [x, y, 0, ONE], fade })
            };
        }
        Ok(Race(racers))
    }
}

#[derive(Arg)]
struct Circle {
    mx: i32,
    my: i32,
    fading: bool,
    alpha: i32,
}

#[derive(Arg, Clone, Copy)]
struct Ent {
    id: i32,
    floor: i32,
    block: i32,
    pos: [u32; 2],
    param2: i32,
}

impl From<&Ent> for dungeon::Ent {
    fn from(e: &Ent) -> dungeon::Ent {
        dungeon::Ent { id: e.id, floor: e.floor, block: e.block, pos: e.pos, param2: e.param2 }
    }
}

/// A floor's squares that are not empty, as `[x, y, square]`.
fn squares(m: &dungeon::DungeonMap, f: usize) -> String {
    let mut sq = Vec::new();
    for x in 0..dungeon::SIDE {
        for y in 0..dungeon::SIDE {
            let v = m.square(f, x, y);
            if v != 0 {
                sq.push(format!("[{x}, {y}, {v}]"));
            }
        }
    }
    format!("[{}]", sq.join(", "))
}

fn list<T: std::fmt::Display>(v: impl IntoIterator<Item = T>) -> String {
    format!("[{}]", v.into_iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

/// What a frame sent, each packet with its corners through `place`.
fn outs(o: &[Out], place: &dyn Fn(u8) -> Option<Place>) -> String {
    list(o.iter().map(|o| match o {
        Out::Send(s) => {
            let p = place(s.spr);
            let packets = list(s.packets.iter().map(|k| {
                let c = p.as_ref().and_then(|p| corners(k, &p.view, p.tex_h));
                let c = match c {
                    Some((cs, rgba)) => {
                        format!("[{}, {}]", list(cs.iter().map(|c| list([c.x, c.y, c.u, c.v]))), list(rgba))
                    }
                    None => "null".into(),
                };
                format!(
                    "[{}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}]",
                    k.code,
                    k.transp,
                    k.cx,
                    k.cy,
                    k.rot,
                    k.dx,
                    k.dy,
                    k.sx,
                    k.sy,
                    k.su,
                    k.sv,
                    k.wu,
                    k.wv,
                    k.wi,
                    list(k.rgba),
                    k.ctrl,
                    c
                )
            }));
            format!("[\"send\", {}, {}, {packets}]", s.spr, u8::from(s.sub))
        }
        Out::Text(t) => format!(
            "[\"text\", {}, {}, {}, {}, {}, {}]",
            t.spr,
            list(t.text.iter().copied()),
            t.dx,
            t.dy,
            list(t.rgba),
            t.transp
        ),
    }))
}

fn icons(t: &town::TownMap, signs: &piney_desktop::TownSigns) -> String {
    list(t.signs(signs).iter().map(|i| list([i.x, i.y, i.u, i.v, i.tmpx, i.tmpy, i.tmpx2, i.tmpy2, i.alpha])))
}

fn main() {
    let iso_path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
    let mut iso = Iso::open(&iso_path).unwrap();
    let archive = Arc::new(Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let volume = iso.volume().unwrap();
    let mut tmap: Option<town::TownMap> = None;
    let mut fmap: Option<field::FieldMap> = None;
    let mut darea: Option<DungeonArea> = None;
    let mut drng = piney_data::dungeon::Rng::POWER_ON;
    // The executable's statics, the maps' pulses among them: from the
    // probe's start, never reset, as the game's from power-on.
    let mut statics = piney_desktop::ExeStatics::default();
    // gcmn's sign tables: from the probe's start, as the game's from a
    // load of GCMN.PRG; a town opened again draws on from them.
    let mut signs: piney_desktop::TownSigns = [None; piney_desktop::SIGN_TABLES];
    let tables = piney_data::area::AreaTables::of(iso.volume().unwrap());
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        let req = match Req::parse(&line) {
            Ok(req) => req,
            Err(Error::Empty) => continue,
            Err(e) => panic!("bad request {line}: {e}"),
        };
        match req {
            Req::Town(file) => {
                let def = piney_world::town::TOWNS.iter().find(|d| d.file == &file[..6]).and_then(|d| d.minimap);
                let t = town::TownMap::open(&archive, volume, def.unwrap(), &file).unwrap();
                println!("{{\"icons\": {}}}", icons(&t, &signs));
                tmap = Some(t);
            }
            Req::Tframe { mode, alpha, pos: [x, y, z], dirc, race } => {
                let t = tmap.as_mut().unwrap();
                let inp =
                    town::Input { mode, alpha, pos: [x, y, z, ONE], dirc: [0, 0, dirc, 0], race: race.map(|r| r.0) };
                let o = t.draw(&inp, &mut statics.pulses.towns[t.def.pulse], &mut signs);
                let t = tmap.as_ref().unwrap();
                println!("{{\"outs\": {}, \"icons\": {}}}", outs(&o, &|s| t.place(s).cloned()), icons(t, &signs));
            }
            Req::Field { seed, field_type, weather, ground, object, event } => {
                let params = piney_data::field::Params {
                    seed,
                    field_type,
                    weather,
                    ground,
                    object,
                    event,
                    protect: false,
                    skip_init: false,
                };
                let a = FieldArea::new(&archive, volume, params, &mut drng).unwrap();
                let m = field::FieldMap::new(&archive, volume, &a.field, &a.core.file).unwrap();
                let two = list(
                    m.fobj2.iter().map(|o| list([o.kind, o.idx as u32, o.mx as u32, o.my as u32, o.wp[0], o.wp[1]])),
                );
                let one =
                    list(a.field.objects.iter().filter(|o| o.kind.number() == 3 || o.kind.number() == 4).map(|o| {
                        list([o.x, o.y, o.kind.number(), o.index as u32, o.cell[0] as u32, o.cell[1] as u32])
                    }));
                let mut rows = Vec::new();
                for y in 0..80usize {
                    for x in 0..80usize {
                        rows.push(m.pixels[(255 - y) * 256 + 79 - x]);
                    }
                }
                println!(
                    "{{\"fobj2\": {two}, \"fobj\": {one}, \"water\": {}, \"dungeon\": {}, \"map\": {}, \"texels\": {}, \"type\": {}}}",
                    m.water,
                    list(m.dungeon),
                    list(a.field.map.iter().copied()),
                    list(rows),
                    m.field_type
                );
                fmap = Some(m);
            }
            Req::Fframe { mode, alpha, pos: [x, y, z], dirc, event_area, fountain, map_flag, circles } => {
                let m = fmap.as_mut().unwrap();
                m.map_flag = map_flag;
                let mut circles: Vec<field::Circle> = circles
                    .0
                    .iter()
                    .map(|c| field::Circle { mx: c.mx, my: c.my, fading: c.fading, alpha: c.alpha })
                    .collect();
                let mut inp = field::Input {
                    mode,
                    alpha,
                    pos: [x, y, z, ONE],
                    dirc: [0, 0, dirc, 0],
                    event_area,
                    fountain,
                    circles: &mut circles,
                    shown: &[],
                    cleared: &BTreeSet::new(),
                };
                let o = m.draw(&mut inp, &mut statics.pulses.world);
                let m = fmap.as_ref().unwrap();
                println!(
                    "{{\"outs\": {}, \"circles\": {}}}",
                    outs(&o, &|s| m.place(s).cloned()),
                    list(circles.iter().map(|c| c.alpha))
                );
            }
            Req::Dungeon(d) => {
                let (wm, scene) = (d.world_man(), d.scene(volume));
                let mut a = DungeonArea::new_banned(
                    &archive,
                    volume,
                    &wm,
                    &scene,
                    piney_world::dungeon::NO_BANS,
                    d.flags(),
                    &mut drng,
                )
                .unwrap();
                let edit = if a.event != 0 { a.tables.edit(a.event, scene.dungeon) } else { None };
                let floors = dungeon::floors_of(&a, edit);
                let file = a.rooms.file.clone();
                let m = dungeon::DungeonMap::new(&archive, volume, &file, a.def.lake, floors).unwrap();
                let sizes = list(m.floors.iter().map(|f| {
                    list(f.rooms.iter().map(|r| format!("[{}, {}, {}]", u8::from(r.made), r.size, u8::from(r.special))))
                }));
                println!(
                    "{{\"dtype\": {}, \"event\": {}, \"file\": \"{}\", \"clut\": {}, \"tex\": {}, \"fog_va\": {}, \
                     \"fog_index\": {}, \"fog\": {}, \"rooms\": {sizes}}}",
                    a.dtype,
                    a.event,
                    file.stem,
                    a.tex_clut.clut_type,
                    a.tex_clut.tex_type,
                    a.fog_table.0,
                    a.fog_table.1,
                    a.fog.packed_colour()
                );
                a.map = Some(Box::new(m));
                darea = Some(a);
            }
            Req::Droom(f, i) => {
                let a = darea.as_mut().unwrap();
                a.set_room(f, i, &mut drng);
                let mut m = a.map.take().unwrap();
                let new = m.make_mini_map(&mut a.core.hits, f, i);
                if new {
                    m.paint(f, false);
                }
                println!("{{\"new\": {}, \"squares\": {}}}", u8::from(new), squares(&m, f));
                a.map = Some(m);
            }
            Req::Dframe {
                floor,
                mode,
                special_room,
                alpha,
                pos: [x, y, z],
                dirc,
                map_hide,
                event_hold,
                circles,
                gims,
            } => {
                let a = darea.as_mut().unwrap();
                let circles: Vec<dungeon::Ent> = circles.0.iter().map(Into::into).collect();
                let gims: Vec<dungeon::Ent> = gims.0.iter().map(Into::into).collect();
                let m = a.map.as_mut().unwrap();
                m.map_hide = map_hide;
                let inp = dungeon::Input {
                    mode,
                    special_room,
                    alpha,
                    pos: [x, y, z, ONE],
                    dirc: [0, 0, dirc, 0],
                    event_hold,
                    circles: &circles,
                    gims: &gims,
                    shown: &[],
                };
                let d = m.draw(floor, &inp, &mut statics.pulses.dungeon);
                let m = a.map.as_ref().unwrap();
                let sum: u64 = m.pixels.iter().enumerate().map(|(i, &p)| (i as u64 + 1) * u64::from(p)).sum();
                println!(
                    "{{\"outs\": {}, \"map_status\": {}, \"texsum\": {sum}}}",
                    outs(&d.outs, &|s| m.place(s).cloned()),
                    u8::from(d.map_status)
                );
            }
            Req::Modes(change, town, field, dungeon) => {
                let mut m = map::MapModes { town, field, dungeon };
                m.change(change);
                println!("{}", list([m.town, m.field, m.dungeon]));
            }
            Req::Showmap(event) => {
                let model = if event == 0 { 0 } else { tables.event_area_info(event, false).map_or(0, |i| i.model) };
                let m = fmap.as_mut().unwrap();
                m.map_flag = false;
                let done = map::show_field_map(m, model);
                println!("[{}, {}]", u8::from(done), u8::from(m.map_flag));
            }
            Req::Dshow { level, x, y } => {
                let a = darea.as_mut().unwrap();
                a.level = level;
                // No foes here: every room clear.
                let done = dungeon::show_map_step(a, [x, y, 0, ONE], &|_, _| true, &mut drng);
                println!("[{}, {}]", u8::from(done), list(a.room_at.map_or([-1, -1], |(f, i)| [f as i32, i as i32])));
            }
            Req::Dset(f, i) => {
                darea.as_mut().unwrap().set_room(f, i, &mut drng);
                println!("null");
            }
            Req::Dsquares(f) => {
                let m = darea.as_ref().unwrap().map.as_ref().unwrap();
                println!("{}", squares(m, f));
            }
        }
    }
}
