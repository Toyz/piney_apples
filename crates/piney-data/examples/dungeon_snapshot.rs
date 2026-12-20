//! Prints what `piney_data::dungeon` makes, one JSON line per request, for
//! `tools/test_dungeon_rs.py` to compare with `tools/dungeon.py`
//! (`dungeon_snapshot DATA.BIN VOLUME [--plain-fixed EV=T,...] < requests`,
//! VOLUME the disc's `volumeNum`, whose tables it reads). The requests are
//! `random`, `story`, `type`, `dummies`, `fog` and `texclut`, with the
//! arguments the test sends; `type plain` asks a copy of the volume's rule
//! with Mutation's save-flag rule and the `--plain-fixed` areas.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{BufRead, Write as _};

use piney_data::archive::Archive;
use piney_data::dungeon::{self, Dummies, Params, SaveFlag, Tables, TexClut, TypeRule};
use piney_data::volume::Volume;
use piney_probe::{Arg, Command};

#[derive(Command)]
enum Req {
    Random(Random),
    Story(i32, i32),
    /// `type RULE FIELDTYPE EVENT FLAG SAVE`.
    Type(Rule, u32, i32, i32, bool),
    Dummies(String),
    /// `fog DTYPE CLUT TEX EVENT`.
    Fog(u8, u8, u8, u32),
    Texclut(u32, u32),
}

/// `own` the volume's rule, `plain` Mutation's on this volume's tables.
#[derive(Command, Clone, Copy)]
enum Rule {
    Own,
    Plain,
}

#[derive(Arg)]
struct Random {
    seed: u32,
    dtype: u8,
    level_max: u32,
    room_max: u32,
    server: u32,
    volume: u32,
    word_a: u32,
    field_type: u32,
    code: u32,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (Some(path), Some(volume)) = (args.get(1), args.get(2).and_then(|n| Volume::from_number(n.parse().ok()?)))
    else {
        eprintln!("usage: dungeon_snapshot DATA.BIN VOLUME [--plain-fixed EV=T,...] < requests");
        std::process::exit(2);
    };
    let tables = dungeon::tables_of(volume);
    let archive = Archive::new(std::fs::read(path).expect("DATA.BIN")).expect("archive");
    let plain_fixed: Vec<(i32, u8)> = match args.iter().position(|a| a == "--plain-fixed") {
        Some(i) => args[i + 1]
            .split(',')
            .map(|kv| {
                let (k, v) = kv.split_once('=').expect("EV=T");
                (k.parse().unwrap(), v.parse().unwrap())
            })
            .collect(),
        None => Vec::new(),
    };
    let plain = TypeRule {
        plain_fixed: Box::leak(plain_fixed.into_boxed_slice()),
        save_flag: SaveFlag::RandomPath { offset: 0x5ec8, bit: 62 },
        ..tables.types
    };
    let mut dummies: HashMap<u8, Dummies> = HashMap::new();
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let req = Req::parse(&line).unwrap_or_else(|e| panic!("bad request {line}: {e}"));
        let json = match req {
            Req::Random(r) => {
                let p = Params {
                    seed: r.seed,
                    dtype: r.dtype,
                    level_max: r.level_max,
                    room_max: r.room_max,
                    server: r.server,
                    volume: r.volume,
                    word_a: r.word_a,
                    field_type: r.field_type,
                    code: r.code,
                };
                let d = dummies
                    .entry(p.dtype)
                    .or_insert_with(|| Dummies::load(&archive, tables, p.dtype, 0).expect("dungeon CCS"));
                random(tables, &p, d)
            }
            Req::Story(event, index) => story(tables, event, index),
            Req::Type(rule, field_type, event, flag, save) => {
                let rule = match rule {
                    Rule::Plain => &plain,
                    Rule::Own => &tables.types,
                };
                let t = rule.types(field_type, event, flag, save);
                format!("[{}, {}]", t[0], t[1])
            }
            Req::Dummies(file) => counts(tables, &archive, &file),
            Req::Fog(dtype, clut_type, tex_type, event) => {
                let tc = TexClut { clut_type, tex_type };
                let (table, index) = tables.fog_table(dtype, tc, event);
                let row = &table.rows[index];
                format!(
                    "{{\"table\": {}, \"index\": {index}, \"fog\": {}, \"ambient\": {}}}",
                    table.va,
                    row.packed_colour(),
                    list(row.ambient(), |v| v.to_bits().to_string()),
                )
            }
            Req::Texclut(a, b) => {
                let tc = tables.tex_clut(a, b);
                format!("[{}, {}]", tc.clut_type, tc.tex_type)
            }
        };
        writeln!(out, "{json}").unwrap();
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        write!(s, "{b:02x}").unwrap();
    }
    s
}

