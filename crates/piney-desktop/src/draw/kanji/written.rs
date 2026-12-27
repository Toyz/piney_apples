//! Words that are not the disc's, a mod's or the port's own, in the letters the
//! disc's font has (docs/port/text.md).

use piney_data::letters::{BY_CODE, code as code_of};
use piney_data::tables::sjis;
use piney_data::volume::{Region, Volume};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use super::{extended_code, japan};

/// The port's own words, or a rule's, as volume `v`'s texts are written.
pub fn own_words(v: Volume, text: &str) -> Vec<u8> {
    sjis::encode(&written(text, "", v, Letters::Lines).0)
}

/// A line of a rule's: its own words, a `%` being one and not the half of a
/// code. The codes of a `#` are the game's.
pub fn own_line(v: Volume, line: &str) -> Vec<u8> {
    own_words(v, &line.replace(char::is_control, " ").replace('%', v.region().pick("%%", "\u{ff05}")))
}

/// How the game draws a text.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Letters {
    /// As lines, whose letters may be the port's own.
    Lines,
    /// A cell to a byte, for the letters of an English keyboard alone.
    Cells,
}

/// `text`, said for the game's `original`, in the characters volume `v` can
/// draw, and those that had to go: a letter with an accent the port has none
/// of is written without it. Japan's font has ASCII in full width alone, but
/// for the few texts that are ASCII there too.
pub fn written(text: &str, original: &str, v: Volume, letters: Letters) -> (String, Vec<char>) {
    let wide = v.region() == Region::Japan && !has_letters(original);
    let own = |c: char| {
        let c = if wide && !original.contains(c) { full_width(c) } else { c };
        original.contains(c).then_some(c).or_else(|| drawn(c, v, letters))
    };
    let mut lost = Vec::new();
    let mut out = String::with_capacity(text.len());
    let mut chars = text.nfc().peekable();
    while let Some(c) = chars.next() {
        if matches!(c, '#' | '%') {
            // A code: a colour, a name, a sign.
            out.push(c);
            out.extend(chars.next_if(char::is_ascii));
        } else if let Some(c) = own(c) {
            out.push(c);
        } else if let Some(plain) = plain(c).chars().map(own).collect::<Option<String>>().filter(|p| !p.is_empty()) {
            out.push_str(&plain);
        } else if !is_combining_mark(c) {
            out.extend(own('?'));
            if !lost.contains(&c) {
                lost.push(c);
            }
        }
    }
    (out, lost)
}

/// A character without its accent, or as near as plain letters come.
fn plain(c: char) -> String {
    let near = match c {
        '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{2032}' => "'",
        '\u{201c}' | '\u{201d}' | '\u{201e}' | '\u{ab}' | '\u{bb}' => "\"",
        '\u{2010}'..='\u{2015}' | '\u{2212}' => "-",
        '\u{a1}' => "!",
        '\u{bf}' => "?",
        '\u{df}' => "ss",
        '\u{c6}' => "AE",
        '\u{e6}' => "ae",
        '\u{152}' => "OE",
        '\u{153}' => "oe",
        '\u{d8}' => "O",
        '\u{f8}' => "o",
        '\u{110}' | '\u{d0}' => "D",
        '\u{111}' | '\u{f0}' => "d",
        '\u{141}' => "L",
        '\u{142}' => "l",
        '\u{131}' => "i",
        _ => return c.nfkd().filter(|&c| !is_combining_mark(c)).collect(),
    };
    near.into()
}

/// Whether a text has a letter or a digit of ASCII that is not a code's.
fn has_letters(text: &str) -> bool {
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '#' | '%' => _ = chars.next(),
            c if c.is_ascii_alphanumeric() => return true,
            _ => {}
        }
    }
    false
}

/// A character of ASCII in full width; any other as it is. The straight
/// quotation marks have none in the game's font.
fn full_width(c: char) -> char {
    match c {
        ' ' => '\u{3000}',
        '\'' => '\u{2019}',
        '"' => '\u{201d}',
        '!'..='~' => char::from_u32(u32::from(c) + 0xfee0).unwrap_or(c),
        _ => c,
    }
}

/// `c` as the tables' texts have it (`tables::sjis`), if volume `v` has a
/// glyph for it, or the port one in America's font.
fn drawn(c: char, v: Volume, letters: Letters) -> Option<char> {
    if c.is_ascii() {
        return Some(c);
    }
    if v.region() == Region::America && letters == Letters::Lines && super::letters::has(c) {
        return char::from_u32(BY_CODE + u32::from(code_of(c)?));
    }
    let mut utf8 = [0; 4];
    let bytes = match u32::from(c).checked_sub(BY_CODE) {
        Some(code) => u16::try_from(code).ok()?.to_be_bytes().to_vec(),
        None => match encoding_rs::SHIFT_JIS.encode(c.encode_utf8(&mut utf8)) {
            (bytes, _, false) => bytes.into_owned(),
            _ => return None,
        },
    };
    let [lead, trail] = bytes[..] else { return None };
    let code = u16::from_be_bytes([lead, trail]);
    let has = match v.region() {
        Region::America => extended_code(code) != code,
        Region::Japan => japan::has(v, code),
    };
    if !has {
        return None;
    }
    // One no table has is written by its code.
    if sjis::encode(c.encode_utf8(&mut [0; 4])) == [lead, trail] {
        Some(c)
    } else {
        char::from_u32(BY_CODE + u32::from(code))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Japan's font has the keyboard's letters in full width alone.
    #[test]
    fn the_ports_words_are_in_the_discs_letters() {
        assert_eq!(own_words(Volume::Inf, "Orb x2 #Ya#W"), b"Orb x2 #Ya#W");
        assert_eq!(
            own_words(Volume::InfJp, "Orb x2 #Ya#W"),
            sjis::encode("\u{ff2f}\u{ff52}\u{ff42}\u{3000}\u{ff58}\u{ff12}\u{3000}#Y\u{ff41}#W")
        );
    }

    #[test]
    fn a_rules_line_keeps_its_per_cent() {
        assert_eq!(own_line(Volume::Inf, "#Y50%\tof 9"), b"#Y50%% of 9");
        assert_eq!(own_line(Volume::InfJp, "5%"), sjis::encode("\u{ff15}\u{ff05}"));
    }
}
