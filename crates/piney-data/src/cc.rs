//! The engine's `cc` maths, shared by every system: the code's pi and
//! its turns, the angle helpers (`ccGetDirc`, `ccSetDirc`, `ccSetRad`,
//! `ccPiLimit`, `RAD2DEG` ...), the distances (`ccGetDist`,
//! `ccGetDist3D`), `ccRandF`, the camera's matrix, on raw bit patterns.
//! Angles are radians in -pi..pi (0 faces -y, growing toward +x), or
//! 16-bit units where 32768 is pi (`RAD2DEG`).

use crate::field::ee::{add, div, eq, from_int, le, lt, mul, sub, to_int};
use crate::libm::{atan2f, cosf, neg, sinf, sqrtf_on};
use crate::rand::Rng;
use crate::volume::Volume;
use crate::vu0::{F, ONE, V4, cross, dot, normalize, vsub};

/// `3.14159274` (0x40490fdb), the code's pi.
pub const PI: F = 0x4049_0fdb;
pub const TWO_PI: F = 0x40c9_0fdb;
pub const HALF_PI: F = 0x3fc9_0fdb;
/// -pi/2 (`0xbfc90fdb`).
pub const NEG_HALF_PI: F = 0xbfc9_0fdb;
/// 32768.0, half a turn in `RAD2DEG`'s units.
pub const HALF_TURN: F = 0x4700_0000;
/// -1.0: the line checks' "nothing in the way".
pub const MINUS_ONE: F = 0xbf80_0000;

/// `vf0`: (0, 0, 0, 1).
pub const VF0: V4 = [0, 0, 0, ONE];

/// A constant's bits.
pub const fn k(x: f32) -> F {
    x.to_bits()
}

/// The code's `sqrtf` on the volume ([`piney_data::libm::sqrtf_on`]):
/// newlib's on Infection and Mutation, the FPU's truncating `sqrt.s` from
/// Outbreak on.
pub fn sqrt_on(volume: Volume, v: F) -> F {
    sqrtf_on(volume, v)
}

/// The ground distance between two points: `(a - b)` with the third lane
/// zeroed, the volume's `sqrtf` of the dot product (`sceVu0SubVector`,
/// `sceVu0InnerProduct`), as the AI's distances are taken.
pub fn plane_dist(volume: Volume, a: V4, b: V4) -> F {
    let d0 = sub(a[0], b[0]);
    let d1 = sub(a[1], b[1]);
    sqrt_on(volume, add(add(mul(d0, d0), mul(d1, d1)), mul(0, 0)))
}

/// The volume's `sqrtf` of a vector's dot product with itself: its length
/// (the ground distance when the third lane is zeroed).
pub fn length_on(volume: Volume, v: V4) -> F {
    sqrt_on(volume, dot(v, v))
}

/// `RAD2DEG` (main 0x001dab50): radians to the game's 16-bit angle,
/// `(short)(int)(32768 (pi + r) / pi - 32768)`.
pub fn rad2deg(r: F) -> i16 {
    let x = div(mul(HALF_TURN, add(PI, r)), PI);
    to_int(sub(x, HALF_TURN)) as i16
}

/// `DEG2RAD` (main 0x001dabb0): `pi * s / 32768`.
pub fn deg2rad(s: i16) -> F {
    div(mul(PI, from_int(i32::from(s))), HALF_TURN)
}

/// libgcc's `fptoui`: a float to an unsigned int (through `cvt.w.s`, with
/// 2^31 taken off first for the values above it).
pub fn fptoui(v: F) -> u32 {
    const TWO_31: F = 0x4f00_0000;
    if lt(v, TWO_31) { to_int(v) as u32 } else { (to_int(sub(v, TWO_31)) as u32) ^ 0x8000_0000 }
}

