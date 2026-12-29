//! Not the game's: the healing done in a fight as the player's rules have it,
//! and what they are to hear of it (docs/port/healing.md). HP and SP come
//! back through [`entry_affect`](crate::rules::affect::entry_affect), as harm
//! is done ([`crate::harm`]).

use crate::chara::{AffectFunc, Char};
use crate::event::Event;
use crate::harm::{Side, part};
use crate::rules::affect::Affect;
use crate::scene::Scene;

/// The kinds of affect that give HP and SP: a healing's, and a gain's.
const HEALS_HP: i16 = 7;
const HEALS_SP: i16 = 8;
const GAINS_HP: i16 = 9;
const GAINS_SP: i16 = 10;
/// The one that takes SP.
const LOSES_SP: i16 = 4;

/// What gives it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// Somebody's own skill.
    Spell,
    Item,
    /// A spell or an item that gives for a while.
    Regeneration,
    /// The one it was taken from, by a blow.
    Drain,
    /// The element of a blow, which the one it hits takes in.
    Element,
    /// Nothing but time: the SP that comes back every second ([`rested`]).
    Time,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pool {
    Hp,
    Sp,
}

/// What `by` gives to `on` is so many per cent of what the game says; from
/// anything and of either where it is not said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Share {
    pub by: Side,
    pub on: Side,
    pub from: Option<Origin>,
    pub pool: Option<Pool>,
    pub percent: i32,
}

/// HP or SP that somebody has been given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Healing {
    /// By their places in the scene.
    pub by: Option<usize>,
    pub on: usize,
    pub from: Origin,
    /// The skill, an item's too.
    pub skill: Option<i16>,
    pub pool: Pool,
    pub amount: i32,
    /// What it found of the two.
    pub had: i32,
}

/// What the rules have asked for, and what they are to hear of.
#[derive(Clone, Debug, Default)]
pub struct Care {
    pub shares: Vec<Share>,
    /// Kept while a rule listens.
    pub healings: Option<Vec<Healing>>,
}

impl Share {
    fn fits(&self, by: Option<&Char>, on: &Char, from: Origin, pool: Pool) -> bool {
        let of = self.from.is_none_or(|f| f == from) && self.pool.is_none_or(|p| p == pool);
        of && self.by.fits(by) && self.on.fits(Some(on))
    }
}

impl Care {
    fn asked(&self) -> bool {
        self.healings.is_some() || !self.shares.is_empty()
    }
}

/// Whose doing the healing in `events` is, which the game does not say: it
/// has 0 in p1 and p2 and reads neither. They carry it for the rules as far
/// as [`given`], which takes it out again.
pub(crate) fn mark<'a>(scene: &Scene, from: Origin, skill: i32, events: impl IntoIterator<Item = &'a mut Event>) {
    if !scene.care.asked() {
        return;
    }
    for e in events {
        if let Event::Affect { kind: HEALS_HP..=GAINS_SP, p: [_, sid, origin], .. } = e {
            (*sid, *origin) = (skill as i16, 1 + from as i16);
        }
    }
}

/// What [`mark`] wrote.
fn marked(origin: i16) -> Option<Origin> {
    use Origin::*;
    [Spell, Item, Regeneration, Drain, Element].into_iter().find(|&o| 1 + o as i16 == origin)
}

