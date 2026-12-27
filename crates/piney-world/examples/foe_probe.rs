//! Answers `tools/test_foe_rs.py` (`foe_probe ISO < requests`: `look`, `pose`,
//! `circle`, `draw` - an enemy row's files, its clump posed, the portal's,
//! and `ccChar::Draw`'s decisions) and renders enemies and a magic portal to
//! PNG (`piney_world::chara::foe`): `foe_probe ISO --shot OUT [--rows 130,151,...]
//! [--frame N] [--circle ANIM,N] [--dist D] [--pitch P] [--yaw Y] [--dead
//! ROW] [--flash ROW]`. Numbers hex, floats their bits.

use piney_render::Renderer as _;
use std::collections::HashMap;
use std::io::BufRead;
use std::sync::Arc;

use glam::Mat4;
use piney_battle::chara::AffectState;
use piney_battle::tables::Tables;
use piney_data::archive::Archive;
use piney_data::cc::cam_matrix;
use piney_data::field;
use piney_data::iso::Iso;
use piney_data::volume::Volume;
use piney_desktop::draw::layers::Layers;
use piney_probe::{Arg, Command};
use piney_render::Frame;
use piney_world::camera::VIEW_SCREEN;
use piney_world::chara::foe::{self, Camera, CharDraw, Circle, EnemyLook, Files, Model};
use piney_world::chara::pose::Play;
use piney_world::draw;
use piney_world::ee::{self, F, ONE, V4};
use piney_world::field::area::{self, FieldArea};

#[derive(Command)]
#[command(hex)]
enum Req {
    Look(i32),
    /// `pose ROW ANIM TIME COLS[16]`: the clump posed at the root's columns.
    Pose {
        row: i32,
        anim: String,
        time: u32,
        cols: [[u32; 4]; 4],
    },
    Circle {
        anim: String,
        time: u32,
        pos: [u32; 3],
        dirc: [u32; 3],
    },
    Index(String),
    Draw(Box<Draw>),
}

/// `ccChar::Draw`'s inputs, in the harness's order.
#[derive(Arg)]
struct Draw {
    dead: i16,
    condition_num: i32,
    effect_sw: bool,
    color_cnt: i16,
    color_rate: i16,
    color: u32,
    cond_color_cnt: i16,
    cond_color_rate: i16,
    cond_color: u32,
    pos: [u32; 3],
    width: u32,
    height: u32,
    set_transparency: u32,
    trans_dist: bool,
    hit_attribute: u32,
    player: [u32; 3],
    cam: [u32; 3],
    deg1: i16,
    eye: bool,
    town: bool,
}

