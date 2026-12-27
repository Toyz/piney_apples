//! Not the game's: a face button pressed while a shoulder button is held,
//! told apart from either button by itself. What the shoulder does at a push
//! waits until it is let go, so that holding it for a chord does not do it
//! first; what it does while held goes on as ever.

use serde::{Deserialize, Serialize};

use crate::{Buttons, Pad};

/// The buttons a chord is held with, and the ones it is pressed with.
pub const SHOULDERS: Buttons = Buttons(0x000f);
pub const FACES: Buttons = Buttons(0x00f0);

/// How long a shoulder is held before it is no tap any more: a third of a
/// second in the field.
const TAP: u8 = 10;

/// The shoulder held and the face button pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chord {
    pub hold: Buttons,
    pub press: Buttons,
}

/// The chords of a pad, followed a frame at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chords {
    /// The shoulder pushed last, while it is down, and for how many frames.
    hold: Buttons,
    frames: u8,
    /// What the game hears nothing of until it is let go.
    taken: Buttons,
}

impl Chords {
    /// This frame's pad: what the game is to hear of it, and the chord made
    /// on it. The buttons of `taps` do their work at the push: the game hears
    /// of one as it is let go, if that is soon and no chord was made with it.
    pub fn read(&mut self, pad: &Pad, taps: Buttons) -> (Pad, Option<Chord>) {
        let down = pad.direct;
        let mut tapped = Buttons::NONE;
        if !self.hold.is_empty() && !down.contains(self.hold) {
            if self.frames <= TAP && taps.contains(self.hold) && !self.taken.contains(self.hold) {
                tapped = self.hold;
            }
            self.hold = Buttons::NONE;
        }
        self.taken = self.taken & down;
        if let Some(b) = one_of(pad.push & SHOULDERS) {
            (self.hold, self.frames) = (b, 0);
        }
        self.frames = self.frames.saturating_add(1);
        let chord =
            one_of(pad.push & FACES).filter(|_| !self.hold.is_empty()).map(|press| Chord { hold: self.hold, press });
        let mut heard = pad.without(self.taken | (taps & SHOULDERS));
        heard.direct |= tapped;
        heard.push |= tapped;
        heard.repeat |= tapped;
        (heard, chord)
    }

    /// `chord` was meant: the game hears nothing more of its buttons.
    pub fn take(&mut self, chord: Chord) {
        self.taken |= chord.hold | chord.press;
    }

    /// The shoulder held for longer than a tap.
    pub fn held(&self) -> Option<Buttons> {
        Some(self.hold).filter(|b| !b.is_empty() && self.frames > TAP)
    }
}

/// The lowest of `b`'s buttons.
fn one_of(b: Buttons) -> Option<Buttons> {
    (!b.is_empty()).then(|| Buttons(1 << b.bits().trailing_zeros()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Raw;

    const L1: Buttons = Buttons::L1;
    const L2: Buttons = Buttons::L2;
    const CROSS: Buttons = Buttons::CROSS;

    /// The pad read a frame for each of `frames`: what the game hears pushed
    /// and down on each, and the chord, taken when `take`.
    fn heard(frames: &[Buttons], taps: Buttons, take: bool) -> Vec<(Buttons, Buttons, Option<Chord>)> {
        let (mut pad, mut chords) = (Pad::default(), Chords::default());
        let one = |&buttons: &Buttons| {
            pad.read(&Raw { buttons, ..Raw::default() });
            let (mut game, chord) = chords.read(&pad, taps);
            if let Some(c) = chord.filter(|_| take) {
                chords.take(c);
                game = game.without(c.hold | c.press);
            }
            (game.push, game.direct, chord)
        };
        frames.iter().map(one).collect()
    }

    #[test]
    fn a_chord_is_told_and_its_buttons_are_not() {
        let both = L1 | CROSS;
        let frames = [L1, both, both, L1, CROSS, Buttons::NONE, CROSS];
        let chord = Some(Chord { hold: L1, press: CROSS });
        let nothing = (Buttons::NONE, Buttons::NONE, None);
        let want = [
            (L1, L1, None),
            (Buttons::NONE, Buttons::NONE, chord),
            nothing,
            nothing,
            (CROSS, CROSS, None),
            nothing,
            (CROSS, CROSS, None),
        ];
        assert_eq!(heard(&frames, Buttons::NONE, true), want);
        // One no one takes is the game's, both buttons of it.
        assert_eq!(heard(&frames[..2], Buttons::NONE, false)[1], (CROSS, both, chord));
    }

    #[test]
    fn a_tap_is_heard_as_it_ends() {
        let nothing = (Buttons::NONE, Buttons::NONE, None);
        let got = heard(&[L2, L2, Buttons::NONE, Buttons::NONE], L2, true);
        assert_eq!(got, [nothing, nothing, (L2, L2, None), nothing]);
        // Held longer, or after a chord, it is none.
        let long = [[L2; TAP as usize + 1].as_slice(), &[Buttons::NONE]].concat();
        assert_eq!(heard(&long, L2, true).pop(), Some(nothing));
        assert_eq!(heard(&[L2, L2 | CROSS, L2, Buttons::NONE], L2, true).pop(), Some(nothing));
        // Another shoulder's push is heard at once.
        assert_eq!(heard(&[L1], L2, true), [(L1, L1, None)]);
    }
}
