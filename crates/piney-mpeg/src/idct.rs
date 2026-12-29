//! The inverse DCT, worked out from its definition (ISO/IEC 13818-2, Annex A):
//!
//! `f(x, y) = 1/4 sum C(u) C(v) F(u, v) cos((2x + 1) u pi / 16) cos((2y + 1) v pi / 16)`
//!
//! with `C(0) = 1 / sqrt(2)` and 1 for the others. The rows are done, then the
//! columns, in 2^20ths that are kept to the end, so there is one rounding, of
//! the sample itself. The PS2's IPU does it in hardware (BDEC, `_decMB0` at INF
//! SLUS_202.67:0x00113ab0), whose own rounding is not documented.

/// The bits after the point, in each of the two passes.
const POINT: u32 = 20;
const ONE: i64 = 1 << POINT;

/// `sqrt(2) cos(k pi / 16)` for k from 1 to 7. With the root in every term the
/// factors before the sums come to 1/8, and those of u = 0 and u = 4 are whole:
/// a flat block is exact.
const ROOT2_COS: [i64; 7] = [1_454_417, 1_370_031, 1_232_995, ONE, 823_861, 567_485, 289_301];

/// `sqrt(2) cos(k pi / 16)` for any k that is not a multiple of 8.
const fn root2_cos(k: usize) -> i64 {
    match k % 32 {
        k @ 1..=7 => ROOT2_COS[k - 1],
        k @ 9..=15 => -ROOT2_COS[15 - k],
        k @ 17..=23 => -ROOT2_COS[k - 17],
        k => ROOT2_COS[31 - k],
    }
}

/// What coefficient `u` is worth at sample `x`: `BASIS[x][u]`, for the first
/// half of the samples. At `7 - x` an even one is worth the same and an odd one
/// as much the other way.
const BASIS: [[i64; 8]; 4] = {
    let mut basis = [[ONE; 8]; 4];
    let mut x = 0;
    while x < 4 {
        let mut u = 1;
        while u < 8 {
            basis[x][u] = root2_cos((2 * x + 1) * u);
            u += 1;
        }
        x += 1;
    }
    basis
};

/// The eight samples of a row or a column of coefficients, `POINT` bits longer.
#[inline]
fn pass(c: [i64; 8]) -> [i64; 8] {
    let mut out = [0; 8];
    for (x, worth) in BASIS.iter().enumerate() {
        let sum = |from: usize| (from..8).step_by(2).map(|u| worth[u] * c[u]).sum::<i64>();
        let (even, odd) = (sum(0), sum(1));
        (out[x], out[7 - x]) = (even + odd, even - odd);
    }
    out
}

/// To the nearest whole sample, a half away from zero, as the standard rounds.
#[inline]
fn rounded(v: i64) -> i32 {
    const BITS: u32 = 2 * POINT + 3;
    ((v + (1 << (BITS - 1)) - i64::from(v < 0)) >> BITS) as i32
}

/// The samples of `block` (coefficients in natural order), row by row and not
/// clipped.
fn samples(block: &[i16; 64]) -> [i32; 64] {
    let mut rows = [[0; 8]; 8];
    for (row, c) in rows.iter_mut().zip(block.as_chunks::<8>().0) {
        // Most of a block's rows are empty.
        if *c != [0; 8] {
            *row = pass(c.map(i64::from));
        }
    }
    let mut out = [0; 64];
    for x in 0..8 {
        for (y, v) in pass(rows.map(|row| row[x])).into_iter().enumerate() {
            out[8 * y + x] = rounded(v);
        }
    }
    out
}

/// Each sample of the 8x8 area at `dst[at..]` made of what it was and the
/// block's, clipped.
fn over(block: &[i16; 64], dst: &mut [u8], at: usize, stride: usize, made: impl Fn(i32, i32) -> i32) {
    for (y, row) in samples(block).as_chunks::<8>().0.iter().enumerate() {
        for (p, &v) in dst[at + y * stride..][..8].iter_mut().zip(row) {
            *p = made(i32::from(*p), v).clamp(0, 255) as u8;
        }
    }
}

/// The samples of `block` written to the 8x8 area at `dst[at..]`.
pub fn put(block: &[i16; 64], dst: &mut [u8], at: usize, stride: usize) {
    over(block, dst, at, stride, |_, v| v);
}

/// The samples of `block` added to the 8x8 area at `dst[at..]`.
pub fn add(block: &[i16; 64], dst: &mut [u8], at: usize, stride: usize) {
    over(block, dst, at, stride, |was, v| was + v);
}