/// `ccGetDircChg(from, to, mode)` (main 0x001d9eb0): the turn toward `to`,
/// the short way, in 16-bit units; with a mode below 0x10000,
/// `(to - from) * 16 / mode`, at least 1, at most 24576. A mode of 0 traps
/// in the game (`__divdi3` divides by zero on purpose); here it takes the
/// whole turn, as any mode of 0x10000 or more does.
pub fn get_dirc_chg(from: i16, to: i16, mode: i32) -> i32 {
    let d = i32::from(to) - i32::from(from);
    if d == 0 {
        return 0;
    }
    let mut x = i64::from((d & 0xffff) << 4);
    let neg = x >= 0x8_0001;
    if neg {
        x = 0x10_0000 - x;
    }
    let div = i64::from(mode & 0xffff);
    if mode & 0xf_0000 == 0 && div != 0 {
        x = (x / div).max(1);
    }
    if x >= 24577 {
        x = 24576;
    }
    if neg { -x as i32 } else { x as i32 }
}

/// `ccGetDirc(a, b)` (main 0x001d9ce0): the heading from `a` to `b` on the
/// ground (0 faces -y), `atan2f(dy, dx) + pi/2` through [`pi_limit`].
pub fn get_dirc(a: V4, b: V4) -> F {
    pi_limit(add(HALF_PI, atan2f(sub(b[1], a[1]), sub(b[0], a[0]))))
}

/// `ccGetDirc0(a, b)` (main 0x001d9c50): the same through the 16-bit
/// angle, `DEG2RAD(RAD2DEG(atan2f(dy, dx)) + 16384)`.
pub fn get_dirc0(a: V4, b: V4) -> F {
    let s = rad2deg(atan2f(sub(b[1], a[1]), sub(b[0], a[0])));
    deg2rad((i32::from(s) + 16384) as i16)
}

/// `ccCheckCameraDeg(pos, deg)` (main 0x001da710) on its three points
/// already through the caller's `W2PPos`: is `p` within `deg` either side
/// of the line from the eye `c` to the point `v` it looks at, on the
/// ground? The bounds are open.
pub fn camera_deg(p: V4, c: V4, v: V4, deg: i16) -> bool {
    let a = rad2deg(atan2f(sub(p[1], c[1]), sub(p[0], c[0])));
    let b = rad2deg(atan2f(sub(v[1], c[1]), sub(v[0], c[0])));
    let d = (i32::from(deg) + (i32::from(a) - i32::from(b))) as i16;
    d > 0 && i32::from(d) < 2 * i32::from(deg)
}

/// `ccSetDirc(&r, to, mode)` (main 0x001da0b0): `r` turned toward `to` by
/// [`get_dirc_chg`]; returns the new `r`.
pub fn set_dirc(r: F, to: F, mode: i32) -> F {
    let s = rad2deg(r);
    let chg = get_dirc_chg(s, rad2deg(to), mode);
    deg2rad((i32::from(s) + chg) as i16)
}

// The enemies' motion helpers (emove) ---------------------------------------

/// -pi, as the code loads it (`0xc0490fdb`).
pub const NEG_PI: F = 0xc049_0fdb;

/// `ccPiLimit(float)` (gcmn 0x0043ad60): `v` brought into -pi..pi by one
/// turn each way: above pi a turn off, then below -pi a turn on. The
/// order does not matter (a turn off never lands below -pi, a turn on
/// never past pi; checked on every float), so every two-way wrap is this.
pub fn pi_limit(mut v: F) -> F {
    if !le(v, PI) {
        v = sub(v, TWO_PI);
    }
    if lt(v, NEG_PI) {
        v = add(v, TWO_PI);
    }
    v
}

/// `ccPiLimit(float *)` (gcmn 0x0043ace0): [`pi_limit`] in place (the
/// game stores after each step; the value is the same).
pub fn pi_limit_mut(v: &mut F) {
    *v = pi_limit(*v);
}

/// The difference `d = to - from` of two angles taken the short way round
/// as `ccSetRad` does: above pi it becomes `2 pi - d` and the turn is
/// negated after scaling (`true`), below -pi `2 pi + d`.
fn short_way(d: F) -> (F, bool) {
    if !le(d, PI) {
        (sub(TWO_PI, d), true)
    } else if lt(d, neg(PI)) {
        (add(TWO_PI, d), false)
    } else {
        (d, false)
    }
}

