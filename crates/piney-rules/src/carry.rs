//! How many of an item somebody can carry, as the rules have it beside the
//! game's own 99 (docs/port/carrying.md).

use piney_data::save::{SaveData, Stock, bag};
use serde::{Deserialize, Serialize};

/// The most the game lets anyone have of one item.
pub const GAMES: i32 = 99;

/// What a limit counts, by the items' categories.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Goods {
    Item {
        cat: i32,
        id: i32,
    },
    /// Every item of these, each by itself.
    Each(Vec<i32>),
    /// All of these in one count.
    Together(Vec<i32>),
}

/// Nobody, or the one of this number, is given more than `most` of these;
/// None takes the rule's limit on them back. What they have already stays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limit {
    pub member: Option<i32>,
    pub of: Goods,
    pub most: Option<i32>,
}

/// How many more of an item somebody can be given, below nothing where they
/// have too many, and the limit that says so.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Room {
    pub left: i32,
    pub most: i32,
}

impl Limit {
    /// Whether both are on the same goods of the same one.
    pub(crate) fn is_of(&self, other: &Limit) -> bool {
        (self.member, &self.of) == (other.member, &other.of)
    }

    /// What is left under this limit for `member` and item `id` of `cat`; None
    /// where it does not count that one.
    fn room(&self, save: &SaveData, member: i32, cat: i32, id: i32) -> Option<Room> {
        let most = self.most.filter(|_| self.member.is_none_or(|m| m == member))?;
        let held = match &self.of {
            Goods::Item { cat: c, id: i } if (*c, *i) == (cat, id) => bag::get_item_num(save, member, cat, id),
            Goods::Each(cats) if cats.contains(&cat) => bag::get_item_num(save, member, cat, id),
            Goods::Together(cats) if cats.contains(&cat) => {
                let bag = usize::try_from(member).map(Stock::Bag).ok()?;
                let counted = save.stock(bag).filter(|held| cats.contains(&held.category.into()));
                counted.map(|held| i32::from(held.count)).sum()
            }
            _ => return None,
        };
        Some(Room { left: most - held, most })
    }
}

/// The room `member` has for item `id` of `cat` under the game's own limit and
/// all of `limits`, each with its rule. A key item is the story's, and no
/// rule's to keep out.
pub fn room(limits: &[(String, Limit)], save: &SaveData, (member, cat, id): (i32, i32, i32)) -> Room {
    let games = Room { left: GAMES - bag::get_item_num(save, member, cat, id), most: GAMES };
    if cat == bag::IMPORTANT {
        return games;
    }
    limits.iter().filter_map(|(_, l)| l.room(save, member, cat, id)).fold(games, Room::min)
}

#[cfg(test)]
mod tests {
    use piney_data::save::by_id;

    use super::*;

    const DRINK: (i32, i32) = (10, 0);
    const POTION: (i32, i32) = (10, 1);

    /// Three bags with so many of these in them and nothing else.
    fn save(items: &[(usize, (i32, i32), u8)]) -> SaveData {
        let mut save = SaveData::new();
        for member in 0..3 {
            let mut its = items.iter().filter(|i| i.0 == member);
            for k in 0..40 {
                let at = by_id::item_list(member) + 4 * k;
                let (id, cat, n) = its.next().map_or((-1, 0xff, 0), |&(_, (cat, id), n)| (id as i16, cat as u8, n));
                save.set_i16(at, id);
                save.set_u8(at + 2, cat);
                save.set_u8(at + 3, n);
            }
        }
        save
    }

    fn limit(member: Option<i32>, of: Goods, most: i32) -> (String, Limit) {
        ("toy".into(), Limit { member, of, most: Some(most) })
    }

    #[test]
    fn the_tightest_limit_counts() {
        let save = save(&[(0, DRINK, 12), (0, POTION, 3), (1, DRINK, 30)]);
        let left = |limits: &[(String, Limit)], member, (cat, id)| room(limits, &save, (member, cat, id));
        assert_eq!(left(&[], 0, DRINK), Room { left: 87, most: 99 });

        let mut all = vec![limit(None, Goods::Item { cat: 10, id: 0 }, 20)];
        assert_eq!(left(&all, 0, DRINK), Room { left: 8, most: 20 });
        assert_eq!(left(&all, 0, POTION), Room { left: 96, most: 99 });
        // One with too many already keeps them.
        assert_eq!(left(&all, 1, DRINK), Room { left: -10, most: 20 });

        all.push(limit(Some(0), Goods::Each(vec![10]), 15));
        assert_eq!(left(&all, 0, DRINK), Room { left: 3, most: 15 });
        assert_eq!(left(&all, 0, POTION), Room { left: 12, most: 15 });
        assert_eq!(left(&all, 2, POTION), Room { left: 99, most: 99 });

        // The twelve drinks and the three potions are fifteen.
        let together = [limit(None, Goods::Together(vec![10, 11]), 16)];
        assert_eq!(left(&together, 0, POTION), Room { left: 1, most: 16 });
        assert_eq!(left(&together, 0, (0, 4)), Room { left: 99, most: 99 });
    }

    #[test]
    fn a_key_item_always_fits() {
        let save = save(&[]);
        let none = [limit(None, Goods::Each(vec![bag::IMPORTANT]), 0)];
        assert_eq!(room(&none, &save, (0, bag::IMPORTANT, 3)), Room { left: 99, most: 99 });
    }
}
