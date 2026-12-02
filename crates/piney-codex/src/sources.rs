//! Where an item comes from and what takes it, from the tables that name
//! items: the shops' stock, the areas' item lists, the time attack
//! idols, what a new game carries, the trade lists, the wanted gifts and
//! the Grunties' food. Built once a volume into an index by item.

use std::collections::HashMap;

use piney_data::tables::types as gt;
use piney_data::tables::{battle::Battle, fieldui::FieldUi, newgame::NewGame};
use piney_data::volume::Volume;
use piney_data::world::{Server, Town};

use crate::items::{Category, ItemId, Kind};
use crate::text::Text;

/// The three shops of a Root Town (`VenderMenu`'s merchant types).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shop {
    Item,
    Weapon,
    Magic,
}

impl Shop {
    pub fn name(self) -> &'static str {
        match self {
            Shop::Item => "item shop",
            Shop::Weapon => "weapon shop",
            Shop::Magic => "magic shop",
        }
    }
}

/// An area's item list (`AreaItem`'s kinds, `piney_battle::exp::AreaList`),
/// by server and the field's element or by server alone: a treasure box's
/// (`ItemBoxMenu`; the trapped list for a trapped box or one in eight), a
/// set-off trap box's (`TrapBoxMenu`), an item object's (`ItemObjMenu`), a
/// Gott statue's first item and its other two (`ItemIdolMenu`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AreaList {
    Box,
    DangerBox,
    SukaBox,
    Area,
    Idol,
    IdolSub,
}

impl AreaList {
    pub const ALL: [AreaList; 6] =
        [AreaList::Box, AreaList::DangerBox, AreaList::SukaBox, AreaList::Area, AreaList::Idol, AreaList::IdolSub];

    pub fn name(self) -> &'static str {
        match self {
            AreaList::Box => "treasure box",
            AreaList::DangerBox => "trapped treasure box",
            AreaList::SukaBox => "set-off trap box",
            AreaList::Area => "item on the ground",
            AreaList::Idol => "Gott statue",
            AreaList::IdolSub => "Gott statue's second and third",
        }
    }

    /// `AreaItem`'s `kind` for it (`piney_battle::exp::AreaList`).
    pub fn kind(self) -> i32 {
        self as i32
    }

    /// Whether the list is by server and element (else by server alone).
    pub fn by_element(self) -> bool {
        !matches!(self, AreaList::SukaBox | AreaList::IdolSub)
    }
}

/// Who someone trading is (`TradeMenu`'s lists).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trader {
    /// A party member, `charTbl` row: `spcTradeList`.
    Member(u16),
    /// A walking PC by its id: `npcTradeList`.
    Pc(u16),
}

/// Who a new game's item is carried by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Holder {
    /// `playerDefaultItemList`, `playerDefaultImportantItemList`.
    Kite,
    /// `spcDefaultItemList`, by `charTbl` row.
    Member(u16),
}

/// Where an item comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A town's shop sells it (at the item's price).
    Shop { shop: Shop, town: Town },
    /// An area list holds it, at these positions (`AreaItem`: the area's
    /// item level plus the floor and `rand() % 5`). `element` is the
    /// field's (`GetFieldAttrb`, 0-5) for the lists by element.
    AreaList { list: AreaList, server: Server, element: Option<u8>, positions: (u8, u8) },
    /// A time attack idol gives it for this place (`timeIdolItem`).
    TimeIdol { place: u8 },
    /// A new game's.
    Start { holder: Holder, count: i8 },
    /// Offered in trade (the lists a new game and each town start from).
    Trade { trader: Trader },
    /// A story area's list can give it there (its fixed item level,
    /// `AreaItem`).
    StoryArea { code: i32, list: AreaList, place: crate::keywords::Place },
    /// A Data Drain of this enemy (or boss) can give it.
    Drain { enemy: u16, odds: crate::enemies::Odds },
    /// A trading PC (id 66 on, `tpcTradeList`) gives it for these.
    TownTrade { pc: u16, wants: Vec<(ItemId, i8)> },
}

/// What takes an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Use {
    /// A trading PC gives this for it (and the rest it wants).
    TownTrade { pc: u16, gives: ItemId, count: i8 },
    /// A party member wants it as a gift (worth 50000 to them).
    Gift { member: u16 },
    /// A Grunty's food (`foodTbl`): what it does to the six stats.
    Food(gt::FoodParam),
}

/// Where an enemy appears.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seen {
    /// A story area's own list, at these places.
    Story { code: i32, places: Vec<crate::keywords::Place> },
    /// A server's list for fields of an element (`ccEnemyListInfo`,
    /// types 0-5): the generated areas there, by their level.
    Fields { server: Server, element: crate::Element },
}