/// `ccSetRad(&r, to, rate)` (main 0x001da150): `r` turned toward `to` by
/// `rate` (held to -1..1) of the way, the short way round. A negative rate
/// turns toward the opposite heading (`to + pi`) by `-rate` of the way and
/// then takes the whole step; both angles are measured 0..2 pi for the
/// step, which is added to the old `r` and wrapped into -pi..pi. Nothing
/// is stored when the step is zero.
pub fn set_rad(r: &mut F, to: F, rate: F) {
    let f3 = *r;
    let mut f2 = f3;
    let mut to = to;
    let mut rate = rate;
    if !le(rate, ONE) {
        rate = ONE;
    }
    if lt(rate, MINUS_ONE) {
        rate = MINUS_ONE;
    }
    if lt(rate, 0) {
        to = pi_limit(add(to, PI));
        rate = neg(rate);
        let (d, flip) = short_way(sub(to, f2));
        let mut d = mul(d, rate);
        if flip {
            d = neg(d);
        }
        to = pi_limit(add(f2, d));
        rate = ONE;
    }
    if lt(f2, 0) {
        f2 = add(f2, TWO_PI);
    }
    if lt(to, 0) {
        to = add(to, TWO_PI);
    }
    let d = sub(to, f2);
    if eq(0, d) {
        return;
    }
    let (d, flip) = short_way(d);
    let mut d = mul(d, rate);
    if flip {
        d = neg(d);
    }
    *r = pi_limit(add(f3, d));
}

/// `ccSetDist(&v, to, rate)` (main 0x001da5d0): `v` moved `rate` of the
/// way to `to` (`v + (to - v) rate`); nothing is stored when `to - v` is 0.
pub fn set_dist(v: &mut F, to: F, rate: F) {
    let d = sub(to, *v);
    if !eq(d, 0) {
        *v = add(*v, mul(d, rate));
    }
}

/// `ccGetDircChgF(from, to, mode)` (main 0x001da030): [`get_dirc_chg`] of
/// the two headings in 16-bit units, back in radians (`DEG2RAD` of the
/// short).
pub fn get_dirc_chg_f(from: F, to: F, mode: i32) -> F {
    deg2rad(get_dirc_chg(rad2deg(from), rad2deg(to), mode) as i16)
}

/// `ccGetCameraTransparency`'s far end and fade as its callers pick them
/// by `game.area`: a town (0) 4000 and 400, a field or dungeon 7000 and 600.
pub const TOWN_FAR: F = 0x457a_0000;
pub const TOWN_FADE: F = 0x43c8_0000;
pub const AREA_FAR: F = 0x45da_c000;
pub const AREA_FADE: F = 0x4416_0000;

/// What `ccGetCameraTransparency` asks of a point besides where it is: its
/// width and height, the far end of its fade and the fade's length.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FadeBox {
    pub width: F,
    pub height: F,
    pub far: F,
    pub fade: F,
}

impl FadeBox {
    /// Not the game's: the box with its `far` end and `fade` length scaled
    /// by the port's draw distance `k`, the fade keeping its shape (the
    /// near fade is the camera's closeness, untouched). At exactly 1.0 the
    /// game's own numbers, bit for bit.
    pub fn scaled(self, k: f32) -> FadeBox {
        if k == 1.0 {
            return self;
        }
        let (far, fade) = scaled_reach(self.far, self.fade, k);
        FadeBox { far, fade, ..self }
    }

    /// Not the game's: the box with its fade over by `last`.
    pub fn over_by(self, last: F) -> FadeBox {
        let far = sub(last, self.fade);
        if le(self.far, far) { self } else { FadeBox { far, ..self } }
    }
}

/// 10,000 from the player `ccEntryObj::routine` freezes an entry. Past it an
/// enemy or a passer-by would be seen standing still, so its fade is over
/// there; a portal or a box stands still anyway and is drawn on.
pub const FREEZE_DIST: F = 0x461c_4000;

