//! The enemies' weapon controller ([`piney_battle::enemy::weapon::WeaponCtrl`])
//! driven line by line for `tools/test_enemy_weapon_rs.py`, which runs the
//! game's own `ccEnemyWeaponCtrl` in eemu and compares: `new` (a controller
//! over `ccEnemyWpInfo` rows), `chunk` (a chunk's place and turn), `mat` (the
//! node's matrix), `note` and `ctrl` (with `AT = DISP ACT CNT ATK ATTR` and
//! the camera's rotation). Each line answers `{"w": [weapon...], "out":
//! [...]}`; `cont` (makePacket's test on a pair) answers `{"cont": bool}`.
//! ccTransPosFW2LW is (x + 0.5, y - 0.25, z, w), as the harness hooks it.

use std::collections::BTreeMap;
use std::io::{BufRead, Write};

use piney_battle::enemy::weapon::{Pair, Weapon, WeaponAt, WeaponCtrl, WeaponOut, WeaponWorld, WpInfo};
use piney_battle::geom::{self, M4, V4};
use piney_battle::gimmick::prim::{RadOut, RadWorld, Radiate};
use piney_battle::world::Note;
use piney_data::volume::Volume;
use piney_probe::{Arg, Command, Error, HexBytes, Radix, Words};

struct World {
    mats: BTreeMap<String, Option<M4>>,
    chunks: BTreeMap<String, (V4, V4)>,
    cam: V4,
}

impl RadWorld for World {
    fn fw2lw(&mut self, p: V4) -> V4 {
        [geom::add(p[0], 0x3f00_0000), geom::add(p[1], 0xbe80_0000), p[2], p[3]]
    }

    fn rand(&mut self) -> i32 {
        panic!("the weapons draw no random number")
    }

    fn camera_rot(&mut self) -> V4 {
        self.cam
    }
}

impl WeaponWorld for World {
    fn node_matrix(&mut self, name: &str, _ext: bool) -> Option<M4> {
        self.mats.get(name).copied().flatten()
    }

    fn chunk(&mut self, name: &str) -> Option<(V4, V4)> {
        self.chunks.get(name).copied()
    }
}