fn list<T: std::fmt::Display>(v: impl IntoIterator<Item = T>) -> String {
    format!("[{}]", v.into_iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

/// Every clump node: [name, matrix bits, transparency bits].
fn nodes(m: &Model, play: &Play, root: Mat4) -> String {
    let worlds = m.worlds(play, root);
    let alphas = m.node_alphas(play);
    let ccs = &m.file().ccs;
    list(m.body.nodes.iter().map(|&n| {
        let w = worlds.get(&n).copied().unwrap_or(root);
        format!(
            "[{:?}, {}, {}]",
            ccs.object_name(n).unwrap_or("?"),
            list(w.to_cols_array().map(f32::to_bits)),
            alphas.get(&n).copied().unwrap_or(1.0).to_bits()
        )
    }))
}

fn play_at(m: &Model, anim: &str, time: u32) -> Option<Play> {
    let mut p = m.play(anim)?;
    p.time = time;
    p.posed = time;
    Some(p)
}

struct Disc {
    archive: Arc<Archive>,
    volume: Volume,
    t: Tables,
}

fn open(path: &str) -> Disc {
    let mut iso = Iso::open(path).unwrap();
    let archive = Arc::new(Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let volume = iso.volume().unwrap();
    let t = Tables::of(volume);
    Disc { archive, volume, t }
}

fn answer(d: &Disc, files: &mut Files, looks: &mut HashMap<i32, EnemyLook>, circle: &mut Option<Circle>, req: Req) {
    match req {
        Req::Look(row) => match EnemyLook::load(files, &d.t, row) {
            Ok(l) => {
                let swaps = list(l.model.swaps.iter().map(|s| format!("[{:?}, {:?}]", s.material, s.clut)));
                let second = l.second.as_ref().map_or("null".to_string(), |m| format!("{:?}", m.file().stem));
                let wait = l.clip(6).to_string();
                let wait2 = l
                    .second
                    .as_ref()
                    .map_or("null".to_string(), |_| format!("{:?}", piney_battle::enemy::races::boss_anm_name(&wait)));
                println!(
                    "{{\"row\": {row}, \"src\": {}, \"file\": {:?}, \"clump\": {:?}, \"swaps\": {swaps}, \
                         \"anim\": {wait:?}, \"second\": {second}, \"anim2\": {wait2}}}",
                    l.src,
                    l.stem(),
                    foe::CLUMP
                );
                looks.insert(row, l);
            }
            Err(e) => println!("{{\"row\": {row}, \"error\": {:?}}}", e.to_string()),
        },
        Req::Pose { row, anim, time, cols } => {
            if let std::collections::hash_map::Entry::Vacant(v) = looks.entry(row) {
                v.insert(EnemyLook::load(files, &d.t, row).unwrap());
            }
            let l = &looks[&row];
            match play_at(&l.model, &anim, time) {
                Some(p) => println!("{{\"nodes\": {}}}", nodes(&l.model, &p, piney_data::vu0::to_mat4(&cols))),
                None => println!("{{\"error\": \"no animation {anim}\"}}"),
            }
        }
        Req::Circle { anim, time, pos: [x, y, z], dirc: [dx, dy, dz] } => {
            let c = circle.get_or_insert_with(|| Circle::load(files, d.volume).unwrap());
            let (pos, dirc) = ([x, y, z, ONE], [dx, dy, dz, 0]);
            let root = Circle::root(pos, dirc);
            match play_at(&c.model, &anim, time) {
                Some(p) => println!(
                    "{{\"root\": {}, \"nodes\": {}}}",
                    list(root.iter().flatten()),
                    nodes(&c.model, &p, piney_data::vu0::to_mat4(&root))
                ),
                None => println!("{{\"error\": \"no animation {anim}\"}}"),
            }
        }
        Req::Index(file) => {
            // Each animation of a file: the objects its index names, in order.
            let f = files.get(&file).unwrap();
            let anims = f.anims.iter().map(|a| format!("[{}, {}]", a.object, list(a.objects.iter().map(|o| o.0))));
            println!("{{\"anims\": {}}}", list(anims));
        }
        Req::Draw(r) => {
            let mut a = AffectState {
                color_cnt: r.color_cnt,
                color_rate: r.color_rate,
                color: r.color,
                cond_color_cnt: r.cond_color_cnt,
                cond_color_rate: r.cond_color_rate,
                cond_color: r.cond_color,
                ..AffectState::default()
            };
            let ([px, py, pz], [cx, cy, cz], [x, y, z]) = (r.player, r.cam, r.pos);
            let cam = Camera {
                player: [px, py, pz, ONE],
                cam: [cx, cy, cz, ONE],
                deg1: r.deg1,
                eye: r.eye,
                bounds: area::BOUNDS,
                town: r.town,
                reach: 1.0,
                volume: d.volume,
            };
            let c: CharDraw = foe::char_draw_parts(
                &foe::DrawState {
                    dead: r.dead,
                    condition_num: r.condition_num,
                    tint: r.effect_sw,
                    pos: [x, y, z, ONE],
                    width: r.width,
                    height: r.height,
                    set_transparency: r.set_transparency,
                    trans_dist: r.trans_dist,
                    hit_attribute: r.hit_attribute,
                },
                &mut a,
                &cam,
            );
            let fog = c.blend.fog().map_or("null".into(), |f| {
                list([u32::from(f.f), u32::from_le_bytes([f.colour[0], f.colour[1], f.colour[2], 0])])
            });
            println!(
                "{{\"blend\": [{}, {}], \"fog\": {fog}, \"transparency\": {}, \"hide\": {}, \"shadow_alpha\": {}, \
                 \"shadow_length\": {}, \"drawn\": {}, \"shaded\": {}, \"affect\": [{}, {}, {}, {}, {}, {}]}}",
                c.blend.rate,
                c.blend.colour,
                c.transparency,
                u8::from(c.hide),
                c.shadow_alpha,
                c.shadow_length,
                u8::from(c.drawn),
                u8::from(c.shaded),
                a.color_cnt,
                a.color_rate,
                a.color,
                a.cond_color_cnt,
                a.cond_color_rate,
                a.cond_color
            );
        }
    }
}

// the shot ------------------------------------------------------------------------------

struct Shot {
    out: String,
    rows: Vec<i32>,
    frame: u32,
    circle: (String, u32),
    dist: f32,
    pitch: f32,
    yaw: f32,
    dead: Option<i32>,
    flash: Option<i32>,
}

fn at(x: f32, y: f32, z: f32) -> V4 {
    [x.to_bits(), y.to_bits(), z.to_bits(), ONE]
}

fn render(archive: Arc<Archive>, frame: &Frame) -> Result<(u32, u32, Vec<u8>), String> {
    let mut gs = piney_render_classic::Gs::headless(piney_render::Assets::new(archive)).map_err(|e| e.to_string())?;
    gs.render(frame);
    let (w, h) = gs.target_size();
    Ok((w, h, gs.read_back()))
}

/// `dispEnemy`'s matrix for an enemy at `pos` facing `dirc_z`, `yoffs` 0:
/// the facing's rotation moved to the position.
fn disp_matrix(pos: V4, dirc_z: F) -> [V4; 4] {
    let m = piney_battle::geom::rot_matrix(&piney_battle::geom::UNIT, [0, 0, dirc_z, 0]);
    piney_battle::geom::trans_matrix(&m, [pos[0], pos[1], pos[2], ONE])
}

fn shot(d: &Disc, s: &Shot) -> Result<(), Box<dyn std::error::Error>> {
    let mut files = Files::new(d.archive.clone());
    // Story area 14's field, as WORLD_MAN::GO(1) makes it.
    let params = field::Params {
        seed: 1_420_855,
        field_type: 10,
        weather: 0,
        ground: 1,
        object: 1,
        event: 14,
        protect: false,
        skip_init: false,
    };
    let mut area = FieldArea::new(&d.archive, d.volume, params, &mut piney_data::dungeon::Rng::new(params.seed))?;
    let heights = area.core.hits.heights.clone().ok_or("no heights")?;
    let ground = |x: f32, y: f32| ee::f(heights.height(x.to_bits(), y.to_bits()));
    // The portal somewhere on dry ground near the middle, the enemies round
    // it.
    let dry = |cx: f32, cy: f32| {
        (0..16).all(|k| {
            let a = std::f32::consts::TAU * k as f32 / 16.0;
            [400.0f32, 900.0, 1400.0].iter().all(|r| ground(cx + r * a.cos(), cy - 300.0 + r * a.sin()) >= 0.0)
        }) && ground(cx, cy) >= 0.0
    };
    let (cx, cy) = (0..40)
        .flat_map(|i| (0..40).map(move |j| (24000.0 + 600.0 * (i - 20) as f32, 24000.0 + 600.0 * (j - 20) as f32)))
        .filter(|&(x, y)| dry(x, y))
        .min_by(|a, b| {
            let d = |p: &(f32, f32)| (p.0 - 24000.0).hypot(p.1 - 24000.0);
            d(a).total_cmp(&d(b))
        })
        .ok_or("no dry ground")?;
    eprintln!("portal at ({cx}, {cy})");
    let cz = ground(cx, cy);
    let centre = at(cx, cy, cz + 250.0);
    let yaw = s.yaw.to_radians();
    let pitch = s.pitch.to_radians();
    let target = at(cx, cy, cz + 150.0);
    let eye = at(
        cx - s.dist * pitch.cos() * yaw.sin(),
        cy + s.dist * pitch.cos() * yaw.cos(),
        cz + 150.0 + s.dist * pitch.sin(),
    );
    let world_screen = piney_data::vu0::mul_matrix(&VIEW_SCREEN, &cam_matrix(eye, target));
    let to_screen = draw::screen(&world_screen);
    let mut layers = Layers::default();
    let player = at(cx, cy + 600.0, ground(cx, cy + 600.0));
    area.set_center(player[0], player[1]);
    area.core.hits.center = [player[0], player[1]];
    area.draw(&mut layers, to_screen, player, eye, true);
    let lights = area.core.lights.clone();
    let cam = Camera {
        player,
        cam: eye,
        deg1: 1512,
        eye: false,
        bounds: area::BOUNDS,
        town: false,
        reach: 1.0,
        volume: d.volume,
    };
    // The portal.
    let circle = Circle::load(&mut files, d.volume)?;
    if let Some(p) = play_at(&circle.model, &s.circle.0, s.circle.1 << 8) {
        let t = cam.transparency5(centre, 0, 0, foe::AREA_FAR, foe::AREA_FADE);
        circle.draw(&mut layers, to_screen, &p, [centre, [0; 4]], t, &lights);
    }
    // The enemies in a row across the view in front of the portal, facing
    // the camera (first on the left).
    let n = s.rows.len().max(1) as f32;
    for (k, &row) in s.rows.iter().enumerate() {
        let look = EnemyLook::load(&mut files, &d.t, row)?;
        let side = (k as f32 - (n - 1.0) / 2.0) * s.dist * 0.6 / n.max(3.0);
        let ahead = 0.3 * s.dist;
        let (x, y) = (cx - side * yaw.cos() - ahead * yaw.sin(), cy - side * yaw.sin() + ahead * yaw.cos());
        let pos = at(x, y, ground(x, y));
        eprintln!("row {row} {} at ({x:.0}, {y:.0}, {:.0})", look.stem(), ee::f(pos[2]));
        // Face the camera: heading 0 faces -y, growing toward +x.
        let dirc = (ee::f(eye[0]) - x).atan2(y - ee::f(eye[1]));
        let clip = look.clip(6).to_string();
        let Some(mut play) = look.play(&clip) else { continue };
        let f = s.frame % (look.model.file().anims[play.anim].frames.max(1));
        play.time = f << 8;
        play.posed = f << 8;
        let mut ch = look_char(&look, pos);
        if s.dead == Some(row) {
            ch.cond.v[piney_battle::param::cond::DEAD] = 2;
        }
        if s.flash == Some(row) {
            ch.affect.color_rate = 40;
            ch.affect.color_cnt = -4;
            ch.affect.color = 0x00ff_ffff;
        }
        let how = foe::char_draw(&mut ch, ONE, true, false, 0, &cam);
        look.draw(&mut layers, to_screen, &play, &disp_matrix(pos, dirc.to_bits()), &how, &lights);
    }
    let mut frame = Frame::new();
    frame.clear = piney_render::Rgba([0x30, 0x40, 0x60, 0x80]);
    frame.cmds = layers.flatten();
    let (w, h, rgba) = render(d.archive.clone(), &frame)?;
    std::fs::write(&s.out, piney_data::png::encode(w, h, &rgba))?;
    println!("{}: {w}x{h}, {} commands", s.out, frame.cmds.len());
    Ok(())
}

/// A battle character standing for `look`'s row at `pos`, as `ccChar::Draw`
/// reads one.
fn look_char(look: &EnemyLook, pos: V4) -> piney_battle::Char {
    let base = piney_battle::param::Base { height: look.height, width: look.width, ..Default::default() };
    let mut ch = piney_battle::Char::other(base, piney_battle::param::Elm::default());
    ch.pos = pos;
    ch.condition_num = -1;
    ch
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let iso_path = args.next().unwrap_or_else(|| "work/infection/infection.iso".into());
    let d = open(&iso_path);
    let rest: Vec<String> = args.collect();
    if rest.first().map(String::as_str) == Some("--shot") {
        let mut s = Shot {
            out: rest.get(1).cloned().unwrap_or_else(|| "foe.png".into()),
            rows: vec![130, 151, 185, 189, 219, 268, 67],
            frame: 10,
            circle: ("ANM_xmagcir1".into(), 20),
            dist: 1800.0,
            pitch: 20.0,
            yaw: 0.0,
            dead: None,
            flash: None,
        };
        let mut it = rest.iter().skip(2);
        while let Some(a) = it.next() {
            let v = it.next().ok_or("missing value")?;
            match a.as_str() {
                "--rows" => s.rows = v.split(',').map(str::parse).collect::<Result<_, _>>()?,
                "--frame" => s.frame = v.parse()?,
                "--circle" => {
                    let (name, f) = v.split_once(',').ok_or("--circle ANIM,N")?;
                    s.circle = (name.into(), f.parse()?);
                }
                "--dist" => s.dist = v.parse()?,
                "--pitch" => s.pitch = v.parse()?,
                "--yaw" => s.yaw = v.parse()?,
                "--dead" => s.dead = Some(v.parse()?),
                "--flash" => s.flash = Some(v.parse()?),
                _ => return Err(format!("unknown argument {a}").into()),
            }
        }
        return shot(&d, &s);
    }
    let mut files = Files::new(d.archive.clone());
    let mut looks = HashMap::new();
    let mut circle = None;
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let line = line?;
        match Req::parse(&line) {
            Ok(req) => answer(&d, &mut files, &mut looks, &mut circle, req),
            Err(e) => println!("{{\"error\": \"{e}\"}}"),
        }
    }
    Ok(())
}
