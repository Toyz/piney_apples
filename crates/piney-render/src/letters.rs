//! Not the game's: its lines of text drawn larger, or with the letters of a
//! mod (docs/port/textures.md). The game writes a line into a small picture of
//! its own ([`crate::Upload`]); that tells here which letters it wrote where,
//! so that the picture can be made again at another size.

use std::collections::HashMap;
use std::fmt;
use std::hash::{DefaultHasher, Hash, Hasher};

use crate::assets::{Image, Stand};

/// A sheet has sixteen rows of sixteen letters.
pub const ACROSS: usize = 16;
pub const A_SHEET: usize = ACROSS * ACROSS;
/// A sheet is as large as the game's, or up to so many times doubled.
const MOST: u32 = 3;
/// Clear texels round a letter that is enlarged, for it to be alone.
const ROUND: usize = 1;

type Texel = [u8; 4];

/// A letter in a line's picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Letter {
    /// Its number in the font.
    pub sign: u16,
    /// The left of its cell and its lowest row, the picture's being bottom-up.
    pub x: u16,
    pub y: u16,
    /// How many of the cell's columns are shown.
    pub wide: u16,
}

/// The letters of a line's picture.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Line {
    /// The size of the font's cells, by which it is known.
    pub cell: (u16, u16),
    pub letters: Vec<Letter>,
}

impl Line {
    /// The sheet that has `l`.
    fn sheet(&self, l: &Letter) -> Sheet {
        (self.cell, l.sign / A_SHEET as u16)
    }
}

/// What a mod's picture of the letters from `256 * n` on is called.
pub fn sheet_name((w, h): (u16, u16), n: u16) -> String {
    format!("FONT_{w}x{h}_{n}")
}

/// What an upload says: a line of text, or nothing. It is not told when a
/// frame is printed, being none of the game's.
#[derive(Clone, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Text(pub Option<Line>);

impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Text")
    }
}

/// Letters larger than the game's, with the smaller sizes of their picture.
struct Drawn {
    doublings: u32,
    image: Image,
}

impl Drawn {
    /// The sheet `image` of cells of this size, as a mod has drawn it.
    fn sheet(image: Image, (w, h): (u16, u16)) -> Result<Drawn, String> {
        let own = (u32::from(w) * ACROSS as u32, u32::from(h) * ACROSS as u32);
        let size = (image.width, image.height);
        let doublings = (0..=MOST).find(|n| (own.0 << n, own.1 << n) == size);
        let wrong = || format!("{} x {}, which is not {} x {} or 2, 4 or 8 times that", size.0, size.1, own.0, own.1);
        doublings.map(|doublings| Drawn { doublings, image }).ok_or_else(wrong)
    }

    /// The game's size doubled `up` times: how many texels a row, and they.
    fn level(&self, up: u32) -> (usize, &[Texel]) {
        let less = self.doublings - up;
        let row = |n: u32| (self.image.width >> n) as usize;
        let before: usize = (0..less).map(|n| row(n) * (self.image.height >> n) as usize).sum();
        (row(less), &self.image.rgba.as_chunks().0[before..])
    }
}

/// The part of a line's picture its letters are in, larger.
pub(crate) struct Large {
    pub doublings: u32,
    /// Its lowest row in the game's picture, and how many of them it has.
    pub first: u32,
    pub rows: u32,
    /// Whether some of it is a mod's, to be read as it is.
    pub drawn: bool,
    pub image: Image,
}

/// The part being put together.
struct Page {
    doublings: u32,
    /// In the game's texels.
    width: usize,
    first: usize,
    levels: Vec<Vec<Texel>>,
}

impl Page {
    /// The cell of `from` whose left and lowest row are `at`, as `l` has it.
    fn lay(&mut self, l: &Letter, h: u16, from: &Drawn, (left, foot): (usize, usize)) {
        for (level, up) in self.levels.iter_mut().zip((0..=self.doublings).rev()) {
            // This one is the game's size so often doubled; of letters not as
            // large, each texel is there several times.
            let has = up.min(from.doublings);
            let less = up - has;
            let (row, own) = from.level(has);
            for y in 0..usize::from(h) << up {
                let a = (((foot << up) + y) >> less) * row + (left << has);
                let b = (((usize::from(l.y) - self.first) << up) + y) * (self.width << up) + (usize::from(l.x) << up);
                let to = &mut level[b..][..usize::from(l.wide) << up];
                to.iter_mut().enumerate().for_each(|(x, t)| *t = own[a + (x >> less)]);
            }
        }
    }
}

