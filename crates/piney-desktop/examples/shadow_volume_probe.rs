//! Answers `tools/test_shadow_rs.py`: one shadow draw a line (the points, the
//! triangles, then as f32 bit patterns in hex the scale, the world matrix,
//! the view's `world_screen` and `view_screen`, near, far, the clip, the
//! light, the length, then the mode, tw and th, then the two depths the
//! buffer is counted against, and optionally the owner's `ccObj::Draw`:
//! 1 its `_SetLWMatrix`, or 2 and four words its model's checked greatest
//! corner), and one line back: the box `ccBbox_SetBox` gives, whether the
//! draw goes on and VU0's vf21 after the check, each GIF packet VU1 kicks,
//! and the buffer's nonzero counts at each depth. VU0's vf21 and VU1's
//! memory carry from one draw to the next, as on the console.

use std::fmt::Write as _;
use std::io::{BufRead, Write};

use piney_data::model::{Kind, Mmat};
use piney_data::shadow::ShadowMesh;
use piney_desktop::draw::shadow::{
    Mode, Params, Prelude, ShadowView, Vf21, Vu1Carry, draw, gs_triangles, kicks, model_box,
};
use piney_probe::{Arg, Error, Radix, Words};

/// One draw: the shape, the floats, the mode, tw and th, the two depths,
/// then the owner's `ccObj::Draw` if any.
#[derive(Arg)]
struct Request {
    shape: Shape,
    #[command(hex)]
    floats: Floats,
    mode: u8,
    tw: u8,
    th: u8,
    depths: [u32; 2],
    owner: Option<Owner>,
}

/// The scale, the world matrix, the view's `world_screen` and
/// `view_screen`, near, far, the clip, the light and the length: f32 bit
/// patterns.
#[derive(Arg)]
struct Floats {
    scale: u32,
    local_world: [[u32; 4]; 4],
    world_screen: [[u32; 4]; 4],
    view_screen: [[u32; 4]; 4],
    near: u32,
    far: u32,
    clip: [u32; 4],
    light: [u32; 4],
    length: u32,
}

/// 1: its `_SetLWMatrix`; 2 and four words: its model's checked greatest
/// corner; anything else, nothing.
struct Owner(Prelude);

impl Arg for Owner {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Owner, Error> {
        Ok(Owner(match u32::take(w, radix)? {
            1 => Prelude { parent: true, checked: None },
            2 => Prelude { parent: true, checked: Some(<[u32; 4]>::take(w, radix)?) },
            _ => Prelude::default(),
        }))
    }
}

/// `N T`, then the N points `x y z` and the T triangles `a b c`.
struct Shape(Mmat);

impl Arg for Shape {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Shape, Error> {
        let (n, t) = <(usize, usize)>::take(w, radix)?;
        let positions = (0..n).map(|_| <[i16; 3]>::take(w, radix)).collect::<Result<_, _>>()?;
        let triangles = (0..t).map(|_| <[u32; 3]>::take(w, radix)).collect::<Result<_, _>>()?;
        Ok(Shape(Mmat {
            kind: Kind::Shadow,
            name: None,
            material: None,
            slot: None,
            positions,
            normals: Vec::new(),
            flags: Vec::new(),
            colours: Vec::new(),
            uvs: Vec::new(),
            skin: Vec::new(),
            triangles,
        }))
    }
}

fn main() {
    let alpha = piney_data::tables::kanji::shared().alpha_blend_tbl;
    let (mut vf21, mut carry) = (Vf21::Known([0; 4]), Vu1Carry::default());
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let q: Request = piney_probe::record(&line, Radix::Dec).unwrap_or_else(|e| panic!("bad request {line}: {e}"));
        let (mm, f) = (q.shape.0, q.floats);
        let (scale, local_world, light, length) = (f.scale, f.local_world, f.light, f.length);
        let Some(mesh) = ShadowMesh::build(&mm) else {
            writeln!(out, "R").unwrap();
            continue;
        };
        let view = ShadowView {
            world_screen: f.world_screen,
            view_screen: f.view_screen,
            near: f.near,
            far: f.far,
            clip: f.clip,
            offset: [0.0; 2],
        };
        let mode = Mode::of(q.mode).expect("a mode the code sets");
        let p = Params { scale, local_world, light, length, mode, tw: q.tw, th: q.th };
        let mut w = String::new();
        for x in model_box(&mesh, scale).as_flattened() {
            write!(w, "{x:08x} ").unwrap();
        }
        let prelude = q.owner.map_or_else(Prelude::default, |o| o.0);
        vf21 = prelude.vf21(vf21, &view, &local_world);
        let setup = draw(&mesh, &view, &p, alpha, &mut vf21);
        write!(w, "{}", u8::from(setup.is_some())).unwrap();
        let Vf21::Known(after) = vf21 else { unreachable!("a check leaves its corner") };
        for x in after {
            write!(w, " {x:08x}").unwrap();
        }
        let packets = setup.as_ref().map(|s| kicks(&mesh, s, &mut carry)).unwrap_or_default();
        write!(w, " {}", packets.len()).unwrap();
        for k in packets.iter().map(|k| k.words()) {
            write!(w, " {}", k.len()).unwrap();
            for q in &k {
                write!(w, " {:08x} {:08x} {:08x} {:08x}", q[0], q[1], q[2], q[3]).unwrap();
            }
        }
        let (size_w, size_h) = (1usize << p.tw, 1usize << p.th);
        let tris = setup.map(|s| gs_triangles(&packets, s.offset, alpha[1])).unwrap_or_default();
        for depth in q.depths {
            let mut count = vec![0i32; size_w * size_h];
            for tri in &tris {
                tri.pixels(size_w, size_h, |x, y, z| {
                    if z > depth {
                        count[y * size_w + x] += if tri.add { 1 } else { -1 };
                    }
                });
            }
            let nonzero: Vec<(usize, i32)> = count.iter().copied().enumerate().filter(|&(_, c)| c != 0).collect();
            write!(w, " {}", nonzero.len()).unwrap();
            for (i, c) in nonzero {
                write!(w, " {i}:{c}").unwrap();
            }
        }
        writeln!(out, "{w}").unwrap();
        out.flush().unwrap();
    }
}
