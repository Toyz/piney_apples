//! Not the game's: a texture drawn at twice its size or four times, for the
//! textures no mod has a picture for (docs/port/textures.md). Nothing is
//! made up: a texel's four parts keep its mean, and no part has a colour
//! that is not between those of the texels round it.

/// RGBA, each 0 to 255.
type Rgba = [f32; 4];

/// Texels of what lies past a texture's edges, worked out with it.
const BORDER: usize = 4;
/// How often the edges are found and drawn sharper.
const ROUNDS: usize = 2;
/// How much of the way to its neighbour a texel goes in a round, at most.
const SHARPEN: f32 = 0.35;

/// How deep a hollow, in light, a texel goes half as far in.
const SHALLOW: f32 = 8.0;
/// Less of an edge than this is none.
const FLAT: f32 = 0.02;

/// `rgba`, `width` texels a row, at `2^doublings` times its size each way.
pub fn enlarged(rgba: &[u8], width: usize, doublings: u32) -> Vec<u8> {
    let small = Grid::of(rgba, width);
    let mut large = small.bordered();
    for _ in 0..doublings {
        large = doubled(&large);
    }
    let (k, cut) = (1 << doublings, BORDER << doublings);
    let row = |y: usize| &large.at[(y + cut) * large.w + cut..][..small.w * k];
    let byte = |c: f32| (c + 0.5) as u8;
    (0..small.h * k).flat_map(row).flat_map(|t| t.map(byte)).collect()
}

/// Values laid out in rows.
#[derive(Clone)]
struct Grid<T> {
    w: usize,
    h: usize,
    at: Vec<T>,
}

impl<T: Copy> Grid<T> {
    fn made(w: usize, h: usize, of: impl Fn(usize, usize) -> T) -> Grid<T> {
        let mut at = Vec::with_capacity(w * h);
        for y in 0..h {
            at.extend((0..w).map(|x| of(x, y)));
        }
        Grid { w, h, at }
    }

    fn map<U: Copy>(&self, f: impl Fn(T) -> U) -> Grid<U> {
        Grid { w: self.w, h: self.h, at: self.at.iter().map(|&t| f(t)).collect() }
    }

    /// The value there, or the nearest one inside.
    fn near(&self, x: isize, y: isize) -> T {
        let (x, y) = (x.clamp(0, self.w as isize - 1), y.clamp(0, self.h as isize - 1));
        self.at[y as usize * self.w + x as usize]
    }
}

/// What can be mixed.
trait Mix: Copy {
    const NONE: Self;
    fn add(self, other: Self, k: f32) -> Self;
}

impl<const N: usize> Mix for [f32; N] {
    const NONE: Self = [0.0; N];
    fn add(mut self, other: Self, k: f32) -> Self {
        self.iter_mut().zip(other).for_each(|(a, b)| *a += b * k);
        self
    }
}

impl<T: Mix> Grid<T> {
    /// `kernel` over the values round each, both ways.
    fn blurred(&self, kernel: &[f32]) -> Grid<T> {
        let first = -(kernel.len() as isize / 2);
        let over = |line: isize| (first + line..).zip(kernel.iter().copied());
        let across = self.rows(self.w, self.h, |y, sums| self.slid(y, over(0), sums, 1));
        across.rows(self.w, self.h, |y, sums| across.stacked(over(y as isize), sums))
    }

    /// `h` rows of `w` sums, each begun at nothing and filled by `fill`.
    fn rows(&self, w: usize, h: usize, fill: impl Fn(usize, &mut [T])) -> Grid<T> {
        let mut at = vec![T::NONE; w * h];
        at.chunks_exact_mut(w).enumerate().for_each(|(y, row)| fill(y, row));
        Grid { w, h, at }
    }

    /// Row `y` moved by each of `moves` and added by its weight, to every
    /// `step`th of `sums`.
    fn slid(&self, y: usize, moves: impl Iterator<Item = (isize, f32)>, sums: &mut [T], step: usize) {
        let row = &self.at[y * self.w..][..self.w];
        let last = self.w as isize - 1;
        for (by, k) in moves {
            let sums = sums.iter_mut().step_by(step);
            // The few whose value lies outside, and those between them.
            let (left, right) = ((-by).max(0) as usize, by.max(0) as usize);
            let inside = &row[right.min(self.w)..self.w - left.min(self.w)];
            let outside = |n: usize, at: isize| std::iter::repeat_n(row[at as usize], n.min(self.w));
            let moved = outside(left, 0).chain(inside.iter().copied()).chain(outside(right, last));
            sums.zip(moved).for_each(|(sum, t)| *sum = sum.add(t, k));
        }
    }

