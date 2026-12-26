//! The menus' texts: slots of a fixed number of glyphs, each a row of
//! `menuKanji`'s 128-texel texture. America's hold 16 of its 8-texel letters,
//! Japan's 9 of its 14-texel characters; the menus fill them with
//! `ccKanjiStrcat(buf, s, n)` (main 0x0015eed0, INFJ 0x0015d4e0) and copy slot
//! `k` of a fixed text from `str + n * k`.

use piney_data::tables::sjis::encode;
use piney_data::volume::{Region, Volume};

use super::{extended_code, japan, letters};

/// A full-width space.
const WIDE_SPACE: [u8; 2] = [0x81, 0x40];

/// Glyphs in a slot.
fn glyphs(region: Region) -> usize {
    region.pick(16, 9)
}

/// Bytes a slot of a fixed text takes.
pub fn slot_bytes(v: Volume) -> usize {
    v.region().pick(16, 18)
}

/// Texels a slot's row is drawn across: `ccKanji::SetClm(glyphs, ..)` (main
/// 0x0015edb0), 8 a letter or 14 a character. Japan's row stops two short of
/// the texture's edge.
pub fn row_width(v: Volume) -> i32 {
    let region = v.region();
    glyphs(region) as i32 * region.pick(8, 14)
}

/// A slot of a menu's text: `s` cut or padded with spaces to its glyphs.
/// `#0` and `#1` (the names) are left out here; `#x` colour codes are kept and
/// not counted; `%x` counts one.
pub fn push_slot(v: Volume, buf: &mut Vec<u8>, s: &[u8]) {
    let region = v.region();
    let mut rest = s;
    let mut left = glyphs(region);
    while left > 0 {
        rest = match *rest {
            [b'#', b'0' | b'1', ref after @ ..] => after,
            [b'#', c, ref after @ ..] => {
                buf.extend([b'#', c]);
                after
            }
            [] | [0, ..] => {
                buf.extend_from_slice(region.pick(b" ", &WIDE_SPACE));
                left -= 1;
                rest
            }
            [b'%', c, ref after @ ..] => {
                buf.extend([b'%', c]);
                left -= 1;
                after
            }
            _ => {
                left -= 1;
                match region {
                    Region::America => push_latin(buf, rest),
                    Region::Japan => japan::push_character(buf, rest),
                }
            }
        };
    }
}

/// One character of America's text; the rest after it. A Shift-JIS character
/// becomes its `%x` code or else `_` for its first byte alone; a letter of the
/// port's own stays.
fn push_latin<'a>(buf: &mut Vec<u8>, s: &'a [u8]) -> &'a [u8] {
    let (c, next) = (s[0], s.get(1).copied().unwrap_or(0));
    if (0x20..0x80).contains(&c) {
        buf.push(c);
        return &s[1..];
    }
    let code = extended_code(u16::from_be_bytes([c, next]));
    if code >> 8 == u16::from(b'%') || letters::glyph(code).is_some() {
        buf.extend(code.to_be_bytes());
        return s.get(2..).unwrap_or(&[]);
    }
    buf.push(b'_');
    &s[1..]
}

/// The game's fixed text from its words, a slot each, padded with spaces as
/// the game's strings hold them.
pub fn slots(v: Volume, words: &[&str]) -> Vec<u8> {
    let slot = |w: &&str| {
        let mut b = encode(w);
        while b.len() < slot_bytes(v) {
            b.extend_from_slice(v.region().pick(b" ", &WIDE_SPACE));
        }
        b.truncate(slot_bytes(v));
        b
    };
    words.iter().flat_map(slot).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(v: Volume, s: &[u8]) -> Vec<u8> {
        let mut b = Vec::new();
        push_slot(v, &mut b, s);
        b
    }

    #[test]
    fn america_pads_to_sixteen_letters() {
        assert_eq!(slot(Volume::Inf, b"#GPotion#W"), b"#GPotion#W          ");
        assert_eq!(slot(Volume::Inf, b"Resurrect the very dead"), b"Resurrect the ve");
        // Alpha has its own letter, a kana none: `_` for each of its bytes.
        assert_eq!(slot(Volume::Inf, &[0x83, 0xbf, 0x82, 0xa0])[..2], *b"__");
        assert_eq!(slot(Volume::Inf, &[0x83, 0xa2])[..3], *b"%0 ");
    }

    #[test]
    fn a_row_is_as_wide_as_its_glyphs() {
        assert_eq!((row_width(Volume::Qua), row_width(Volume::InfJp)), (128, 126));
    }

    #[test]
    fn japan_pads_to_nine_characters() {
        let v = Volume::InfJp;
        let words = encode("\u{30a2}\u{30a4}");
        let b = slot(v, &words);
        assert_eq!((b.len(), &b[..4], &b[4..6]), (slot_bytes(v), &words[..], &WIDE_SPACE[..]));
        // A half-width letter is a box, and a row's slots stay in step.
        assert_eq!(slot(v, b"a")[..4], [0x81, 0xa0, 0x81, 0x40]);
        assert_eq!(slots(v, &["\u{30a2}", "\u{30a4}"]).len(), 2 * slot_bytes(v));
    }
}
