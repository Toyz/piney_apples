//! EE single-precision arithmetic on raw bit patterns, as `tools/eemu.py`'s
//! `f_*` functions model the Emotion Engine's FPU (`docs/engine/field.md`, "EE
//! floating point"): no denormals (exponent 0 is zero), no infinities or NaNs
//! (exponent 255 is a number), overflow to +/-[`FMAX`] and underflow to a
//! signed zero, division by zero +/-[`FMAX`], every result the exact one
//! truncated toward zero to 24 bits. Worked in doubles, which hold every EE
//! float; the tests hold them to the integer arithmetic they replace.
//! `madd.s`/`msub.s` round the product first, so the game's multiply-adds are
//! a [`mul`] then an [`add`].

use std::cmp::Ordering;

/// The EE's largest float, what overflow and division by zero give.
pub const FMAX: u32 = 0x7fff_ffff;
const SIGN: u32 = 0x8000_0000;
const FRACTION: u32 = 0x007f_ffff;
const HIDDEN: u32 = 0x0080_0000;
const EXPONENT: u32 = 0x7f80_0000;
/// Exponent bias plus the 23 fraction bits: value = mantissa * 2^(exp - 150).
const BIAS: i32 = 150;
/// A double's exponent bias over the EE's, at the EE's exponent field.
const REBIAS: u64 = (1023 - 127) << 23;
/// The fraction bits a double has past the EE's.
const EXTRA: u32 = 52 - 23;

/// The value as a double, exactly: exponent 255 is a number, exponent 0 a
/// zero of its sign.
fn wide(v: u32) -> f64 {
    let magnitude = u64::from(v & !SIGN);
    let bits = if v & EXPONENT == 0 { 0 } else { (magnitude + REBIAS) << EXTRA };
    f64::from_bits(u64::from(v & SIGN) << 32 | bits)
}

/// `x` truncated toward zero to an EE float: +/-[`FMAX`] past the largest, a
/// zero of its sign below the smallest.
fn narrow(x: f64) -> u32 {
    let bits = x.to_bits();
    let sign = (bits >> 32) as u32 & SIGN;
    let magnitude = (bits & !(1 << 63)) >> EXTRA;
    match magnitude.checked_sub(REBIAS) {
        Some(m) if m > u64::from(FMAX) => sign | FMAX,
        Some(m) if m >= u64::from(HIDDEN) => sign | m as u32,
        _ => sign,
    }
}

/// Four floats held as doubles between operations, for the chains of them
/// that make most of a frame ([`crate::vu0::Rows`]): each lane is what the
/// operation on bits gives, without the way there and back. No lane
/// branches, so the compiler works them side by side.
#[derive(Clone, Copy)]
pub struct Wide([f64; 4]);

/// All of a double's bits when `yes`, else none.
fn mask(yes: bool) -> u64 {
    u64::from(yes).wrapping_neg()
}

impl Wide {
    /// The smallest and the largest magnitude an EE float has past zero.
    const LEAST: f64 = f64::from_bits((HIDDEN as u64 + REBIAS) << EXTRA);
    const MOST: f64 = f64::from_bits((FMAX as u64 + REBIAS) << EXTRA);
    const MINUS: u64 = 1 << 63;

    pub fn of(v: [u32; 4]) -> Wide {
        Wide(v.map(|v| {
            let magnitude = (u64::from(v & !SIGN) + REBIAS) << EXTRA & mask(v & EXPONENT != 0);
            f64::from_bits(u64::from(v & SIGN) << 32 | magnitude)
        }))
    }

    pub fn all(v: u32) -> Wide {
        Wide([wide(v); 4])
    }

    pub fn bits(self) -> [u32; 4] {
        self.0.map(|x| {
            let bits = x.to_bits();
            let magnitude = (bits & !Self::MINUS) >> EXTRA;
            let kept = magnitude.wrapping_sub(REBIAS) & mask(x != 0.0);
            (bits >> 32) as u32 & SIGN | kept as u32
        })
    }