/// The index: each item's sources and uses, each enemy's places.
#[derive(Debug, Default)]
pub struct Index {
    pub sources: HashMap<ItemId, Vec<Source>>,
    pub uses: HashMap<ItemId, Vec<Use>>,
    pub seen: HashMap<u16, Vec<Seen>>,
}

impl Index {
    pub(crate) fn build(volume: Volume, b: &Battle, f: &FieldUi, n: &NewGame, pcs: &HashMap<u16, Text>) -> Index {
        let mut ix = Index::default();
        ix.shops(volume, f);
        ix.area_lists(f);
        for (k, &code) in f.time_idol_item.iter().enumerate() {
            ix.source(ItemId::of_code(code), Source::TimeIdol { place: k as u8 + 1 });
        }
        let start = |h: Holder, l: &gt::ItemList| (held(l), Source::Start { holder: h, count: l.num });
        let kite = b.player_default_items.iter().chain(b.player_default_important).map(|l| start(Holder::Kite, l));
        let members = b
            .spc_default_items
            .iter()
            .enumerate()
            .take(MEMBERS_STOCKED)
            .skip(1)
            .flat_map(|(m, l)| l.iter().map(move |l| start(Holder::Member(m as u16), l)));
        for (id, s) in kite.chain(members).collect::<Vec<_>>() {
            ix.source(id, s);
        }
        ix.trades(volume, n, pcs);
        ix.gifts(volume, f);
        // foodTbl: key items 26 on.
        for (k, food) in f.food.iter().enumerate() {
            let id = ItemId { category: Category::Item(Kind::Key), id: 26 + k as u16 };
            ix.use_(Some(id), Use::Food(*food));
        }
        ix
    }

    /// The story areas' lists, each place's items (their addresses' own
    /// areas, on their servers).
    pub(crate) fn story_areas(&mut self, k: &crate::keywords::Keywords) {
        for s in &k.stories {
            let Some(area) = k.story_area(s.code) else { continue };
            for (list, place, items) in &area.items {
                for &id in items {
                    self.source(Some(id), Source::StoryArea { code: s.code, list: *list, place: *place });
                }
            }
        }
    }

    /// Each enemy's Data Drain items, and where each enemy appears: the
    /// story areas' places, and the servers' lists by element.
    pub(crate) fn enemies(&mut self, v: Volume, foes: &[crate::enemies::Enemy], k: &crate::keywords::Keywords) {
        for e in foes {
            for &(odds, id) in &e.drains {
                self.source(Some(id), Source::Drain { enemy: e.index, odds });
            }
        }
        for s in &k.stories {
            let Some(area) = k.story_area(s.code) else { continue };
            let mut at: std::collections::BTreeMap<u16, Vec<crate::keywords::Place>> = Default::default();
            for (place, ids) in &area.enemies {
                for &id in ids {
                    at.entry(id).or_default().push(*place);
                }
            }
            for (id, places) in at {
                let seen = Seen::Story { code: s.code, places };
                let v = self.seen.entry(id).or_default();
                if !v.contains(&seen) {
                    v.push(seen);
                }
            }
        }
        let lists = piney_battle::entry::EnemyLists::of(v);
        for server in Server::ALL {
            for (ty, element) in crate::Element::ALL.into_iter().enumerate() {
                let rows = lists.rows(server as i32, ty as i32).unwrap_or_default();
                for &id in rows {
                    let Ok(id) = u16::try_from(id) else { continue };
                    let seen = Seen::Fields { server, element };
                    let v = self.seen.entry(id).or_default();
                    if !v.contains(&seen) {
                        v.push(seen);
                    }
                }
            }
        }
    }

    fn source(&mut self, id: Option<ItemId>, s: Source) {
        if let Some(id) = id {
            let v = self.sources.entry(id).or_default();
            if !v.contains(&s) {
                v.push(s);
            }
        }
    }

    fn use_(&mut self, id: Option<ItemId>, u: Use) {
        if let Some(id) = id {
            let v = self.uses.entry(id).or_default();
            if !v.contains(&u) {
                v.push(u);
            }
        }
    }

    /// `BuyMenu`'s stock: by `game.server`, each town's own (`@1489`).
    fn shops(&mut self, volume: Volume, f: &FieldUi) {
        let end = piney_battle::item::stock_end(volume);
        for (shop, lists) in [(Shop::Item, f.item_shop), (Shop::Weapon, f.equip_shop), (Shop::Magic, f.magic_shop)] {
            for (town, stock) in Town::ALL.into_iter().zip(lists) {
                for &code in stock.iter().take_while(|&&c| !end(c)) {
                    self.source(ItemId::of_code(code), Source::Shop { shop, town });
                }
            }
        }
    }

