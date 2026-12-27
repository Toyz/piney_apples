//! Not the game's: what a rule of the player's makes of an enemy
//! (docs/port/foes.md): another name, size, colour and other numbers than its
//! row of `enemyTbl` has. The row's class, its clips, attacks and thinking stay.

use crate::chara::Char;
use crate::geom::{F, ONE, div, mul};
use crate::param::Elm;

/// The most HP a foe is given: a heal of 9999 still fits the game's halfword.
pub const MOST_HP: i16 = 22_000;

/// What of a foe is a rule's own; None is its row's.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Own {
    /// Whose it is, and what that rule calls it.
    pub rule: String,
    pub who: String,
    pub name: Option<String>,
    /// How many times its row's size.
    pub size: Option<F>,
    pub tint: Option<Tint>,
    pub numbers: Numbers,
}

/// `SetFogBlend`'s values: a colour (red in the low byte) and how much of it,
/// 0 to 100. The game's own colours, of a blow or a condition, go before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Tint {
    pub rate: F,
    pub colour: u32,
}

/// Its row's numbers ([`crate::param::FoeRow`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Numbers {
    pub level: Option<i16>,
    pub hp: Option<i16>,
    pub sp: Option<i16>,
    /// The protect gauge's size.
    pub protect: Option<i16>,
    /// In the order of [`crate::param::elm`].
    pub elm: [Option<i16>; 16],
    /// What Data Drain gives, from the likeliest to the rarest.
    pub item: Option<[i32; 3]>,
}

/// `f` with what `own` has in place of its own; what a rule has made of it
/// before stays where `own` says nothing. HP and SP stay full if they were.
pub fn make(ch: &mut Char, own: Own) {
    let Some(f) = ch.foe_state_mut() else { return };
    let was = f.own.take().map(|o| *o).unwrap_or_default();
    let (n, row) = (own.numbers, &mut f.row);
    if let Some(size) = own.size {
        let by = div(size, was.size.unwrap_or(ONE));
        for side in [&mut row.base.height, &mut row.base.width] {
            *side = mul(*side, by);
        }
    }
    let set = |to: &mut i16, n: Option<i16>| *to = n.unwrap_or(*to);
    set(&mut row.base.level, n.level);
    set(&mut row.max_hp, n.hp);
    set(&mut row.max_sp, n.sp);
    set(&mut row.max_pp, n.protect);
    for (to, n) in row.elm.iter_mut().zip(n.elm) {
        set(to, n);
    }
    row.item = n.item.unwrap_or(row.item);
    let (elm, max): (Elm, [i16; 2]) = (row.elm, [row.max_hp, row.max_sp]);
    if let Some(p) = f.param_mut() {
        p.real = elm;
    }
    f.own = Some(Box::new(Own {
        rule: own.rule,
        who: if own.who.is_empty() { was.who } else { own.who },
        name: own.name.or(was.name),
        size: own.size.or(was.size),
        tint: own.tint.or(was.tint),
        numbers: n,
    }));
    for ((now, most), max) in [(&mut ch.hp, &mut ch.max_hp), (&mut ch.sp, &mut ch.max_sp)].into_iter().zip(max) {
        *now = if *now == *most { max } else { (*now).min(max) };
        *most = max;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::{Base, FoeRow, elm};

    /// A foe of 50 HP, a third taller than wide.
    fn goblin() -> Char {
        let base = Base { height: 180f32.to_bits(), width: 60f32.to_bits(), level: 1, ..Base::default() };
        Char::foe(FoeRow { base, max_hp: 50, max_sp: 15, item: [1, 2, 3], ..FoeRow::default() })
    }

    #[test]
    fn a_foe_is_made_another_and_again_another() {
        let mut ch = goblin();
        let mut numbers = Numbers { hp: Some(900), level: Some(12), ..Numbers::default() };
        numbers.elm[elm::P_ATK] = Some(80);
        let name = Some("Old Goblin".to_string());
        let old = Own { rule: "hunt".into(), who: "old".into(), name, size: Some(2f32.to_bits()), tint: None, numbers };
        make(&mut ch, old);
        let base = |ch: &Char| [ch.base().height, ch.base().width].map(f32::from_bits);
        assert_eq!((base(&ch), ch.level()), ([360.0, 120.0], 12));
        assert_eq!((ch.hp, ch.max_hp, ch.sp, ch.real()[elm::P_ATK]), (900, 900, 15, 80));

        // Smaller again, hurt, and by another rule that gives it no name.
        ch.hp = 400;
        make(&mut ch, Own { rule: "imps".into(), size: Some(0.5f32.to_bits()), ..Own::default() });
        let own = ch.foe_state().unwrap().own.as_ref().unwrap();
        assert_eq!((own.rule.as_str(), own.who.as_str(), own.name.as_deref()), ("imps", "old", Some("Old Goblin")));
        assert_eq!((base(&ch), ch.hp, ch.max_hp), ([90.0, 30.0], 400, 900));
        assert_eq!(ch.foe_state().unwrap().row.item, [1, 2, 3]);
    }
}
