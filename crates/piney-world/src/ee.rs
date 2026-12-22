//! The EE's single-precision arithmetic as the field code uses it: the FPU's
//! scalar operations ([`piney_data::field::ee`]), newlib's maths
//! ([`piney_data::libm`]) and `libvu0`'s macro-mode vector routines, on raw bit
//! patterns so the results are the game's to the bit. VU0 follows the FPU's
//! rules here (no denormals, no infinities, truncated); its multiply-adds round
//! the product first. The engine's `cc` maths come from [`piney_data::cc`].

pub use piney_data::cc::*;
pub use piney_data::field::ee::{add, cmp, div, eq, from_int, le, lt, mul, sqrt, sub, to_int};
pub use piney_data::libm::{atan2f, cosf, dsqrt_on, fabsf, fmodf, neg, sinf, sqrtf, sqrtf_on, tanf};
pub use piney_data::vu0::{F, ONE, Rows, V4, apply, cross, dot, normalize, vadd, vscale, vscale_xyz, vsub};

/// `sqrt(dx dx + dy dy)` in double (`mula`, `madd` in singles, then
/// `fptodp`, `sqrt`, `dptofp`): the ground distance the statics, objects,
/// clouds and fireflies measure; `sqrt.s` from Outbreak on ([`dsqrt_on`]).
pub fn ground_dist(volume: piney_data::volume::Volume, dx: F, dy: F) -> F {
    dsqrt_on(volume, add(mul(dx, dx), mul(dy, dy)))
}

pub const ZERO: F = 0;

/// `vftoi12(x)`: fixed point with 12 fraction bits, as the 16 bits a
/// material's UV offset keeps.
pub fn vftoi12(x: F) -> u16 {
    (to_int(mul(x, 0x4580_0000)) & 0xffff) as u16
}

/// A vector's x, y, z as floats, for drawing.
pub fn f3(v: V4) -> [f32; 3] {
    [f(v[0]), f(v[1]), f(v[2])]
}

/// Bits to an `f32`, for reporting and drawing.
pub fn f(x: F) -> f32 {
    f32::from_bits(x)
}

/// `sceVu0RotTransPers(out, m, v, 0)`: [`apply`], x, y and z times
/// `Q = 1 / w`, then `vftoi4` (fixed point with 4 fraction bits) of all
/// four.
pub fn rot_trans_pers(m: &[V4; 4], v: V4) -> [i32; 4] {
    on_screen(apply(m, v))
}

/// [`rot_trans_pers`] past its matrix, for many points through one
/// ([`Rows`]).
pub fn on_screen(p: V4) -> [i32; 4] {
    let [x, y, z, _] = vscale(p, div(ONE, p[3]));
    vscale([x, y, z, p[3]], 0x4180_0000).map(to_int)
}