/// `a`, about to reach `on`, as the rules have it, and what of it they are to
/// hear. `first` is Japan's Vol. 1, which has an enemy lose the SP it
/// regains and gain what a curse takes.
pub(crate) fn given(scene: &Scene, on: usize, first: bool, a: &mut Affect) -> Option<Healing> {
    let ch = &scene.chars[on];
    if !scene.care.asked() || !matches!(a.kind, LOSES_SP | HEALS_HP..=GAINS_SP) {
        return None;
    }
    let enemy = ch.affect.func == AffectFunc::Enemy;
    let pool = match a.kind {
        HEALS_HP | GAINS_HP => Some(Pool::Hp),
        LOSES_SP => (enemy && first).then_some(Pool::Sp),
        // An enemy makes nothing of an item for its SP.
        HEALS_SP => (!enemy).then_some(Pool::Sp),
        _ => (!(enemy && first)).then_some(Pool::Sp),
    };
    let mut skill = 0;
    let mut from = None;
    if a.kind != LOSES_SP {
        (skill, from) = (std::mem::take(&mut a.p[1]), marked(std::mem::take(&mut a.p[2])));
    }
    let pool = pool.filter(|_| !scene.harm.own && a.p[0] > 0 && !ch.dead())?;
    let from = from.unwrap_or(match a.kind {
        HEALS_HP | HEALS_SP => Origin::Element,
        _ if a.by == Some(on) => Origin::Regeneration,
        _ => Origin::Drain,
    });
    let by = a.by.map(|i| &scene.chars[i]);
    let shares = scene.care.shares.iter().filter(|s| s.fits(by, ch, from, pool));
    a.p[0] = part(a.p[0], shares.map(|s| s.percent));
    scene.care.healings.as_ref().map(|_| Healing {
        by: a.by,
        on,
        from,
        skill: (skill > 0).then_some(skill),
        pool,
        amount: a.p[0].into(),
        had: if pool == Pool::Hp { ch.hp } else { ch.sp }.into(),
    })
}

