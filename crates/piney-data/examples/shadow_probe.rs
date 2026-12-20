//! Answers `tools/test_shadow_rs.py`: one shadow mmat a line, what
//! `ShadowMesh::build` makes of it, one line back.
//!
//! ```text
//! request   N T  x y z (N times)  a b c (T times)
//! answer    R                                  (refused)
//!           NN x y z fx fy fz ... NT a b c face ... NE v0 v1 faceA faceB ...
//! ```
//!
//! Each direction is its integer cross product and the floats VU1 is sent
//! (`shadow::direction`, as bits).

use std::io::{BufRead, Write};

use piney_data::model::{Kind, Mmat};
use piney_data::shadow::{ShadowMesh, direction};
use piney_probe::{Arg, Error, Radix, Words};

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
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let Shape(mm) = piney_probe::record(&line, Radix::Dec).unwrap_or_else(|e| panic!("bad request {line}: {e}"));
        let Some(s) = ShadowMesh::build(&mm) else {
            writeln!(out, "R").unwrap();
            continue;
        };
        let mut w = format!("{}", s.normals.len());
        for n in &s.normals {
            let f = direction(*n);
            w += &format!(" {} {} {} {} {} {}", n[0], n[1], n[2], f[0], f[1], f[2]);
        }
        w += &format!(" {}", s.tris.len());
        for (v, f) in &s.tris {
            w += &format!(" {} {} {} {}", v[0], v[1], v[2], f);
        }
        w += &format!(" {}", s.edges.len());
        for e in &s.edges {
            // An open edge's second side as the stream points at it.
            let b = e.face_b.map_or(-1 - i32::from(e.face_a), i32::from);
            w += &format!(" {} {} {} {b}", e.v0, e.v1, e.face_a);
        }
        writeln!(out, "{w}").unwrap();
        out.flush().unwrap();
    }
}