#[cfg(test)]
mod tests {
    use super::samples;

    /// `k[x][u]` = C(u) cos((2x + 1) u pi / 16) / 2, C(0) = 1 / sqrt(2).
    fn basis() -> [[f64; 8]; 8] {
        std::array::from_fn(|x| {
            std::array::from_fn(|u| {
                let c = if u == 0 { std::f64::consts::FRAC_1_SQRT_2 } else { 1.0 };
                c * ((2 * x + 1) as f64 * u as f64 * std::f64::consts::PI / 16.0).cos() / 2.0
            })
        })
    }

    /// The double-precision reference IDCT of IEEE 1180, rounded to the
    /// nearest integer and clipped to -256..255.
    fn reference(block: &[i16; 64]) -> [i32; 64] {
        let k = basis();
        let mut out = [0i32; 64];
        for y in 0..8 {
            for x in 0..8 {
                let mut s = 0.0;
                for v in 0..8 {
                    for u in 0..8 {
                        s += k[x][u] * k[y][v] * f64::from(block[v * 8 + u]);
                    }
                }
                out[y * 8 + x] = s.round().clamp(-256.0, 255.0) as i32;
            }
        }
        out
    }

    /// IEEE 1180-1990's random number generator and input blocks: the
    /// forward DCT of random samples in `-low..=high`, rounded and clipped
    /// to -2048..2047.
    #[derive(Clone)]
    struct Ieee {
        randx: i64,
    }

    impl Ieee {
        fn rand(&mut self, low: i64, high: i64) -> i64 {
            self.randx = (self.randx * 1_103_515_245 + 12345) & 0xffff_ffff;
            let i = self.randx & 0x7fff_fffe;
            let x = i as f64 / 0x7fff_ffff as f64 * (high - low + 1) as f64;
            x as i64 + low
        }

        fn block(&mut self, low: i64, high: i64, sign: i64) -> [i16; 64] {
            let mut px = [0f64; 64];
            for p in px.iter_mut() {
                *p = (sign * self.rand(-low, high)) as f64;
            }
            let k = basis();
            let mut out = [0i16; 64];
            for v in 0..8 {
                for u in 0..8 {
                    let mut s = 0.0;
                    for y in 0..8 {
                        for x in 0..8 {
                            s += px[y * 8 + x] * k[x][u] * k[y][v];
                        }
                    }
                    out[v * 8 + u] = s.round().clamp(-2048.0, 2047.0) as i16;
                }
            }
            out
        }
    }

    /// IEEE 1180-1990: for each range (L, H) and each sign, 10,000 blocks
    /// against the reference: peak error at most 1, per-sample mean square
    /// error at most 0.06, overall at most 0.02, per-sample mean error at
    /// most 0.015 in magnitude, overall at most 0.0015; an all-zero block
    /// gives zero. More than it asks: hardly a sample is not the reference's.
    /// The blocks are fewer here in debug builds.
    #[test]
    fn ieee1180() {
        let n = if cfg!(debug_assertions) { 1000 } else { 10000 };
        let (mut wrong, mut all) = (0u64, 0u64);
        for (low, high) in [(256, 255), (5, 5), (300, 300)] {
            for sign in [1, -1] {
                let mut g = Ieee { randx: 1 };
                let mut err = [0i64; 64];
                let mut sq = [0i64; 64];
                let mut peak = 0;
                for _ in 0..n {
                    let block = g.block(low, high, sign);
                    let ours = samples(&block).map(|v| v.clamp(-256, 255));
                    let refr = reference(&block);
                    for i in 0..64 {
                        let e = i64::from(ours[i] - refr[i]);
                        peak = peak.max(e.abs());
                        wrong += u64::from(e != 0);
                        all += 1;
                        err[i] += e;
                        sq[i] += e * e;
                    }
                }
                let n = n as f64;
                assert!(peak <= 1, "peak error {peak} for ({low}, {high}) sign {sign}");
                for i in 0..64 {
                    assert!(sq[i] as f64 / n <= 0.06, "mse at {i}");
                    assert!((err[i] as f64 / n).abs() <= 0.015, "mean error at {i}");
                }
                assert!(sq.iter().sum::<i64>() as f64 / (64.0 * n) <= 0.02);
                assert!((err.iter().sum::<i64>() as f64 / (64.0 * n)).abs() <= 0.0015);
            }
        }
        // Halves, on whose side the reference's own sums come down.
        assert!(wrong * 10_000 < all, "{wrong} of {all} samples are not the reference's");
        assert_eq!(samples(&[0; 64]), [0; 64]);
    }
}
