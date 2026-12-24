//! The enemies (`enemyTbl`) and the bosses (`bossTbl`): what each row
//! says of the foe, what a Data Drain of it gives, and the skills it uses.
//! One list, the bosses after the enemies, so an enemy's index is its
//! `enemyTbl` row.

use piney_data::tables::types as gt;
use piney_data::volume::Volume;

use piney_battle::enemy;

use crate::items::{Effect, ItemId, Stat, effects};
use crate::text::Text;
use crate::{Element, elements};

/// How likely a drained item is (`piney_battle::rules::drain`'s pick): the roll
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

/// The protect gauge (`maxPP`, `pDefPP`, `mDefPP`), which a hit fills
/// as damage is figured (`piney_battle::rules::damage`'s `protect`): the attack
/// squared over twice the defence of its kind, by the hit rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Protect {
    pub gauge: i16,
    pub physical: i16,
    pub magic: i16,
}

/// An Exdefense bit (`exdefense`): a kind of attack the foe takes no
/// damage from while its defence against it is not lowered below the
/// row's (`CalcBattleDamage`, `piney_battle::rules::damage`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guard {
    Physical,
    Magic,
    Element(Element),
}

impl Guard {
    /// Bit 0x1 physical, 0x2 magic, 0x4 on the six elements.
    fn of(bits: i16) -> Vec<Guard> {
        [Guard::Physical, Guard::Magic]
            .into_iter()
            .chain(Element::ALL.map(Guard::Element))
            .enumerate()
            .filter(|&(k, _)| bits & (1 << k) != 0)
            .map(|(_, g)| g)
            .collect()
    }

    /// The attacks it turns, and the defence that holds it.
    pub fn words(self) -> (String, String) {
        match self {
            Guard::Physical => ("physical attacks".into(), "physical defence".into()),
            Guard::Magic => ("magic".into(), "magic defence".into()),
            Guard::Element(e) => (format!("{} attacks", e.name()), format!("{} resistance", e.name())),
        }
    }
}

/// Whom it goes for (`ccEnemyThinkParam.targetType`, `selectTarget`):
/// among the party members in sight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Nearest,
    LeastHp,
    LowestLevel,
    /// Any other value: the first in the party's order.
    First,
}

/// How it moves and fights (`ccEnemyThinkParam`), in the world's units
/// and frames (60 a second).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Behaviour {
    pub target: Target,
    /// `viewRange`: a target farther off is let go.
    pub sight: f32,
    /// `area`: past this from where it appeared it turns back, and
    /// `territory`: it walks back until within this.
    pub leash: f32,
    pub home: f32,
    /// `maxSpd`: its top speed a frame.
    pub speed: f32,
    /// `attackDelay`: frames between attacks, plus 8 for each enemy
    /// fighting (`setInterval`).
    pub attack_delay: i32,
}

impl Behaviour {
    fn of(t: &gt::EnemyThinkParam) -> Behaviour {
        Behaviour {
            target: match t.target_type {
                0 => Target::Nearest,
                1 => Target::LeastHp,
                2 => Target::LowestLevel,
                _ => Target::First,
            },
            sight: t.view_range,
            leash: t.area,
            home: t.territory,
            speed: t.max_spd,
            attack_delay: t.attack_delay,
        }
    }
}

/// A foe, as its row says.
#[derive(Clone, Debug, PartialEq)]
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
    /// The protect gauge a Data Drain needs broken; None where `maxPP`
    /// is below 0 (it never fills).
    pub protect: Option<Protect>,
    /// The battle abilities, elements and tolerances, the non-zero ones.
    pub stats: Vec<(Stat, i16)>,
    /// `beff`: its attacks' added effects.
    pub effects: Vec<(Effect, i16)>,
    /// `exdefense`'s guards, and bit 0x100, which from Mutation on turns
    /// them all off.
    pub guards: Vec<Guard>,
    pub guards_off: bool,
    /// The row a Data Drain turns it into (`ccGetDrainId`), where not
    /// itself: the first of its race, or a middle boss's base form.
    pub drained: Option<u16>,
    /// It is the first of its race (`ccCheckDrainEnemy`), the form a
    /// drained enemy takes, whose protect never fills.
    pub drained_form: bool,
    /// A middle boss (type 0x40): `gold` is its base form's row.
    pub middle_boss: bool,
    /// `ccEnemyThinkParam`, for an enemy (not a boss).
    pub behaviour: Option<Behaviour>,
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

/// The gauge where `maxPP` is 0 or more (the battle code skips a row
/// below 0).
fn protect(gauge: i16, physical: i16, magic: i16) -> Option<Protect> {
    (gauge >= 0).then_some(Protect { gauge, physical, magic })
}

impl Enemy {
    /// Row `row` of volume `v`'s `enemyTbl`, with `race_num` the races'
    /// counts.
    pub(crate) fn of_enemy(v: Volume, row: usize, e: &gt::EnemyTable, race_num: &[i32]) -> Enemy {
        let p = &e.param;
        let s = &e.skill;
        let attacks =
            [s.atc0.name, s.atc1.name, s.ski0.name, s.ski1.name].into_iter().map(Text::of).filter(|t| !t.is_empty());
        let middle_boss = p.base.kind == piney_battle::param::ty::MIDDLE_BOSS;
        let id = row as i32;
        let becomes = enemy::ai::drain_id_of(v, race_num, if middle_boss { p.base.gold } else { -1 }, id);
        Enemy {
            index: row as u16,
            row: row as u16,
            boss: false,
            name: Text::of(p.base.name),
            level: p.base.level,
            exp: p.base.exp,
            gold: if middle_boss { 0 } else { p.base.gold },
            hp: p.max_hp,
            sp: p.max_sp,
            protect: protect(p.max_pp, p.p_def_pp, p.m_def_pp),
            stats: stats(&p.elm),
            effects: effects(&p.beff),
            guards: Guard::of(p.exdefense),
            guards_off: p.exdefense & 0x100 != 0,
            drained: (becomes != id).then(|| u16::try_from(becomes).ok()).flatten(),
            drained_form: piney_battle::tables::check_drain_enemy(race_num, id),
            middle_boss,
            behaviour: Some(Behaviour::of(&e.think)),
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
            protect: protect(b.max_pp, b.p_def_pp, b.m_def_pp),
            stats: stats(&b.elm),
            effects: effects(&b.beff),
            guards: Guard::of(b.exdefense),
            guards_off: b.exdefense & 0x100 != 0,
            drained: None,
            drained_form: false,
            middle_boss: false,
            behaviour: None,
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
