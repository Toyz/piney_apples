//! The game's text as a player reads it. The generated tables hold it as
//! Rust strings (`piney_data::tables::sjis`); what is left is what
//! `ccKanji::Disp` makes of its escapes (docs/engine/font.md, "Glyph
//! numbers"): `#R #G #B #Y` colour what follows until `#W`, `#0` is the
//! player's name, `%x` pairs are the font's own glyphs. Full-width letters
//! read as their ASCII; a glyph Unicode does not assign reads as `_`, as
//! the game draws it.

use std::fmt;

use piney_data::letters::{self, BY_CODE};

/// The colours `#R #G #B #Y` select (`ccSpriteColorTable` 18, 20, 17, 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Colour {
    Red,
    Green,
    Blue,
    Yellow,
}

/// A run of text in one colour (None: the line's own).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub colour: Option<Colour>,
}

/// A line of the game's text, decoded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Text {
    spans: Vec<Span>,
}

/// What `#0` reads as: Kite, the player's character.
const PLAYER: &str = "Kite";
/// What `#1` reads as (`plRealName`, the player's own name).
const REAL_NAME: &str = "Player";

impl Text {
    /// A table's line, decoded; empty for none.
    pub fn of(raw: Option<&str>) -> Text {
        raw.map(Text::read).unwrap_or_default()
    }

    /// A table's line, decoded.
    pub fn read(raw: &str) -> Text {
        let mut t = Text::default();
        let mut colour = None;
        let mut chars = raw.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '#' | '%' => {
                    let Some(d) = chars.next() else { break };
                    if c == '#' {
                        match d {
                            '0' => t.push(PLAYER, colour),
                            '1' => t.push(REAL_NAME, colour),
                            _ => colour = escape_colour(d),
                        }
                    } else {
                        t.push(percent(d), colour);
                    }
                }
                _ => t.push(plain(c).encode_utf8(&mut [0; 4]), colour),
            }
        }
        t
    }

    fn push(&mut self, s: &str, colour: Option<Colour>) {
        if s.is_empty() {
            return;
        }
        match self.spans.last_mut() {
            Some(last) if last.colour == colour => last.text.push_str(s),
            _ => self.spans.push(Span { text: s.to_string(), colour }),
        }
    }

    pub fn spans(&self) -> &[Span] {
        &self.spans
    }

    /// The text without its colours.
    pub fn plain(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }

    /// The text in ASCII, for the game's console font: the font's glyphs
    /// by a near letter, any other character as `?`.
    pub fn ascii(&self) -> String {
        self.plain().chars().map(ascii).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.spans.iter().all(|s| s.text.trim().is_empty())
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.spans.iter().try_for_each(|s| f.write_str(&s.text))
    }
}

/// A search's terms: its words in lower case, a word split where letters
/// and digits meet ("14abc" is "14" and "abc").
pub fn terms(query: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in query.split_whitespace() {
        let mut cur = String::new();
        for c in word.chars().flat_map(char::to_lowercase) {
            if cur.chars().last().is_some_and(|l| l.is_ascii_digit() != c.is_ascii_digit()) {
                out.push(std::mem::take(&mut cur));
            }
            cur.push(c);
        }
        out.extend((!cur.is_empty()).then_some(cur));
    }
    out
}

/// A table's lines (a comment, a help), the empty ones at the end dropped.
pub fn lines(raw: Option<&[&str]>) -> Vec<Text> {
    let mut v: Vec<Text> = raw.unwrap_or_default().iter().map(|l| Text::read(l)).collect();
    while v.last().is_some_and(Text::is_empty) {
        v.pop();
    }
    v
}

/// A `#x` that is no name: a colour, `#W` (or any other) back to the
/// line's own.
fn escape_colour(d: char) -> Option<Colour> {
    match d {
        'R' => Some(Colour::Red),
        'G' => Some(Colour::Green),
        'B' => Some(Colour::Blue),
        'Y' => Some(Colour::Yellow),
        _ => None,
    }
}

/// A `%x` pair's glyph: `%0`-`%8` the symbols, `%9%A` one star and
/// `%B%C` one prohibition sign (each drawn as two halves), `%D` and `%E`
/// marks, `%F` `%G` blank, `%%` and `%#` themselves; any other nothing.
fn percent(d: char) -> &'static str {
    match d {
        '0' => "Δ",
        '1' => "Λ",
        '2' => "Σ",
        '3' => "Ω",
        '4' => "Θ",
        '5' => "○",
        '6' => "△",
        '7' => "□",
        '8' => "×",
        '9' => "★",
        'B' => "⊘",
        'D' => "‘",
        'E' => "®",
        'F' | 'G' => " ",
        '%' => "%",
        '#' => "#",
        _ => "",
    }
}

/// A character as it reads: full-width forms as ASCII, the ideographic
/// space as a space, a mod's letter as itself, an unassigned glyph of the
/// font as `_`.
fn plain(c: char) -> char {
    match u32::from(c) {
        0x3000 => ' ',
        n @ 0xff01..=0xff5e => char::from_u32(n - 0xff01 + 0x21).unwrap_or(c),
        n if n >= BY_CODE => u16::try_from(n - BY_CODE).ok().and_then(letters::letter).unwrap_or('_'),
        _ => c,
    }
}

/// A character for the console's ASCII font.
fn ascii(c: char) -> char {
    match c {
        c if c.is_ascii() => c,
        '★' => '*',
        '⊘' | '×' => 'x',
        '‘' | '’' => '\'',
        '“' | '”' => '"',
        '○' => 'o',
        '…' => '.',
        _ => '?',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_names_and_glyphs() {
        let t = Text::read("#Ybright#W then #0 %9%A %B%C%%");
        assert_eq!(t.plain(), "bright then Kite ★ ⊘%");
        assert_eq!(t.spans()[0], Span { text: "bright".into(), colour: Some(Colour::Yellow) });
        assert_eq!(t.spans()[1].colour, None);
        assert_eq!(t.ascii(), "bright then Kite * x%");
        // A trailing escape is read past its end by the game: nothing.
        assert_eq!(Text::read("end#").plain(), "end");
    }

    #[test]
    fn wide_forms_and_unassigned_glyphs() {
        let glyph = char::from_u32(BY_CODE + 0x8740).unwrap();
        assert_eq!(Text::read(&format!("ＡＢ\u{3000}x{glyph}")).plain(), "AB x_");
        assert_eq!(Text::read("Δ").ascii(), "?");
    }

    #[test]
    fn search_terms() {
        assert_eq!(terms("14abc  Def"), ["14", "abc", "def"]);
        assert_eq!(terms(" "), Vec::<String>::new());
    }

    #[test]
    fn lines_drop_the_empty_tail() {
        let l = lines(Some(&["one", "", " "]));
        assert_eq!(l.len(), 1);
        assert!(lines(None).is_empty());
    }
}