    /// The rows `lines`, those past an edge its last, added by their weights.
    fn stacked(&self, lines: impl Iterator<Item = (isize, f32)>, sums: &mut [T]) {
        for (y, k) in lines {
            let y = y.clamp(0, self.h as isize - 1) as usize;
            sums.iter_mut().zip(&self.at[y * self.w..][..self.w]).for_each(|(sum, &t)| *sum = sum.add(t, k));
        }
    }

    /// Between the four values round (`x`, `y`).
    fn between(&self, x: f32, y: f32) -> T {
        let (x, y) = (x.clamp(0.0, self.w as f32 - 1.0), y.clamp(0.0, self.h as f32 - 1.0));
        let (i, j) = ((x as usize).min(self.w - 2), (y as usize).min(self.h - 2));
        let (u, v) = (x - i as f32, y - j as f32);
        let rows = &self.at[j * self.w + i..];
        T::NONE
            .add(rows[0], (1.0 - u) * (1.0 - v))
            .add(rows[1], u * (1.0 - v))
            .add(rows[self.w], (1.0 - u) * v)
            .add(rows[self.w + 1], u * v)
    }

    /// At twice the size: each value's four parts, a quarter of it off its
    /// middle, from the values round it by `kernel`. It is for the part to the
    /// right, whose nearest value is its middle one but one.
    fn parts(&self, kernel: &[f32]) -> Grid<T> {
        let before = kernel.len() as isize / 2 - 1;
        let over = |odd: usize| {
            let side = if odd == 1 { 1 } else { -1 };
            (-before..).zip(kernel.iter().copied()).map(move |(i, k)| (i * side, k))
        };
        let across = self.rows(self.w * 2, self.h, |y, sums| {
            [0, 1].into_iter().for_each(|odd| self.slid(y, over(odd), &mut sums[odd..], 2));
        });
        across.rows(self.w * 2, self.h * 2, |y, sums| {
            across.stacked(over(y % 2).map(|(i, k)| (i + (y / 2) as isize, k)), sums);
        })
    }

    /// At half the size: the mean of each four.
    fn halved(&self) -> Grid<T> {
        Grid::made(self.w / 2, self.h / 2, |x, y| {
            let (a, b) = self.at[y * 2 * self.w + x * 2..].split_at(self.w);
            T::NONE.add(a[0], 0.25).add(a[1], 0.25).add(b[0], 0.25).add(b[1], 0.25)
        })
    }
}

impl Grid<Rgba> {
    fn of(rgba: &[u8], w: usize) -> Grid<Rgba> {
        let at: Vec<Rgba> = rgba.as_chunks().0.iter().map(|t: &[u8; 4]| t.map(f32::from)).collect();
        Grid { w, h: at.len() / w, at }
    }

    /// With [`BORDER`] texels more on every side: the opposite side's where
    /// the texture goes on there, as a floor's does, or else its last.
    fn bordered(&self) -> Grid<Rgba> {
        let (w, h) = (self.w, self.h);
        let over_x = goes_on(w, |x| self.at.iter().skip(x).step_by(w));
        let over_y = goes_on(h, |y| self.at[y * w..][..w].iter());
        // Where in `n` texels the border's `i`th is.
        let place = |i: usize, n: usize, over: bool| {
            let i = i as isize - BORDER as isize;
            if over { i.rem_euclid(n as isize) } else { i }
        };
        Grid::made(w + 2 * BORDER, h + 2 * BORDER, |x, y| self.near(place(x, w, over_x), place(y, h, over_y)))
    }

    /// The least and the most of each channel in the 3 x 3 texels round
    /// each.
    fn bounds(&self) -> Grid<(Rgba, Rgba)> {
        let both = |(lo, hi): (Rgba, Rgba), (a, b): (Rgba, Rgba)| {
            let each = |f: fn(f32, f32) -> f32, a: Rgba, b: Rgba| std::array::from_fn(|c| f(a[c], b[c]));
            (each(f32::min, lo, a), each(f32::max, hi, b))
        };
        let three = |g: &Grid<(Rgba, Rgba)>, dx: isize, dy: isize| {
            Grid::made(g.w, g.h, |x, y| {
                let (x, y) = (x as isize, y as isize);
                both(both(g.near(x, y), g.near(x - dx, y - dy)), g.near(x + dx, y + dy))
            })
        };
        three(&three(&self.map(|t| (t, t)), 1, 0), 0, 1)
    }
}

