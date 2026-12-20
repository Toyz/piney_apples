//! Answers `tools/test_morph_rs.py`: one request a line, the rigid positions
//! `Model::morph` gives, one line of numbers back. A request is `BASE_SCALE N
//! K`, N base positions `x y z`, then K times `SCALE WEIGHT` and N positions;
//! the answer is N positions. Scales and weights are f32 bit patterns in hex.

use std::io::{BufRead, Write};

use piney_data::model::{Kind, Mmat, Model};
use piney_probe::{Arg, Error, Radix, Words};

fn model(scale: f32, positions: Vec<[i16; 3]>) -> Model {
    let mmat = Mmat {
        kind: Kind::Rigid,
        name: None,
        material: None,
        slot: None,
        positions,
        normals: Vec::new(),
        flags: Vec::new(),
        colours: Vec::new(),
        uvs: Vec::new(),
        skin: Vec::new(),
        triangles: Vec::new(),
    };
    Model { offset: 0, end: 0, object: 0, scale, mtype: 0, flag: 0, zoffs: 0, mmats: vec![mmat] }
}

/// A request: the base model, then each target and its weight.
struct Morph {
    base: Model,
    targets: Vec<(Model, f32)>,
}

impl Arg for Morph {
    fn take(w: &mut Words<'_>, _: Radix) -> Result<Morph, Error> {
        let bits = |w: &mut Words<'_>| u32::take(w, Radix::Hex).map(f32::from_bits);
        let base_scale = bits(w)?;
        let (n, k) = <(usize, usize)>::take(w, Radix::Dec)?;
        let positions =
            |w: &mut Words<'_>| (0..n).map(|_| <[i16; 3]>::take(w, Radix::Dec)).collect::<Result<Vec<_>, _>>();
        let base = model(base_scale, positions(w)?);
        let targets = (0..k)
            .map(|_| {
                let (scale, weight) = (bits(w)?, bits(w)?);
                Ok((model(scale, positions(w)?), weight))
            })
            .collect::<Result<_, Error>>()?;
        Ok(Morph { base, targets })
    }
}

fn main() {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let Morph { base, targets } =
            piney_probe::record(&line, Radix::Dec).unwrap_or_else(|e| panic!("bad request {line}: {e}"));
        let targets: Vec<(&Model, f32)> = targets.iter().map(|(m, w)| (m, *w)).collect();
        let m = base.morph(0, &targets).unwrap();
        let s: Vec<String> = m.iter().flatten().map(|v| v.to_string()).collect();
        writeln!(out, "{}", s.join(" ")).unwrap();
    }
}
