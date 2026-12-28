//! Not the game's: the ways a rule has laid through a town
//! (docs/port/walkers.md) for the walking PCs, in the place of the game's
//! marks and main lines. The PCs on them are the game's own ([`super::pc`]).

use std::collections::BTreeSet;

use piney_battle::rand::{Genrand, Rng as _};
use piney_data::volume::Volume;
use piney_rules::walkers::{Does, Sells, Stop, Walkers};

use crate::chara::navi::{Landmark, NaviMap};
use crate::ee::{ONE, V4};

/// The rule's, for what the game reads of its tables by town.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Ways {
    /// The rule.
    pub rule: String,
    /// Its places as marks, with their links.
    pub map: NaviMap,
    /// `markPosTbl` by slot: the four marks a PC goes between, or its place
    /// in the three who talk.
    pub slots: Vec<[i8; 4]>,
    /// The marks where one leaves the town.
    pub gates: Vec<i8>,
    /// A shop's mark, where the shop is, and its list of `rtpcChatMesShop`.
    pub shops: Vec<(i8, V4, i16)>,
}

/// How many stand and talk together.
const TALK: i8 = 3;

/// The number of place `k` as a mark: they count from 1.
fn mark(k: usize) -> i8 {
    k as i8 + 1
}

/// What `asked` lays, its places' points at `at`: who goes where is drawn from
/// `cc`.
pub fn laid(volume: Volume, rule: String, asked: &Walkers, at: &[V4], cc: &mut Genrand) -> Ways {
    let places = &asked.places[..asked.places.len().min(at.len())];
    let mut links = vec![BTreeSet::new(); places.len()];
    for &[a, b] in &asked.ways {
        if a != b && a.max(b) < places.len() {
            links[a].insert(b);
            links[b].insert(a);
        }
    }
    let blank = Landmark { pos: [0, 0, 0, ONE], name: -1, link: [-1; 8], near: [-1; 4], line: [-1; 4] };
    let marks = at.iter().map(|&pos| Landmark { pos, ..blank });
    let map = NaviMap {
        volume,
        num: places.len() as i32 + 1,
        marks: std::iter::once(blank).chain(marks).chain([blank]).collect(),
        lines: Vec::new(),
        links: std::iter::once(Vec::new())
            .chain(links.iter().map(|to| to.iter().map(|&k| mark(k) as u8).collect()))
            .collect(),
    };
    let does = |k: usize| places[k].does;
    let of = |wanted: fn(Does) -> bool| (0..places.len()).filter(move |&k| wanted(does(k)));
    let slots = slots(asked.count, places, &links, cc);
    let gates = of(|d| d == Does::Leaves).map(mark).collect();
    let shops = places.iter().enumerate().filter_map(|(k, p)| match p.does {
        Does::Shops { looks, sells } => {
            let [x, y] = [looks.x, looks.y].map(|n| (n as f32).to_bits());
            Some((mark(k), [x, y, at[k][2], ONE], lines(sells)))
        }
        _ => None,
    });
    let shops = shops.collect();
    Ways { rule, map, slots, gates, shops }
}

/// The list of `rtpcChatMesShop` for one who comes from there.
fn lines(sells: Sells) -> i16 {
    match sells {
        Sells::Weapons => 0,
        Sells::Magic => 1,
        Sells::Items => 2,
        Sells::Storage => 3,
        Sells::Records => 4,
    }
}