    /// The areas' lists: index `server * 6 + element`, or `server`.
    fn area_lists(&mut self, f: &FieldUi) {
        let lists = [
            f.item_box_list,
            f.danger_item_box_list,
            f.suka_item_box_list,
            f.area_item_list,
            f.idol_item_list,
            f.idol_sub_item_list,
        ];
        for (list, table) in AreaList::ALL.into_iter().zip(lists) {
            for (i, codes) in table.iter().enumerate() {
                let (server, element) = match list.by_element() {
                    true => (i / 6, Some((i % 6) as u8)),
                    false => (i, None),
                };
                let Some(server) = Server::from_index(server as i32) else { continue };
                let mut at: HashMap<i32, (u8, u8)> = HashMap::new();
                for (p, &code) in codes.iter().enumerate() {
                    let p = p as u8;
                    at.entry(code).and_modify(|r| r.1 = p).or_insert((p, p));
                }
                let mut found: Vec<_> = at.into_iter().collect();
                found.sort_by_key(|&(_, r)| r);
                for (code, positions) in found {
                    self.source(ItemId::of_code(code), Source::AreaList { list, server, element, positions });
                }
            }
        }
    }

    /// The wanted gifts (`piney_battle::item::gift_wanted`): Infection's
    /// one written in its code; from Mutation on `gift_wants`' entries,
    /// but a row of blank entries (members 18-20 on Mutation and Outbreak)
    /// is [`blank_gift_row`]'s, worded on the member.
    fn gifts(&mut self, volume: Volume, f: &FieldUi) {
        use piney_battle::item::{GiftRule, INF_GIFT_WANTED};
        match GiftRule::of(volume) {
            GiftRule::Price => {
                let (sid, cat, id) = INF_GIFT_WANTED;
                self.use_(ItemId::of_code(cat << 16 | id), Use::Gift { member: sid as u16 });
            }
            GiftRule::Weighed => {
                for (m, wants) in f.gift_wants.iter().enumerate().filter(|(m, _)| !blank_gift_row(f, m + 1)) {
                    for w in wants {
                        self.use_(ItemId::of_list(w), Use::Gift { member: m as u16 + 1 });
                    }
                }
            }
        }
    }

    /// The trade lists a new game copies (`InitTradeItem`), and the
    /// trading PCs': trade k of PC j is offered while PC j's first trade
    /// names an item (the loop sets `tpcTradeListSW[j][k]` from trade 0).
    fn trades(&mut self, volume: Volume, n: &NewGame, pcs: &HashMap<u16, Text>) {
        for (m, list) in n.spc_trade.iter().enumerate() {
            for t in list.iter() {
                self.source(held(&t.lst), Source::Trade { trader: Trader::Member(m as u16 + 1) });
            }
        }
        // Only those with a Trade to choose (`trades::place`).
        for id in npc_ids().filter(|&id| pcs.contains_key(&id) && crate::trades::place(volume, id).is_some()) {
            let row = usize::try_from(piney_battle::item::npc_trade_row(volume, i32::from(id))).ok();
            for t in row.and_then(|r| n.npc_trade.get(r)).into_iter().flat_map(|l| l.iter()) {
                self.source(held(&t.lst), Source::Trade { trader: Trader::Pc(id) });
            }
        }
        for (j, trades) in n.tpc_trade.iter().enumerate().take(crate::trades::TRADING_PCS.len()) {
            if trades[0][0].category < 0 {
                continue;
            }
            let pc = 66 + j as u16;
            for t in trades {
                let wants: Vec<(ItemId, i8)> = t[1..].iter().filter_map(|l| held(l).map(|id| (id, l.num))).collect();
                let Some(gives) = held(&t[0]) else { continue };
                for &(w, count) in &wants {
                    self.use_(Some(w), Use::TownTrade { pc, gives, count });
                }
                self.source(Some(gives), Source::TownTrade { pc, wants });
            }
        }
    }
}

/// Whether member `sid`'s row of `gift_wants` is all blank entries
/// (category 0, id 0: zero bytes in the executable). The game's check
/// compares category and id alone, so each still matches item 0 0.
pub fn blank_gift_row(f: &FieldUi, sid: usize) -> bool {
    sid.checked_sub(1).and_then(|r| f.gift_wants.get(r)).is_some_and(|w| w.iter().all(|e| e.category == 0 && e.id == 0))
}

/// The party members a new game stocks (`NewGame`'s loop, 1-17).
const MEMBERS_STOCKED: usize = 18;

/// A list entry that holds something: an item, and a count above 0 (the
/// tables fill their unused entries with 0 or -1).
fn held(l: &gt::ItemList) -> Option<ItemId> {
    ItemId::of_list(l).filter(|_| l.num > 0)
}

/// The PCs' ids `TradeMenu` reads `npcTradeList` for: from 30, but the
/// trading PCs' 66-79, to the sign PCs 180-183 (a row past the table
/// trades nothing, and only the ids a PC of `npcTbl` has are met).
pub(crate) fn npc_ids() -> impl Iterator<Item = u16> {
    (30..66).chain(80..160).chain(180..184)
}
