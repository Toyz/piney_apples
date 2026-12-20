//! The request words the effect probes share. Each probe takes the parts
//! it reads.
#![allow(dead_code)]

use piney_effect::{ONE, V4};
use piney_probe::{Arg, Error, Radix, Words};

/// A place: three words, w ONE.
#[derive(Clone, Copy)]
pub struct V3(pub V4);

impl Arg for V3 {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<V3, Error> {
        let [x, y, z] = w.arg(radix)?;
        Ok(V3([x, y, z, ONE]))
    }
}

/// A vector field's words: the first, then up to three more (0 when left
/// out).
#[derive(Clone, Copy)]
pub struct Quad(pub V4);

impl Arg for Quad {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Quad, Error> {
        let (x, rest): (u32, [Option<u32>; 3]) = w.arg(radix)?;
        Ok(Quad([x, rest[0].unwrap_or(0), rest[1].unwrap_or(0), rest[2].unwrap_or(0)]))
    }
}

/// A word that is all ones for none.
#[derive(Clone, Copy)]
pub struct Maybe(pub Option<u32>);

impl Arg for Maybe {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Maybe, Error> {
        let v: u32 = w.arg(radix)?;
        Ok(Maybe((v != u32::MAX).then_some(v)))
    }
}
