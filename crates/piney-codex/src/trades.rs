//! The town PCs' trades (`TradeMenu`): each walking PC's list
//! (`npcTradeList`) and the rates it weighs an offer by
//! (`npcTradeRateTbl`), each trading PC's three swaps (`tpcTradeList`),
//! the grown Grunties' lists, where each stands, and the piece of
//! equipment a town may add to a walking PC's list on arrival
//! (`SetTradeItemTown`, `piney_battle::rules::restock`).

use piney_data::tables::types as gt;
use piney_data::tables::{fieldui::FieldUi, newgame::NewGame};
use piney_data::volume::Volume;
use piney_data::world::{EXTRA_WALKER_EVENTS, Server, Town, WALKING_PCS, grown_grunty};

use crate::items::{Category, ItemId};
use crate::text::Text;

/// What kind of PC trades.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A walking PC: a list, an offer weighed by its rates.
    Walking,
    /// A trading PC (66-79): three swaps, each once.
    Trading,
    /// A grown Grunty (`OtonainuMenu`'s Trade): a list, as a walking PC's.
    Grunty,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Walking => "Walking PC",
            Kind::Trading => "Trading PC",
            Kind::Grunty => "Grunty",
        }
    }
}

/// Where it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Where {
    /// Drawn at random among a root town's walking PCs on each visit
    /// (`ccRegisterRandomNpc`): one of the fifty, or from Mutation on one
    /// of the rows past them once its event is done.
    Walks { after: Option<usize> },
    /// The Grunty pens of these towns, once a Grunty raised there has
    /// grown into it (`ccSetChibiGuso`).
    Pens(Vec<Town>),
}

/// An entry of a walking PC's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub item: ItemId,
    pub count: i8,
    /// `sw`: put back on each arrival in a town once traded
    /// (`SetTradeItemTown`), else traded once.
    pub restocks: bool,
}

/// A trading PC's swap: what it gives, for what.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Swap {
    pub gives: ItemId,
    pub count: i8,
    pub wants: Vec<(ItemId, i8)>,
}

/// What a PC trades.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trades {
    /// A list taken from by an offer worth as much: `rates` its
    /// `npcTradeRateTbl` row, in tenths
    /// (`piney_battle::rules::item::trade_rate_slot`'s order).
    List { offers: Vec<Offer>, rates: [i16; 14] },
    /// Three swaps, each once; `open` while `tpcTradeListSW` is set,
    /// which a new game sets for all three when the first gives an item.
    Swaps { swaps: Vec<Swap>, open: bool },
}

/// A PC that trades.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trader {
    /// Its `npcTbl` id.
    pub id: u16,
    pub name: Text,
    pub kind: Kind,
    pub place: Where,
    pub trades: Trades,
    /// Its `npcTradeList` row (`npc_trade_row`), for a list.
    pub row: Option<usize>,
}

/// A category's ladder (`feTbl[cat]`) the town's pick reads, with each
/// server's last row it can give (`town_pick_limit`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ladder {
    pub category: Category,
    pub items: Vec<ItemId>,
    pub last: [usize; 5],
}

/// The trading PCs `TradeMenu` reads `tpcTradeList` for (66-79).
pub const TRADING_PCS: std::ops::Range<u16> = 66..80;

/// A list entry that holds something (`held` in the index's terms).
fn held(l: &gt::ItemList) -> Option<(ItemId, i8)> {
    ItemId::of_list(l).filter(|_| l.num > 0).map(|i| (i, l.num))
}

/// What kind PC `id` is and where it stands, None where it has no Trade:
/// `PcMenu` shows Trade to the walking and trading PCs
/// (`piney_battle::rules::item::pc_trades`), `OtonainuMenu` to a grown Grunty.
pub(crate) fn place(volume: Volume, id: u16) -> Option<(Kind, Where)> {
    let id = i32::from(id);
    let extra = piney_data::tables::world::of(volume).walk_extra_rows;
    let after = extra.iter().zip(EXTRA_WALKER_EVENTS).find(|&(&r, _)| r == id).map(|(_, n)| n);
    let towns: Vec<Town> =
        (1..=4).filter(|&t| (0..3).any(|k| grown_grunty(k, t) == Some(id))).filter_map(Town::from_index).collect();
    let trading = TRADING_PCS.contains(&(id as u16));
    match (piney_battle::rules::item::pc_trades(volume, id), WALKING_PCS.contains(&id)) {
        (true, true) => Some((if trading { Kind::Trading } else { Kind::Walking }, Where::Walks { after: None })),
        (true, false) => Some((Kind::Walking, Where::Walks { after })),
        (false, _) if !towns.is_empty() => Some((Kind::Grunty, Where::Pens(towns))),
        (false, _) => None,
    }
}

/// The PCs with something to trade, by id: the walking PCs and Grunties
/// whose `npcTradeList` row holds an item, the trading PCs whose first
/// swap gives one. `named` tells which ids `npcTbl` has.
pub(crate) fn traders(volume: Volume, n: &NewGame, f: &FieldUi, named: impl Fn(u16) -> Option<Text>) -> Vec<Trader> {
    let mut out = Vec::new();
    for id in crate::sources::npc_ids() {
        let Some(name) = named(id) else { continue };
        let row = usize::try_from(piney_battle::rules::item::npc_trade_row(volume, i32::from(id))).ok();
        let Some(list) = row.and_then(|r| n.npc_trade.get(r)) else { continue };
        let offers: Vec<Offer> = list
            .iter()
            .filter_map(|t| held(&t.lst).map(|(item, count)| Offer { item, count, restocks: t.sw != 0 }))
            .collect();
        if offers.is_empty() {
            continue;
        }
        let rates = row.and_then(|r| f.npc_trade_rate.get(r)).copied().unwrap_or([10; 14]);
        let Some((kind, place)) = place(volume, id) else { continue };
        out.push(Trader { id, name, kind, place, trades: Trades::List { offers, rates }, row });
    }
    for id in TRADING_PCS {
        let Some(t) = n.tpc_trade.get(usize::from(id - TRADING_PCS.start)) else { continue };
        let swaps: Vec<Swap> = t
            .iter()
            .filter_map(|s| {
                let (gives, count) = held(&s[0])?;
                Some(Swap { gives, count, wants: s[1..].iter().filter_map(held).collect() })
            })
            .collect();
        let Some(name) = named(id).filter(|_| !swaps.is_empty()) else { continue };
        let open = t[0][0].category >= 0;
        let Some((kind, place)) = place(volume, id) else { continue };
        out.push(Trader { id, name, kind, place, trades: Trades::Swaps { swaps, open }, row: None });
    }
    out.sort_by_key(|t| t.id);
    out
}

/// The ten categories' ladders the town's pick reads.
pub(crate) fn ladders(volume: Volume, f: &FieldUi) -> Vec<Ladder> {
    (0..10)
        .filter_map(|cat| {
            let category = Category::from_number(cat)?;
            let last = Server::ALL.map(|s| {
                usize::try_from(piney_battle::rules::restock::town_pick_limit(volume, s as i32, cat)).unwrap_or(0)
            });
            let rows = f.fe_tbl.get(cat as usize)?;
            let end = last.iter().max().map_or(0, |&m| m + 1).min(rows.len());
            let items = rows[..end].iter().map(|&id| ItemId { category, id: u16::try_from(id).unwrap_or(0) }).collect();
            Some(Ladder { category, items, last })
        })
        .collect()
}