/// Not the game's: a visibility's `far` end and `fade` length scaled by
/// the port's draw distance `k` (0 the length: the one end scaled). At
/// exactly 1.0 the game's own numbers, bit for bit.
pub fn scaled_reach(far: F, fade: F, k: f32) -> (F, F) {
    if k == 1.0 { (far, fade) } else { (mul(far, k.to_bits()), if fade == 0 { 0 } else { mul(fade, k.to_bits()) }) }
}

/// `ccGetCameraTransparency(pos, width, height, far, fade, &hide)` (QUA
/// main 0x001eefa0) with both points already in the player's frame: toward 0 as the camera comes within 1.25 r of the point (r the
/// pitch's blend of `width` and `height`, at least 180; `hide` set, unless
/// it was), 1 out to `far`, then down to 0 over `fade`.
pub fn camera_transparency(volume: Volume, pos_p: V4, cam_p: V4, deg1: i16, b: FadeBox, hide: &mut bool) -> F {
    let FadeBox { width, height, far, fade } = b;
    let d = vsub(cam_p, pos_p);
    let dist = sqrt_on(volume, dot(d, d));
    let t = div(from_int(8192 - i32::from(deg1)), 0x4600_0000);
    let u = sub(ONE, t);
    let mut r = add(mul(width, t), mul(height, u));
    if lt(r, 0x4334_0000) {
        r = 0x4334_0000;
    }
    let r2 = mul(0x3fa0_0000, r);
    if !*hide && lt(dist, r2) {
        *hide = true;
        let near = mul(0x3f4c_cccd, r);
        let f = sub(dist, near);
        return if le(f, 0) { 0 } else { div(f, sub(r2, near)) };
    }
    *hide = false;
    if le(far, 0) || le(dist, far) {
        return ONE;
    }
    let over = sub(dist, far);
    if le(over, fade) { div(sub(fade, over), fade) } else { 0 }
}

/// `ccGetDist(a, b)` (main 0x001d9dd0): the distance on the ground,
/// `sqrtf` of `|b - a|^2` with the third lane zeroed (`sceVu0SubVector`,
/// `sceVu0InnerProduct`), by the volume's `sqrtf` (Outbreak's and
/// Quarantine's `sqrt.s`, OUT main 0x001e6ec0, QUA 0x001ee540).
pub fn get_dist(volume: Volume, a: V4, b: V4) -> F {
    plane_dist(volume, b, a)
}

/// `ccGetDist3D(a, b)` (main 0x001d9e40), by the volume's `sqrtf`.
pub fn get_dist3d(volume: Volume, a: V4, b: V4) -> F {
    length_on(volume, vsub(b, a))
}

/// `ccRandF(x)` (main 0x001d9a90): `x * r / 2^31` in double precision
/// (`fptodp`, `litodp`, `dpdiv`, `dpmul`, `dptofp`), `r` the next
/// `ccRand()`: between `-x` and `x`. The product of a float and a 31-bit
/// integer is exact in a double, and `dptofp` rounds to nearest with a
/// sticky bit, so IEEE double arithmetic gives the game's bits.
pub fn rand_f(cc: &mut dyn Rng, x: F) -> F {
    let r = f64::from(cc.rand());
    ((f64::from(f32::from_bits(x)) * (r / 2_147_483_648.0)) as f32).to_bits()
}

/// `ccRandF(x, y)` (main 0x001d9b20): [`rand_f`] of `x` held to `-y..y`.
pub fn rand_f2(cc: &mut dyn Rng, x: F, y: F) -> F {
    let v = rand_f(cc, x);
    if lt(v, 0) {
        let ny = neg(y);
        if lt(v, ny) { ny } else { v }
    } else if le(v, y) {
        v
    } else {
        y
    }
}

/// `ccSetRadDisperse(&v, x)` (main 0x001da4a0): `v + ccRandF(x)`, wrapped.
pub fn rad_disperse(v: F, x: F, cc: &mut dyn Rng) -> F {
    pi_limit(add(v, rand_f(cc, x)))
}