#[derive(Command)]
enum Req {
    /// `new ROW...`, each row `INFO:NAME:NAME2` in hex.
    New(Vec<Row>),
    /// `chunk NAME ROT[8]`: a chunk's place and turn.
    #[command(hex)]
    Chunk(Name, [u32; 4], [u32; 4]),
    /// `mat NAME M[16]`, or `none` for a node the model lacks.
    #[command(hex)]
    Mat(Name, Mat),
    Note(i64, i64, At),
    Ctrl(At, #[command(hex)] V4),
    /// `cont CONT X0 Y0 Z0 X1 Y1 Z1` (hex words): makePacket's test.
    Cont(bool, #[command(hex)] [u32; 6]),
}

/// A node's or chunk's name, its bytes in hex.
struct Name(String);

impl Arg for Name {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Name, Error> {
        let HexBytes(b) = HexBytes::take(w, radix)?;
        String::from_utf8(b).map(Name).map_err(|e| Error::Bad { what: "name", word: e.to_string() })
    }
}

/// One `ccEnemyWpInfo` row: its bytes and its two names, `:` between.
struct Row(WpInfo);

impl Arg for Row {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Row, Error> {
        let word = w.word("a row")?;
        // A part may be empty: a row without a name.
        let bytes = |p: &str| match p {
            "" => Ok(Vec::new()),
            p => HexBytes::take(&mut Words::new(p), radix).map(|b| b.0),
        };
        let mut parts = word.split(':').map(bytes);
        let mut next = || parts.next().unwrap_or(Err(Error::Missing { what: "a row's part" }));
        let (info, name, name2) = (next()?, next()?, next()?);
        let text = |b: Vec<u8>| String::from_utf8(b).map_err(|e| Error::Bad { what: "row name", word: e.to_string() });
        Ok(Row(WpInfo::from_bytes(&info, text(name)?, text(name2)?)))
    }
}

/// A node's matrix, or none.
struct Mat(Option<M4>);

impl Arg for Mat {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Mat, Error> {
        if w.peek() == Some("none") {
            w.word("none")?;
            return Ok(Mat(None));
        }
        M4::take(w, radix).map(|m| Mat(Some(m)))
    }
}

/// `DISP ACT CNT ATK ATTR`.
#[derive(Arg)]
struct At {
    disp_sw: bool,
    act_num: i16,
    act_cnt: i16,
    atk_num: i16,
    attr: i32,
}

impl From<&At> for WeaponAt {
    fn from(a: &At) -> WeaponAt {
        WeaponAt { disp_sw: a.disp_sw, act_num: a.act_num, act_cnt: a.act_cnt, atk_num: a.atk_num, attr: a.attr }
    }
}

fn list<T: ToString>(v: impl IntoIterator<Item = T>) -> String {
    let parts: Vec<String> = v.into_iter().map(|x| x.to_string()).collect();
    format!("[{}]", parts.join(","))
}

fn ix(v: Option<usize>) -> i64 {
    v.map_or(-1, |k| k as i64)
}

fn rad_vec(r: &Radiate) -> Vec<i64> {
    let mut v = vec![i64::from(u8::from(r.rad_flag) | u8::from(r.lgt_flag) << 1), i64::from(r.ty), i64::from(r.pnum)];
    v.extend(
        [r.center, r.scale, r.lscale, r.angle, r.bank, r.alpha, r.length, r.width, r.fzoom, r.dp_length, r.dp_bank]
            .map(i64::from),
    );
    v.push(i64::from(r.packet));
    v.extend(r.pos.map(i64::from));
    v.extend(r.rot.map(i64::from));
    v.extend([r.attr, r.life, r.act_num, r.act_cnt].map(i64::from));
    v.extend(r.param.map(i64::from));
    let l = &r.light;
    v.extend(l.matrix.iter().flatten().map(|&x| i64::from(x)));
    v.extend([i64::from(l.mat_calc), i64::from(l.rgb), i64::from(l.intensity)]);
    v.extend([l.far_start, l.far_end, l.far_end2].map(i64::from));
    for p in &r.parts {
        v.extend([i64::from(p.col0), i64::from(p.col1)]);
        for q in &p.vert {
            v.push(i64::from(q.color));
            v.extend(q.pos.map(i64::from));
        }
    }
    v
}

/// A weapon as the harness reads it from memory.
fn weapon_vec(w: &Weapon) -> String {
    let mut head = vec![
        i64::from(u8::from(w.ext) | u8::from(w.on) << 1 | u8::from(w.skill) << 2),
        i64::from(w.flags),
        i64::from(w.attr),
        i64::from(w.edges),
    ];
    head.extend(w.rate.map(i64::from));
    head.extend([ix(w.newest), ix(w.oldest), i64::from(w.count), i64::from(w.rad_life)]);
    head.extend(w.packet.map(i64::from));
    let n = usize::try_from(w.edges).unwrap_or(0).min(4);
    let cells: Vec<String> = w
        .cells
        .iter()
        .map(|c| {
            let mut v = vec![i64::from(c.between), i64::from(c.life), i64::from(c.alpha), ix(c.newer), ix(c.older)];
            for p in &c.vert[..n] {
                v.extend([i64::from(p.drawn), i64::from(p.color)]);
                v.extend(p.pos.map(i64::from));
            }
            list(v)
        })
        .collect();
    format!("[{},{},{}]", list(head), list(cells), list(rad_vec(&w.rad)))
}

fn pairs(p: &Option<Vec<Pair>>) -> String {
    match p {
        None => "null".into(),
        Some(v) => list(v.iter().map(|q| {
            let mut x: Vec<i64> = q.pos[0].iter().chain(&q.pos[1]).map(|&a| i64::from(a)).collect();
            x.extend([i64::from(q.color[0]), i64::from(q.color[1]), i64::from(q.cont)]);
            list(x)
        })),
    }
}

fn out_vec(o: &WeaponOut) -> String {
    match o {
        WeaponOut::Trail { weapon, polys, lines } => {
            format!("[\"trail\",{},{},{}]", weapon, pairs(polys), pairs(lines))
        }
        WeaponOut::Rad { out: RadOut::LightOn(l), .. } => {
            let mut v: Vec<i64> = l.matrix.iter().flatten().map(|&x| i64::from(x)).collect();
            v.extend([i64::from(l.mat_calc), i64::from(l.rgb), i64::from(l.intensity)]);
            format!("[\"light_on\",{}]", list(v))
        }
        WeaponOut::Rad { out: RadOut::LightOff, .. } => "[\"light_off\"]".into(),
        WeaponOut::Rad { out: RadOut::Draw(_), .. } => "[\"rays\"]".into(),
    }
}

fn main() {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    let mut world = World { mats: BTreeMap::new(), chunks: BTreeMap::new(), cam: [0; 4] };
    let disc = std::env::args().nth(1).expect("the disc's directory name");
    let volume = Volume::from_dir(&disc).expect("a disc");
    let mut ctrl = WeaponCtrl::default();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        let mut out = Vec::new();
        match Req::parse(&line).unwrap_or_else(|e| panic!("{e}: {line}")) {
            Req::New(rows) => ctrl = WeaponCtrl::new(volume, rows.into_iter().map(|r| r.0).collect()),
            Req::Mat(Name(name), Mat(m)) => {
                world.mats.insert(name, m);
            }
            Req::Chunk(Name(name), a, b) => {
                world.chunks.insert(name, (a, b));
            }
            Req::Note(event, param, at) => {
                ctrl.note(&WeaponAt::from(&at), Note { event: event as u32, param: param as u32 });
            }
            Req::Ctrl(at, cam) => {
                world.cam = cam;
                ctrl.ctrl(&WeaponAt::from(&at), &mut world, &mut out);
            }
            Req::Cont(cont, w) => {
                let w = w.map(|x| x as i32);
                let pair = [[w[0], w[1], w[2], 0], [w[3], w[4], w[5], 0]];
                let on = piney_battle::gimmick::prim::pair_continues(pair, cont);
                writeln!(stdout, "{{\"cont\":{on}}}").unwrap();
                stdout.flush().unwrap();
                continue;
            }
        }
        let ws: Vec<String> = ctrl.weapons.iter().map(weapon_vec).collect();
        let os: Vec<String> = out.iter().map(out_vec).collect();
        writeln!(stdout, "{{\"w\":[{}],\"out\":[{}]}}", ws.join(","), os.join(",")).unwrap();
        stdout.flush().unwrap();
    }
}
