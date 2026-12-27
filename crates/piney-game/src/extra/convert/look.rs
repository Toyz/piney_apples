//! What a picture looks like, whatever its size: made very small.

/// The cells a side a picture is told by, and those it is looked for with.
const FINE: usize = 32;
const COARSE: usize = 16;

/// A picture in cells, each its mean colour as far as it is seen (weighed by
/// the alpha) and its alpha.
pub struct Look {
    width: u32,
    height: u32,
    fine: Vec<u8>,
    coarse: Vec<u8>,
    /// Clear all over: its colours are taken as seen, and are like no
    /// picture's that is.
    unseen: bool,
}

impl Look {
    /// A picture whose alpha is `opaque` where nothing shows through. More is
    /// no more than that: what enlarged a pack's picture may have gone past it.
    pub fn of(rgba: &[u8], width: u32, height: u32, opaque: u8) -> Look {
        let texels = rgba.as_chunks::<4>().0;
        let unseen = texels.iter().all(|t| t[3] == 0);
        let share = |a: u8| if unseen { 1.0 } else { f32::from(a.min(opaque)) / f32::from(opaque) };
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
        Look { width, height, coarse: halved(&fine), fine, unseen }
    }

    /// The same with its last row first.
    pub fn upside_down(&self) -> Look {
        let turned = |cells: &[u8], side: usize| cells.rchunks_exact(side * 4).flatten().copied().collect();
        Look { fine: turned(&self.fine, FINE), coarse: turned(&self.coarse, COARSE), ..*self }
    }

    /// Of the same proportions, and to be seen if the other is.
    pub fn shaped_as(&self, other: &Look) -> bool {
        self.unseen == other.unseen
            && u64::from(self.width) * u64::from(other.height) == u64::from(self.height) * u64::from(other.width)
    }

    /// How far apart two are, of 255.
    pub fn apart(&self, other: &Look) -> f32 {
        apart(&self.fine, &other.fine)
    }

    /// How far the patterns of two agree, whatever their colours: 1 for the
    /// same one, about 0 for two that have nothing to do with each other.
    pub fn agrees(&self, other: &Look) -> f32 {
        /// A picture with no more to it than this is plain.
        const PLAIN: f32 = 2.0;
        let (a, b) = (departures(&self.fine), departures(&other.fine));
        let sum = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(x, y)| x * y).sum::<f32>();
        let (ours, theirs) = (sum(&a, &a), sum(&b, &b));
        let plain = |sum: f32| sum <= PLAIN * PLAIN * a.len() as f32;
        match (plain(ours), plain(theirs)) {
            (true, true) => 1.0,
            (false, false) => sum(&a, &b) / (ours * theirs).sqrt(),
            _ => 0.0,
        }
    }

    /// [`Look::apart`] sooner, and less sure.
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

/// How far each value of `cells` is from its channel's mean.
fn departures(cells: &[u8]) -> Vec<f32> {
    let cells = cells.as_chunks::<4>().0;
    let sum = cells.iter().fold([0u32; 4], |sum, c| std::array::from_fn(|i| sum[i] + u32::from(c[i])));
    let mean = sum.map(|s| s as f32 / cells.len() as f32);
    cells.iter().flat_map(|c| std::array::from_fn::<_, 4, _>(|i| f32::from(c[i]) - mean[i])).collect()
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
        Look::of(&(0..w * h).flat_map(texel).collect::<Vec<_>>(), w, h, opaque)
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
        assert!(!small.shaped_as(&Look::of(&[0; 64 * 4], 8, 8, 255)));
        // Smaller than the cells, and seen nowhere.
        let unseen = |side: u32| Look::of(&[9, 0, 0, 0].repeat((side * side) as usize), side, side, 255);
        assert!(unseen(1).apart(&unseen(2)) < 0.1 && unseen(1).shaped_as(&unseen(2)));
        assert!(!unseen(2).shaped_as(&Look::of(&[9, 0, 0, 128].repeat(4), 2, 2, 128)));
        // The pattern is the same in other colours; a plain one has none.
        let red = Look::of(&[90, 30, 30, 255].repeat(64 * 32), 64, 32, 255);
        assert!(small.agrees(&large) > 0.99 && small.agrees(&large.upside_down()) < 0.7);
        assert_eq!((small.agrees(&red), red.agrees(&red)), (0.0, 1.0));
        // One speck past what is opaque changes nothing.
        let mut specked = [90, 90, 90, 128].repeat(64 * 64);
        let plain = Look::of(&specked, 64, 64, 128);
        specked[3] = 178;
        assert!(plain.apart(&Look::of(&specked, 64, 64, 128)) < 0.1);
    }
}
