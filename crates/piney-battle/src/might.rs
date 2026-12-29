//! Not the game's: how strong a rule of the player's has a foe be
//! (docs/port/foes.md), in percent of what the game gives it. An enemy has its
//! numbers once. A boss takes them anew with each of its forms, from another
//! row of `bossTbl` or from its class, and its parts have their own: all of
//! those go through [`Scene::bosses`](crate::scene::Scene::bosses).

use crate::chara::Char;
use crate::enemy::own::MOST_HP;
use crate::param::{Elm, FoeRow};

/// The most a scaled number comes to, where the game's own is not above it:
/// of the sixteen the most a boss has, of Protect too.
const MOST: i16 = 9990;
const MOST_PROTECT: i16 = 25_000;
const MOST_SP: i16 = 9999;
const MOST_LEVEL: i16 = 99;

/// Each in percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Might {
    pub level: i32,
    pub hp: i32,
    pub sp: i32,
    pub protect: i32,
    /// In the order of [`crate::param::elm`].
    pub elm: [i32; 16],
}

impl Default for Might {
    /// The game's own.
    fn default() -> Might {
        Might { level: 100, hp: 100, sp: 100, protect: 100, elm: [100; 16] }
    }
}

/// `percent` of `n`, 1 at least and `most` at most, or `n` where the game goes
/// higher; a row's 0 and -1, which mean none, stay.
fn part(n: i16, percent: i32, most: i16) -> i16 {
    if n <= 0 || percent == 100 {
        return n;
    }
    let by = i64::from(n) * i64::from(percent) / 100;
    by.clamp(1, most.max(n).into()) as i16
}

impl Might {
    /// This, and `other` on top of it.
    #[must_use]
    pub fn and(self, other: Might) -> Might {
        let both = |a: i32, b: i32| (i64::from(a) * i64::from(b) / 100).clamp(1, 100_000) as i32;
        Might {
            level: both(self.level, other.level),
            hp: both(self.hp, other.hp),
            sp: both(self.sp, other.sp),
            protect: both(self.protect, other.protect),
            elm: std::array::from_fn(|k| both(self.elm[k], other.elm[k])),
        }
    }

    pub fn of_hp(&self, hp: i16) -> i16 {
        part(hp, self.hp, MOST_HP)
    }

    pub fn of_protect(&self, max_pp: i16) -> i16 {
        part(max_pp, self.protect, MOST_PROTECT)
    }

    fn of_elm(&self, elm: Elm) -> Elm {
        let mut out = elm;
        for (n, percent) in out.iter_mut().zip(self.elm) {
            *n = part(*n, percent, MOST);
        }
        out
    }

    #[must_use]
    pub fn of_row(&self, mut row: FoeRow) -> FoeRow {
        if *self != Might::default() {
            row.base.level = part(row.base.level, self.level, MOST_LEVEL);
            row.max_hp = self.of_hp(row.max_hp);
            row.max_sp = part(row.max_sp, self.sp, MOST_SP);
            row.max_pp = self.of_protect(row.max_pp);
            row.elm = self.of_elm(row.elm);
        }
        row
    }

    /// A foe that has its numbers already is this strong from now on, and as
    /// hurt as it was.
    pub fn lay_on(&self, ch: &mut Char) {
        let Some(f) = ch.foe_state_mut() else { return };
        f.row = self.of_row(std::mem::take(&mut f.row));
        let elm = f.row.elm;
        if let Some(p) = f.param_mut() {
            p.real = elm;
        }
        for n in [&mut ch.hp, &mut ch.max_hp] {
            *n = self.of_hp(*n);
        }
        for n in [&mut ch.sp, &mut ch.max_sp] {
            *n = part(*n, self.sp, MOST_SP);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::{Base, elm};

    fn row() -> FoeRow {
        let mut row = FoeRow { base: Base { level: 40, ..Base::default() }, max_hp: 4500, ..FoeRow::default() };
        (row.max_sp, row.max_pp) = (50, -1);
        (row.elm[elm::P_ATK], row.elm[elm::P_DEF]) = (200, 9990);
        row
    }

    #[test]
    fn a_foe_is_as_strong_as_it_is_told() {
        let mut by = Might { level: 150, hp: 200, sp: 10, protect: 300, ..Might::default() };
        (by.elm[elm::P_ATK], by.elm[elm::P_DEF]) = (50, 200);
        let mut ch = Char::foe(row());
        ch.hp = 1000;
        by.lay_on(&mut ch);
        assert_eq!((ch.level(), ch.hp, ch.max_hp, ch.max_sp), (60, 2000, 9000, 5));
        // The most a row has stays the most, and a boss without Protect has none.
        let of = &ch.foe_state().unwrap().row;
        assert_eq!((of.elm[elm::P_ATK], of.elm[elm::P_DEF], of.max_pp), (100, 9990, -1));
        assert_eq!(ch.real()[elm::P_ATK], 100);
        assert_eq!(of, &by.of_row(row()), "as if its row had been so");
    }

    #[test]
    fn numbers_stay_in_what_the_game_can_hold() {
        let by = Might { hp: 1000, ..Might::default() };
        assert_eq!([4500, 30_000, 1, 0].map(|hp| by.of_hp(hp)), [MOST_HP, 30_000, 10, 0]);
        let less = Might { hp: 1, ..Might::default() };
        assert_eq!([4500, 25].map(|hp| less.of_hp(hp)), [45, 1]);
        assert_eq!(by.and(less).hp, 10);
        assert_eq!(Might::default().and(by), by);
        assert_eq!(Might::default().of_row(row()), row());
    }
}
