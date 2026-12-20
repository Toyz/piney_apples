//! Prints what `piney_data::field` makes, one JSON line per request, for
//! `tools/test_field_rs.py` to compare with `tools/field.py` and
//! `tools/eemu.py` (`field_snapshot VOLUME [DATA.BIN] < requests`, VOLUME the
//! disc's `volumeNum`, whose tables it reads). The requests are
//! `field`, `render` (what the game draws of a field under a light: vertex
//! normals and colours, the ground tiles and covers, `WORLD::GetHeight` at 200
//! fixed points), `light` (a background file's frame-0 light), `objcol`
//! (`CalcObjectVertexColor`) and `fpu` (one FPU operation), with the arguments
//! the test sends. Floats are printed as their bit patterns, in decimal.

use std::fmt::Write as _;
use std::io::{BufRead, Write as _};

use piney_data::archive::Archive;
use piney_data::ccs::Ccs;
use piney_data::field::{self, Light, Params, Tables, ee};
use piney_data::volume::Volume;
use piney_probe::{Arg, Command};

#[derive(Command)]
enum Req {
    Field(Field),
    Render(Field, LightArg),
    /// `light FILE ANIME OBJECT`.
    Light(String, String, String),
    /// `objcol LIGHT (NORMAL COLOUR)...`, each a word of four bytes.
    Objcol(LightArg, Vec<(u32, u32)>),
    Fpu(Op, u32, Option<u32>),
}

#[derive(Arg)]
struct Field {
    seed: u32,
    field_type: u32,
    weather: u32,
    ground: u32,
    object: u32,
    event: i32,
    protect: bool,
    skip_init: bool,
}

impl Field {
    fn params(&self) -> Params {
        Params {
            seed: self.seed,
            field_type: self.field_type,
            weather: self.weather,
            ground: self.ground,
            object: self.object,
            event: self.event,
            protect: self.protect,
            skip_init: self.skip_init,
        }
    }
}

#[derive(Arg)]
struct LightArg {
    ambient: u32,
    rotation: [u32; 3],
    colour: u32,
}

impl LightArg {
    fn light(&self) -> Light {
        Light { ambient: self.ambient, rotation: self.rotation, colour: self.colour }
    }
}

/// The FPU operations `fpu` runs.
#[derive(Command, Clone, Copy)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Cmp,
    FromInt,
    ToInt,
    Sqrt,
    Sqrtf,
}

/// The points `render` asks WORLD::GetHeight for; tools/test_field_rs.py
/// makes the same.
fn height_points() -> Vec<[f32; 2]> {
    (0..200u32)
        .map(|k| {
            let x = ((k * 7919) % 48000) as f32 + 0.25 * (k % 4) as f32;
            let y = ((k * 104_729) % 48000) as f32 + 0.5 * (k % 3) as f32;
            [x, y]
        })
        .collect()
}

fn main() {
    let mut args = std::env::args().skip(1);
    let volume = args.next().and_then(|n| Volume::from_number(n.parse().ok()?)).expect("VOLUME: volumeNum 1-4");
    let tables = field::tables_of(volume);
    let archive = args.next().map(|p| Archive::new(std::fs::read(p).expect("DATA.BIN")).expect("archive"));
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let req = Req::parse(&line).unwrap_or_else(|e| panic!("bad request {line}: {e}"));
        let json = match req {
            Req::Field(f) => snapshot(tables, &f.params()),
            Req::Render(f, l) => render(tables, &f.params(), &l.light()),
            Req::Light(file, anime, object) => {
                let arc = archive.as_ref().expect("light needs DATA.BIN");
                match arc.inflate_named(&file).and_then(Ccs::parse).and_then(|c| Light::from_anime(&c, &anime, &object))
                {
                    Ok(l) => format!(
                        "{{\"ambient\": {}, \"rotation\": {}, \"colour\": {}}}",
                        l.ambient,
                        nums(&l.rotation),
                        l.colour
                    ),
                    Err(e) => format!("{{\"error\": \"{e}\"}}"),
                }
            }
            Req::Objcol(light, verts) => {
                let normals: Vec<[u8; 4]> = verts.iter().map(|(n, _)| n.to_le_bytes()).collect();
                let colours: Vec<[u8; 4]> = verts.iter().map(|(_, c)| c.to_le_bytes()).collect();
                let lit = field::object_colours(&normals, &colours, &light.light());
                list(lit, |c| u32::from_le_bytes(c).to_string())
            }
            Req::Fpu(op, a, b) => fpu(op, a, b.unwrap_or(0)),
        };
        writeln!(out, "{json}").unwrap();
    }
}

