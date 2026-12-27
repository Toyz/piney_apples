//! DirectDraw surfaces, which most packs also come as: the first level of
//! the formats a picture of colours is kept in.

use super::Pixels;

/// The largest side one may have, as a PNG.
const SIDE: u32 = 8192;

/// How the pixels are kept.
#[derive(Clone, Copy)]
enum Kept {
    /// Blocks of 4 x 4, of so many bytes, by their decoder: from a block, to
    /// RGBA8 rows, of so many bytes each.
    Blocks(usize, fn(&[u8], &mut [u8], usize)),
    /// Four bytes each, and where red, green, blue and alpha are; an alpha
    /// nowhere is opaque.
    Bytes([Option<usize>; 4]),
}

const BC1: Kept = Kept::Blocks(8, bcdec_rs::bc1);
const BC2: Kept = Kept::Blocks(16, bcdec_rs::bc2);
const BC3: Kept = Kept::Blocks(16, bcdec_rs::bc3);
const BC7: Kept = Kept::Blocks(16, bcdec_rs::bc7);

/// `file`'s size and its RGBA8 pixels, in its order.
pub fn read(file: &[u8]) -> Result<Pixels, String> {
    let word = |at: usize| {
        let bytes = file.get(at..at + 4).and_then(|b| b.first_chunk());
        bytes.map(|&b| u32::from_le_bytes(b)).ok_or("cut short")
    };
    if file.get(..4) != Some(b"DDS ") {
        return Err("no DDS file".into());
    }
    let (height, width) = (word(12)?, word(16)?);
    if !(1..=SIDE).contains(&width) || !(1..=SIDE).contains(&height) {
        return Err(format!("{width} x {height}, past {SIDE} a side"));
    }
    /// A pixel format is named by a code, not by where its bits are.
    const NAMED: u32 = 4;
    let (kept, start) = if word(80)? & NAMED == 0 {
        let place = |mask: u32| (0..4).find(|b| mask == 0xff_u32 << (b * 8));
        let places = [place(word(92)?), place(word(96)?), place(word(100)?), place(word(104)?)];
        if word(88)? != 32 || places[..3].contains(&None) {
            return Err("its pixels are not four bytes each".into());
        }
        (Kept::Bytes(places), 128)
    } else {
        match file.get(84..88).ok_or("cut short")? {
            b"DXT1" => (BC1, 128),
            b"DXT2" | b"DXT3" => (BC2, 128),
            b"DXT4" | b"DXT5" => (BC3, 128),
            // The numbers are DXGI's, a format plain and in sRGB.
            b"DX10" => match word(128)? {
                71 | 72 => (BC1, 148),
                74 | 75 => (BC2, 148),
                77 | 78 => (BC3, 148),
                98 | 99 => (BC7, 148),
                28 | 29 => (Kept::Bytes([Some(0), Some(1), Some(2), Some(3)]), 148),
                87 | 91 => (Kept::Bytes([Some(2), Some(1), Some(0), Some(3)]), 148),
                other => return Err(format!("its format is DXGI's {other}")),
            },
            other => return Err(format!("its format is {}", other.escape_ascii())),
        }
    };
    let (w, h, data) = (width as usize, height as usize, file.get(start..).ok_or("cut short")?);
    let rgba = match kept {
        Kept::Bytes(places) => {
            let texels = data.get(..w * h * 4).ok_or("cut short")?.as_chunks::<4>().0;
            texels.iter().flat_map(|t| places.map(|p| p.map_or(255, |p| t[p]))).collect()
        }
        Kept::Blocks(size, decode) => {
            let (across, down) = (w.div_ceil(4), h.div_ceil(4));
            let blocks = data.get(..across * down * size).ok_or("cut short")?;
            // Whole blocks, and then as much of them as the picture has.
            let stride = across * 16;
            let mut whole = vec![0; stride * down * 4];
            for (i, block) in blocks.chunks_exact(size).enumerate() {
                decode(block, &mut whole[i / across * stride * 4 + i % across * 16..], stride);
            }
            whole.chunks_exact(stride).take(h).flat_map(|row| &row[..w * 4]).copied().collect()
        }
    };
    Ok((width, height, rgba))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A header, `data` after it.
    fn file(width: u32, height: u32, format: [u32; 7], more: &[u32], data: &[u8]) -> Vec<u8> {
        let mut words = [0u32; 32];
        words[0] = u32::from_le_bytes(*b"DDS ");
        (words[1], words[3], words[4], words[19]) = (124, height, width, 32);
        words[20..27].copy_from_slice(&format);
        words.iter().chain(more).flat_map(|w| w.to_le_bytes()).chain(data.iter().copied()).collect()
    }

    /// `rgba` as one of blue, green, red and alpha.
    pub fn bgra(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
        let data: Vec<u8> = rgba.as_chunks().0.iter().flat_map(|&[r, g, b, a]| [b, g, r, a]).collect();
        file(width, height, [0x41, 0, 32, 0xff_0000, 0xff00, 0xff, 0xff00_0000], &[], &data)
    }

    fn named(code: &[u8; 4]) -> [u32; 7] {
        [4, u32::from_le_bytes(*code), 0, 0, 0, 0, 0]
    }

    #[test]
    fn a_surface_is_read() {
        let texels: Vec<u8> = (0..24).collect();
        assert_eq!(read(&bgra(3, 2, &texels)).unwrap(), (3, 2, texels));
        // A block of BC1 of one colour, 5:6:5 bits: red. Five texels across
        // take a second block, blue.
        let (red, blue) = ([0, 0xf8, 0, 0xf8, 0, 0, 0, 0], [0x1f, 0, 0x1f, 0, 0, 0, 0, 0]);
        let row = [[255, 0, 0, 255]; 4].into_iter().chain([[0, 0, 255, 255]]);
        let two: Vec<u8> = row.clone().chain(row).flatten().collect();
        for (format, more) in [(named(b"DXT1"), vec![]), (named(b"DX10"), vec![71, 3, 0, 1, 0])] {
            let read = read(&file(5, 2, format, &more, &[red, blue].concat())).unwrap();
            assert_eq!(read, (5, 2, two.clone()));
        }
        // BC7's sixth way, bit 6 first: two ends of 7 bits a channel and one
        // more each, here all ones, and so white.
        let white = (1u128 << 6) | (((1 << 58) - 1) << 7);
        let read = read(&file(4, 4, named(b"DX10"), &[98, 3, 0, 1, 0], &white.to_le_bytes())).unwrap();
        assert_eq!(read, (4, 4, vec![255; 64]));
    }

    #[test]
    fn what_is_no_surface_says_so() {
        let fails = |file: &[u8]| read(file).unwrap_err();
        assert_eq!(fails(b"GIF89a"), "no DDS file");
        assert_eq!(fails(b"DDS "), "cut short");
        assert_eq!(fails(&file(4, 4, named(b"DXT5"), &[], &[0; 15])), "cut short");
        assert_eq!(fails(&file(4, 4, named(b"ATI2"), &[], &[0; 16])), "its format is ATI2");
        assert_eq!(fails(&file(4, 4, named(b"DX10"), &[83, 3, 0, 1, 0], &[0; 16])), "its format is DXGI's 83");
        assert_eq!(fails(&file(9000, 4, named(b"DXT1"), &[], &[])), "9000 x 4, past 8192 a side");
    }
}