fn list<T>(items: impl IntoIterator<Item = T>, f: impl Fn(T) -> String) -> String {
    format!("[{}]", items.into_iter().map(f).collect::<Vec<_>>().join(", "))
}

fn random(tables: &Tables, p: &Params, d: &Dummies) -> String {
    let g = match dungeon::generate(tables, p, d) {
        Ok(g) => g,
        Err(dungeon::GenerateError::NoDownStairs { floor }) => {
            return format!("{{\"error\": \"no down stairs\", \"floor\": {floor}}}");
        }
        Err(e) => return format!("{{\"error\": \"{e}\"}}"),
    };
    let lake = dungeon::is_lake(g.dtype);
    let sym = match g.statue {
        Some(s) => [u32::from(!lake), s.floor as u32, s.room as u32, u32::from(lake)],
        None => [0; 4],
    };
    let floors = list(&g.floors, |fl| {
        let start = list(&fl.start, |s| match s {
            None => "null".to_string(),
            Some(s) => {
                let pos = s.pos.map_or("null".to_string(), |p| format!("[{}, {}]", p[0].to_bits(), p[1].to_bits()));
                format!("{{\"pos\": {pos}, \"w\": {}}}", s.w().to_bits())
            }
        });
        let rooms = list(&fl.rooms, |r| {
            let model = match &r.model {
                None => "null".to_string(),
                Some(m) => format!(
                    "{{\"table\": \"{}\", \"k\": {}, \"r\": {}, \"name\": \"{}\", \"rotate\": {}, \"minimap\": {}, \
                     \"statue\": {}, \"gims\": {}}}",
                    m.table.name,
                    m.row,
                    m.pick,
                    m.name,
                    m.rotate.radians().to_bits(),
                    m.minimap.code(),
                    m.statue,
                    list(&m.dummies, |d| format!("[{}, {}]", d.pattern, d.keep)),
                ),
            };
            format!(
                "{{\"index\": {}, \"x\": {}, \"y\": {}, \"size\": {}, \"direc\": {}, \"pos\": [{}, {}], \"model\": {model}}}",
                r.index,
                r.x,
                r.y,
                r.size.index(),
                r.exits.0,
                r.pos[0].to_bits(),
                r.pos[1].to_bits(),
            )
        });
        format!(
            "{{\"level\": {}, \"up\": {}, \"down\": {}, \"room_num\": {}, \"retries\": {}, \"start\": {start}, \
             \"map\": \"{}\", \"rooms\": {rooms}}}",
            fl.level,
            fl.up,
            fl.down.unwrap_or(dungeon::NO_ROOM as usize),
            fl.rooms.len(),
            fl.retries,
            hex(&fl.map.bytes()),
        )
    });
    format!(
        "{{\"level_max\": {}, \"seed\": {}, \"randcnt\": {}, \"sym\": {}, \"gims\": {}, \"floorRoomNum\": {}, \
         \"floors\": {floors}}}",
        g.level_max,
        g.rng.seed,
        g.rng.count,
        list(sym, |v| v.to_string()),
        list(&g.gimmicks, |x| format!("[{}, {}, {}]", x.floor, x.room, x.gim.slot_type())),
        g.floors.last().map_or(0, |f| f.rooms.len()),
    )
}

fn story(tables: &Tables, event: i32, index: i32) -> String {
    let Some(s) = dungeon::story(tables, event, index) else { return "null".to_string() };
    let slot = tables.edit.iter().position(|e| std::ptr::eq(e, s.edit)).unwrap();
    let floors = list(&s.floors, |fl| {
        format!(
            "{{\"level\": {}, \"up\": {}, \"down\": {}, \"rooms\": {}, \"map\": \"{}\"}}",
            fl.level,
            fl.up,
            fl.down.unwrap_or(dungeon::NO_ROOM as usize),
            list(&fl.rooms, |r| r.index.to_string()),
            hex(&fl.map.bytes()),
        )
    });
    format!(
        "{{\"slot\": {slot}, \"name\": \"{}\", \"gimmicks\": {}, \"floors\": {floors}}}",
        s.edit.name,
        s.edit.gimmicks.len()
    )
}

fn counts(tables: &Tables, archive: &Archive, name: &str) -> String {
    let Ok(data) = archive.inflate_named(name) else { return "null".to_string() };
    let c = piney_data::ccs::Ccs::parse(data).expect("CCSF");
    let d = Dummies::read(&c, &tables.gim_patterns).expect("dummies");
    let mut names: Vec<_> = d.by_anime.keys().collect();
    names.sort();
    let items: Vec<String> = names.iter().map(|k| format!("\"{k}\": {}", list(d.get(k), |v| v.to_string()))).collect();
    format!("{{{}}}", items.join(", "))
}
