//! Not the game's: a ranch of a rule's own (docs/port/ranches.md). Its
//! Grunties are a town's in all but where they stand, who keeps their record
//! and where that is.

use piney_battle::geom::get_dirc0;

use super::{Growth, Tables};
use crate::ee::{self, F, ONE, V4};

/// Where a young one is fed: the fixed camera and what it looks at, the
/// Grunty and Kite.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Feeding {
    pub cam_pos: V4,
    pub cam_view: V4,
    pub inu: V4,
    pub player: V4,
}

impl Feeding {
    /// As in Dun Loireag, with the Grunty at `at` and looking along `turn`.
    pub fn like_dun_loireag(tables: &Tables, at: V4, turn: F) -> Feeding {
        let there = tables.feeding(0);
        let turned = f32::from_bits(turn) - f32::from_bits(get_dirc0(there.inu, there.player));
        let (sin, cos) = turned.sin_cos();
        let off = |p: V4| -> [f32; 3] { std::array::from_fn(|i| f32::from_bits(p[i]) - f32::from_bits(there.inu[i])) };
        let here = |p: V4| {
            let [x, y, z] = off(p);
            let [ax, ay, az, _] = at.map(f32::from_bits);
            [ax + x * cos - y * sin, ay + x * sin + y * cos, az + z, 1.0].map(f32::to_bits)
        };
        Feeding {
            cam_pos: here(there.cam_pos),
            cam_view: here(there.cam_view),
            inu: here(there.inu),
            player: here(there.player),
        }
    }

    /// So far behind the Grunty, seen from Kite.
    pub fn behind(&self, far: F) -> V4 {
        ee::ahead([self.inu[0], self.inu[1], self.inu[2], ONE], far, get_dirc0(self.player, self.inu))
    }
}

/// A rule's ranch, as each of its Grunties knows it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Own {
    pub rule: String,
    pub who: String,
    pub route: Vec<V4>,
    /// Each grown one's place and heading.
    pub stalls: [(V4, V4); 3],
    pub feeding: Feeding,
    /// Where one runs whose kind is there already.
    pub runs: [F; 3],
    /// The record, which the game keeps in the save.
    pub kept: Growth,
}

#[cfg(test)]
mod tests {
    use piney_data::volume::Volume;

    use super::*;

    #[test]
    fn the_feeding_place_is_turned_as_a_whole() {
        if !piney_data::store::has_tables(Volume::Inf) {
            return;
        }
        let tables = Tables::of(Volume::Inf).unwrap();
        let there = tables.feeding(0);
        let turn = get_dirc0(there.inu, there.player);
        let near = |a: V4, b: V4| {
            let far = (0..3).map(|i| (f32::from_bits(a[i]) - f32::from_bits(b[i])).abs()).fold(0.0, f32::max);
            assert!(far < 0.01, "{:?} and {:?}", a.map(f32::from_bits), b.map(f32::from_bits));
        };
        let same = Feeding::like_dun_loireag(&tables, there.inu, turn);
        near(same.cam_pos, there.cam_pos);
        near(same.player, there.player);
        // Looking along -y, Kite is straight before it.
        let at = [100.0f32, 200.0, 30.0, 1.0].map(f32::to_bits);
        let new = Feeding::like_dun_loireag(&tables, at, 0);
        near(new.inu, at);
        near(new.player, [100.0f32, 200.0 - 212.12, 30.0, 1.0].map(f32::to_bits));
        near(new.behind(1000.0f32.to_bits()), [100.0f32, 1200.0, 30.0, 1.0].map(f32::to_bits));
    }
}