/// A sheet of letters: of cells of this size, the n-th.
pub(crate) type Sheet = ((u16, u16), u16);

/// The letters there are to draw lines with.
#[derive(Default)]
pub(crate) struct Letters {
    /// The mods' sheets that a line has asked for; None where there is none,
    /// or not yet.
    sheets: HashMap<Sheet, Option<Drawn>>,
    /// The game's own, enlarged, by what each is known by; None while it is
    /// made.
    own: HashMap<Stand, Option<Drawn>>,
}

impl Letters {
    /// The sheets `line` is the first to need.
    pub fn new_sheets(&mut self, line: &Line) -> Vec<Sheet> {
        let mut new = Vec::new();
        for l in &line.letters {
            let sheet = line.sheet(l);
            self.sheets.entry(sheet).or_insert_with(|| {
                new.push(sheet);
                None
            });
        }
        new
    }

    /// `image` for `sheet`, if it has its size.
    pub fn take(&mut self, sheet: Sheet, image: Image) -> Result<(), String> {
        let drawn = Drawn::sheet(image, sheet.0)?;
        self.sheets.insert(sheet, Some(drawn));
        Ok(())
    }

    /// `image` for the letter of the game's own known by `stand`.
    pub fn take_own(&mut self, stand: Stand, image: Image) {
        if let Stand::Larger { doublings, .. } = stand {
            self.own.insert(stand, Some(Drawn { doublings, image }));
        }
    }

    fn sheet(&self, line: &Line, l: &Letter) -> Option<&Drawn> {
        self.sheets.get(&line.sheet(l))?.as_ref()
    }

    /// How often `line` is doubled where the game's letters are `own` times,
    /// and whether a mod's are in it; None where it stays as it is.
    pub fn size(&self, line: &Line, own: u32) -> Option<(u32, bool)> {
        let largest = line.letters.iter().filter_map(|l| self.sheet(line, l)).map(|s| s.doublings).max();
        let doublings = largest.map_or(own, |of_a_mod| of_a_mod.max(own));
        (largest.is_some() || own > 0).then_some((doublings, largest.is_some()))
    }

    /// `line`, which the game has in `small`, with the letters of the mods,
    /// and its own doubled `own` times where there are none. None while one
    /// of those is not there: it is asked of `make`, which has it at once or
    /// brings it later ([`Letters::take_own`]).
    pub fn written(
        &mut self,
        small: &Image,
        line: &Line,
        own: u32,
        mut make: impl FnMut(&Stand, Image) -> Option<Image>,
    ) -> Option<Large> {
        let (doublings, drawn) = self.size(line, own)?;
        let (width, (w, h)) = (small.width as usize, line.cell);
        let fits = |l: &&Letter| {
            l.wide > 0 && l.wide <= w && u32::from(l.x + l.wide) <= small.width && u32::from(l.y + h) <= small.height
        };
        let letters: Vec<&Letter> = line.letters.iter().filter(fits).collect();
        let first = letters.iter().map(|l| l.y).min()?;
        let rows = letters.iter().map(|l| l.y + h).max()? - first;
        let clear = small.rgba.as_chunks().0.iter().find(|t| t[3] == 0).copied().unwrap_or_default();
        // The game's own among them, all asked for before any is waited for.
        let mut alone = |l: &Letter| {
            let (stand, image) = cut(small, l, h, clear, own);
            let made = |stand: &Stand| make(stand, image).map(|image| Drawn { doublings: own, image });
            self.own.entry(stand.clone()).or_insert_with_key(made);
            stand
        };
        let cells = letters.iter().map(|l| (*l, line.sheet(l)));
        let of_the_game = |sheet: &Sheet| !matches!(self.sheets.get(sheet), Some(Some(_)));
        let cells: Vec<_> = cells.map(|(l, sheet)| (l, of_the_game(&sheet).then(|| alone(l)), sheet)).collect();
        let texels = width * usize::from(rows);
        let levels = (0..=doublings).rev().map(|up| vec![clear; texels << (2 * up)]).collect();
        let mut page = Page { doublings, width, first: first.into(), levels };
        for (l, own, sheet) in cells {
            if let Some(own) = own {
                page.lay(l, h, self.own.get(&own)?.as_ref()?, (ROUND, ROUND));
            } else {
                let (row, column) = (usize::from(l.sign) % A_SHEET / ACROSS, usize::from(l.sign) % ACROSS);
                let at = (column * usize::from(w), (ACROSS - 1 - row) * usize::from(h));
                page.lay(l, h, self.sheets.get(&sheet)?.as_ref()?, at);
            }
        }
        let rgba = page.levels.concat().into_flattened();
        let (width, height) = (small.width << doublings, u32::from(rows) << doublings);
        let image = Image { width, height, levels: doublings + 1, rgba };
        Some(Large { doublings, first: first.into(), rows: rows.into(), drawn, image })
    }
}

