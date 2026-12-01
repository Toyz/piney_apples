//! The skills (`skillTbl`, `ccGetSkillParam`): what an item casts and an
//! equipment piece teaches, by the id the tables give.

use piney_data::tables::types as gt;

use crate::text::{self, Text};
use crate::{Element, elements};

/// What a skill is (`ccSkillParam +0x2c type`'s bits).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Attack,
    Magic,
    /// Centred on the user.
    AroundUser,
    Area,
    Strengthen,
    Weaken,
    Recovery,
}

impl Kind {
    const BITS: [(u32, Kind); 7] = [
        (0x1, Kind::Attack),
        (0x2, Kind::Magic),
        (0x2000, Kind::AroundUser),
        (0x4000, Kind::Area),
        (0x10000, Kind::Strengthen),
        (0x20000, Kind::Weaken),
        (0x40000, Kind::Recovery),
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Attack => "physical",
            Kind::Magic => "magic",
            Kind::AroundUser => "around the user",
            Kind::Area => "area",
            Kind::Strengthen => "strengthens",
            Kind::Weaken => "weakens",
            Kind::Recovery => "recovery",
        }
    }
}

/// A skill, as the menus and the rules read its row.
#[derive(Clone, Debug, PartialEq)]
pub struct Skill {
    pub id: u16,
    pub name: Text,
    /// +0x28 `cost`: the SP it takes.
    pub sp: i32,
    /// +0x08 `atk`, +0x0a `hit`.
    pub attack: i16,
    pub accuracy: i16,
    /// +0x0c `attribute`: its elements, the non-zero ones.
    pub elements: Vec<(Element, i16)>,
    /// +0x1c `triggerRange`, +0x20 `targetRange`.
    pub reach: f32,
    pub radius: f32,
    /// +0x24 `targetType`: 3 the party.
    pub on_party: bool,
    pub kinds: Vec<Kind>,
    /// +0x30 `level`.
    pub level: i16,
    /// +0x34 `str`: the help, up to three lines.
    pub help: Vec<Text>,
}

impl Skill {
    pub(crate) fn of(id: usize, s: &gt::SkillParam) -> Skill {
        let bits = s.kind as u32;
        Skill {
            id: id as u16,
            name: Text::of(s.name),
            sp: s.cost,
            attack: s.atk,
            accuracy: s.hit,
            elements: elements(&s.attribute).filter(|&(_, v)| v != 0).collect(),
            reach: s.trigger_range,
            radius: s.target_range,
            on_party: s.target_type == 3,
            kinds: Kind::BITS.iter().filter(|(b, _)| bits & b != 0).map(|&(_, k)| k).collect(),
            level: s.level,
            help: text::lines(s.str),
        }
    }
}