/// Whether a texture goes on past its last of `n` lines at its first: the two
/// are about as alike as lines side by side are.
fn goes_on<'a, L: Iterator<Item = &'a Rgba>>(n: usize, line: impl Fn(usize) -> L) -> bool {
    let apart = |a: usize, b: usize| -> f32 {
        let texels = line(a).zip(line(b)).flat_map(|(a, b)| a.iter().zip(b));
        texels.map(|(a, b)| (a - b).abs()).sum()
    };
    n > 1 && apart(n - 1, 0) <= 1.5 * apart(0, 1).max(apart(n - 2, n - 1))
}

/// For a part a quarter of a texel past the middle: the texel before, its
/// own, the next, and the one after. Catmull and Rom's cubic, and straight.
const CUBIC: [f32; 4] = [-9.0 / 128.0, 111.0 / 128.0, 29.0 / 128.0, -3.0 / 128.0];
const STRAIGHT: [f32; 2] = [0.75, 0.25];

/// `small` at twice its size.
fn doubled(small: &Grid<Rgba>) -> Grid<Rgba> {
    let bounds = small.bounds();
    let hold = |large: Grid<Rgba>| {
        Grid::made(large.w, large.h, |x, y| {
            let (lo, hi) = bounds.at[y / 2 * small.w + x / 2];
            let t = large.at[y * large.w + x];
            std::array::from_fn(|c| t[c].clamp(lo[c], hi[c]))
        })
    };
    // What the parts' mean is off by goes back to them, twice.
    let settled = |large: Grid<Rgba>| {
        (0..2).fold(hold(large), |large, _| {
            let mean = large.halved();
            let off = Grid { at: small.at.iter().zip(&mean.at).map(|(a, b)| a.add(*b, -1.0)).collect(), ..mean };
            let back = off.parts(&STRAIGHT);
            hold(Grid { at: large.at.iter().zip(&back.at).map(|(a, b)| a.add(*b, 1.0)).collect(), ..large })
        })
    };
    (0..ROUNDS).fold(settled(small.parts(&CUBIC)), |large, _| settled(sharper(&large)))
}

/// A bell's weights, `spread` texels wide.
fn bell(spread: f32) -> Vec<f32> {
    let r = (3.0 * spread + 0.5) as i32;
    let k: Vec<f32> = (-r..=r).map(|i| (-(i * i) as f32 / (2.0 * spread * spread)).exp()).collect();
    let sum: f32 = k.iter().sum();
    k.into_iter().map(|k| k / sum).collect()
}