/// Letter `l` of the picture `small`, `h` rows high, with [`ROUND`] texels of
/// `clear` round it, and what it is known by doubled so often.
fn cut(small: &Image, l: &Letter, h: u16, clear: Texel, doublings: u32) -> (Stand, Image) {
    let texels = small.rgba.as_chunks().0;
    let (x, y) = (usize::from(l.x), usize::from(l.y));
    let (width, height) = (usize::from(l.wide) + 2 * ROUND, usize::from(h) + 2 * ROUND);
    let mut cut = vec![clear; width * height];
    for (row, to) in cut.chunks_mut(width).skip(ROUND).take(h.into()).enumerate() {
        let from = &texels[(y + row) * small.width as usize + x..][..l.wide.into()];
        to[ROUND..][..from.len()].copy_from_slice(from);
    }
    let mut hasher = DefaultHasher::new();
    (width, &cut).hash(&mut hasher);
    let image = Image { width: width as u32, height: height as u32, levels: 1, rgba: cut.into_flattened() };
    (Stand::Larger { texels: hasher.finish(), doublings }, image)
}

#[cfg(test)]
mod tests {
    use super::*;
    use piney_data::texture;

    const INK: Texel = [255, 255, 255, 255];
    const CLEAR: Texel = [0, 0, 0, 0];

    /// A picture of 32 x 32 texels with a stroke down the middle of each of
    /// two letters of 8 x 16, signs 3 and 260, in its upper row.
    fn line() -> (Image, Line) {
        let at = |x: u16, sign| Letter { sign, x, y: 16, wide: 8 };
        let ink = |x: usize, y: usize| (18..30).contains(&y) && (x == 4 || x == 12);
        let rgba = (0..32 * 32).flat_map(|i| if ink(i % 32, i / 32) { INK } else { CLEAR }).collect();
        let small = Image { width: 32, height: 32, levels: 1, rgba };
        (small, Line { cell: (8, 16), letters: vec![at(0, 3), at(8, 260)] })
    }

    /// A sheet of cells of 8 x 16 so often doubled, each texel the number of
    /// its cell and how high in it it is.
    fn sheet(doublings: u32) -> Image {
        let (w, h) = (128 << doublings, 256 << doublings);
        let texel = |i: usize| {
            let (x, up) = ((i % w) >> doublings, (h - 1 - i / w) >> doublings);
            // The rows are bottom-up, the letters from the top on.
            [(up / 16 * 16 + x / 8) as u8, 15 - (up % 16) as u8, 7, 255]
        };
        with_levels(w as u32, h as u32, (0..w * h).flat_map(texel).collect())
    }

    fn with_levels(width: u32, height: u32, rgba: Vec<u8>) -> Image {
        let levels = texture::mip_chain(width, height, vec![rgba]);
        Image { width, height, levels: levels.len() as u32, rgba: levels.concat() }
    }

    /// A letter made at once.
    fn at_once(stand: &Stand, Image { width, height, rgba, .. }: Image) -> Option<Image> {
        let Stand::Larger { doublings, .. } = stand else { return None };
        let rgba = crate::enlarged(&rgba, width as usize, *doublings);
        Some(with_levels(width << doublings, height << doublings, rgba))
    }

