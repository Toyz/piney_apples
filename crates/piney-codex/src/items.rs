//! The items and equipment (`ccGetItemParam`, `ccGetEquipParam`): every
//! row of the sixteen categories the console's `item CAT ID [N]` takes,
//! by the id it takes, with what the row says and does.

use std::fmt;

use piney_battle::rules::item::item_useful;
use piney_data::tables::battle::Battle;
use piney_data::tables::types as gt;
use piney_data::volume::Volume;

use crate::text::{self, Text};
use crate::{Element, elements};

/// A character class, `ccSpcParam.job`: its weapons are category 0-5.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Job {
    TwinBlade,
    Blademaster,
    HeavyBlade,
    HeavyAxe,
    LongArm,
    Wavemaster,
}

impl Job {
    pub const ALL: [Job; 6] =
        [Job::TwinBlade, Job::Blademaster, Job::HeavyBlade, Job::HeavyAxe, Job::LongArm, Job::Wavemaster];

    pub fn number(self) -> i32 {
        self as i32
    }

    pub fn name(self) -> &'static str {
        match self {
            Job::TwinBlade => "Twin Blade",
            Job::Blademaster => "Blademaster",
            Job::HeavyBlade => "Heavy Blade",
            Job::HeavyAxe => "Heavy Axe",
            Job::LongArm => "Long Arm",
            Job::Wavemaster => "Wavemaster",
        }
    }

    /// The highest equipment level the class wears.
    pub fn max_level(self) -> i16 {
        piney_battle::param::job_weapon(self.number()).1
    }
}

/// Where armour is worn: categories 6-9.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Part {
    Head,
    Body,
    Arms,
    Legs,
}

/// The items' categories 10-15 (docs/engine/battle.md, "Items").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Recovery,
    Scroll,
    Book,
    Tool,
    Treasure,
    /// Key items, counted in the save's `impItemList`.
    Key,
}

/// An item category, as the code's high half and the console number it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    Weapon(Job),
    Armour(Part),
    Item(Kind),
}

impl Category {
    pub const ALL: [Category; 16] = [
        Category::Weapon(Job::TwinBlade),
        Category::Weapon(Job::Blademaster),
        Category::Weapon(Job::HeavyBlade),
        Category::Weapon(Job::HeavyAxe),
        Category::Weapon(Job::LongArm),
        Category::Weapon(Job::Wavemaster),
        Category::Armour(Part::Head),
        Category::Armour(Part::Body),
        Category::Armour(Part::Arms),
        Category::Armour(Part::Legs),
        Category::Item(Kind::Recovery),
        Category::Item(Kind::Scroll),
        Category::Item(Kind::Book),
        Category::Item(Kind::Tool),
        Category::Item(Kind::Treasure),
        Category::Item(Kind::Key),
    ];

    /// The game's number, 0-15.
    pub fn number(self) -> u8 {
        Category::ALL.iter().position(|&c| c == self).unwrap_or_default() as u8
    }

    pub fn from_number(n: i32) -> Option<Category> {
        Category::ALL.get(usize::try_from(n).ok()?).copied()
    }

    pub fn name(self) -> &'static str {
        match self {
            Category::Weapon(j) => j.name(),
            Category::Armour(Part::Head) => "Head armour",
            Category::Armour(Part::Body) => "Body armour",
            Category::Armour(Part::Arms) => "Hand armour",
            Category::Armour(Part::Legs) => "Leg armour",
            Category::Item(Kind::Recovery) => "Recovery",
            Category::Item(Kind::Scroll) => "Scrolls",
            Category::Item(Kind::Book) => "Books",
            Category::Item(Kind::Tool) => "Tools",
            Category::Item(Kind::Treasure) => "Treasure",
            Category::Item(Kind::Key) => "Key items",
        }
    }

    pub fn is_equipment(self) -> bool {
        !matches!(self, Category::Item(_))
    }
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// An item: its category and row, the two numbers the console takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemId {
    pub category: Category,
    pub id: u16,
}

impl ItemId {
    /// An item code (`category << 16 | row`), None for none.
    pub fn of_code(code: i32) -> Option<ItemId> {
        Some(ItemId { category: Category::from_number(code >> 16)?, id: u16::try_from(code & 0xffff).ok()? })
    }

