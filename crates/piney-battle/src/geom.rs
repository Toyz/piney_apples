//! The EE arithmetic the motion layer computes with, in one place: the
//! FPU's scalar operations ([`piney_data::field::ee`]), newlib's maths
//! ([`piney_data::libm`]), libvu0's routines ([`piney_data::vu0`]) and the
//! engine's `cc` maths ([`piney_data::cc`]), on raw bit patterns.

pub use piney_data::field::ee::{add, cmp, div, eq, from_int, le, lt, mul, sqrt, sub, to_int};
pub use piney_data::libm::{atan2f, cosf, fabsf, neg, sinf, sqrtf};
pub use piney_data::vu0::{
    F, M4, ONE, UNIT, V4, apply, dot, mul_matrix, normalize, rot_matrix, rot_matrix_x, rot_matrix_y, rot_matrix_z,
    trans_matrix, vadd, vscale, vscale_xyz, vsub,
};

pub use piney_data::cc::*;
