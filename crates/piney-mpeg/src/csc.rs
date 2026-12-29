//! The IPU's colour space conversion (the CSC command), YCbCr 4:2:0 to RGBA32,
//! as the game's movies are shown. libmpeg sends CSC with OFM 0 (RGBA32) and
//! DTE 0 (`_doCSC`, INF SLUS_202.67:0x00116010), and SETTH with both
//! thresholds 0, so every alpha is 0x80. The colours are ITU-R BT.601's in its
//! studio range, in 128ths (`docs/formats/pss.md`). Chroma is not interpolated:
//! each 2 x 2 square shares one Cb and one Cr.

use crate::decoder::Picture;

/// How much of the luma is red, green and blue (BT.601).
const RED: f64 = 0.299;
const BLUE: f64 = 0.114;
const GREEN: f64 = 1.0 - RED - BLUE;
/// Black and white are 219 steps apart, and the ends of Cb and Cr 224.
const LUMA: f64 = 255.0 / 219.0;
const CHROMA: f64 = 255.0 / 224.0;

/// What a step of each is worth in the colours, in 128ths of a level.
const Y: i32 = in_128ths(LUMA);
const CR_RED: i32 = in_128ths(2.0 * (1.0 - RED) * CHROMA);
const CR_GREEN: i32 = in_128ths(2.0 * (1.0 - RED) * RED / GREEN * CHROMA);
const CB_GREEN: i32 = in_128ths(2.0 * (1.0 - BLUE) * BLUE / GREEN * CHROMA);
const CB_BLUE: i32 = in_128ths(2.0 * (1.0 - BLUE) * CHROMA);

const fn in_128ths(v: f64) -> i32 {
    (v * 128.0 + 0.5) as i32
}

/// `steps` of what is worth `worth`, in whole half levels, rounded down.
const fn halves(worth: i32, steps: i32) -> i32 {
    (worth * steps).div_euclid(64)
}

/// One sample: Y, Cb, Cr to R, G, B, A (A 0x80, GS units).
#[inline]
pub fn ipu_rgba(y: u8, cb: u8, cr: u8) -> [u8; 4] {
    let (y, cb, cr) = (i32::from(y.saturating_sub(16)), i32::from(cb) - 128, i32::from(cr) - 128);
    let light = halves(Y, y);
    let level = |halves: i32| (halves + 1).div_euclid(2).clamp(0, 255) as u8;
    [
        level(light + halves(CR_RED, cr)),
        level(light + halves(-CR_GREEN, cr) + halves(-CB_GREEN, cb)),
        level(light + halves(CB_BLUE, cb)),
        0x80,
    ]
}

impl Picture {
    /// The picture as the IPU's RGBA32 output: `width` x `height` texels,
    /// row-major, R, G, B, A.
    pub fn to_rgba(&self) -> Vec<u8> {
        let cw = self.width.div_ceil(2);
        let mut out = Vec::with_capacity(self.width * self.height * 4);
        for y in 0..self.height {
            let luma = &self.y[y * self.width..(y + 1) * self.width];
            let crow = (y / 2) * cw;
            for (x, &l) in luma.iter().enumerate() {
                let c = crow + x / 2;
                out.extend_from_slice(&ipu_rgba(l, self.cb[c], self.cr[c]));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::{CB_BLUE, CB_GREEN, CR_GREEN, CR_RED, Y, ipu_rgba};

    #[test]
    fn what_a_step_is_worth() {
        assert_eq!([Y, CR_RED, CR_GREEN, CB_GREEN, CB_BLUE], [0x95, 0xcc, 0x68, 0x32, 0x102]);
    }

    #[test]
    fn studio_range() {
        // Black and white of BT.601 studio range come out full range.
        assert_eq!(ipu_rgba(16, 128, 128), [0, 0, 0, 0x80]);
        assert_eq!(ipu_rgba(235, 128, 128), [255, 255, 255, 0x80]);
        // Below 16 clamps to black. BT.601 red (81, 90, 240) falls a level
        // short: lum 151, rcr 357, (151 + 357 + 1) >> 1 = 254.
        assert_eq!(ipu_rgba(0, 128, 128), [0, 0, 0, 0x80]);
        assert_eq!(ipu_rgba(81, 90, 240), [254, 0, 0, 0x80]);
        // Mid grey: lum = (0x95 * 110) >> 6 = 256, (256 + 1) >> 1 = 128.
        assert_eq!(ipu_rgba(126, 128, 128), [128, 128, 128, 0x80]);
    }
}