/// `g` smoothed along the edges in it, by how much of an edge there is, and
/// drawn together across them: each texel to the neighbour on its own side.
fn sharper(g: &Grid<Rgba>) -> Grid<Rgba> {
    // An edge of the alpha's is one too.
    let light = g.map(|[r, g, b, a]| [0.299 * r + 0.587 * g + 0.114 * b + a]).blurred(&bell(0.7));
    let slopes = Grid::made(g.w, g.h, |x, y| {
        let (x, y) = (x as isize, y as isize);
        let across = (light.near(x + 1, y)[0] - light.near(x - 1, y)[0]) / 2.0;
        let down = (light.near(x, y + 1)[0] - light.near(x, y - 1)[0]) / 2.0;
        [across * across, across * down, down * down]
    });
    // The way across the edge at each texel, and how much of one it is.
    let edges = slopes.blurred(&bell(1.5)).map(|[a, b, c]| {
        let d = ((a - c) * (a - c) + 4.0 * b * b).sqrt();
        let cos = if d > 0.0 { (a - c) / d } else { 1.0 };
        let (x, y) = (((1.0 + cos) / 2.0).max(0.0).sqrt(), ((1.0 - cos) / 2.0).max(0.0).sqrt().copysign(b));
        (x, y, d / (a + c + 4.0))
    });
    let along = Grid::made(g.w, g.h, |x, y| {
        let i = y * g.w + x;
        let (dx, dy, much) = edges.at[i];
        if much < FLAT {
            return g.at[i];
        }
        let (x, y) = (x as f32, y as f32);
        let one = |t: f32| g.between(x - dy * t, y + dx * t);
        let mean = Rgba::NONE.add(g.at[i], 0.4).add(one(-1.5), 0.12).add(one(-0.75), 0.18);
        let mean = mean.add(one(0.75), 0.18).add(one(1.5), 0.12);
        g.at[i].add(mean, much).add(g.at[i], -much)
    });
    Grid::made(g.w, g.h, |x, y| {
        let i = y * g.w + x;
        let (dx, dy, much) = edges.at[i];
        let (x, y, here) = (x as f32, y as f32, along.at[i]);
        if much < FLAT {
            return here;
        }
        let ([a], [b]) = (light.between(x + dx, y + dy), light.between(x - dx, y - dy));
        let hollow = a + b - 2.0 * light.at[i][0];
        // In a hollow the darker side is its own, on a ridge the lighter.
        let side = if (a > b) == (hollow > 0.0) { -1.0 } else { 1.0 };
        let to = along.between(x + side * dx, y + side * dy);
        let k = hollow.abs() / (hollow.abs() + SHALLOW) * much * SHARPEN;
        here.add(to, k).add(here, -k)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A texture of `w` by `h` with a texel of `of` at each place.
    fn texture(w: usize, h: usize, of: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
        (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| of(x, y)).collect()
    }

    /// A disc with a stripe through it, see-through round it.
    fn drawn(x: usize, y: usize) -> [u8; 4] {
        let (dx, dy) = (x as i32 - 16, y as i32 - 16);
        let inside = dx * dx + dy * dy < 150;
        [if (dx + dy).abs() < 4 { 250 } else { 40 }, 90, 160, if inside { 255 } else { 0 }]
    }

    #[test]
    fn one_colour_stays_one() {
        let flat = texture(8, 4, |_, _| [10, 200, 77, 128]);
        assert_eq!(enlarged(&flat, 8, 2), texture(32, 16, |_, _| [10, 200, 77, 128]));
    }

    /// Every four parts have their texel's mean, but for a hair, and no
    /// colour that none of the texels round it reach.
    #[test]
    fn a_texel_keeps_its_mean_and_its_neighbours_colours() {
        let (small, large) = (texture(32, 32, drawn), enlarged(&texture(32, 32, drawn), 32, 1));
        let part = |x: usize, y: usize, c: usize| f32::from(large[(y * 64 + x) * 4 + c]);
        let mut off = 0.0;
        for (i, &was) in small.iter().enumerate() {
            let (x, y, c) = (i / 4 % 32, i / 128, i % 4);
            let parts = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| part(2 * x + dx, 2 * y + dy, c));
            off += (parts.iter().sum::<f32>() / 4.0 - f32::from(was)).abs();
            // The first line's neighbours may be the last one's.
            if (1..31).contains(&x) && (1..31).contains(&y) {
                let round = (y - 1..=y + 1).flat_map(|y| (x - 1..=x + 1).map(move |x| (x, y)));
                let round: Vec<f32> = round.map(|(x, y)| f32::from(small[(y * 32 + x) * 4 + c])).collect();
                let (lo, hi) = round.iter().fold((255f32, 0f32), |(lo, hi), &v| (lo.min(v), hi.max(v)));
                assert!(parts.iter().all(|p| (lo..=hi).contains(p)), "({x}, {y}): {parts:?} of {lo} to {hi}");
            }
        }
        assert!(off / (small.len() as f32) < 1.5, "{}", off / small.len() as f32);
    }

    /// A floor's texture goes on at its edges, a face's does not.
    #[test]
    fn a_floor_goes_on_at_its_edges() {
        let wave = |x: usize| (128.0 + 100.0 * (x as f32 * std::f32::consts::TAU / 32.0).sin()) as u8;
        let floor = Grid::of(&texture(32, 32, |x, _| [wave(x), 0, 0, 255]), 32).bordered();
        assert_eq!(floor.at[0][0], f32::from(wave(28)));
        let slope = Grid::of(&texture(32, 32, |x, _| [x as u8 * 8, 0, 0, 255]), 32).bordered();
        assert_eq!(slope.at[0][0], 0.0);
    }
}
