//! Codes for letters no disc has, so that a mod's words may be written in
//! them (docs/port/text.md): accents, Cyrillic and their like. The game reads
//! its texts as Shift-JIS, which leaves two-byte codes from 0xf040 on to
//! whoever needs some; the letters take them in Unicode's order, always the
//! same ones, so a save state means the same letter wherever it is loaded.
//! Which of them have a shape is the drawing's to say.

use std::ops::RangeInclusive;

/// Where a table's text keeps a character by its code alone
/// (`tables::sjis`): U+F0000 + the code.
pub const BY_CODE: u32 = 0xf0000;

/// The blocks with a code: Latin with accents, Greek and Cyrillic, more
/// Latin, punctuation and money. More may follow; none may move.
const BLOCKS: [RangeInclusive<u32>; 4] = [0xa0..=0x24f, 0x370..=0x52f, 0x1e00..=0x1eff, 0x2010..=0x20cf];
/// The user's area: ten first bytes of 188 second ones each.
const FIRST: u8 = 0xf0;
const SECONDS: u32 = 188;

/// Every letter with a code, in the codes' order.
pub fn all() -> impl Iterator<Item = char> {
    BLOCKS.into_iter().flatten().filter_map(char::from_u32)
}

/// The code of a letter.
pub fn code(c: char) -> Option<u16> {
    let mut before = 0;
    for block in BLOCKS {
        if block.contains(&u32::from(c)) {
            let n = before + u32::from(c) - block.start();
            // The second byte leaves out 0x7f.
            let second = 0x40 + n % SECONDS;
            let second = if second < 0x7f { second } else { second + 1 };
            return Some(u16::from_be_bytes([FIRST + (n / SECONDS) as u8, second as u8]));
        }
        before += block.end() - block.start() + 1;
    }
    None
}

/// The letter of a code.
pub fn letter(code: u16) -> Option<char> {
    let [first, second] = code.to_be_bytes().map(u32::from);
    let row = first.checked_sub(u32::from(FIRST))?;
    let cell = match second {
        0x40..=0x7e => second - 0x40,
        0x80..=0xfc => second - 0x41,
        _ => return None,
    };
    let mut n = row * SECONDS + cell;
    for block in BLOCKS {
        let len = block.end() - block.start() + 1;
        if n < len {
            return char::from_u32(block.start() + n);
        }
        n -= len;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_one_letters() {
        let codes: Vec<u16> = all().map(|c| code(c).unwrap()).collect();
        assert!(codes.is_sorted_by(|a, b| a < b), "each its own, in order");
        assert!(all().zip(&codes).all(|(c, &n)| letter(n) == Some(c)));
        // States hold these: they never change.
        for (c, n) in [('\u{a0}', 0xf040), ('é', 0xf08a), ('ł', 0xf0e3), ('Я', 0xf37b), ('€', 0xf6e5)] {
            assert_eq!(code(c), Some(n), "{c} {:#x}", code(c).unwrap());
        }
        assert_eq!((code('a'), code('日'), letter(0x82a0), letter(0xf07f)), (None, None, None, None));
        // None is in what the game itself may have.
        assert!(codes.iter().all(|&n| (0xf040..=0xf9fc).contains(&n)));
    }
}
