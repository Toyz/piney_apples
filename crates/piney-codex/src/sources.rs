//! Where an item comes from and what takes it, from the tables that name
//! items: the shops' stock, the areas' item lists, the time attack
//! idols, what a new game carries, the trade lists, the Flag Race's
//! prizes, the wanted gifts and the Grunties' food. Built once a volume
//! into an index by item.

use std::collections::HashMap;

use piney_battle::rules::exp::{self, AreaInfo};
use piney_data::tables::types as gt;
use piney_data::tables::{battle::Battle, fieldui::FieldUi, newgame::NewGame};
use piney_data::volume::Volume;
use piney_data::world::{Server, Town};

use crate::items::{Category, ItemId, Kind};
use crate::keywords::FieldKind;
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

/// An area's item list (`AreaItem`'s kinds, `piney_battle::rules::exp::AreaList`),
/// by server and the field's element or by server alone: a treasure box's
/// (`ItemBoxMenu`; the trapped list for a trapped box or one in eight), a
/// set-off trap box's (`TrapBoxMenu`), an item object's (`ItemObjMenu`), a
/// Gott statue's first item and its other two (`ItemIdolMenu`). Japan's
/// Vol. 1 has two: whatever is opened ([`AreaList::Opened`]) and a statue's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AreaList {
    Box,
    DangerBox,
    SukaBox,
    Area,
    Idol,
    IdolSub,
    Opened,
}

