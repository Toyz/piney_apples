//! The enemies (`enemyTbl`) and the bosses (`bossTbl`): what each row
//! says of the foe, what a Data Drain of it gives, and the skills it uses.
//! One list, the bosses after the enemies, so an enemy's index is its
//! `enemyTbl` row.

use piney_data::tables::types as gt;

use crate::items::{ItemId, Stat};
use crate::text::Text;
use crate::{Element, elements};

/// How likely a drained item is (`piney_battle::drain`'s pick): the roll
/// is `rand() % 100` plus half the bracelet's infection (plus 60 for 2128
/// Drain and Drain Heart); a drain of the one aimed at gives the first
/// below 50, the second from 50, the third from 96.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Odds {
    Common,
    Uncommon,
    Rare,
}

impl Odds {
    pub const ALL: [Odds; 3] = [Odds::Common, Odds::Uncommon, Odds::Rare];

    pub fn name(self) -> &'static str {
        match self {
            Odds::Common => "common",
            Odds::Uncommon => "uncommon",
            Odds::Rare => "rare",
        }
    }
}

/// A foe, as its row says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Enemy {
    /// Its place in the codex's list.
    pub index: u16,
    /// Its row in `enemyTbl`, or in `bossTbl` for a boss.
    pub row: u16,
    pub boss: bool,
    pub name: Text,
    /// `ccCharBaseParam`: level, experience, gold.
    pub level: i16,
    pub exp: i16,
    pub gold: i32,
    pub hp: i16,
    pub sp: i16,
    /// `maxPP`: the protect a Data Drain needs broken.
    pub protect: i16,
    /// The battle abilities, elements and tolerances, the non-zero ones.
    pub stats: Vec<(Stat, i16)>,
    /// `item[3]`: what a Data Drain gives, by odds (a boss: the first).
    pub drains: Vec<(Odds, ItemId)>,
    /// `EnemySkillParam`: its two attacks' and two skills' names, and the
    /// two spells it casts (`skillTbl` ids).
    pub attacks: Vec<Text>,
    pub magic: Vec<u16>,
}

/// The battle abilities, elements and tolerances of a `ccCharParamElement`.
pub(crate) fn stats(e: &gt::CharParamElement) -> Vec<(Stat, i16)> {
    let a = &e.battle_ability;
    let t = &e.tolerance;
    [
        (Stat::PhysicalAttack, a.p_atk),
        (Stat::PhysicalDefence, a.p_def),
        (Stat::PhysicalAccuracy, a.p_hit),
        (Stat::PhysicalEvasion, a.p_eva),
        (Stat::MagicAttack, a.m_atk),
        (Stat::MagicDefence, a.m_def),
        (Stat::MagicAccuracy, a.m_hit),
        (Stat::MagicEvasion, a.m_eva),
    ]
    .into_iter()
    .chain(elements(&e.attribute).map(|(el, v): (Element, i16)| (Stat::Element(el), v)))
    .chain([(Stat::Spirit, t.spirit), (Stat::Body, t.body)])
    .filter(|&(_, v)| v != 0)
    .collect()
}

impl Enemy {
    pub(crate) fn of_enemy(row: usize, e: &gt::EnemyTable) -> Enemy {
        let p = &e.param;
        let s = &e.skill;
        let attacks =
            [s.atc0.name, s.atc1.name, s.ski0.name, s.ski1.name].into_iter().map(Text::of).filter(|t| !t.is_empty());
        Enemy {
            index: row as u16,
            row: row as u16,
            boss: false,
            name: Text::of(p.base.name),
            level: p.base.level,
            exp: p.base.exp,
            gold: p.base.gold,
            hp: p.max_hp,
            sp: p.max_sp,
            protect: p.max_pp,
            stats: stats(&p.elm),
            drains: Odds::ALL.into_iter().zip(p.item).filter_map(|(o, c)| Some((o, drained(c)?))).collect(),
            attacks: attacks.collect(),
            magic: [s.mag0, s.mag1].into_iter().filter_map(|m| u16::try_from(m).ok()).collect(),
        }
    }

    pub(crate) fn of_boss(index: usize, row: usize, b: &gt::BossParamData) -> Enemy {
        Enemy {
            index: index as u16,
            row: row as u16,
            boss: true,
            name: Text::of(b.base.name),
            level: b.base.level,
            exp: b.base.exp,
            gold: b.base.gold,
            hp: b.max_hp,
            sp: b.max_sp,
            protect: b.max_pp,
            stats: stats(&b.elm),
            drains: drained(b.item[0]).map(|i| (Odds::Common, i)).into_iter().collect(),
            attacks: Vec::new(),
            magic: Vec::new(),
        }
    }
}

/// A drain's item code: an item, none below 0.
fn drained(code: i32) -> Option<ItemId> {
    ItemId::of_code(code)
}
