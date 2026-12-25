//! What the race constructors of Japan's Vol. 2 make their own way (gcmn
//! 0x0043b440-0x0044ae00 of that disc): America's types and trails but for a
//! few, no dust controller, and a gold goblin with one figure for its speed.

use super::{CtorRow, Cx, Enemy, hoard};

/// A row of `race` from America's.
pub(super) fn row(race: i32, (ty, theirs, _): CtorRow) -> CtorRow {
    let weapon = match (race, ty) {
        (4, 4) => Some(("eak1WpInfo", 5)),
        (7, 2) => Some(("edd1WpInfo", 2)),
        // The types whose trails came with America's Vol. 1.
        (5 | 14 | 16, 3) | (7 | 9, 4) | (21, _) => None,
        _ => theirs,
    };
    (ty, weapon, None)
}

/// `ccEnemyG::checkGold()` (0x00442990): the hoard and kind as America's,
/// `goldParam` the way it runs, how it turns, the power its speed grows by and
/// how much; drawn (`ccRand`) for the larger hoards.
pub(super) fn check_gold(cx: &mut Cx, e: &mut Enemy) {
    hoard(e);
    let param = match (e.gold.volume, e.gold.ty) {
        (1, _) => [0, 0, 0, 80],
        (2, 1) => [1, 1, 32, 120],
        (2, 2) => [2, 1, 64, 150],
        (2, 3) => [2, 1, 16, 150],
        (2, 4) => [2, 1, 16, 160],
        (2, 5) => [2, 1, 16, 140],
        (3 | 4, _) => {
            let mut draw = || cx.cc.rand();
            [draw() % 3, draw() & 1, 2 << (draw() % 4), (draw() & 0x3f) + 150]
        }
        _ => return,
    };
    e.gold.param = param.map(|x| x as i16);
}
