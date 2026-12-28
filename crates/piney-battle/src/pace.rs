//! Not the game's: how fast a plain attack is swung, as the player's rules have
//! it (docs/port/blows.md). A blow lands where its clip has it land, so one
//! that is played faster strikes sooner.

use crate::harm::Side;
use crate::scene::Scene;

/// The swings of `who` go so many per cent as fast as the game's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pace {
    pub who: Side,
    pub percent: i32,
}

/// The slowest and the fastest of all the rules' together, in per cent. A
/// clip passes no more than four of its frames at a step.
const BOUNDS: [i64; 2] = [25, 400];

fn percent(scene: &Scene, me: usize) -> i64 {
    let its = scene.paces.iter().filter(|p| p.who.fits(Some(&scene.chars[me])));
    let [slowest, fastest] = BOUNDS;
    its.fold(100, |n, p| (n * i64::from(p.percent) / 100).clamp(slowest, fastest))
}

/// How far the clip of `me`'s swing goes on in a frame where the game has it
/// go on by `step`.
pub(crate) fn step(scene: &Scene, me: usize, step: u16) -> u16 {
    (i64::from(step) * percent(scene, me) / 100) as u16
}

/// The `frames` the game counts from a swing to the next round of them.
pub(crate) fn wait(scene: &Scene, me: usize, frames: i16) -> i16 {
    (i64::from(frames) * 100 / percent(scene, me)) as i16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chara::Char;
    use crate::param::ty::ENEMY;
    use crate::param::{FoeRow, SpcParam};

    #[test]
    fn a_pace_is_of_those_it_is_for() {
        let [mut kite, mut foe] = [Char::pc(SpcParam::default()), Char::foe(FoeRow::default())];
        (kite.base_mut().ty, foe.base_mut().ty) = (1, ENEMY);
        let mut scene = Scene { chars: vec![kite, foe], ..Scene::default() };
        let paced = |scene: &Scene| [0, 1].map(|me| (step(scene, me, 256), wait(scene, me, 50)));
        assert_eq!(paced(&scene), [(256, 50); 2]);
        scene.paces.push(Pace { who: Side::Party, percent: 125 });
        assert_eq!(paced(&scene), [(320, 40), (256, 50)]);
        // One on the other, and within bounds.
        scene.paces.push(Pace { who: Side::Any, percent: 1000 });
        assert_eq!(paced(&scene), [(1024, 12); 2]);
        scene.paces = vec![Pace { who: Side::Any, percent: 1 }];
        assert_eq!(paced(&scene), [(64, 200); 2]);
    }
}
