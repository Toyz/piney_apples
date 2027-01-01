//! Chance for the rules: numbers a rule throws one after another ([`Dice`])
//! and the number that goes with a text ([`of_text`]). Neither draws from the
//! game's own generators, so what the game does is the same with a rule that
//! throws and without. Both are the same again in a replay, after the rewind
//! and from a save state.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

/// A rule's dice: how far they have come, nothing before the first throw.
/// Save states and the rewind keep them, a save does not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dice(Option<u64>);

impl Dice {
    /// A number of `range`, each as likely as the others; None where there is
    /// none in it. The first throw of `rule` begins at `frame`, the frames
    /// since power-on, as the game's `ccInitRand` does.
    pub fn throw(&mut self, rule: &str, frame: u32, range: RangeInclusive<i64>) -> Option<i64> {
        // SplitMix64.
        let at = self.0.unwrap_or_else(|| word(&format!("{rule} {frame}"))).wrapping_add(0x9e37_79b9_7f4a_7c15);
        self.0 = Some(at);
        let z = (at ^ (at >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        within(z ^ (z >> 31), range)
    }
}

/// The number of `range` that goes with `text`; None where there is none in it.
/// It is the same in every game, on every computer and in every version of the
/// port: a seed a player hands on makes the same of it there.
pub fn of_text(text: &str, range: RangeInclusive<i64>) -> Option<i64> {
    within(word(text), range)
}

/// 64 bits of a text.
fn word(text: &str) -> u64 {
    let [a, b, c, d, e, f, g, h, ..] = *blake3::hash(text.as_bytes()).as_bytes();
    u64::from_le_bytes([a, b, c, d, e, f, g, h])
}

/// As far into `range` as `word` is into all it can be.
fn within(word: u64, range: RangeInclusive<i64>) -> Option<i64> {
    let (from, to) = (i128::from(*range.start()), i128::from(*range.end()));
    let many = u128::try_from(to - from + 1).ok().filter(|&n| n > 0)?;
    let on = (u128::from(word) * many) >> 64;
    i64::try_from(from + on as i128).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All of a range comes up about as often, its ends with the rest, and a
    /// range of nothing gives nothing.
    #[test]
    fn a_throw_is_any_of_its_range() {
        let mut dice = Dice::default();
        let mut many = [0; 6];
        for _ in 0..6000 {
            many[dice.throw("a", 1, 1..=6).unwrap() as usize - 1] += 1;
        }
        assert!(many.iter().all(|n| (880..1120).contains(n)), "{many:?}");
        assert_eq!(dice.throw("a", 1, -3..=-3), Some(-3));
        assert_eq!(dice.throw("a", 1, RangeInclusive::new(5, 4)), None);
        for _ in 0..100 {
            assert!(dice.throw("a", 1, i64::MIN..=i64::MAX).is_some());
        }
    }

    /// The same rule at the same frame throws the same, another rule or
    /// another frame something else; the frame counts at the first throw alone.
    #[test]
    fn a_rule_throws_the_same_again() {
        let row = |rule: &str, frames: [u32; 2]| {
            let mut dice = Dice::default();
            let first = dice.throw(rule, frames[0], 1..=1_000_000);
            (first, [0; 5].map(|_| dice.throw(rule, frames[1], 1..=1_000_000)))
        };
        assert_eq!(row("a", [700, 700]), row("a", [700, 900]));
        assert_ne!(row("a", [700, 700]), row("a", [701, 701]));
        assert_ne!(row("a", [700, 700]), row("b", [700, 700]));
    }

    /// These never change: they are in the seeds players hand on.
    #[test]
    fn a_text_keeps_its_number() {
        let of = |text| of_text(text, 1..=1000).unwrap();
        assert_eq!(["", "1", "12345 chest 1", "12345 chest 2", "葬奴"].map(of), [651, 757, 443, 150, 8]);
        assert_eq!(of_text("1", RangeInclusive::new(2, 1)), None);
    }
}