    /// A `ccItemList` entry's, None for an empty one.
    pub fn of_list(l: &gt::ItemList) -> Option<ItemId> {
        Some(ItemId { category: Category::from_number(i32::from(l.category))?, id: u16::try_from(l.id).ok()? })
    }

    /// The key item a Grunty food's gimmick row gives (`FoodMenu`: rows
    /// 22-37 are items 26-41).
    pub fn of_food(row: i32) -> ItemId {
        ItemId { category: Category::Item(Kind::Key), id: (row + 4) as u16 }
    }

    /// The console line that gives one to Kite.
    pub fn console(self) -> String {
        format!("item {self}")
    }
}

impl fmt::Display for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.category.number(), self.id)
    }
}

/// A stat a piece of equipment changes (`ccCharParamElement`'s order).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stat {
    PhysicalAttack,
    PhysicalDefence,
    PhysicalAccuracy,
    PhysicalEvasion,
    MagicAttack,
    MagicDefence,
    MagicAccuracy,
    MagicEvasion,
    Element(Element),
    /// `ccTolerance`: resistance to conditions of the mind and the body.
    Spirit,
    Body,
}

impl Stat {
    pub fn name(self) -> &'static str {
        match self {
            Stat::PhysicalAttack => "Physical attack",
            Stat::PhysicalDefence => "Physical defence",
            Stat::PhysicalAccuracy => "Physical accuracy",
            Stat::PhysicalEvasion => "Physical evasion",
            Stat::MagicAttack => "Magic attack",
            Stat::MagicDefence => "Magic defence",
            Stat::MagicAccuracy => "Magic accuracy",
            Stat::MagicEvasion => "Magic evasion",
            Stat::Element(e) => e.name(),
            Stat::Spirit => "Spirit resistance",
            Stat::Body => "Body resistance",
        }
    }
}

/// An added effect in battle (`ccBattleEffect`): the chance of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Effect {
    DrainHp,
    DrainSp,
    Critical,
    Death,
    NoDamage,
}

impl Effect {
    pub fn name(self) -> &'static str {
        match self {
            Effect::DrainHp => "Life drain",
            Effect::DrainSp => "Skill drain",
            Effect::Critical => "Critical hit",
            Effect::Death => "Death",
            Effect::NoDamage => "No damage",
        }
    }
}

/// A `ccBattleEffect`'s added effects, the non-zero ones.
pub(crate) fn effects(b: &gt::BattleEffect) -> Vec<(Effect, i16)> {
    [
        (Effect::DrainHp, b.drain_hp),
        (Effect::DrainSp, b.drain_sp),
        (Effect::Critical, b.critical),
        (Effect::Death, b.dying),
        (Effect::NoDamage, b.invincible),
    ]
    .into_iter()
    .filter(|&(_, v)| v != 0)
    .collect()
}

/// What a piece of equipment is (`ccEquipmentParam`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Equipment {
    /// +0x38 `level`: the classes whose highest level reaches it wear it.
    pub level: i16,
    pub worn_by: Vec<Job>,
    /// +0x0a `elm`, the stats it changes (the non-zero ones).
    pub stats: Vec<(Stat, i16)>,
    /// +0x2a `beff`, the added effects it gives (the non-zero ones).
    pub effects: Vec<(Effect, i16)>,
    /// +0x3a `skillID[3]`: the skills worn with it.
    pub skills: Vec<u16>,
}

/// How the item menu uses an item (`ccCheckItemUseful`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Usable {
    Never,
    OnATarget,
    AtOnce,
}

/// What a row is beyond its name, price and comment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Detail {
    Equipment(Equipment),
    Item {
        /// +0x08 `skillID`: the skill using it casts.
        skill: Option<u16>,
        usable: Usable,
    },
}

/// One row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: ItemId,
    pub name: Text,
    /// `ccGetItemPrice`: what a shop asks.
    pub price: i32,
    /// `ccGetItemComment`: up to three lines.
    pub comment: Vec<Text>,
    pub detail: Detail,
}

impl Item {
    /// What a shop pays (`SellMenu`: half the price, toward 0); key items
    /// are not in the bag the shop buys from.
    pub fn sell_price(&self) -> Option<i32> {
        (self.id.category != Category::Item(Kind::Key)).then_some(self.price / 2)
    }