    /// Each lane's sign, a -0 negative: what the MAC flag keeps of it.
    pub fn signs(self) -> [bool; 4] {
        self.0.map(|x| x.is_sign_negative())
    }

    /// `x` as [`narrow`] cuts it, still a double.
    fn cut(x: f64) -> f64 {
        let kept = f64::from_bits(x.to_bits() & !Self::MINUS & !((1 << EXTRA) - 1));
        let held = if kept < Self::MOST { kept } else { Self::MOST };
        f64::from_bits(held.to_bits() & mask(held >= Self::LEAST) | x.to_bits() & Self::MINUS)
    }

    /// [`mul`], lane by lane.
    pub fn times(self, o: Wide) -> Wide {
        Wide(std::array::from_fn(|i| Self::cut(self.0[i] * o.0[i])))
    }

    /// [`sub`], lane by lane.
    pub fn minus(self, o: Wide) -> Wide {
        self.plus(Wide(o.0.map(|x| -x)))
    }

    /// [`add`], lane by lane.
    pub fn plus(self, o: Wide) -> Wide {
        Wide(std::array::from_fn(|i| Self::cut(sum(self.0[i], o.0[i]))))
    }
}

/// (sign bit, exponent field, mantissa with the hidden bit), the mantissa 0
/// when the exponent field is 0.
fn unpack(v: u32) -> (u32, i32, u64) {
    let e = (v >> 23) & 0xff;
    let m = if e == 0 { 0 } else { u64::from(v & FRACTION | HIDDEN) };
    (v >> 31, e as i32, m)
}

/// The float of sign `sign` and exact magnitude `n * 2^e2`, truncated.
fn round(sign: u32, n: u128, e2: i32) -> u32 {
    if n == 0 {
        return sign << 31;
    }
    let len = (128 - n.leading_zeros()) as i32;
    let m = if len >= 24 { n >> (len - 24) } else { n << (24 - len) } as u32;
    let exp = e2 + len - 24 + BIAS;
    if exp > 255 {
        return sign << 31 | FMAX;
    }
    if exp < 1 {
        return sign << 31;
    }
    sign << 31 | (exp as u32) << 23 | (m & FRACTION)
}

/// A sum that truncates as the exact one does. The double's is exact while
/// the exponents are within 29, and past that still on the right side of the
/// larger operand, unless it comes out as that operand: one of the other
/// sign, lost below its last bit, then takes it one step toward zero.
fn sum(x: f64, y: f64) -> f64 {
    let sum = x + y;
    let lost = (sum == x) & (y != 0.0) | (sum == y) & (x != 0.0);
    let opposite = (x.to_bits() ^ y.to_bits()) >> 63;
    f64::from_bits(sum.to_bits() - (u64::from(lost) & opposite))
}

/// `add.s`.
pub fn add(a: u32, b: u32) -> u32 {
    narrow(sum(wide(a), wide(b)))
}

/// `sub.s`.
pub fn sub(a: u32, b: u32) -> u32 {
    add(a, b ^ SIGN)
}

/// `mul.s`: 24 bits by 24, exact in a double's 53.
pub fn mul(a: u32, b: u32) -> u32 {
    narrow(wide(a) * wide(b))
}

/// `div.s`. A quotient of 24-bit mantissas that is no 24-bit number itself
/// is at least 2^-24 of a last bit from one, so the double's rounding (2^-29
/// of it) never reaches one.
pub fn div(a: u32, b: u32) -> u32 {
    if b & EXPONENT == 0 {
        return (a ^ b) & SIGN | FMAX;
    }
    narrow(wide(a) / wide(b))
}

/// `sqrt.s`: the square root of the magnitude, truncated; as far from a
/// 24-bit number as [`div`]'s quotient, so the double's rounding is safe.
pub fn sqrt(v: u32) -> u32 {
    narrow(wide(v & !SIGN).sqrt())
}

