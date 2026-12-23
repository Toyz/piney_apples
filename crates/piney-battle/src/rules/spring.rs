//! The Spring of Myst's rule (`FountainMenu3`, gcmn 0x00548a00, steps 7 and
//! 15): what comes back for a piece of equipment thrown in. The spring
//! knows the first `f_limitTbl[slot]` rows of the piece's ladder
//! (`feTbl[category]`); answered Neither, a known piece comes back moved
//! along it by the lake's `GetBG`, held to 0 .. that limit; an unknown one
//! comes back with both axes. piney-fieldui's menu and piney-codex share it.

/// The Golden and Silver Axes (`category << 16 | id`: Heavy Axe 60, 61).
pub const GOLDEN_AXE: i32 = 0x3_003c;
pub const SILVER_AXE: i32 = 0x3_003d;

/// The area level from which the spring reads its second ten limits.
pub const HIGH_LEVEL: i32 = 4;

/// `f_limitTbl`'s slot for a piece of `category` on `server`: + 10 from
/// area level 4 (`high`), + 5 for category 2. The town's pick of a trade
/// (`town_pick_limit`) reads the high ten.
pub fn limit_slot(server: i32, high: bool, category: i32) -> i32 {
    server + if high { 10 } else { 0 } + if category == 2 { 5 } else { 0 }
}

/// The limit for `category` on `server` at `area_level` (0 past the table).
pub fn limit(limits: &[i16], server: i32, area_level: i32, category: i32) -> i16 {
    let slot = limit_slot(server, area_level >= HIGH_LEVEL, category);
    usize::try_from(slot).ok().and_then(|k| limits.get(k)).copied().unwrap_or(0)
}

/// The row of `item` (`category << 16 | id`) among the first `limit` rows
/// of its ladder (the first of equal ids), and that limit.
pub fn known(
    fe: &[impl AsRef<[i16]>],
    limits: &[i16],
    server: i32,
    area_level: i32,
    item: i32,
) -> (Option<usize>, i16) {
    let cat = item >> 16;
    let limit = limit(limits, server, area_level, cat);
    let id = (item & 0xffff) as i16;
    let list = usize::try_from(cat).ok().and_then(|c| fe.get(c)).map(AsRef::as_ref);
    let row = list.and_then(|l| l.iter().take(limit.max(0) as usize).position(|&v| v == id));
    (row, limit)
}

/// The move along the ladder at a lake of `bgnum`: weapons (0-5) + 2 at 0
/// or 3, + 1 at 1 or 2, - 1 else; armour - 1 at 0 or 3, + 1 at 1 or 2,
/// + 2 else. The answer's line and sound go by it (2 and up the success).
pub fn step(category: i32, bgnum: i32) -> i32 {
    match (category < 6, bgnum) {
        (true, 0 | 3) => 2,
        (true, 1 | 2) => 1,
        (true, _) => -1,
        (false, 0 | 3) => -1,
        (false, 1 | 2) => 1,
        (false, _) => 2,
    }
}

/// What the spring gives back for a piece thrown in and Neither answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Answer {
    /// The ladder's row `row` (the piece's plus [`step`], held to 0 .. the
    /// limit): `item` (`category << 16 | id`, the id a short as the game
    /// reads it, 0 past the list).
    Moved { row: usize, item: i32, step: i32 },
    /// Not among the known rows: the piece back, with both axes.
    BothAxes,
}

/// The spring's answer for `item` on `server` at `area_level` by a lake of
/// `bgnum`.
pub fn answer(fe: &[impl AsRef<[i16]>], limits: &[i16], server: i32, area_level: i32, bgnum: i32, item: i32) -> Answer {
    let cat = item >> 16;
    let (Some(row), limit) = known(fe, limits, server, area_level, item) else { return Answer::BothAxes };
    let step = step(cat, bgnum);
    let row = (row as i32 + step).clamp(0, i32::from(limit).max(0)) as usize;
    let list = usize::try_from(cat).ok().and_then(|c| fe.get(c)).map(AsRef::as_ref);
    let id = list.and_then(|l| l.get(row)).copied().unwrap_or(0);
    Answer::Moved { row, item: (cat << 16) | i32::from(id), step }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piney_data::tables::fieldui;
    use piney_data::volume::Volume;

    /// The steps by lake as `FountainMenu3` takes them.
    #[test]
    fn steps_by_lake() {
        assert_eq!((0..5).map(|bg| step(0, bg)).collect::<Vec<_>>(), [2, 1, 1, 2, -1]);
        assert_eq!((0..5).map(|bg| step(9, bg)).collect::<Vec<_>>(), [-1, 1, 1, -1, 2]);
        assert_eq!(limit_slot(3, true, 2), 18);
        assert_eq!(limit_slot(0, false, 6), 0);
    }

    /// On every volume a known piece moves along its ladder, held at the
    /// limit (which the spring may give but does not know), and an unknown
    /// one brings both axes.
    #[test]
    fn answers_on_every_volume() {
        for v in Volume::PLAYED.into_iter().filter(|&v| piney_data::store::has_tables(v)) {
            let f = fieldui::of(v);
            let (fe, limits) = (f.fe_tbl, f.f_limit);
            let lim = limit(limits, 0, 1, 0) as usize;
            let first = fe[0][0];
            assert_eq!(
                answer(fe, limits, 0, 1, 1, i32::from(first)),
                Answer::Moved { row: 1, item: i32::from(fe[0][1]), step: 1 }
            );
            let last = i32::from(fe[0][lim - 1]);
            let Answer::Moved { row, .. } = answer(fe, limits, 0, 1, 0, last) else { panic!("{v:?}") };
            assert_eq!(row, lim, "{v:?}: held at the limit");
            assert_eq!(known(fe, limits, 0, 1, i32::from(fe[0][lim])).0, None, "{v:?}");
            assert_eq!(answer(fe, limits, 0, 1, 0, (9 << 16) | 0x7fff), Answer::BothAxes);
            let armour = (6 << 16) | i32::from(fe[6][0]);
            assert!(matches!(answer(fe, limits, 0, 1, 0, armour), Answer::Moved { row: 0, step: -1, .. }));
        }
    }
}