    /// Whether `query` finds it: its `CAT ID` exactly (a console line,
    /// `item CAT ID`, too), or every term of it ([`crate::text::terms`])
    /// in its name, or a number term its category or row.
    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim();
        let q = q.strip_prefix("item ").map_or(q, str::trim);
        if q.is_empty() || self.id.to_string() == q.split_whitespace().collect::<Vec<_>>().join(" ") {
            return true;
        }
        let name = self.name.plain().to_lowercase();
        let numbers = [u32::from(self.id.category.number()), u32::from(self.id.id)];
        crate::text::terms(q).iter().all(|t| name.contains(t.as_str()) || t.parse().is_ok_and(|n| numbers.contains(&n)))
    }

    fn equipment(id: ItemId, e: &gt::EquipmentParam) -> Item {
        let a = &e.elm.battle_ability;
        let t = &e.elm.tolerance;
        let stats = [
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
        .chain(elements(&e.elm.attribute).map(|(el, v)| (Stat::Element(el), v)))
        .chain([(Stat::Spirit, t.spirit), (Stat::Body, t.body)])
        .filter(|&(_, v)| v != 0)
        .collect();
        let effects = effects(&e.beff);
        let worn_by = match id.category {
            Category::Weapon(j) => vec![j].into_iter().filter(|j| e.level <= j.max_level()).collect(),
            _ => Job::ALL.into_iter().filter(|j| e.level <= j.max_level()).collect(),
        };
        Item {
            id,
            name: Text::of(e.name),
            price: e.price,
            comment: text::lines(e.str),
            detail: Detail::Equipment(Equipment {
                level: e.level,
                worn_by,
                stats,
                effects,
                skills: e.skill_id.iter().filter_map(|&s| u16::try_from(s).ok()).collect(),
            }),
        }
    }

    fn consumable(volume: Volume, id: ItemId, i: &gt::ItemParam) -> Item {
        let usable = match item_useful(volume, i32::from(id.category.number()), i32::from(id.id)) {
            1 => Usable::OnATarget,
            2 => Usable::AtOnce,
            _ => Usable::Never,
        };
        Item {
            id,
            name: Text::of(i.name),
            price: i.price,
            comment: text::lines(i.str),
            detail: Detail::Item { skill: u16::try_from(i.skill_id).ok(), usable },
        }
    }
}

/// Every row of the sixteen categories, in the console's order.
pub(crate) fn all(volume: Volume, b: &Battle) -> Vec<Item> {
    let equip: [&[gt::EquipmentParam]; 10] =
        [b.weapon1, b.weapon2, b.weapon3, b.weapon4, b.weapon5, b.weapon6, b.head, b.body, b.arm, b.leg];
    let items: [&[gt::ItemParam]; 6] = [b.item_r, b.item_d, b.item_u, b.item_x, b.item_t, b.item_e];
    let id = |c: usize, k: usize| ItemId { category: Category::ALL[c], id: k as u16 };
    let equip = equip
        .into_iter()
        .enumerate()
        .flat_map(|(c, t)| t.iter().enumerate().map(move |(k, e)| Item::equipment(id(c, k), e)));
    let items = items
        .into_iter()
        .enumerate()
        .flat_map(|(c, t)| t.iter().enumerate().map(move |(k, i)| Item::consumable(volume, id(c + 10, k), i)));
    equip.chain(items).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_and_codes() {
        for (n, c) in Category::ALL.iter().enumerate() {
            assert_eq!(usize::from(c.number()), n);
            assert_eq!(Category::from_number(n as i32), Some(*c));
        }
        assert_eq!(Category::from_number(16), None);
        let id = ItemId::of_code(10 << 16 | 3).unwrap();
        assert_eq!(id, ItemId { category: Category::Item(Kind::Recovery), id: 3 });
        assert_eq!(id.console(), "item 10 3");
        assert_eq!(ItemId::of_code(-1), None);
        assert_eq!(ItemId::of_list(&gt::ItemList { id: -1, category: -1, num: 0 }), None);
    }

    #[test]
    fn who_wears_what() {
        // Twin Blade 2, Blademaster to Heavy Axe 3, Long Arm 2, Wavemaster 1.
        let levels: Vec<i16> = Job::ALL.iter().map(|j| j.max_level()).collect();
        assert_eq!(levels, [2, 3, 3, 3, 2, 1]);
    }
}
