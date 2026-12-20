//! The pad as the harnesses send it, read as a probe argument. Included by
//! the probes with `#[path]`.

#![allow(dead_code)]

use piney_probe::{Arg, Error, Radix, Words};
use piney_world::camera::CamPad;

/// `direct push powL dircL powR dircR pow[12]`.
pub struct Pad(pub CamPad);

impl Arg for Pad {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Pad, Error> {
        Ok(Pad(CamPad {
            direct: u32::take(w, radix)?,
            push: u32::take(w, radix)?,
            pow_l: u8::take(w, radix)?,
            dirc_l: u32::take(w, radix)?,
            pow_r: u8::take(w, radix)?,
            dirc_r: u32::take(w, radix)?,
            pow: <[u8; 12]>::take(w, radix)?,
        }))
    }
}

/// A trailing pad, or none (the pad at rest).
pub fn pad(p: Option<Pad>) -> CamPad {
    p.map_or_else(CamPad::default, |p| p.0)
}