impl AreaList {
    /// The lists a volume's areas have.
    pub fn of(volume: Volume) -> &'static [AreaList] {
        use AreaList::*;
        if volume.first() { &[Opened, Idol] } else { &[Box, DangerBox, SukaBox, Area, Idol, IdolSub] }
    }

    /// Its rows in the disc's data.
    pub(crate) fn rows(self, f: &FieldUi) -> &'static [&'static [i32]] {
        match self {
            AreaList::Box => f.item_box_list,
            AreaList::DangerBox => f.danger_item_box_list,
            AreaList::SukaBox => f.suka_item_box_list,
            AreaList::Area | AreaList::Opened => f.area_item_list,
            AreaList::Idol => f.idol_item_list,
            AreaList::IdolSub => f.idol_sub_item_list,
        }
    }

    /// What it can give in an area: the entries a draw can fall on.
    pub(crate) fn draws(self, volume: Volume, f: &FieldUi, at: &AreaInfo, story: bool) -> Vec<ItemId> {
        let mut got: Vec<ItemId> = (0..5)
            .map(|roll| {
                let (row, n) = if volume.first() {
                    exp::first_area_entry(self == AreaList::Idol, story, at, roll)
                } else {
                    let (_, row, n) = exp::area_entry(volume, self.kind(), at, roll);
                    (row, n)
                };
                exp::list_entry(self.rows(f), row, n)
            })
            .filter_map(ItemId::of_code)
            .collect();
        got.sort();
        got.dedup();
        got
    }

    pub fn name(self) -> &'static str {
        match self {
            AreaList::Box => "treasure box",
            AreaList::DangerBox => "trapped treasure box",
            AreaList::SukaBox => "set-off trap box",
            AreaList::Area => "item on the ground",
            AreaList::Idol => "Gott statue",
            AreaList::IdolSub => "Gott statue's second and third",
            AreaList::Opened => "treasure box or breakable",
        }
    }

    /// `AreaItem`'s `kind` for it (`piney_battle::rules::exp::AreaList`).
    pub fn kind(self) -> i32 {
        self as i32
    }

    /// Its rows a server: an element's fields each, or one for them all.
    /// The seventh of [`AreaList::Opened`] is the story areas', which are
    /// listed by their places.
    fn a_server(self) -> usize {
        match self {
            AreaList::SukaBox | AreaList::IdolSub => 1,
            AreaList::Opened => 7,
            _ => 6,
        }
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

/// How a Flag Race ends for its prize: the rank its time took (1-3), 4
/// for one within a second of the third, else 0 (`enter_time`). Once a
/// town has given a rank's prize three times it gives another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RaceResult {
    Ranked { rank: u8, gone: bool },
    Close,
    Unranked,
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
    /// An event gives it (`item_add`, `item_add_menu`) to Kite (0) or a
    /// member, where its block plays.
    Event { event: u16, to: u16, count: i16, spot: Option<crate::story::Spot> },
    /// The Spring of Myst gives it back for `thrown`, moved `step` along
    /// the ladder by the lake's kind (Neither answered).
    Spring { thrown: ItemId, step: i8 },
    /// The Spring of Myst gives it as an axe: the answer that names it, or
    /// with the other axe for a piece it does not know.
    SpringAxe,
    /// A Grunty food lying in the fields of a kind (`WORLD::SetFood`).
    FieldFood { kind: FieldKind },
    /// A Grunty food in a box's place (`SetItemBox`), `odds` in 100, in the
    /// dungeons under fields of a kind.
    DungeonFood { under: FieldKind, odds: u8 },
    /// The same in a lake, its food for the egg too.
    LakeFood { odds: u8 },
    /// A town's Flag Race gives it (menu 88, from Mutation on).
    Race { town: Town, result: RaceResult },
    /// A breeder's gift for a Grunty grown into a kind its town has not,
    /// while Kite has none (`BreederMenu`).
    Breeder,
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
    /// An event's `entry` of enemies of its row (types 5, 6).
    Event { event: u16, spot: Option<crate::story::Spot> },
    /// A boss fight an event starts (`entry` type 7) reads its row.
    Boss { event: u16, spot: Option<crate::story::Spot> },
    /// What a Data Drain leaves of this enemy (`ccGetDrainId`).
    Drained { from: u16 },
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
        ix.area_lists(volume, f);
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
        ix.source(Some(ItemId { category: Category::Item(Kind::Key), id: GRUNTY_FLUTE }), Source::Breeder);
        ix.races(volume);
        ix
    }

    /// The Flag Race's prizes (`race::prizes` by server 1-4 and result).
    fn races(&mut self, volume: Volume) {
        if !volume.after_inf() {
            return;
        }
        let t = piney_data::tables::race::of(volume);
        for (gone, table) in [(false, t.prizes), (true, t.prizes_gone)] {
            for (town, row) in Town::ALL.into_iter().skip(1).zip(table) {
                for (k, p) in row.iter().enumerate() {
                    let result = match k {
                        1..=3 => RaceResult::Ranked { rank: k as u8, gone },
                        4 => RaceResult::Close,
                        _ => RaceResult::Unranked,
                    };
                    // Only a rank's prize runs out.
                    if gone && !matches!(result, RaceResult::Ranked { .. }) {
                        continue;
                    }
                    self.source(
                        ItemId::of_code(i32::from(p.cat) << 16 | i32::from(p.id)),
                        Source::Race { town, result },
                    );
                }
            }
        }
    }

    /// The Grunty foods of the fields and the dungeons (`set_item_box`: of
    /// 100, a box place's 10 the Golden Egg and 20 the dungeon's food, a
    /// lake's 30 its food).
    pub(crate) fn foods(&mut self, k: &crate::keywords::Keywords) {
        for kind in FieldKind::ALL {
            self.source(kind.food(), Source::FieldFood { kind });
            self.source(Some(k.dungeon_food(kind)), Source::DungeonFood { under: kind, odds: 20 });
            self.source(Some(ItemId::of_food(GOLDEN_EGG)), Source::DungeonFood { under: kind, odds: 10 });
        }
        self.source(Some(crate::keywords::lake_food()), Source::LakeFood { odds: 30 });
    }

    /// The items the volume's events give.
    pub(crate) fn story(&mut self, s: &crate::story::Story) {
        for g in &s.given {
            self.source(Some(g.item), Source::Event { event: g.event, to: g.to, count: g.count, spot: g.spot });
        }
    }

    /// What the Spring of Myst gives back for each piece of each ladder it
    /// can know, by every server, level half and kind of lake; and the
    /// axes. A piece given back as itself (held at row 0) is no source.
    pub(crate) fn spring(&mut self, f: &FieldUi, open: &[Server]) {
        use crate::spring::{LAKES, Level, answer};
        use piney_battle::rules::spring::Answer;
        for (cat, ladder) in f.fe_tbl.iter().enumerate() {
            let most = open
                .iter()
                .flat_map(|&s| Level::ALL.map(|l| (s, l)))
                .filter_map(|(s, l)| Some(crate::spring::limit(f, s, l, Category::from_number(cat as i32)?)))
                .max()
                .unwrap_or(0);
            for &id in ladder.iter().take(most) {
                let Some(thrown) = ItemId::of_code(((cat as i32) << 16) | i32::from(id)) else { continue };
                for (server, level, bg) in
                    open.iter().flat_map(|&s| Level::ALL.into_iter().flat_map(move |l| LAKES.map(|b| (s, l, b))))
                {
                    if let Answer::Moved { item, step, .. } = answer(f, server, level, bg, thrown) {
                        let given = ItemId::of_code(item).filter(|&g| g != thrown);
                        self.source(given, Source::Spring { thrown, step: step as i8 });
                    }
                }
            }
        }
        for axe in crate::spring::axes() {
            self.source(Some(axe), Source::SpringAxe);
        }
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

    /// Where each enemy appears (the story areas' places, the open
    /// servers' lists by element, the events' entries and boss fights,
    /// what a drain leaves), then the Data Drain items of those a player
    /// can drain: met, with a protect gauge that fills ([`can_drain`]).
    pub(crate) fn enemies(
        &mut self,
        v: Volume,
        foes: &[crate::enemies::Enemy],
        k: &crate::keywords::Keywords,
        story: &crate::story::Story,
        open: &[Server],
    ) {
        self.places(v, k, open);
        let bosses = foes.iter().position(|e| e.boss).unwrap_or(foes.len());
        for f in &story.fought {
            let (rows, seen): (Vec<usize>, Seen) = match f.foe {
                crate::story::Foe::Enemy(row) => (vec![usize::from(row)], Seen::Event { event: f.event, spot: f.spot }),
                crate::story::Foe::Boss(code) => {
                    let rows = piney_battle::boss::fight_rows(code).iter().map(|&r| bosses + r).collect();
                    (rows, Seen::Boss { event: f.event, spot: f.spot })
                }
            };
            for row in rows.into_iter().filter(|&r| r < foes.len()) {
                self.saw(row as u16, seen.clone());
            }
        }
        let drained: Vec<(u16, u16)> = foes
            .iter()
            .filter(|e| self.seen.contains_key(&e.index))
            .filter_map(|e| Some((e.drained?, e.index)))
            .collect();
        for (to, from) in drained {
            self.saw(to, Seen::Drained { from });
        }
        let drains: Vec<(ItemId, Source)> = foes
            .iter()
            .filter(|e| self.seen.contains_key(&e.index) && can_drain(e))
            .flat_map(|e| e.drains.iter().map(|&(odds, id)| (id, Source::Drain { enemy: e.index, odds })))
            .collect();
        for (id, s) in drains {
            self.source(Some(id), s);
        }
    }

    fn saw(&mut self, id: u16, seen: Seen) {
        let v = self.seen.entry(id).or_default();
        if !v.contains(&seen) {
            v.push(seen);
        }
    }

    /// The story areas' places and the open servers' lists by element.
    fn places(&mut self, v: Volume, k: &crate::keywords::Keywords, open: &[Server]) {
        for s in &k.stories {
            let Some(area) = k.story_area(s.code) else { continue };
            let mut at: std::collections::BTreeMap<u16, Vec<crate::keywords::Place>> = Default::default();
            for (place, ids) in &area.enemies {
                for &id in ids {
                    at.entry(id).or_default().push(*place);
                }
            }
            for (id, places) in at {
                self.saw(id, Seen::Story { code: s.code, places });
            }
        }
        let lists = piney_battle::enemy::entry::EnemyLists::of(v);
        for &server in open {
            for (ty, element) in crate::Element::ALL.into_iter().enumerate() {
                let rows = lists.rows(server as i32, ty as i32).unwrap_or_default();
                for &id in rows {
                    let Ok(id) = u16::try_from(id) else { continue };
                    self.saw(id, Seen::Fields { server, element });
                }
            }
        }
    }

    /// Drop what only a server the gate never opens has: its town's shops
    /// and its area lists.
    pub(crate) fn keep_open(&mut self, open: &[Server]) {
        let town_open = |t: Town| Server::from_index(t as i32).is_some_and(|s| open.contains(&s));
        for v in self.sources.values_mut() {
            v.retain(|s| match s {
                Source::Shop { town, .. } | Source::Race { town, .. } => town_open(*town),
                Source::AreaList { server, .. } => open.contains(server),
                _ => true,
            });
        }
        self.sources.retain(|_, v| !v.is_empty());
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
        let end = piney_battle::rules::item::stock_end(volume);
        for (shop, lists) in [(Shop::Item, f.item_shop), (Shop::Weapon, f.equip_shop), (Shop::Magic, f.magic_shop)] {
            for (town, stock) in Town::ALL.into_iter().zip(lists) {
                for &code in stock.iter().take_while(|&&c| !end(c)) {
                    self.source(ItemId::of_code(code), Source::Shop { shop, town });
                }
            }
        }
    }

    /// The areas' lists, by server and most by element.
    fn area_lists(&mut self, volume: Volume, f: &FieldUi) {
        for &list in AreaList::of(volume) {
            for (i, codes) in list.rows(f).iter().enumerate() {
                let (server, element) = match list.a_server() {
                    1 => (i, None),
                    n if i % n < 6 => (i / n, Some((i % n) as u8)),
                    _ => continue,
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

    /// The wanted gifts (`piney_battle::rules::item::gift_wanted`): Infection's
    /// one written in its code; from Mutation on `gift_wants`' entries,
    /// but a row of blank entries (members 18-20 on Mutation and Outbreak)
    /// is [`blank_gift_row`]'s, worded on the member.
    fn gifts(&mut self, volume: Volume, f: &FieldUi) {
        use piney_battle::rules::item::{GiftRule, INF_GIFT_WANTED};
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
            let row = usize::try_from(piney_battle::rules::item::npc_trade_row(volume, i32::from(id))).ok();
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

/// The breeder's gift (`breeder::PG_GIFT`), a key item.
const GRUNTY_FLUTE: u16 = 49;
/// The Golden Egg's gimmick row, any dungeon's but a lake's.
pub(crate) const GOLDEN_EGG: i32 = 22;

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

/// Whether a Data Drain can take an enemy: its protect gauge fills (a row
/// with `maxPP` below 0 has none) and it is not the first of its race,
/// whose never does (`ccCheckDrainEnemy`).
pub fn can_drain(e: &crate::enemies::Enemy) -> bool {
    e.protect.is_some() && !e.drained_form
}
