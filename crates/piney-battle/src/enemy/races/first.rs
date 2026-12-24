//! What the race constructors of Japan's Vol. 1 make their own way (gcmn
//! 0x0041c8c0-0x0042aa00 of that disc): fewer weapon trails, no dust
//! controller, a gold goblin without a hoard, wyrms where America's Vol. 1 put
//! its lizards (rows 203-206).

use super::CtorRow;

/// Row `id` of `race` from America's row of its table.
pub(super) fn row(race: i32, id: i32, (ty, theirs, _): CtorRow) -> CtorRow {
    let ty = match (race, ty) {
        (11, 4) => 3,
        (14, 3) => 2,
        (14, 4) => 3,
        _ => ty,
    };
    // The knights' and ccEnemy2's trails are the same.
    let weapon = if matches!(race, 0 | 1) { theirs } else { weapon(race, ty, id) };
    (ty, weapon, None)
}

/// The `ccEnemyWpInfo` rows of a type's weapon controller. The first row of
/// a race, unused, has none but in race K.
fn weapon(race: i32, ty: i16, id: i32) -> Option<(&'static str, i32)> {
    Some(match (race, ty) {
        (2, 1) => ("e3s1WpInfo", 1),
        (2, 2) => ("e3m1WpInfo", 1),
        (3, 1) => ("e4m1WpInfo", 1),
        (3, 2) => ("e4w1WpInfo", 1),
        (4, 1) => match id {
            50 => ("eagaWpInfo", 2),
            51 => ("eagbWpInfo", 2),
            _ => ("eag1WpInfo", 2),
        },
        (4, 2) => ("eac1WpInfo", 2),
        (4, 3) => ("ea11WpInfo", 2),
        (5, 1) => ("ebl1WpInfo", 2),
        (5, 2) => ("ebq1WpInfo", 3),
        (6, 1) => ("ecc1WpInfo", 2),
        (6, 2) => ("ecm1WpInfo", 2),
        (6, 3) => ("ecs1WpInfo", 2),
        (7, 1) => ("edi1WpInfo", 1),
        (7, 2) => ("edd1WpInfo", 2),
        (7, 3) => ("edv1WpInfo", 3),
        (8, 1) => ("eer1WpInfo", 3),
        (8, 2) => ("eee1WpInfo", 3),
        (8, 3) => ("eet1WpInfo", 4),
        (9, 1) => ("eff1WpInfo", 1),
        (9, 2) => ("efm1WpInfo", 1),
        (9, 3) => ("efs1WpInfo", 1),
        (10, 1) => ("egn1WpInfo", 1),
        (10, 2) => ("egf1WpInfo", 1),
        (10, 3) => ("egk1WpInfo", 1),
        (10, 4) => ("egm1WpInfo", 1),
        (10, 5) => ("ego1WpInfo", 1),
        (10, 6) => ("egg1WpInfo", 3),
        (11, 1) => ("ehs1WpInfo", 2),
        (11, 2) => ("ehh1WpInfo", 1),
        (11, 3) => ("ehk1WpInfo", 3),
        (12, 1) => ("eii1WpInfo", 1),
        (13, 0) => ("ekx1WpInfo", 1),
        (13, 1) => ("ekd1WpInfo", 3),
        (13, 2) => ("eks1WpInfo", 1),
        (13, 3) => ("eka1WpInfo", 2),
        (14, 1) => ("ell1WpInfo", 4),
        (14, 2) => ("elw1WpInfo", 2),
        (14, 3) => ("eld1WpInfo", 1),
        (15, 1) => ("epg1WpInfo", 1),
        (15, 2) => ("epw1WpInfo", 2),
        (15, 3) => ("epm1WpInfo", 2),
        (16, 1) => ("esf1WpInfo", 3),
        (16, 2) => ("ess1WpInfo", 1),
        (17, 1) => ("etn1WpInfo", 2),
        (18, 1) => ("eus1WpInfo", 1),
        (18, 2) => ("euz1WpInfo", 1),
        (18, 3) => ("eud1WpInfo", 3),
        (18, 4) if id == 259 => ("eugaWpInfo", 3),
        (18, 4) => ("eug1WpInfo", 3),
        (18, 5) => ("eugzWpInfo", 6),
        (18, 6) => ("euc1WpInfo", 4),
        (19, 1) => ("evm1WpInfo", 3),
        (19, 2) => match id {
            272 => ("evbaWpInfo", 4),
            273 => ("evbbWpInfo", 4),
            _ => ("evb1WpInfo", 4),
        },
        (19, 3) => ("evr1WpInfo", 3),
        (20, 1) => ("eww1WpInfo", 1),
        (20, 2) => ("ewp1WpInfo", 2),
        (20, 3) => ("ewi1WpInfo", 2),
        _ => return None,
    })
}