/// `rsqrt.s` (and VU1's `ERSQRT` as `tools/vu.py` runs it, with `a` 1):
/// `a / sqrt(b)` rounded once, as eemu's `f_rsqrt`: `floor(A / sqrt(B)) =
/// isqrt(A * A / B)`. The numerator's `2^120` and the denominator's `2^t`
/// cancel exactly, so the quotient fits in 128 bits.
pub fn rsqrt(a: u32, b: u32) -> u32 {
    let (sa, ea, ma) = unpack(a);
    let (_, eb, mb) = unpack(b);
    if mb == 0 {
        return sa << 31 | FMAX;
    }
    let t = 60 + ((eb - BIAS - 60) & 1);
    let q = ((u128::from(ma) * u128::from(ma)) << (120 - t)) / u128::from(mb);
    round(sa, q.isqrt(), ea - BIAS - 60 - (eb - BIAS - t) / 2)
}

/// `__ieee754_sqrtf` (`INF SLUS_202.67:0x00124ab0`): newlib's bit-by-bit
/// square root, rounding to nearest; exponent 0 comes back unchanged, a
/// negative number gives [`FMAX`] (the EE's 0/0).
pub fn sqrtf(v: u32) -> u32 {
    if v & EXPONENT == 0 {
        return v;
    }
    if v & SIGN != 0 {
        return FMAX;
    }
    let mut ix = (v >> 23) as i32 - 127;
    let mut m = u64::from(v & FRACTION | HIDDEN) << (ix & 1);
    ix >>= 1;
    m <<= 1;
    let (mut q, mut s, mut r) = (0u64, 0u64, 0x0100_0000u64);
    while r != 0 {
        let t = s + r;
        if m >= t {
            m -= t;
            s = t + r;
            q += r;
        }
        m <<= 1;
        r >>= 1;
    }
    if m != 0 {
        q += q & 1;
    }
    ((q >> 1) as i64 + 0x3f00_0000 + (i64::from(ix) << 23)) as u32
}

/// `cvt.s.w`.
pub fn from_int(i: i32) -> u32 {
    narrow(f64::from(i))
}

/// A u32 to float as the compiled code does it: `cvt.s.w`, halving (the
/// low bit kept as a sticky bit) and doubling when the top bit is set.
pub fn from_u32(x: u32) -> u32 {
    match i32::try_from(x) {
        Ok(i) => from_int(i),
        Err(_) => {
            let h = from_int((x >> 1 | x & 1) as i32);
            add(h, h)
        }
    }
}

/// `cvt.w.s`: truncate toward zero, saturating at the int range.
pub fn to_int(v: u32) -> i32 {
    wide(v) as i32
}

/// `c.lt.s` / `c.le.s` / `c.eq.s` as an ordering of exact values: both
/// zeros (any pattern with exponent 0) are equal.
pub fn cmp(a: u32, b: u32) -> Ordering {
    key(a).cmp(&key(b))
}

/// A float's value order: for normalised numbers the pattern's magnitude
/// bits order like the value, exponent 255 included.
fn key(v: u32) -> i64 {
    if v & EXPONENT == 0 {
        return 0;
    }
    let mag = i64::from(v & !SIGN);
    if v & SIGN != 0 { -mag } else { mag }
}

/// `a < b`.
pub fn lt(a: u32, b: u32) -> bool {
    cmp(a, b) == Ordering::Less
}

/// `a <= b`.
pub fn le(a: u32, b: u32) -> bool {
    cmp(a, b) != Ordering::Greater
}

/// `c.eq.s`: exact values, both zeros equal.
pub fn eq(a: u32, b: u32) -> bool {
    cmp(a, b) == Ordering::Equal
}

/// `c.lt.s` against zero.
pub fn negative(a: u32) -> bool {
    key(a) < 0
}

/// The value as a double: exponent 255 stays a finite number, exponent 0
/// is +0.
pub fn to_f64(v: u32) -> f64 {
    wide(v) + 0.0
}