fn fpu(op: Op, a: u32, b: u32) -> String {
    let v: i64 = match op {
        Op::Add => ee::add(a, b).into(),
        Op::Sub => ee::sub(a, b).into(),
        Op::Mul => ee::mul(a, b).into(),
        Op::Div => ee::div(a, b).into(),
        Op::Cmp => ee::cmp(a, b) as i64,
        Op::FromInt => ee::from_int(a as i32).into(),
        Op::ToInt => (ee::to_int(a) as u32).into(),
        Op::Sqrt => ee::sqrt(a).into(),
        Op::Sqrtf => ee::sqrtf(a).into(),
    };
    v.to_string()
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

fn nums(v: &[u32]) -> String {
    list(v, |x| x.to_string())
}

fn snapshot(tables: &Tables, p: &Params) -> String {
    let fl = match field::generate(tables, p) {
        Ok(f) => f,
        Err(e) => return format!("{{\"error\": \"{e}\"}}"),
    };
    let mut map = String::with_capacity(fl.map.len() * 8);
    for v in &fl.map {
        write!(map, "{v:08x}").unwrap();
    }
    let hills = list(&fl.hills, |h| nums(&[h.x, h.y, h.size]));
    let objects = list(&fl.objects, |o| {
        format!(
            "[{}, {}, {}, {}, {}, {}, \"{}\", {}, {}, {}, {}, {}, {}]",
            o.kind.number(),
            o.index,
            o.x,
            o.y,
            o.w,
            o.h,
            o.info.clump,
            o.pos[0],
            o.pos[1],
            o.cell[0],
            o.cell[1],
            o.level,
            o.z
        )
    });
    let covers = list(&fl.covers, |c| format!("[{}, {}, {}, \"{}\"]", c.x, c.y, c.quadrant, c.mesh));
    let opt = |v: Option<&[u32]>| v.map_or("null".to_string(), nums);
    format!(
        "{{\"init_draws\": {}, \"map\": \"{map}\", \"check\": \"{}\", \"check3\": \"{}\", \"mnt\": \"{}\", \
         \"hills\": {hills}, \"objects\": {objects}, \"covers\": {covers}, \"entrance\": {}, \
         \"dungeon_pos\": {}, \"start\": {}, \"start_pos\": {}, \"seed\": {}, \"randcnt\": {}}}",
        fl.init_draws,
        hex(&fl.check),
        hex(&fl.check3),
        hex(&fl.mnt),
        opt(fl.entrance.as_ref().map(|e| &e[..])),
        opt(fl.dungeon_pos.as_ref().map(|d| &d[..])),
        nums(&fl.start),
        nums(&fl.start_pos),
        fl.rng.seed,
        fl.rng.count
    )
}

fn words_hex(v: impl IntoIterator<Item = u32>) -> String {
    let mut s = String::new();
    for x in v {
        write!(s, "{x:08x}").unwrap();
    }
    s
}

fn render(tables: &Tables, p: &Params, light: &Light) -> String {
    let fl = match field::generate(tables, p) {
        Ok(f) => f,
        Err(e) => return format!("{{\"error\": \"{e}\"}}"),
    };
    let normals = fl.vertex_normals();
    let colours = fl.vertex_colours(light);
    let mut tiles = Vec::with_capacity(1600);
    for x in 0..40 {
        for y in 0..40 {
            let t = fl.tile(tables, x, y, 600f32.to_bits(), Some(&colours));
            tiles.push(format!(
                "[{}, {}, {}, {}]",
                t.visible,
                nums(&t.pos),
                list(&t.z, |(_, z)| z.to_string()),
                list(&t.colours, |(_, c)| format!("[{}, {}, {}]", c[0], c[1], c[2]))
            ));
        }
    }
    let covers = list(&fl.covers, |c| {
        let m = fl.cover_mesh(tables, c, 300f32.to_bits(), Some(&colours));
        format!(
            "[{}, {}, {}]",
            nums(&m.pos),
            list(&m.z, |(_, z)| z.to_string()),
            list(&m.colours, |(_, c)| format!("[{}, {}, {}]", c[0], c[1], c[2]))
        )
    });
    let heights = list(height_points(), |[x, y]| fl.get_height(x.to_bits(), y.to_bits()).to_string());
    format!(
        "{{\"dirc\": {}, \"direction\": {}, \"ambient\": {}, \"colour\": {}, \"normals\": \"{}\", \
         \"colours\": \"{}\", \"tiles\": [{}], \"covers\": {covers}, \"heights\": {heights}}}",
        nums(&light.dirc()),
        nums(&light.direction()),
        nums(&light.ambient_rgb()),
        nums(&light.colour_rgb()),
        words_hex(normals.iter().flatten().copied()),
        words_hex(colours.iter().flatten().copied()),
        tiles.join(", ")
    )
}