/// Up to `count` rows of `markPosTbl`: the three who talk first, then for each
/// of the others four ends a way leads between, every second one's a gate among
/// them where there is one.
fn slots(count: usize, places: &[Stop], links: &[BTreeSet<usize>], cc: &mut Genrand) -> Vec<[i8; 4]> {
    let talk = places.iter().position(|p| p.does == Does::Talks);
    let mut slots: Vec<_> = talk.into_iter().flat_map(|k| (0..TALK).map(move |n| [mark(k), -1, 0, n])).collect();
    let is_end = |k: &usize| !matches!(places[*k].does, Does::Passes | Does::Talks);
    let starts: Vec<usize> = (0..places.len()).filter(is_end).filter(|&k| !links[k].is_empty()).collect();
    for (n, &from) in starts.iter().cycle().take(count.saturating_sub(slots.len())).enumerate() {
        let mut others: Vec<usize> = reached(from, links).into_iter().filter(|k| is_end(k) && *k != from).collect();
        let mut goes = Vec::new();
        let gate = others.iter().position(|&k| places[k].does == Does::Leaves).filter(|_| n % 2 == 0);
        goes.extend(gate.map(|at| others.swap_remove(at)));
        while goes.len() < 3 && !others.is_empty() {
            let at = (cc.rand() % others.len() as i32).unsigned_abs() as usize;
            goes.push(others.swap_remove(at));
        }
        if !goes.is_empty() {
            let [a, b, c] = std::array::from_fn(|k| mark(goes[k % goes.len()]));
            slots.push([mark(from), a, b, c]);
        }
    }
    slots.truncate(count);
    slots
}

/// Every place `links` lead to from `from`, itself among them.
fn reached(from: usize, links: &[BTreeSet<usize>]) -> BTreeSet<usize> {
    let mut seen = BTreeSet::from([from]);
    let mut next = vec![from];
    while let Some(k) = next.pop() {
        next.extend(links[k].iter().filter(|&&to| seen.insert(to)));
    }
    seen
}

#[cfg(test)]
mod tests {
    use piney_rules::put::Point;

    use super::*;
    use crate::chara::navi::{END, START};

    fn town(does: &[Does], ways: &[[usize; 2]], count: usize) -> Ways {
        let places: Vec<_> =
            does.iter().enumerate().map(|(k, &does)| Stop { at: Point::on(1000 * k as i32, 0), does }).collect();
        let at: Vec<V4> = places.iter().map(|p| [(p.at.x as f32).to_bits(), 0, 0, ONE]).collect();
        let asked = Walkers { count, places, ways: ways.to_vec(), ..Walkers::default() };
        laid(Volume::Qua, "rule".into(), &asked, &at, &mut piney_battle::rand::init_rand(1, &mut 0))
    }

    #[test]
    fn a_way_is_the_shortest_over_the_links() {
        use Does::*;
        // 1 to 5 by 2, 3 and 4, or by 6, which lies further off.
        let map =
            town(&[Turns, Passes, Passes, Passes, Turns, Passes], &[[0, 1], [1, 2], [2, 3], [3, 4], [0, 5], [5, 4]], 0)
                .map;
        let at = |k: usize| map.marks[k].pos;
        assert_eq!(map.own_route(at(1), at(5)).unwrap().0, [START, 1, 2, 3, 4, 5, END]);
        assert_eq!(map.own_route(at(5), at(1)).unwrap().0, [START, 5, 4, 3, 2, 1, END]);
        assert_eq!(map.own_route(at(3), at(3)).unwrap().0, [START, 3, END]);
        assert!(NaviMap::default().own_route(at(1), at(5)).is_none(), "the game's own map");
    }

    #[test]
    fn each_goes_between_ends_that_ways_join() {
        use Does::*;
        // Two towns in one: nobody goes from the one to the other.
        let does = [Leaves, Passes, Turns, Turns, Talks, Turns, Turns, Turns];
        let ways = town(&does, &[[0, 1], [1, 2], [2, 3], [5, 6]], 12);
        assert_eq!(ways.gates, [1]);
        assert_eq!(ways.slots.len(), 12);
        assert_eq!(ways.slots[..3], [[5, -1, 0, 0], [5, -1, 0, 1], [5, -1, 0, 2]]);
        for (n, row) in ways.slots[3..].iter().enumerate() {
            let ours: BTreeSet<i8> = row.iter().copied().collect();
            assert!(ours.is_subset(&[1, 3, 4].into()) || ours == [6, 7].into(), "{row:?}");
            assert!(ours.len() > 1, "{row:?}");
            assert!(n % 2 == 1 || ours.contains(&1) || ours.contains(&6), "{row:?}: no gate");
        }
        // One place alone, or none, and nobody walks.
        assert!(town(&[Turns, Turns], &[], 5).slots.is_empty());
        assert!(town(&[], &[], 5).slots.is_empty());
    }
}
