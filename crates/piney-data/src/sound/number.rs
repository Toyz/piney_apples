//! How the discs number the sound effects. Japanese Vol. 1's `seData` lacks 14
//! of the 237 rows every later disc has, and counts on without them, so its
//! own numbers from 70 up are lower (INFJ main `seData` beside INF's,
//! 0x00308db0). The engine names a sound by the later discs' number: Vol. 1's
//! are turned into those where its data is read (the table's rows, setbl.cpp's
//! codes, the scripts' `sound`), and a row it lacks is [`SeTbl::NONE`].

use super::SeTbl;
use crate::volume::{Revision, Volume};

/// The rows Japanese Vol. 1 has not, as the later discs number them.
const LATER_ROWS: [i32; 14] = [70, 99, 100, 101, 102, 103, 196, 197, 213, 214, 232, 233, 234, 236];
/// How many Japanese Vol. 1 has.
const OLDER_COUNT: i32 = 223;

fn older(v: Volume) -> bool {
    v.revision() == Revision::InfJp
}

/// The engine's number for `v`'s own sound effect `n`; what is not a row's
/// number (-1, none) stays.
pub fn from_own(v: Volume, n: i32) -> i32 {
    if !older(v) || !(0..OLDER_COUNT).contains(&n) {
        return n;
    }
    LATER_ROWS.into_iter().fold(n, |n, row| if n >= row { n + 1 } else { n })
}

/// `v`'s own number for the engine's sound effect `n`, `None` where the disc
/// has no such row.
pub fn to_own(v: Volume, n: i32) -> Option<i32> {
    if !older(v) || n < 0 {
        return Some(n);
    }
    (!LATER_ROWS.contains(&n)).then(|| n - LATER_ROWS.iter().filter(|&&row| row < n).count() as i32)
}

/// The steam's (program 30 at note 58: Carmina Gadelica's airship, Innis's
/// field), the last row or nearly on every disc: Japan's Vol. 3 has six new
/// ones before it, America's Mutation on 22.
pub fn steam(v: Volume) -> i32 {
    match v.revision() {
        Revision::OutJp => 241,
        _ if v.later() => 257,
        _ => 235,
    }
}

/// `v`'s own `seData` at the engine's numbers.
pub fn at_engine_numbers(v: Volume, own: Vec<SeTbl>) -> Vec<SeTbl> {
    let mut rows = own;
    if older(v) {
        for row in LATER_ROWS {
            rows.insert(row as usize, SeTbl::NONE);
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vol_1s_numbers_step_over_the_rows_it_lacks() {
        let v = Volume::InfJp;
        assert_eq!([69, 70, 73, 98, 99, 222].map(|n| from_own(v, n)), [69, 71, 74, 104, 105, 235]);
        assert_eq!(from_own(v, -1), -1);
        assert_eq!(to_own(v, 70), None);
        assert!((0..OLDER_COUNT).all(|n| to_own(v, from_own(v, n)) == Some(n)));
        assert_eq!(from_own(Volume::Inf, 73), 73);
    }

    #[test]
    fn the_table_is_filled_to_the_later_discs_length() {
        let own = (0..OLDER_COUNT).map(|n| SeTbl { prog: 1, decay: n as i16, ..SeTbl::NONE }).collect();
        let rows = at_engine_numbers(Volume::InfJp, own);
        assert_eq!(rows.len(), 237);
        for (n, row) in rows.iter().enumerate() {
            assert_eq!(to_own(Volume::InfJp, n as i32).map(|own| own as i16), (row.prog == 1).then_some(row.decay));
        }
    }
}