    fn texel(large: &Large, level: u32, x: usize, y: usize) -> Texel {
        let size = |n: u32| (large.image.width >> n) as usize * (large.image.height >> n) as usize;
        let before: usize = (0..level).map(size).sum();
        large.image.rgba.as_chunks().0[before + y * (large.image.width >> level) as usize + x]
    }

    /// Whether it is ink, which enlarging may leave a little short of it.
    fn is_ink(t: Texel) -> bool {
        t.iter().all(|&c| c > 250)
    }

    #[test]
    fn a_line_stays_as_it_is_or_grows() {
        let (small, line) = line();
        let mut letters = Letters::default();
        assert!(letters.written(&small, &line, 0, at_once).is_none());
        let large = letters.written(&small, &line, 2, at_once).unwrap();
        assert_eq!((large.doublings, large.first, large.rows, large.drawn), (2, 16, 16, false));
        assert_eq!((large.image.width, large.image.height, large.image.levels), (128, 64, 3));
        // Both strokes, alike, and the same stroke at the game's own size.
        for x in 0..32 {
            assert_eq!(texel(&large, 0, x, 32), texel(&large, 0, 32 + x, 32));
        }
        assert!(is_ink(texel(&large, 0, 18, 32)) && texel(&large, 0, 2, 32) == CLEAR);
        assert!(is_ink(texel(&large, 2, 4, 8)) && texel(&large, 2, 2, 8) == CLEAR);
        assert_eq!(letters.own.len(), 1, "one letter, made once");
    }

    #[test]
    fn a_line_waits_for_all_its_letters() {
        let (mut small, line) = line();
        // The second is another letter: its stroke is one texel lower.
        small.rgba[(17 * 32 + 12) * 4..][..4].copy_from_slice(&INK);
        let (mut letters, mut asked) = (Letters::default(), Vec::new());
        let mut later = |stand: &Stand, of| {
            asked.push((stand.clone(), at_once(stand, of).unwrap()));
            None
        };
        assert!(letters.written(&small, &line, 1, &mut later).is_none());
        assert!(letters.written(&small, &line, 1, &mut later).is_none());
        assert_eq!(asked.len(), 2, "each asked for once");
        let never = |_: &Stand, _| panic!("asked for again");
        for (stand, image) in asked {
            assert!(letters.written(&small, &line, 1, never).is_none());
            letters.take_own(stand, image);
        }
        let now = Letters::default().written(&small, &line, 1, at_once).unwrap();
        assert!(letters.written(&small, &line, 1, never).unwrap().image.rgba == now.image.rgba);
    }

    #[test]
    fn a_mods_letters_are_laid_beside_the_games() {
        let (small, line) = line();
        let mut letters = Letters::default();
        assert_eq!(letters.new_sheets(&line), [((8, 16), 0), ((8, 16), 1)]);
        assert_eq!(letters.new_sheets(&line), []);
        letters.take(((8, 16), 0), sheet(3)).unwrap();
        let large = letters.written(&small, &line, 1, at_once).unwrap();
        assert_eq!((large.doublings, large.drawn, large.image.levels), (3, true, 4));
        for level in 0..4 {
            let up = 3 - level;
            for (x, y) in [(0, 0), (7, 0), (3, 9), (7, 15)] {
                assert_eq!(texel(&large, level, x << up, y << up), [3, y as u8, 7, 255], "level {level}");
            }
        }
        // The other is the game's: twice as large, and that four times over.
        let other = |x| texel(&large, 0, x, 64);
        assert!(is_ink(other(100)) && other(66) == CLEAR);
        assert!((64..128).step_by(4).all(|x| (x..x + 4).all(|at| other(at) == other(x))));
    }

    #[test]
    fn a_sheet_has_the_fonts_size_or_two_four_or_eight_times_that() {
        let mut letters = Letters::default();
        for doublings in 0..=3 {
            letters.take(((8, 16), 0), sheet(doublings)).unwrap();
        }
        let wrong = letters.take(((12, 20), 0), sheet(0)).unwrap_err();
        assert_eq!(wrong, "128 x 256, which is not 192 x 320 or 2, 4 or 8 times that");
    }
}
