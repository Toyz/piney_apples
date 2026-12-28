//! What the game itself has standing in a field: the rules are told of it
//! ([`Cx::scenery`](crate::Cx::scenery)), and it is not there where one says
//! so ([`Action::ClearScenery`](crate::Action::ClearScenery)). A field goes
//! round, so how far things are is counted the shorter way.

pub use piney_data::field::Kind;
use serde::{Deserialize, Serialize};

use crate::put::Point;

/// How far a field goes each way before it is round.
const ROUND: i32 = 48_000;

/// A tree, a rock, a hut: whatever a field is made with but its ground, a lake,
/// the dungeon's entrance and what the game puts there to be met.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Landmark {
    /// Its number, the same whenever the area is made.
    pub id: usize,
    pub kind: Kind,
    /// Where its middle is.
    pub at: Point,
    /// What it is drawn with, as [`Look::Model`](crate::Look::Model) names it.
    pub model: String,
}

/// Those of `all` whose middle is no further than `within` from `at`, and how
/// far that is, the nearest first.
pub fn near(all: &[Landmark], at: Point, within: f64) -> Vec<(f64, &Landmark)> {
    let mut near: Vec<_> = all.iter().map(|l| (apart(at, l.at), l)).filter(|(away, _)| *away <= within).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near
}

fn apart(a: Point, b: Point) -> f64 {
    let way = |a: i32, b: i32| f64::from((b - a + ROUND / 2).rem_euclid(ROUND) - ROUND / 2);
    way(a.x, b.x).hypot(way(a.y, b.y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_goes_round() {
        let tree = |id, x, y| Landmark { id, kind: Kind::Tree, at: Point::on(x, y), model: String::new() };
        let all = [tree(0, 1000, 0), tree(1, 47_900, 47_900), tree(2, 24_000, 24_000), tree(3, 0, 300)];
        let ids = |x, y, within| near(&all, Point::on(x, y), within).iter().map(|n| n.1.id).collect::<Vec<_>>();
        assert_eq!(ids(0, 0, 1000.0), [1, 3, 0]);
        assert_eq!(ids(47_000, 47_000, 1300.0), [1]);
        assert_eq!(ids(0, 0, f64::MAX).len(), 4);
    }
}