/// `ccRotate(r, a)` (main 0x00102190): `r + a` back into -pi..pi by a
/// turn the way `a` went (past pi when it is positive, else below -pi).
pub fn rotate(r: F, a: F) -> F {
    let x = add(r, a);
    if le(a, 0) { wrap_lo(x) } else { wrap_hi(x) }
}

/// An angle past pi taken a turn back, once (no lower bound).
pub fn wrap_hi(v: F) -> F {
    if le(v, PI) { v } else { sub(v, TWO_PI) }
}

/// An angle below -pi taken a turn on, once (no upper bound).
pub fn wrap_lo(v: F) -> F {
    if lt(v, NEG_PI) { add(v, TWO_PI) } else { v }
}

/// `ccCam::SetMatrix_PosTarget(P, V)` (0x001387a0) through
/// `sceVu0CameraMatrix` (0x00110ca0): world to view, looking from `p` at
/// `v` with +y down the screen.
pub fn cam_matrix(p: V4, v: V4) -> [V4; 4] {
    let zd = vsub(v, p);
    let yd = if eq(0, zd[0]) && eq(0, zd[1]) { [ONE, 0, 0, 0] } else { [0, 0, MINUS_ONE, 0] };
    let x = normalize(cross(yd, zd));
    let z = normalize(zd);
    let y = cross(z, x);
    let cols = [[x[0], y[0], z[0], 0], [x[1], y[1], z[1], 0], [x[2], y[2], z[2], 0]];
    let t: [F; 3] = std::array::from_fn(|i| {
        let acc = mul(cols[0][i], p[0]);
        let acc = add(acc, mul(cols[1][i], p[1]));
        sub(0, add(acc, mul(cols[2][i], p[2])))
    });
    [cols[0], cols[1], cols[2], [t[0], t[1], t[2], ONE]]
}

