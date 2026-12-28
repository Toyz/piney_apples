//! Not the game's: what a rule of the player's makes of an enemy
//! (docs/port/foes.md): another name, size, colour and other numbers than its
//! row of `enemyTbl` has, another pace and sight, other spells and blows. The
//! row's class and its clips stay.

use crate::chara::Char;
use crate::enemy::ai::{self, Enemy};
use crate::geom::{F, ONE, div, k, mul};
use crate::param::{Elm, SkillParam, ThinkParam};
use crate::rules::skill::bits;
use crate::tables::Tables;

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
    /// The shape of a mod's it is drawn as.
    pub model: Option<String>,
    pub tint: Option<Tint>,
    pub numbers: Numbers,
    pub habits: Habits,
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

/// How it goes about things, and its blows; None is its row's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Habits {
    /// How many times its row's speed.
    pub speed: Option<F>,
    pub view_range: Option<F>,
    /// How far from its spawn point it goes.
    pub area: Option<F>,
    /// `atkRangeC`: from how far it attacks.
    pub atk_range: Option<F>,
    pub attack_delay: Option<i32>,
    pub target_type: Option<i32>,
    /// The `skillTbl` numbers of its two spells, 0 for none.
    pub mag: Option<[i32; 2]>,
    pub atk: Option<i16>,
    pub hit: Option<i16>,
    /// The place of its blows' element among the six, None in it for none.
    pub element: Option<Option<u8>>,
}

/// What an enemy goes by in the place of its row's thinking and skills once a
/// rule has changed any of them.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Ways {
    pub think: ThinkParam,
    pub mag: [i32; 2],
    /// `atc0`, `atc1`, `ski0` and `ski1`.
    blows: [SkillParam; 4],
    /// The clip it casts with, where its row has none for a spell.
    pub casts_with: Option<i16>,
}

/// Where a foe that casts backs off and where it closes in again, in the
/// distance it attacks from: a Grand Mage's.
const CLOSE: f32 = 0.55;
const NEAR: f32 = 0.8;
/// How much of its element a blow has that had none: every row's.
const MUCH: i16 = 10;

impl Ways {
    fn of(t: &Tables, e: &Enemy) -> Ways {
        let row = &t.enemies[e.ene_id as usize];
        let [[a, b], [c, d]] = [row.atc.clone(), row.ski.clone()];
        Ways { think: ai::think(t, e), mag: row.mag, blows: [a, b, c, d], casts_with: None }
    }

    /// The blow or the skill of its own in slot `k` of the skill list.
    pub fn blow(&self, k: usize) -> Option<&SkillParam> {
        self.blows.get(match k {
            0 | 1 => k,
            4 | 5 => k - 2,
            _ => return None,
        })
    }

    fn think(&mut self, row: &ThinkParam, h: &Habits) {
        let p = &mut self.think;
        if let Some(by) = h.speed {
            p.max_spd = mul(row.max_spd, by);
            // Its feet keep up, but for a clip that has one pace.
            if row.anm_spd != ONE {
                p.anm_spd = mul(row.anm_spd, by);
            }
        }
        if let Some(area) = h.area {
            (p.area, p.territory) = (area, mul(area, div(row.territory, row.area)));
        }
        if let Some(far) = h.atk_range {
            (p.atk_range_a, p.atk_range_b, p.atk_range_c) = (mul(far, k(CLOSE)), mul(far, k(NEAR)), far);
        }
        p.view_range = h.view_range.unwrap_or(p.view_range);
        p.attack_delay = h.attack_delay.unwrap_or(p.attack_delay);
        p.target_type = h.target_type.unwrap_or(p.target_type);
    }

    fn strike(&mut self, h: &Habits) {
        for blow in self.blows.iter_mut().filter(|b| b.ty != -1) {
            blow.atk = h.atk.unwrap_or(blow.atk);
            blow.hit = h.hit.unwrap_or(blow.hit);
            let Some(element) = h.element else { continue };
            let much = blow.attr.into_iter().max().filter(|&n| n > 0).unwrap_or(MUCH);
            blow.attr = std::array::from_fn(|i| if element == Some(i as u8) { much } else { 0 });
            blow.ty = blow.ty & !bits::ELEMENTS | element.map_or(0, |i| 4 << i);
        }
    }
}

/// `e` with the ways `h` gives it.
fn accustom(t: &Tables, e: &mut Enemy, h: &Habits) {
    let row = &t.enemies[e.ene_id as usize];
    let mut ways = e.ways.take().unwrap_or_else(|| Box::new(Ways::of(t, e)));
    ways.think(&row.think, h);
    ways.strike(h);
    let Some(mag) = h.mag else {
        e.ways = Some(ways);
        return;
    };
    let mut clips = ai::anim_slots(row).unwrap_or_default();
    (ways.mag, ways.casts_with) = (mag, (!clips[2]).then_some(0));
    (clips[2], clips[3]) = (true, true);
    e.ways = Some(ways);
    ai::init_skill_list(t, e, clips);
}

/// A foe of a row added to the table casts what the row says it does, with
/// its blow where the one it is like has no gesture for a spell. The game's
/// rows keep to themselves the spells they have no gesture for.
pub(super) fn speak_up(t: &Tables, e: &mut Enemy) {
    let mag = t.enemies[e.ene_id as usize].mag;
    if e.like != e.ene_id && mag != [0; 2] {
        accustom(t, e, &Habits { mag: Some(mag), ..Habits::default() });
    }
}

/// Foe `ch`, `e` with what `own` has in place of its own; what a rule has made
/// of it before stays where `own` says nothing. HP and SP stay full if they
/// were.
pub fn make(t: &Tables, (ch, e): (&mut Char, Option<&mut Enemy>), own: Own) {
    if let Some(e) = e.filter(|_| own.habits != Habits::default()) {
        accustom(t, e, &own.habits);
    }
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
        model: own.model.or(was.model),
        tint: own.tint.or(was.tint),
        numbers: n,
        habits: own.habits,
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
        let size = Some(2f32.to_bits());
        let model = Some("old".to_string());
        let old = Own { rule: "hunt".into(), who: "old".into(), name, size, model, numbers, ..Own::default() };
        let t = Tables::default();
        make(&t, (&mut ch, None), old);
        let base = |ch: &Char| [ch.base().height, ch.base().width].map(f32::from_bits);
        assert_eq!((base(&ch), ch.level()), ([360.0, 120.0], 12));
        assert_eq!((ch.hp, ch.max_hp, ch.sp, ch.real()[elm::P_ATK]), (900, 900, 15, 80));

        // Smaller again, hurt, and by another rule that gives it no name and
        // no model.
        ch.hp = 400;
        make(&t, (&mut ch, None), Own { rule: "imps".into(), size: Some(0.5f32.to_bits()), ..Own::default() });
        let own = ch.foe_state().unwrap().own.as_ref().unwrap();
        assert_eq!((own.rule.as_str(), own.who.as_str(), own.name.as_deref()), ("imps", "old", Some("Old Goblin")));
        assert_eq!(own.model.as_deref(), Some("old"));
        assert_eq!((base(&ch), ch.hp, ch.max_hp), ([90.0, 30.0], 400, 900));
        assert_eq!(ch.foe_state().unwrap().row.item, [1, 2, 3]);
    }
}
