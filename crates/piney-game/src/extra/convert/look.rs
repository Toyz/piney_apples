//! What a picture looks like, whatever its size: made very small.

/// The cells a side a picture is told by, and those it is looked for with.
const FINE: usize = 32;
const COARSE: usize = 16;

/// A picture in cells, each its mean colour as far as it is seen (weighed by
/// the alpha) and its alpha, as a share of the picture's greatest. Such a
/// share is the same whether 128 is opaque or 255.
pub struct Look {
    width: u32,
    height: u32,
    fine: Vec<u8>,
    coarse: Vec<u8>,
    /// The mean of its alpha as it is.
    pub alpha: f32,
}

impl Look {
    pub fn of(rgba: &[u8], width: u32, height: u32) -> Look {
        let texels = rgba.as_chunks::<4>().0;
        let most = texels.iter().map(|t| t[3]).max().unwrap_or(0);
        // One that is seen nowhere has colours all the same.
        let share = |a: u8| if most == 0 { 1.0 } else { f32::from(a) / f32::from(most) };
        let span = |cell: usize, size: u32| {
            let at = |c: usize| c * size as usize / FINE;
            at(cell)..at(cell + 1).max(at(cell) + 1)
        };
        let cell = |x: usize, y: usize| {
            let (across, mut sum) = (span(x, width), [0.0f32; 4]);
            for row in span(y, height) {
                let row = &texels[row * width as usize..];
                for &[r, g, b, a] in &row[across.clone()] {
                    let a = share(a);
                    let seen = [f32::from(r) * a, f32::from(g) * a, f32::from(b) * a, 255.0 * a];
                    sum.iter_mut().zip(seen).for_each(|(s, v)| *s += v);
                }
            }
            let count = (across.len() * span(y, height).len()) as f32;
            sum.map(|s| (s / count).round() as u8)
        };
        let fine: Vec<u8> = (0..FINE * FINE).flat_map(|i| cell(i % FINE, i / FINE)).collect();
        let alpha = texels.iter().map(|t| f64::from(t[3])).sum::<f64>() / texels.len().max(1) as f64;
        Look { width, height, coarse: halved(&fine), fine, alpha: alpha as f32 }
    }

    /// The same with its last row first.
    pub fn upside_down(&self) -> Look {
        let turned = |cells: &[u8], side: usize| cells.rchunks_exact(side * 4).flatten().copied().collect();
        Look { fine: turned(&self.fine, FINE), coarse: turned(&self.coarse, COARSE), ..*self }
    }

    /// Of the same proportions.
    pub fn shaped_as(&self, other: &Look) -> bool {
        u64::from(self.width) * u64::from(other.height) == u64::from(self.height) * u64::from(other.width)
    }

    /// How far apart two are, of 255.
    pub fn apart(&self, other: &Look) -> f32 {
        apart(&self.fine, &other.fine)
    }

    /// The same sooner, and less sure.
    pub fn roughly_apart(&self, other: &Look) -> f32 {
        apart(&self.coarse, &other.coarse)
    }
}

/// `FINE` cells a side as `COARSE`.
fn halved(fine: &[u8]) -> Vec<u8> {
    let at = |x: usize, y: usize, c: usize| u32::from(fine[(y * FINE + x) * 4 + c]);
    let mean =
        |x: usize, y: usize, c: usize| (at(x, y, c) + at(x + 1, y, c) + at(x, y + 1, c) + at(x + 1, y + 1, c) + 2) / 4;
    let cells = (0..COARSE * COARSE).map(|i| (i % COARSE * 2, i / COARSE * 2));
    cells.flat_map(|(x, y)| [0, 1, 2, 3].map(|c| mean(x, y, c) as u8)).collect()
}

/// The root of the mean square between `a` and `b`.
fn apart(a: &[u8], b: &[u8]) -> f32 {
    let sum: u32 = a.iter().zip(b).map(|(&a, &b)| u32::from(a.abs_diff(b)).pow(2)).sum();
    (sum as f32 / a.len() as f32).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slope of red over 64 x 32, its left half `see` through.
    fn slope(scale: u32, see: u8, opaque: u8) -> Look {
        let (w, h) = (64 * scale, 32 * scale);
        let texel = |i: u32| [(i / w * 255 / h) as u8, 40, 90, if i % w < w / 2 { see } else { opaque }];
        Look::of(&(0..w * h).flat_map(texel).collect::<Vec<_>>(), w, h)
    }

    /// Neither the size nor what stands for opaque changes a look; which way
    /// up it is does.
    #[test]
    fn a_look_is_the_same_at_any_size() {
        let (small, large) = (slope(1, 60, 255), slope(4, 30, 128));
        assert!(small.shaped_as(&large) && small.apart(&large) < 1.5, "{}", small.apart(&large));
        assert!(small.roughly_apart(&large) < 1.5);
        assert!(small.apart(&large.upside_down()) > 30.0);
        assert!(small.apart(&large.upside_down().upside_down()) < 1.5);
        assert!((small.alpha - 157.5).abs() < 0.1 && (large.alpha - 79.0).abs() < 0.1);
        assert!(!small.shaped_as(&Look::of(&[0; 64 * 4], 8, 8)));
        // Smaller than the cells, and seen nowhere.
        assert!(Look::of(&[9, 0, 0, 0], 1, 1).apart(&Look::of(&[[9, 0, 0, 0]; 4].concat(), 2, 2)) < 0.1);
    }
}
