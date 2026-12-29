//! Not the game's: what a rule has the pad's buttons shown as
//! (docs/port/buttons.md), ready to be drawn: in the disc's letters where a
//! text names a button, and in the windows on a key or as a mod's picture.

use std::borrow::Cow;

use piney_data::volume::{Region, Volume};
use piney_rules::Book;
use piney_rules::hook::Button;
use piney_rules::sign::{Face, Hands};

use super::kanji::written::own_line;
use super::kanji::{extended_code, letters};

/// One button's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sign {
    /// In the disc's letters; empty where there is only a picture.
    pub text: Vec<u8>,
    pub picture: Option<Face>,
}

/// All of them, as [`Button::ALL`] has them; None is the game's own sign.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Signs([Option<Sign>; 8]);

/// The word after a sign that is a button's on Japan's discs. The four are
/// also what a riddle leaves out there, and "times".
const BOTAN: [u8; 6] = [0x83, 0x7b, 0x83, 0x5e, 0x83, 0x93];

impl Signs {
    /// What the rules of `book` want of volume `v`, with the player's
    /// controls as they are.
    pub fn of(book: &Book, hands: &Hands, v: Volume) -> Signs {
        Signs(Button::ALL.map(|button| {
            let shown = book.sign(button, hands)?;
            let words = hands.key(button).filter(|_| shown.key).or(shown.text.as_deref()).unwrap_or_default();
            let sign = Sign { text: own_line(v, words), picture: shown.picture.clone() };
            (sign != Sign::default()).then_some(sign)
        }))
    }

    pub fn get(&self, button: Button) -> Option<&Sign> {
        self.0[button.place()].as_ref()
    }

    /// The words for a sign the texts have, `%5` to `%8`.
    fn words(&self, sign: u8) -> Option<&[u8]> {
        let button = match sign {
            b'5' => Button::Circle,
            b'6' => Button::Triangle,
            b'7' => Button::Square,
            b'8' => Button::Cross,
            _ => return None,
        };
        self.get(button).map(|s| s.text.as_slice()).filter(|t| !t.is_empty())
    }

    /// A text with these in the place of the signs of its buttons.
    pub fn told<'a>(&self, raw: &'a [u8], region: Region) -> Cow<'a, [u8]> {
        if self.0.iter().all(Option::is_none) {
            return raw.into();
        }
        let mut out = Vec::with_capacity(raw.len());
        let mut rest = raw;
        while let [first, more @ ..] = rest
            && *first != 0
        {
            let second = more.first().copied().unwrap_or(0);
            let pair = u16::from_be_bytes([*first, second]);
            let sign = match (region, first) {
                (_, b'#') => Err(2),
                (Region::America, b'%') => Ok(second),
                (Region::Japan, b'%') => Err(2),
                (_, 0x20..0x80) => Err(1),
                (Region::America, _) => match extended_code(pair).to_be_bytes() {
                    [b'%', sign] => Ok(sign),
                    _ => Err(if letters::glyph(pair).is_some() { 2 } else { 1 }),
                },
                (Region::Japan, _) => match extended_code(pair).to_be_bytes() {
                    [b'%', sign] if rest[2..].starts_with(&BOTAN) => Ok(sign),
                    _ => Err(2),
                },
            };
            let long = sign.err().unwrap_or(2).min(rest.len());
            match sign.ok().and_then(|sign| self.words(sign)) {
                Some(words) => out.extend_from_slice(words),
                None => out.extend_from_slice(&rest[..long]),
            }
            rest = &rest[long..];
        }
        out.into()
    }
}

#[cfg(test)]
mod tests {
    use piney_data::tables::sjis::encode;

    use super::*;

    fn signs(v: Volume) -> Signs {
        let sign = |t: &str| Some(Sign { text: own_line(v, t), picture: None });
        Signs(Button::ALL.map(|b| match b {
            Button::Triangle => sign("S"),
            Button::Cross => sign("Enter"),
            _ => None,
        }))
    }

    fn told(v: Volume, raw: &[u8]) -> Vec<u8> {
        signs(v).told(raw, v.region()).into_owned()
    }

    /// America's texts have a button's sign as `%x` or by its code, and no
    /// other use for the four.
    #[test]
    fn a_sign_is_its_buttons_words() {
        let v = Volume::Inf;
        assert_eq!(told(v, b"%6 button: view 50%%6 #Y%8#W"), b"S button: view 50%%6 #YEnter#W");
        assert_eq!(told(v, &encode("the △ and the ○")), [b"the S and the ".as_slice(), &encode("○")].concat());
        assert_eq!(told(v, b"%5%7%"), b"%5%7%", "the game's own");
        assert_eq!(told(v, b"%6\0%6"), b"S", "a text ends at its first 0");
        assert!(matches!(Signs::default().told(b"%6 button", v.region()), Cow::Borrowed(_)));
    }

    /// Japan's have them for "times" and what a riddle leaves out as well,
    /// and `%x` for the marks after a line.
    #[test]
    fn japans_are_buttons_before_the_word_for_one() {
        let v = Volume::InfJp;
        assert_eq!(told(v, &encode("△ボタン：×ボタン")), encode("Ｓボタン：Ｅｎｔｅｒボタン"));
        for other in ["尻尾ビンタ×２", "『△の上にも３年』", "うーん%6"] {
            assert_eq!(told(v, &encode(other)), encode(other));
        }
    }
}
