//! The characters (`charTbl`): each as a new game sets them up, their
//! class, stats and equipment, and what a level adds (`LevelUpParamTbl`).

use piney_data::tables::types as gt;

use crate::items::{Category, ItemId, Job, Part, Stat};
use crate::text::Text;

/// A character, row `id` of `charTbl` (0 Kite).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub id: u16,
    pub name: Text,
    pub job: Option<Job>,
    pub level: i16,
    pub hp: i16,
    pub sp: i16,
    pub stats: Vec<(Stat, i16)>,
    /// What it wears at the start: head, body, hands, legs, then the
    /// class's weapon.
    pub equipment: Vec<ItemId>,
    /// `LevelUpParamTbl`: what each level adds.
    pub growth_hp: i16,
    pub growth_sp: i16,
    pub growth: Vec<(Stat, i16)>,
}

impl Member {
    pub(crate) fn of(id: usize, c: &gt::SpcParamData, up: Option<&gt::LevelUpTbl>) -> Member {
        let job = usize::try_from(c.job).ok().and_then(|j| Job::ALL.get(j)).copied();
        let e = &c.equipment;
        let armour = [(Part::Head, e.head), (Part::Body, e.body), (Part::Arms, e.arm), (Part::Legs, e.leg)]
            .map(|(p, id)| (Category::Armour(p), id));
        let weapon = job.map(|j| (Category::Weapon(j), e.weapon));
        let equipment = armour
            .into_iter()
            .chain(weapon)
            .filter_map(|(category, id)| Some(ItemId { category, id: u16::try_from(id).ok()? }))
            .collect();
        let growth = up.map(|l| {
            let elm = gt::CharParamElement {
                battle_ability: l.battle_ability,
                attribute: l.attribute,
                tolerance: l.tolerance,
            };
            crate::enemies::stats(&elm)
        });
        Member {
            id: id as u16,
            name: Text::of(c.base.name),
            job,
            level: c.base.level,
            hp: c.max_hp,
            sp: c.max_sp,
            stats: crate::enemies::stats(&c.elm),
            equipment,
            growth_hp: up.map_or(0, |l| l.max_hp),
            growth_sp: up.map_or(0, |l| l.max_sp),
            growth: growth.unwrap_or_default(),
        }
    }
}
