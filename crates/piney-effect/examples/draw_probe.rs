//! Answers `tools/test_effect_draw_rs.py`: `ccEff::Draw` and `mc_DrawEff` as
//! the port runs them ([`Eff::packet`], [`Eff::render`]) on the sprites it is
//! sent, one JSON line each, so the test can compare them with the game's own
//! `Draw` in eemu and `mc_DrawEff` in `tools/vu.py` (`draw_probe ISO <
//! requests`). Numbers are hex; floats travel as their bit patterns, matrices
//! as 16 words, column by column. The requests are `view`, `env`, `eff`,
//! `clump` and `anm`, with the arguments the test sends.

use std::io::BufRead;

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_desktop::draw::layers::Layers;
use piney_effect::Effects;
use piney_effect::draw::Camera;
use piney_effect::eff::Eff;
use piney_effect::files::ObjRef;
use piney_effect::nodes;
use piney_effect::sprite::{self, Packet};
use piney_probe::Command;
use piney_render::{AlphaTest, Cmd, PrimKind, TexRef};
use piney_world::chara::pose::Play;

fn list<T: ToString>(v: &[T]) -> String {
    format!("[{}]", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

/// A matrix, sixteen words column by column.
type Mat = [[u32; 4]; 4];

/// The harness's requests, numbers in hex.
#[derive(Command)]
#[command(hex)]
enum Req {
    View {
        world_view: Mat,
        world_screen: Mat,
    },
    Env {
        near: u32,
        far: u32,
        fog: [u32; 5],
        tex1: u64,
        zbuf: u64,
    },
    /// An effect chunk's sprite: its file, chunk and pattern, then the
    /// sprite's members.
    Eff {
        file: usize,
        chunk: usize,
        pat: u16,
        rect: [u32; 4],
        pos: [u32; 4],
        scale: [u32; 2],
        rotate: u32,
        color: u32,
        transparency: u32,
        wh: u32,
        alpha: u64,
        test: u64,
        flag: u16,
        prim: u16,
    },
    /// An object of a file drawn as a clump.
    Clump {
        file: usize,
        object: String,
        matrix: Mat,
        alpha: u32,
    },
    /// An object animated by its own clip, FRAMES frames at SPEED.
    Anm {
        file: usize,
        object: String,
        frames: u32,
        speed: u32,
        matrix: Mat,
        alpha: u32,
    },
}

fn packet(p: &Option<Packet>) -> String {
    let Some(p) = p else { return "null".into() };
    let gs = match &p.gs {
        None => "null".into(),
        Some(g) => {
            let verts: Vec<String> =
                g.verts.iter().map(|v| list(&[v.s, v.t, u32::from(v.x), u32::from(v.y), v.z])).collect();
            format!(
                "{{\"alpha\": {}, \"test\": {}, \"tex1\": {}, \"clamp\": {}, \"tex0fmt\": {}, \"tex\": {}, \"rgbaq\": {}, \
                 \"fogcol\": {}, \"zbuf\": {}, \"prim\": {}, \"fog\": {}, \"verts\": [{}]}}",
                g.alpha,
                g.test,
                g.tex1,
                g.clamp,
                g.tex.map_or(0, |t| t.tex0_format()),
                g.tex.map_or("null".into(), |t| list(&[t.texture, t.clut])),
                g.rgbaq,
                g.fog_color,
                g.zbuf,
                g.prim,
                g.fog,
                verts.join(", ")
            )
        }
    };
    format!("{{\"key\": {}, \"m\": {}, \"gs\": {}}}", p.key, list(&p.matrix.concat()), gs)
}

fn prims(layers: Layers) -> String {
    let out: Vec<String> = layers
        .flatten()
        .iter()
        .map(|c| {
            let Cmd::Prim(p) = c else { return "\"model\"".into() };
            let s = &p.state;
            let atest = match s.alpha_test {
                AlphaTest::Off => "null".into(),
                AlphaTest::On { method, reference, fail } => list(&[method as u32, u32::from(reference), fail as u32]),
            };
            let tex = match &s.texture {
                None => "null".into(),
                Some(t) => {
                    let TexRef::Ccs { file, texture, clut } = &t.tex else { panic!("not a scene file texture") };
                    format!(
                        "[\"{file}\", {texture}, {clut}, {}, {}, {}, {}]",
                        t.func as u32,
                        u32::from(t.use_alpha),
                        matches!(t.filter, piney_render::Filter::Linear) as u32,
                        matches!(t.wrap, piney_render::Wrap::Clamp) as u32
                    )
                }
            };
            let verts: Vec<String> = p
                .verts
                .iter()
                .map(|v| list(&[v.x.to_bits(), v.y.to_bits(), v.z, v.u.to_bits(), v.v.to_bits(), u32::from_le_bytes(v.rgba.0)]))
                .collect();
            format!(
                "{{\"kind\": {}, \"gouraud\": {}, \"blend\": {}, \"atest\": {atest}, \"depth\": [{}, {}], \"tex\": {tex}, \
                 \"verts\": [{}]}}",
                match p.kind {
                    PrimKind::Sprite => 6,
                    PrimKind::Triangles => 3,
                    PrimKind::Strip => 4,
                    PrimKind::Fan => 5,
                },
                u32::from(p.gouraud),
                s.blend.map_or("null".into(), |b| b.to_reg().to_string()),
                s.depth.test as u32,
                u32::from(s.depth.write),
                verts.join(", ")
            )
        })
        .collect();
    format!("[{}]", out.join(", "))
}

fn main() {
    let iso_path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
    let mut iso = Iso::open(&iso_path).unwrap();
    let archive = Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap();
    let mut fx = Effects::new(&archive, iso.volume().unwrap()).unwrap();
    // The magic portal's file after the effect files (as the field adds
    // it): its circle and its two animations are drawn the effects' way.
    piney_effect::files::Assets::add_file(&mut fx.assets, &archive, piney_effect::portal::FILE).unwrap();
    let mut camera = Camera::default();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        if line.trim().is_empty() {
            continue;
        }
        match Req::parse(&line).expect("a request") {
            Req::View { world_view, world_screen } => {
                camera.world_view = world_view;
                camera.world_screen = world_screen;
                println!("{{\"fview\": {}}}", list(&sprite::fview(&camera.world_view).concat()));
            }
            Req::Env { near, far, fog: [a, b, c, d, colour], tex1, zbuf } => {
                let e = &mut camera.env;
                e.near = near;
                e.far = far;
                e.set_fog(a, b, c, d, colour);
                e.tex1 = tex1;
                e.zbuf = zbuf;
                println!("{{\"fog\": {}}}", list(&[e.fog_min, e.fog_max, e.fog_a, e.fog_b, e.fog_color]));
            }
            Req::Eff {
                file,
                chunk,
                pat,
                rect: [x0, y0, x1, y1],
                pos,
                scale: [scale_x, scale_y],
                rotate,
                color,
                transparency,
                wh,
                alpha,
                test,
                flag,
                prim,
            } => {
                let c = &fx.assets.effs[file][chunk];
                let e = Eff {
                    file,
                    chunk,
                    x0,
                    y0,
                    x1,
                    y1,
                    pos,
                    scale_x,
                    scale_y,
                    rotate,
                    color,
                    pat_num: c.pat_num(),
                    zoffs: c.zoffs,
                    transparency,
                    wh,
                    alpha,
                    test,
                    flag,
                    prim,
                    clut: None,
                };
                let p = e.packet(&fx.assets, pat, &camera);
                let mut layers = Layers::default();
                e.render(&fx.assets, &mut layers, 20, pat, &camera);
                println!("{{\"packet\": {}, \"prims\": {}}}", packet(&p), prims(layers));
            }
            r @ (Req::Clump { .. } | Req::Anm { .. }) => {
                let (Req::Clump { file, ref object, .. } | Req::Anm { file, ref object, .. }) = r else {
                    unreachable!()
                };
                let f = &fx.assets.files[file];
                let obj = ObjRef { file, object: f.ccs.find_object(object).unwrap() };
                let draws = match r {
                    Req::Anm { ref object, frames, speed, matrix, alpha, .. } => {
                        let mut play = Play::new(f, object).unwrap();
                        play.frame_spd = speed;
                        for _ in 0..frames {
                            play.forward(f);
                        }
                        nodes::anm(&fx.assets, obj, &play, &matrix, alpha)
                    }
                    Req::Clump { matrix, alpha, .. } => nodes::clump(&fx.assets, obj, &matrix, alpha),
                    _ => unreachable!("clump or anm"),
                };
                let name = |o: u32| f.ccs.object_name(o).unwrap_or("");
                let out: Vec<String> = draws
                    .iter()
                    .map(|d| {
                        format!(
                            "[\"{}\", \"{}\", {}, {}]",
                            name(d.obj),
                            name(d.model),
                            list(&d.world.concat()),
                            d.alpha
                        )
                    })
                    .collect();
                println!("[{}]", out.join(", "));
            }
        }
    }
}