/// An `f32` constant's bits, for the constants the code loads with lui/ori.
pub const fn bits(x: f32) -> u32 {
    x.to_bits()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vu0::ONE;

    #[test]
    fn truncates_toward_zero() {
        // 1 + 2^-24 is below 1's last bit: stays 1; 1 - 2^-24 truncates to
        // the float below 1, not back up to 1.
        let tiny = 0x3380_0000; // 2^-24
        assert_eq!(add(ONE, tiny), ONE);
        assert_eq!(sub(ONE, tiny), 0x3f7f_ffff);
        // 1/3 truncates (IEEE rounds 0x3eaaaaab).
        assert_eq!(div(ONE, bits(3.0)), 0x3eaa_aaaa);
        assert_eq!(div(bits(-1.0), bits(3.0)), 0xbeaa_aaaa);
        // A product truncated: (1 + 2^-23)^2 = 1 + 2^-22 + 2^-46.
        assert_eq!(mul(0x3f80_0001, 0x3f80_0001), 0x3f80_0002);
    }

    #[test]
    fn far_apart_operands() {
        let big = bits(1.0e30);
        assert_eq!(add(big, ONE), big);
        assert_eq!(sub(big, ONE), big - 1);
        assert_eq!(add(bits(-1.0e30), ONE), bits(-1.0e30) - 1);
        // A power of two drops into the binade below.
        assert_eq!(sub(0x7000_0000, ONE), 0x6fff_ffff);
    }

    #[test]
    fn no_denormals_infinities_or_nans() {
        // Exponent 0 is zero whatever the mantissa.
        assert_eq!(add(0x0000_0001, ONE), ONE);
        assert_eq!(mul(0x0000_1234, ONE), 0);
        assert_eq!(cmp(0x0000_1234, 0x8000_0000), Ordering::Equal);
        // Underflow gives a signed zero, overflow and x/0 Fmax.
        assert_eq!(mul(0x0080_0000, 0x0080_0000), 0);
        assert_eq!(mul(0x8080_0000, 0x0080_0000), SIGN);
        assert_eq!(mul(0x7f00_0000, 0x7f00_0000), FMAX);
        assert_eq!(div(bits(-2.0), 0), SIGN | FMAX);
        assert_eq!(div(0, 0), FMAX);
        // Exponent 255 is a number.
        assert_eq!(cmp(0x7f80_0000, 0x7f7f_ffff), Ordering::Greater);
        assert_eq!(sub(0x7f80_0000, 0x7f80_0000), 0);
        // Zeros: -0 only from -0 + -0.
        assert_eq!(add(SIGN, SIGN), SIGN);
        assert_eq!(add(SIGN, 0), 0);
        assert_eq!(sub(ONE, ONE), 0);
    }

    #[test]
    fn conversions() {
        assert_eq!(from_int(600), bits(600.0));
        assert_eq!(from_int(-7), bits(-7.0));
        assert_eq!(from_int(0x0100_0001), bits(16_777_216.0)); // truncated
        assert_eq!(from_int(-0x0100_0001), bits(-16_777_216.0));
        assert_eq!(from_int(i32::MIN), 0xcf00_0000);
        assert_eq!(to_int(bits(27.99)), 27);
        assert_eq!(to_int(bits(-27.99)), -27);
        assert_eq!(to_int(bits(3.0e9)), i32::MAX);
        assert_eq!(to_int(bits(-3.0e9)), i32::MIN);
        assert_eq!(to_int(bits(0.5)), 0);
        assert_eq!(to_int(SIGN), 0);
    }

    /// The same operations on the integer mantissas, as eemu works them:
    /// what the doubles are held to.
    mod exact {
        use super::super::{BIAS, FMAX, SIGN, round, unpack};

        /// `add.s`.
        pub fn add(a: u32, b: u32) -> u32 {
            let (sa, ea, ma) = unpack(a);
            let (sb, eb, mb) = unpack(b);
            match (ma, mb) {
                (0, 0) => return a & b & SIGN, // -0 only when both are -0
                (0, _) => return b,
                (_, 0) => return a,
                _ => {}
            }
            // x has the larger exponent.
            let ((sx, ex, mx, x), (sy, ey, my)) =
                if ea >= eb { ((sa, ea, ma, a), (sb, eb, mb)) } else { ((sb, eb, mb, b), (sa, ea, ma)) };
            let d = (ex - ey) as u32;
            if d > 64 {
                // y lies wholly below x's last bit: the same sign leaves x, the
                // other sign takes x one step toward zero (a bit pattern's
                // magnitude is monotonic, and x's exponent is far above 1).
                return if sx == sy { x } else { x - 1 };
            }
            let signed = |s: u32, m: i128| if s == 1 { -m } else { m };
            let n = signed(sx, i128::from(mx) << d) + signed(sy, i128::from(my));
            round(u32::from(n < 0), n.unsigned_abs(), ey - BIAS)
        }

        /// `mul.s`.
        pub fn mul(a: u32, b: u32) -> u32 {
            let (sa, ea, ma) = unpack(a);
            let (sb, eb, mb) = unpack(b);
            round(sa ^ sb, u128::from(ma * mb), ea + eb - 2 * BIAS)
        }

        /// `div.s`.
        pub fn div(a: u32, b: u32) -> u32 {
            let (sa, ea, ma) = unpack(a);
            let (sb, eb, mb) = unpack(b);
            if mb == 0 {
                return (sa ^ sb) << 31 | FMAX;
            }
            round(sa ^ sb, (u128::from(ma) << 60) / u128::from(mb), ea - eb - 60)
        }

        /// `sqrt.s`: the square root of the magnitude, truncated.
        pub fn sqrt(v: u32) -> u32 {
            let (_, e, m) = unpack(v);
            let t = 60 + ((e - BIAS - 60) & 1);
            let root = (u128::from(m) << t).isqrt();
            round(0, root, (e - BIAS - t) / 2)
        }

        /// `cvt.s.w`.
        pub fn from_int(i: i32) -> u32 {
            round(u32::from(i < 0), u128::from(i.unsigned_abs()), 0)
        }

        /// `cvt.w.s`.
        pub fn to_int(v: u32) -> i32 {
            let (s, e, m) = unpack(v);
            let e = e - BIAS;
            let mag = match e {
                _ if m == 0 || e <= -64 => 0,
                0..=40 => u128::from(m) << e,
                41.. => u128::MAX,
                _ => u128::from(m >> -e),
            };
            match s {
                1 if mag > 0x8000_0000 => i32::MIN,
                1 => (mag as i64).wrapping_neg() as i32,
                _ => mag.min(0x7fff_ffff) as i32,
            }
        }
    }

    /// splitmix64: the same operands every run.
    struct Mix(u64);

    impl Mix {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let z = (self.0 ^ self.0 >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            let z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ z >> 31
        }

        /// Two floats, their exponents within 63 of each other in three
        /// pairs of four: sums that cancel, carry or lose an operand.
        fn pair(&mut self) -> (u32, u32) {
            let (n, m) = (self.next(), self.next());
            let (a, b) = (n as u32, (n >> 32) as u32);
            if m & 3 == 0 {
                return (a, b);
            }
            let apart = (m >> 2) as i32 & 63;
            let e = ((a >> 23 & 0xff) as i32 - apart).clamp(0, 255) as u32;
            (a, b & !EXPONENT | e << 23)
        }
    }

    fn held(a: u32, b: u32) {
        let both = [(add(a, b), exact::add(a, b)), (mul(a, b), exact::mul(a, b)), (div(a, b), exact::div(a, b))];
        for (op, (got, want)) in ["add", "mul", "div"].iter().zip(both) {
            assert_eq!(got, want, "{op} {a:#010x} {b:#010x}: {got:#010x}, not {want:#010x}");
        }
        // Held as doubles: the same, and the same double as those bits'.
        let (x, y) = (Wide::all(a), Wide::of([b; 4]));
        let less = exact::add(a, b ^ SIGN);
        for (kept, want) in [(x.plus(y), both[0].1), (x.minus(y), less), (x.times(y), both[1].1)] {
            assert_eq!(kept.bits(), [want; 4], "{a:#010x} {b:#010x} held: not {want:#010x}");
            assert_eq!(kept.0.map(f64::to_bits), [wide(want).to_bits(); 4], "{a:#010x} {b:#010x}");
            assert_eq!(kept.signs(), [want & SIGN != 0; 4], "{a:#010x} {b:#010x}");
        }
    }

    fn held_alone(v: u32) {
        assert_eq!(sqrt(v), exact::sqrt(v), "sqrt {v:#010x}");
        assert_eq!(to_int(v), exact::to_int(v), "to_int {v:#010x}");
        assert_eq!(from_int(v as i32), exact::from_int(v as i32), "from_int {v:#x}");
    }

    /// Every exponent against every other, with the mantissas at which a
    /// sum, a product or a quotient turns over, and both signs.
    #[test]
    fn doubles_give_what_the_integers_do_at_the_edges() {
        const MANTISSAS: [u32; 6] = [0, 1, 0x3f_ffff, 0x40_0000, 0x7f_fffe, 0x7f_ffff];
        for (ea, eb) in (0..256u32).flat_map(|a| (0..256).map(move |b| (a, b))) {
            for (ma, mb) in MANTISSAS.iter().flat_map(|&a| MANTISSAS.map(|b| (a, b))) {
                let (a, b) = (ea << 23 | ma, eb << 23 | mb);
                held(a, b);
                held(a, b | SIGN);
                held(a | SIGN, b);
                held(a | SIGN, b | SIGN);
            }
        }
    }

    #[test]
    fn doubles_give_what_the_integers_do() {
        let mut mix = Mix(1);
        for _ in 0..2_000_000 {
            let (a, b) = mix.pair();
            held(a, b);
            held_alone(a);
        }
    }

    /// Every float through the operations of one operand, and `PINEY_PAIRS`
    /// (default 4,000,000,000) pairs through those of two: some minutes on
    /// a release build.
    #[test]
    #[ignore = "minutes on a release build"]
    fn doubles_give_what_the_integers_do_everywhere() {
        let pairs = std::env::var("PINEY_PAIRS").ok().and_then(|n| n.parse().ok()).unwrap_or(4_000_000_000u64);
        const THREADS: u64 = 4;
        std::thread::scope(|s| {
            for k in 0..THREADS {
                s.spawn(move || {
                    (k as u32..=u32::MAX).step_by(THREADS as usize).for_each(held_alone);
                    let mut mix = Mix(k << 60 | 2);
                    for _ in 0..pairs / THREADS {
                        let (a, b) = mix.pair();
                        held(a, b);
                    }
                });
            }
        });
    }

    #[test]
    fn square_roots() {
        assert_eq!(sqrtf(bits(4.0)), bits(2.0));
        assert_eq!(sqrt(bits(4.0)), bits(2.0));
        // sqrt(2): newlib rounds to nearest (0x3fb504f3), sqrt.s truncates.
        assert_eq!(sqrtf(bits(2.0)), 0x3fb5_04f3);
        assert_eq!(sqrt(bits(2.0)), 0x3fb5_04f3);
        assert_eq!(sqrtf(bits(3.0)), 0x3fdd_b3d7);
        assert_eq!(sqrt(bits(3.0)), 0x3fdd_b3d7);
        assert_eq!(sqrtf(bits(5.0)), 0x400f_1bbd);
        assert_eq!(sqrt(bits(5.0)), 0x400f_1bbc);
        assert_eq!(sqrtf(bits(-4.0)), FMAX);
        assert_eq!(sqrt(bits(-4.0)), bits(2.0));
        assert_eq!(sqrtf(0x0000_0005), 0x0000_0005);
        assert_eq!(sqrt(0x0000_0005), 0);
    }
}
