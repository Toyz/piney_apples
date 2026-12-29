//! Not the game's: its letters as the pictures a mod draws its own over
//! (docs/port/textures.md, "Letters").

use piney_render::letters::{ACROSS, sheet_name};
use piney_render::{Upload, UploadFormat};

use super::{BITMAP_GLYPH_ROWS, Face, Fonts, GLYPHS, Kt, Latin, Lettering, japan};

impl Fonts {
    /// All the letters in both sizes: pictures of 16 x 16 cells, by what a
    /// mod calls its own.
    pub fn sheets(&self) -> Vec<(String, Upload)> {
        let mut all = Vec::new();
        for kt in [Kt::SmallFixed, Kt::LargeFixed] {
            let (w, h, _) = self.cell(kt);
            // Two texels a byte.
            let row = ACROSS * w / 2;
            let (cells, clear) = match &self.lettering {
                Lettering::Latin(latin) => (vec![(0, latin.cells(kt.face()))], 0),
                Lettering::Japanese(sheets) => (sheets.cells(kt.small()), japan::CLEAR),
            };
            for (first, bitmap) in cells {
                for (n, page) in (first..).zip(bitmap.chunks(row * h * ACROSS)) {
                    let mut pixels = vec![clear; row * h * ACROSS];
                    // An upload's lowest row is its first.
                    for (to, from) in pixels.chunks_exact_mut(row).rev().zip(page.chunks_exact(row)) {
                        to.copy_from_slice(from);
                    }
                    let cell = (w as u16, h as u16);
                    let upload = Upload {
                        id: 0,
                        width: cell.0 * ACROSS as u16,
                        height: cell.1 * ACROSS as u16,
                        format: UploadFormat::Psmt4,
                        pixels,
                        clut: self.palette.clone(),
                        text: Default::default(),
                    };
                    all.push((sheet_name(cell, n), upload));
                }
            }
        }
        all
    }
}

impl Latin {
    /// The size's bitmap with the port's own letters after it. What the game
    /// reads past its glyphs for `%X` to `%Z` is no letter, and left out.
    fn cells(&self, f: Face) -> Vec<u8> {
        let glyphs = GLYPHS / ACROSS * f.ch * f.stride;
        let own = self.own.map(|own| &own.sheet(f.small).bytes[..]);
        let none = vec![0; BITMAP_GLYPH_ROWS * f.ch * f.stride - glyphs];
        [&self.bitmap(f)[..glyphs], &none, own.unwrap_or_default()].concat()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use piney_data::volume::Volume;

    use super::super::{Kanji, Names};
    use super::*;

    /// The palette index of a texel.
    fn texel(u: &Upload, x: u16, y: u16) -> u8 {
        let i = usize::from(y) * usize::from(u.width) + usize::from(x);
        u.pixels[i / 2] >> (4 * (i % 2)) & 15
    }

    /// Where a line's picture is said to have a letter, it has what the sheet
    /// has under that number, in every size and past the first row.
    #[test]
    fn a_line_has_the_sheets_letters_where_it_says() {
        // The fonts are in the parts' tables: none without them (CI).
        for v in [Volume::Inf, Volume::InfJp, Volume::QuaJp].into_iter().filter(|&v| piney_data::store::has_tables(v)) {
            let fonts = Fonts::bare(v);
            let sheets: HashMap<String, Upload> = fonts.sheets().into_iter().collect();
            let raw: Vec<u8> = if v == Volume::Inf {
                b"#Rfill#W it: Wj.%0 %5, 0123456789 THE quick brown".to_vec()
            } else {
                // Kana, a kanji of each sheet and a sign of the second.
                [&b"\x82\xa0\x83A\x88\x9f\xe4\xa9%0"[..], &b"\x82\xa2".repeat(9)].concat()
            };
            for kt in [Kt::SmallProportional, Kt::SmallFixed, Kt::LargeProportional, Kt::LargeFixed] {
                let mut k = Kanji::new(kt, 128, 24);
                k.write(&fonts, &fonts.expand(&raw, &Names::default()), kt);
                let line = k.upload(0, &fonts);
                let text = line.text.0.as_ref().expect("its letters");
                assert!(text.letters.len() > 12 && text.letters.iter().all(|l| l.wide > 0), "{v}, {kt:?}: {text:?}");
                let (w, h) = text.cell;
                for l in &text.letters {
                    let sheet = &sheets[&sheet_name(text.cell, l.sign / 256)];
                    let (row, column) = (l.sign % 256 / 16, l.sign % 16);
                    for (x, y) in (0..l.wide).flat_map(|x| (0..h).map(move |y| (x, y))) {
                        let in_sheet = texel(sheet, column * w + x, (15 - row) * h + y);
                        assert_eq!(texel(&line, l.x + x, l.y + y), in_sheet, "{v}, {kt:?}: {l:?} at {x}, {y}");
                    }
                }
            }
        }
    }
}