/// The `sp` that comes back to `ch` by itself, once a second, which is no
/// affect of the game's: as the rules have it. They are not told of it.
pub(crate) fn rested(care: &Care, ch: &Char, sp: i16) -> i16 {
    let shares = care.shares.iter().filter(|s| s.fits(Some(ch), ch, Origin::Time, Pool::Sp));
    part(sp, shares.map(|s| s.percent))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Who;
    use crate::param::ty::ENEMY;
    use crate::param::{FoeRow, SpcParam};

    fn scene(shares: &[Share]) -> Scene {
        let of = |ty: i32, id: i16| {
            let mut ch = if ty == ENEMY { Char::foe(FoeRow::default()) } else { Char::pc(SpcParam::default()) };
            (ch.base_mut().ty, ch.base_mut().id, ch.hp, ch.sp) = (ty, id, 30, 20);
            if ty == ENEMY {
                ch.affect.func = AffectFunc::Enemy;
            }
            ch
        };
        let mut scene = Scene { chars: vec![of(1, 0), of(2, 5), of(ENEMY, 0)], ..Scene::default() };
        scene.care.shares = shares.to_vec();
        scene
    }

    const ALL: Share = Share { by: Side::Any, on: Side::Any, from: None, pool: None, percent: 50 };

    #[test]
    fn healing_is_shared_by_whose_it_is_and_where_it_is_from() {
        let took = |shares: &[Share], on, by, kind, p| {
            let mut a = Affect { by, kind, p };
            assert_eq!(given(&scene(shares), on, false, &mut a), None, "nobody listens");
            a.p
        };
        let spell = [100, 150, 1];
        assert_eq!(took(&[], 0, Some(1), 7, [100, 0, 0]), [100, 0, 0]);
        assert_eq!(took(&[ALL], 0, Some(1), 7, spell), [50, 0, 0], "the marks are gone");
        assert_eq!(took(&[ALL], 0, Some(1), 7, [1, 0, 0])[0], 1, "a little stays");
        assert_eq!(took(&[Share { percent: 0, ..ALL }], 0, Some(1), 7, spell)[0], 0);
        let only = |from| [Share { from: Some(from), ..ALL }];
        assert_eq!(took(&only(Origin::Spell), 0, Some(1), 7, spell)[0], 50);
        assert_eq!(took(&only(Origin::Item), 0, Some(1), 7, spell)[0], 100);
        assert_eq!(took(&only(Origin::Element), 0, Some(0), 7, [100, 0, 0])[0], 50);
        assert_eq!(took(&only(Origin::Regeneration), 0, Some(0), 9, [100, 0, 0])[0], 50);
        assert_eq!(took(&only(Origin::Drain), 0, Some(2), 9, [100, 0, 0])[0], 50);
        assert_eq!(took(&only(Origin::Drain), 0, Some(0), 9, [100, 0, 4])[0], 50, "of a blow on oneself");
        let foes = [Share { by: Side::Foes, on: Side::Foes, ..ALL }, Share { pool: Some(Pool::Sp), ..ALL }];
        assert_eq!(took(&foes, 2, Some(2), 7, spell)[0], 50);
        assert_eq!(took(&foes, 2, Some(2), 10, [100, 0, 0])[0], 25, "both, one on the other");
        assert_eq!(took(&foes, 0, Some(1), 7, spell)[0], 100);
        // A blow and a curse are no healing.
        assert_eq!(took(&[ALL], 0, Some(2), 1, [100, 7, 0]), [100, 7, 0]);
        assert_eq!(took(&[ALL], 0, Some(0), 4, [100, 0, 0])[0], 100);
    }

    #[test]
    fn sp_comes_back_as_the_rules_have_it() {
        let rests = |shares: &[Share], on: usize| {
            let scene = scene(shares);
            rested(&scene.care, &scene.chars[on], 12)
        };
        let only = |from, percent| Share { from: Some(from), percent, ..ALL };
        assert_eq!(rests(&[], 0), 12);
        assert_eq!(rests(&[ALL], 0), 6);
        assert_eq!(rests(&[only(Origin::Time, 0)], 0), 0);
        assert_eq!(rests(&[only(Origin::Regeneration, 0)], 0), 12, "that is a spell's");
        let foes = [Share { on: Side::Foes, ..only(Origin::Time, 200) }];
        assert_eq!([0, 2].map(|on| rests(&foes, on)), [12, 24]);
    }

    #[test]
    fn healing_is_told_with_what_it_found() {
        let mut scene = scene(&[ALL]);
        scene.care.healings = Some(Vec::new());
        let told = |scene: &Scene, on, first, by, kind, p| given(scene, on, first, &mut Affect { by, kind, p });
        let ours =
            Healing { by: Some(1), on: 0, from: Origin::Item, skill: Some(150), pool: Pool::Hp, amount: 50, had: 30 };
        assert_eq!(told(&scene, 0, false, Some(1), 7, [100, 150, 2]), Some(ours));
        let sp = Healing { skill: None, pool: Pool::Sp, had: 20, ..ours };
        assert_eq!(told(&scene, 0, false, Some(1), 8, [100, 0, 2]), Some(sp));
        assert_eq!(told(&scene, 2, false, Some(1), 8, [100, 0, 2]), None, "an enemy's SP");
        // The first of Japan's has the two SP ticks of an enemy the wrong way
        // round.
        let tick = Healing { by: Some(2), on: 2, from: Origin::Regeneration, ..sp };
        let ticks = |first| [4, 10].map(|kind| told(&scene, 2, first, Some(2), kind, [100, 0, 0]));
        assert_eq!(ticks(false), [None, Some(tick)]);
        assert_eq!(ticks(true), [Some(tick), None]);
        // Not what a rule does itself, nor for one who is down.
        scene.harm.own = true;
        assert_eq!(told(&scene, 0, false, None, 7, [100, 0, 0]), None);
        scene.harm.own = false;
        scene.chars[0].cond[crate::param::cond::DEAD] = 2;
        assert_eq!(told(&scene, 0, false, Some(1), 7, [100, 150, 1]), None);
    }

    /// The game's own numbers stay what they are while nobody asks.
    #[test]
    fn a_healing_is_marked_for_a_rule_alone() {
        let heal = || Event::affect(Who::Char(0), Who::Char(1), 7, 150, 0, 0);
        let marked = |scene: &Scene| {
            let mut events = [heal(), Event::Critical(Who::Me), Event::affect(Who::Me, Who::Me, 1, 9, 7, 0)];
            mark(scene, Origin::Spell, 150, &mut events);
            events
        };
        assert_eq!(marked(&scene(&[]))[0], heal());
        let events = marked(&scene(&[ALL]));
        assert_eq!(events[0], Event::affect(Who::Char(0), Who::Char(1), 7, 150, 150, 1));
        assert_eq!(events[2], Event::affect(Who::Me, Who::Me, 1, 9, 7, 0));
    }
}
