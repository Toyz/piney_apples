//! Not the game's: the harm done in a fight as the player's rules have it
//! (docs/port/blows.md). All of it passes through
//! [`entry_affect`](crate::rules::affect::entry_affect), which asks here how
//! much it is to be and keeps what a rule wants to hear of.

use crate::chara::Char;
use crate::rules::affect::Affect;
use crate::scene::Scene;

/// The kinds of affect that take HP.
const BLOW: i16 = 1;
const POISON: i16 = 3;
/// What the game shows and takes at most.
const MOST: i64 = 9999;

/// Whose harm, or to whom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    /// Anybody's, a trap's and a poison's too.
    #[default]
    Any,
    Party,
    Foes,
    /// One of the party's, by the character's number: 0 is Kite.
    Member(i32),
    /// A poison's, which is nobody's.
    Poison,
}

impl Side {
    /// Whether `who` is of it, or nobody.
    pub(crate) fn fits(self, who: Option<&Char>) -> bool {
        match self {
            Side::Any => true,
            Side::Party => who.is_some_and(Char::is_pc),
            Side::Foes => who.is_some_and(Char::is_foe),
            Side::Member(id) => who.is_some_and(|ch| ch.is_pc() && i32::from(ch.id()) == id),
            Side::Poison => false,
        }
    }
}

/// What `by` does to `on` is so many per cent of what the game says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Share {
    pub by: Side,
    pub on: Side,
    pub percent: i32,
}

/// A blow that has landed or missed, or what a poison took.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blow {
    /// By their places in the scene. A poison is nobody's.
    pub by: Option<usize>,
    pub on: usize,
    /// None for a miss.
    pub amount: Option<i32>,
    pub poison: bool,
    /// The HP it found.
    pub hp: i32,
}

/// What the rules have asked for, and what they are to hear of.
#[derive(Clone, Debug, Default)]
pub struct Harm {
    pub shares: Vec<Share>,
    /// Whether the blows are kept for a rule.
    pub told: bool,
    pub blows: Vec<Blow>,
    /// What a rule itself does, which is neither changed nor told.
    pub own: bool,
}

/// `a`, about to reach `on`, as the rules have it.
pub(crate) fn shared(scene: &Scene, on: usize, mut a: Affect) -> Affect {
    if a.p[0] > 0 && !scene.harm.own && matches!(a.kind, BLOW | POISON) {
        let by = striker(a).map(|i| &scene.chars[i]);
        let its = |side: Side| side.fits(by) || side == Side::Poison && a.kind == POISON;
        let shares = scene.harm.shares.iter().filter(|s| its(s.by) && s.on.fits(Some(&scene.chars[on])));
        a.p[0] = part(a.p[0], shares.map(|s| s.percent));
    }
    a
}

/// `n` by all of `percents`, one on the other. A little is not nothing, unless
/// it is to be.
pub(crate) fn part(n: i16, percents: impl Iterator<Item = i32>) -> i16 {
    let least = |n: i64, percent: i32| {
        let percent = i64::from(percent.max(0));
        (n * percent / 100).clamp(i64::from(percent > 0 && n > 0), MOST)
    };
    percents.fold(i64::from(n), least) as i16
}

/// `a` reaches `on`: kept for the rules that listen.
pub(crate) fn landed(scene: &mut Scene, on: usize, a: Affect) {
    if scene.harm.told && !scene.harm.own && matches!(a.kind, BLOW | POISON) {
        let amount = (a.p[0] >= 0).then(|| a.p[0].into());
        let blow = Blow { by: striker(a), on, amount, poison: a.kind == POISON, hp: scene.chars[on].hp.into() };
        scene.harm.blows.push(blow);
    }
}

/// The game has a poison be the poisoned one's own doing.
fn striker(a: Affect) -> Option<usize> {
    a.by.filter(|_| a.kind != POISON)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::ty::ENEMY;
    use crate::param::{FoeRow, SpcParam};

    fn scene(shares: &[Share]) -> Scene {
        let of = |ty: i32, id: i16| {
            let mut ch = if ty == ENEMY { Char::foe(FoeRow::default()) } else { Char::pc(SpcParam::default()) };
            (ch.base_mut().ty, ch.base_mut().id) = (ty, id);
            ch
        };
        let mut scene = Scene { chars: vec![of(1, 0), of(2, 5), of(ENEMY, 0)], ..Scene::default() };
        scene.harm.shares = shares.to_vec();
        scene
    }

    #[test]
    fn harm_is_shared_by_whose_it_is_and_whom_it_meets() {
        let share = |by, on, percent| Share { by, on, percent };
        let blow = |by, on, n, shares: &[Share]| shared(&scene(shares), on, Affect { by, kind: BLOW, p: [n, 7, 0] }).p;
        let half = [share(Side::Party, Side::Any, 50)];
        assert_eq!(blow(Some(0), 2, 100, &half), [50, 7, 0]);
        assert_eq!(blow(Some(0), 2, 1, &half)[0], 1, "a little stays");
        assert_eq!(blow(Some(0), 2, -1, &half)[0], -1, "a miss is one");
        assert_eq!(blow(Some(2), 0, 100, &half)[0], 100);
        assert_eq!(blow(None, 0, 100, &half)[0], 100, "a trap is nobody's");
        let two = [share(Side::Foes, Side::Any, 200), share(Side::Any, Side::Member(5), 150)];
        assert_eq!(blow(Some(2), 1, 100, &two)[0], 300, "both, one on the other");
        assert_eq!(blow(Some(2), 0, 100, &two)[0], 200);
        assert_eq!(blow(Some(2), 1, 9000, &two)[0], 9999);
        assert_eq!(blow(Some(2), 0, 100, &[share(Side::Any, Side::Party, 0)])[0], 0);
        // The poisoned one is told as its own striker.
        let poison =
            |shares: &[Share]| shared(&scene(shares), 0, Affect { by: Some(0), kind: POISON, p: [40, 0, 0] }).p[0];
        assert_eq!(poison(&half), 40);
        assert_eq!(poison(&[share(Side::Poison, Side::Party, 0)]), 0);
        // Healing is no harm, nor is what a rule does itself changed.
        let mut own = scene(&half);
        assert_eq!(shared(&own, 2, Affect { by: Some(0), kind: 7, p: [100, 0, 0] }).p[0], 100);
        own.harm.own = true;
        assert_eq!(shared(&own, 2, Affect { by: Some(0), kind: BLOW, p: [100, 0, 0] }).p[0], 100);
    }

    #[test]
    fn a_blow_is_kept_for_who_listens() {
        let mut scene = scene(&[]);
        let blow = Affect { by: Some(2), kind: BLOW, p: [30, 0, 0] };
        landed(&mut scene, 0, blow);
        assert_eq!(scene.harm.blows, []);
        scene.harm.told = true;
        scene.chars[0].hp = 200;
        landed(&mut scene, 0, blow);
        landed(&mut scene, 0, Affect { p: [-1, 0, 0], ..blow });
        landed(&mut scene, 0, Affect { by: Some(0), kind: POISON, p: [5, 0, 0] });
        landed(&mut scene, 0, Affect { kind: 20, ..blow });
        let kept = |by, amount| Blow { by, on: 0, amount, poison: by.is_none(), hp: 200 };
        assert_eq!(scene.harm.blows, [kept(Some(2), Some(30)), kept(Some(2), None), kept(None, Some(5))]);
    }
}
