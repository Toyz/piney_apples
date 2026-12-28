//! The room somebody has for an item: up to the game's 99 of it, or to where a
//! rule has set the limit (docs/port/carrying.md), and the game's refusals with
//! the number that counts then.

use piney_data::tables::sjis::encode;
pub use piney_rules::carry::{GAMES, Room};

use crate::ctrl::Ctx;

/// The room `member` has for item `id` of `cat`.
pub fn room_for(x: &Ctx, member: i32, cat: i32, id: i32) -> Room {
    x.save.rules.room_for(&x.save.save, member, cat, id)
}

/// A refusal of the game's, which says 99 in letters as wide as the rest of
/// it, with `most` in that number's place.
pub fn refusal(line: &[u8], most: i32) -> Vec<u8> {
    let wide = |n: i32| -> String {
        n.to_string().chars().map(|c| char::from_u32(c as u32 - '0' as u32 + '０' as u32).unwrap_or(c)).collect()
    };
    let numbers = [(GAMES.to_string(), most.to_string()), (wide(GAMES), wide(most))];
    for (theirs, ours) in numbers.map(|(theirs, ours)| (encode(&theirs), encode(&ours))) {
        if let Some(at) = line.windows(theirs.len()).position(|w| w == theirs) {
            return [&line[..at], &ours, &line[at + theirs.len()..]].concat();
        }
    }
    line.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_names_the_limit_that_counts() {
        let says = |line: &str, most| refusal(&encode(line), most);
        assert_eq!(says("will exceed the limit of 99 ", 20), encode("will exceed the limit of 20 "));
        assert_eq!(says("#Wはすでに９９個持っています", 5), encode("#Wはすでに５個持っています"));
        assert_eq!(says("#Wはすでに９９個持っています", 99), encode("#Wはすでに９９個持っています"));
        assert_eq!(says("items of the same type.", 20), encode("items of the same type."));
    }
}