/// `p` moved `d` along heading `a` on the ground: `x + d sin a`,
/// `y - d cos a` (heading 0 faces -y), the step every walker takes.
pub fn ahead(p: V4, d: F, a: F) -> V4 {
    [add(p[0], mul(d, sinf(a))), sub(p[1], mul(d, cosf(a))), p[2], p[3]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vu0::{UNIT, apply, rot_matrix, rot_matrix_z, trans_matrix};

    /// The draw distance scales a reach's far end and fade together, and
    /// at exactly 1 - the default - the game's own numbers come back
    /// untouched, bit for bit, so the camera transparency is the game's.
    #[test]
    fn the_draw_distance_scales_the_fade_and_leaves_one_point_zero_alone() {
        assert_eq!(scaled_reach(AREA_FAR, AREA_FADE, 1.0), (AREA_FAR, AREA_FADE));
        let (far, fade) = scaled_reach(AREA_FAR, AREA_FADE, 1.5);
        assert_eq!(far, k(7000.0 * 1.5));
        assert_eq!(fade, k(600.0 * 1.5));
        // Through the funnel at 1: full out to 7000, 0 past 7600, the
        // game's own fade between.
        let at = |dist: f32, b: FadeBox| {
            let mut hide = false;
            camera_transparency(Volume::Inf, [0; 4], [k(dist), 0, 0, ONE], 0, b, &mut hide)
        };
        let b = FadeBox { width: 0, height: 0, far: AREA_FAR, fade: AREA_FADE };
        assert_eq!(at(6000.0, b), ONE);
        assert_eq!(at(8000.0, b), 0);
        // Scaled by 1.5 where the box is built, the same point is still
        // inside the far end.
        let b = b.scaled(1.5);
        assert_eq!(at(8000.0, b), ONE);
        assert_eq!(at(10500.0, b), ONE);
        // Who the game stops 10,000 off is not drawn there at any distance.
        let b = b.over_by(FREEZE_DIST);
        assert_eq!(at(9000.0, b), ONE);
        assert_eq!(at(10000.0, b), 0);
    }

    #[test]
    fn dirc_chg_quirks() {
        // A quarter of the way, at least 1.
        assert_eq!(get_dirc_chg(0, 1024, 64), 256);
        assert_eq!(get_dirc_chg(0, 3, 64), 1);
        assert_eq!(get_dirc_chg(0, -1024, 64), -256);
        // Past half a turn the other way round.
        assert_eq!(get_dirc_chg(-30000, 30000, 64), -(16 * 5536) / 64);
        // The switch on `mode & 0xf0000` compares with 2, 1 and 0 (main
        // 0x001d9f20): only 0 can match, so 0x10000 and 0x20000 are not
        // told apart: the whole step, capped at 24576.
        assert_eq!(get_dirc_chg(0, 1000, 0x1_0000), 16_000);
        assert_eq!(get_dirc_chg(0, 3000, -5), 24576);
        // A rate of 0 (the game traps): the whole step, not a panic.
        assert_eq!(get_dirc_chg(0, 1000, 0), 16_000);
        // RAD2DEG truncates: 2048 comes back as 2047, and DEG2RAD of that
        // as 2046.
        assert_eq!(rad2deg(set_dirc(0, deg2rad(8192), 64)), 2046);
    }

    #[test]
    fn angles_round_trip_in_sixteen_bits() {
        assert_eq!(rad2deg(0), 0);
        // Truncation: pi/2 as a float lands one short (checked in eemu).
        assert_eq!(rad2deg(k(std::f32::consts::FRAC_PI_2)), 16383);
        assert_eq!(rad2deg(ONE), 10430);
        assert_eq!(rad2deg(neg(PI)), -32768);
        assert_eq!(deg2rad(-32768), neg(PI));
        assert_eq!(f32::from_bits(deg2rad(16384)), std::f32::consts::FRAC_PI_2);
    }

    #[test]
    fn turning_takes_the_short_way() {
        assert_eq!(get_dirc_chg(0, 0x4000, 64), 0x4000 * 16 / 64);
        // 0x7000 to -0x7000 is 0x2000 forward, capped at 24576 unscaled.
        assert_eq!(get_dirc_chg(0x7000, -0x7000, 0x10000), 24576);
        assert_eq!(get_dirc_chg(0x7000, -0x7000, 64), 0x2000 * 16 / 64);
        assert_eq!(get_dirc_chg(0, 1, 64), 1);
        assert_eq!(fptoui(k(3.9)), 3);
        assert_eq!(fptoui(k(3_000_000_000.0)), 3_000_000_000);
    }

    #[test]
    fn set_rad_turns_the_short_way_and_wraps() {
        let f = |x: F| f32::from_bits(x);
        // halfway from 3 to -3 is across pi, not through 0
        let mut r = k(3.0);
        set_rad(&mut r, k(-3.0), k(0.5));
        assert!(f(r).abs() > 3.1);
        // a negative rate turns toward the opposite heading
        let mut r = 0;
        set_rad(&mut r, k(0.5), k(-1.0));
        assert!((f(r) - (0.5 - std::f32::consts::PI)).abs() < 1e-5);
        // no step, nothing stored
        let mut r = k(1.0);
        set_rad(&mut r, k(1.0), k(0.5));
        assert_eq!(r, k(1.0));
        assert_eq!(pi_limit(k(4.0)), sub(k(4.0), TWO_PI));
        let mut v = k(2.0);
        set_dist(&mut v, k(4.0), k(0.5));
        assert_eq!(v, k(3.0));
    }

    #[test]
    fn rotation_matrices_are_rotations() {
        let m = rot_matrix_z(&UNIT, deg2rad(16384));
        // a quarter turn about z sends x to y
        let v = apply(&m, [ONE, 0, 0, ONE]);
        assert!(f32::from_bits(v[0]).abs() < 1e-3 && (f32::from_bits(v[1]) - 1.0).abs() < 1e-3);
        let t = trans_matrix(&UNIT, [k(1.0), k(2.0), k(3.0), 0]);
        assert_eq!(t[3], [k(1.0), k(2.0), k(3.0), ONE]);
        assert_eq!(rot_matrix(&UNIT, [0, 0, 0, ONE])[0], [ONE, 0, 0, 0]);
    }
}
