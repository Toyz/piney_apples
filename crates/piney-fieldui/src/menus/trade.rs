//! Trading with a PC (or a party member): `TradeMenu` (gcmn 0x0054e720,
//! menu 48: what the trader offers), `TradeSubMenu` (0x0054f4b0, 49: what
//! Kite gives for it) and `TradeMenuDisp` (0x00551570), the page both
//! draw; each page builds its lists again every frame. A party member is
//! handed what it traded for by `ccMenuCtrl::AddSpcItem`
//! ([`crate::menus::talk::add_spc_item`], which Gift shares). The lists,
//! steps and the trade's worth (`ccGetItemTradeRate`) are in
//! docs/engine/field-ui.md (Trade).

use piney_battle::rules::item as bitem;
use piney_data::save::by_id;
use piney_data::volume::Region;
use piney_desktop::draw::kanji::written::own_line;
use piney_desktop::eef::{add, from_int, sub};
use piney_rules::hook::Carried;
use piney_rules::menu::{Menu, Page, Swap};

use crate::Request;
use crate::ctrl::{Cont, Ctx, Flow, MenuCtrl, SE_BACK, SE_OK};
use crate::items::{self, Item};
use crate::menus::about;
use crate::menus::merchant::{TPC_TRADE_LIST_SW, add_trade_count};
use crate::menus::system::{extract_menu, push_msg_requests};
use crate::menus::talk::{Added, SpcGift, SpcItem, add_spc_item, add_spc_item_after, tell_done};
use crate::menus::under;
use crate::names::Names;
use crate::room::{self, Room};
use crate::spr::{Grid, Spr, font_type, make_num, set_clm, slot_rows};
use crate::talk::{self, MenuTail, Then};
use crate::window::{SelectBox, disp_square, disp_square_sb, disp_target, set_type};
use piney_desktop::draw::kanji::slots::push_slot;

/// `TradeMenu`'s number.
pub const TRADE: i16 = 48;
/// `presentMenuHelp`'s lines of a member's use of what it got.
const EQUIPPED: u32 = 4;
const USED: u32 = 5;
/// The save's lists: `spcTradeList[17][16]` (+0xe3c), `npcTradeList[48][16]`
/// (+0x127c), 64 bytes a row.
pub const SPC_TRADE_LIST: i64 = 0x0e3c;
pub const NPC_TRADE_LIST: i64 = 0x127c;
/// `ccSpcParam.friendship` (+0xda), which a member's rates add to.
pub const SPC_FRIENDSHIP: usize = 0xda;
/// The sounds: the trade made, a book read.
pub const SE_TRADE: i32 = 74;
pub const SE_BOOK: i32 = 92;

/// The pages' texts, read from the executable once.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Texts {
    /// `tradeMenuHelp[7]`: the pages' help, questions and refusals, three
    /// lines each (`ccKanjiStrSeparate` 0-2).
    pub help: Vec<[Vec<u8>; 3]>,
    /// `tradeMenuStr`: the gauge's glyphs, then "Approve".
    pub menu_str: Vec<u8>,
    /// `getItemMenuStr`'s first line, "You now have ".
    pub get_item: Vec<u8>,
}

impl Texts {
    /// The volume's (`piney_data::tables::fieldui`).
    pub fn of(volume: piney_data::volume::Volume) -> Texts {
        use crate::tables::piece;
        use piney_data::tables::sjis::encode;
        let f = piney_data::tables::fieldui::of(volume);
        Texts {
            help: f.trade_help.iter().map(|l| [piece(l, 0), piece(l, 1), piece(l, 2)]).collect(),
            menu_str: encode(f.trade_menu_str),
            get_item: piece(f.get_item_str, 0),
        }
    }
}

/// What the pages do after a breath.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Tail {
    /// `proccess 100` after its breath: the flips back on, back to the
    /// list (49: its prev made 48's first).
    Leave { sub: bool },
    /// `AddSpcItem` after its equipment thread's breath, then the page.
    Spc { gift: SpcGift, then: SpcThen },
}

/// Where TradeSubMenu goes on after an `AddSpcItem` that breathed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SpcThen {
    /// `proccess 15`'s item `k` (12's on Japan's Vol. 1).
    Equip(usize),
    /// `proccess 19`'s loop (14's), after item `k`.
    Rest(usize),
}

impl MenuTail for Tail {
    /// The pages' tails.
    fn run(self, m: &mut MenuCtrl, x: &mut Ctx) -> Option<Cont> {
        match self {
            Tail::Leave { sub } => {
                m.still = 0;
                x.req.push(Request::Still(false));
                back(m, sub);
                None
            }
            Tail::Spc { gift, then } => {
                let tr = trader(m, x).unwrap_or_default();
                let r = add_spc_item_after(x, gift);
                match then {
                    SpcThen::Equip(k) => {
                        equipped(m, x, &tr, k, r);
                        None
                    }
                    SpcThen::Rest(k) => talk::then(rest(m, x, &tr, k + 1)),
                }
            }
        }
    }
}

/// Where a trader's offers are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Offers {
    /// 16 entries at a save offset (`spcTradeList`, `npcTradeList`).
    Save(i64),
    /// A trading PC's three trades: its row of `tpcTradeList`.
    Tpc(usize),
    /// Not the game's: a rule's own trades, what each gives and the three it
    /// wants.
    Own(Vec<[Item; 4]>),
    /// A character of neither kind: the game reads the list from a stale
    /// register; the port offers nothing.
    #[default]
    None,
}

/// `cmndTargetPrev` as the pages read it.
#[derive(Clone, Debug, Default)]
struct Trader {
    handle: u32,
    types: u32,
    id: i32,
    name: Vec<u8>,
    offers: Offers,
}

impl Trader {
    fn trading(&self) -> bool {
        matches!(self.offers, Offers::Tpc(_) | Offers::Own(_))
    }

    fn own(&self) -> bool {
        matches!(self.offers, Offers::Own(_))
    }

    /// A rule's, whose menu the page is up for.
    fn of_rule(m: &MenuCtrl, x: &Ctx, menu: &Menu) -> Trader {
        let swaps = if let Page::Trade(swaps) = &menu.page { &swaps[..] } else { &[] };
        let name = if menu.speech.speaker.is_empty() {
            talk::prev_base(m, x).map(|b| b.name).unwrap_or_default()
        } else {
            own_line(x.texts.volume, &menu.speech.speaker)
        };
        let offers = Offers::Own(swaps.iter().map(|s| own_trade(x, s)).collect());
        Trader { name, offers, ..Trader::default() }
    }
}

/// A rule's trade as a trading PC's is written; none where the disc does not
/// have something of it, or it is a key item, which the pages leave out.
fn own_trade(x: &Ctx, swap: &Swap) -> [Item; 4] {
    let item = |c: &Carried| {
        x.texts.items.item(c.cat, c.id)?;
        let it = Item { id: c.id as i16, cat: c.cat as i8, num: c.count.clamp(1, 99) as i8 };
        listed(it).then_some(it)
    };
    let all: Option<Vec<Item>> = std::iter::once(&swap.gives).chain(&swap.wants).map(item).collect();
    let all = all.unwrap_or_default();
    std::array::from_fn(|k| all.get(k).copied().unwrap_or(Item::NONE))
}

/// The trader's row of `npcTradeList` and `npcTradeRateTbl`.
fn npc_row(x: &Ctx, id: i32) -> i32 {
    bitem::npc_trade_row(x.texts.volume, id)
}

/// Where a trader's list is in the save: Infection's at +0xe3c and
/// +0x127c by row, as its code reads them (a row past the table reads on);
/// from Mutation on `GetSpcTradeList` and `GetNpcTradeList` (MUT main
/// 0x0017aa20, 0x0017ab30), members 18-20 and rows 48-53 in the extension.
fn spc_list(x: &Ctx, id: i32) -> i64 {
    match (x.texts.volume.later(), usize::try_from(id - 1)) {
        (false, _) | (_, Err(_)) => SPC_TRADE_LIST + 64 * i64::from(id - 1),
        (_, Ok(i)) => by_id::spc_trade_list(i) as i64,
    }
}

fn npc_list(x: &Ctx, id: i32) -> i64 {
    let row = npc_row(x, id);
    match (x.texts.volume.later(), usize::try_from(row)) {
        (false, _) | (_, Err(_)) => NPC_TRADE_LIST + 64 * i64::from(row),
        (_, Ok(k)) => by_id::npc_trade_list(k) as i64,
    }
}

/// `cmndTargetPrev`, `None` when there is none.
fn trader(m: &MenuCtrl, x: &Ctx) -> Option<Trader> {
    if let Some(menu) = m.own_page(TRADE) {
        return Some(Trader::of_rule(m, x, menu));
    }
    let prev = x.target_prev.as_ref()?;
    let base = talk::prev_base(m, x).unwrap_or_default();
    let (types, id) = (base.types, i32::from(base.id));
    let offers = if types & 4 != 0 {
        Offers::Save(spc_list(x, id))
    } else if types & 0x0200_0018 != 0 {
        if (66..80).contains(&id) { Offers::Tpc((id - 66) as usize) } else { Offers::Save(npc_list(x, id)) }
    } else {
        Offers::None
    };
    Some(Trader { handle: prev.handle, types, id, name: base.name, offers })
}

/// A `ccItemList` in the save (`{-1, -1, 0}` outside it).
fn save_item_at(x: &Ctx, at: i64) -> Item {
    if at < 0 || at as usize + 4 > piney_data::save::FULL {
        return Item::NONE;
    }
    let (s, a) = (&x.save.save, at as usize);
    Item { id: s.i16(a), cat: s.u8(a + 2) as i8, num: s.u8(a + 3) as i8 }
}

/// Item `slot` of a trading PC's trade `k` (`tpcTradeList[row][k]`: what
/// it gives, then the three it wants); none past the table.
fn tpc_item(x: &Ctx, row: usize, k: i32, slot: i32) -> Item {
    let tpc = piney_data::tables::newgame::of(x.texts.volume).tpc_trade;
    let it =
        tpc.get(row).and_then(|t| t.get(usize::try_from(k).ok()?)).and_then(|t| t.get(usize::try_from(slot).ok()?));
    it.map_or(Item::NONE, |i| Item { id: i.id, cat: i.category, num: i.num })
}

/// The same of a rule's.
fn own_item(all: &[[Item; 4]], k: i32, slot: i32) -> Item {
    let at = |k: i32| usize::try_from(k).ok();
    at(k).and_then(|k| all.get(k)?.get(at(slot)?)).copied().unwrap_or(Item::NONE)
}

/// The trader's offer `k` (a trading PC's: what trade `k` gives).
fn offer(x: &Ctx, t: &Trader, k: i32) -> Item {
    match &t.offers {
        Offers::Save(at) => save_item_at(x, at + 4 * i64::from(k)),
        Offers::Tpc(row) => tpc_item(x, *row, k, 0),
        Offers::Own(all) => own_item(all, k, 0),
        Offers::None => Item::NONE,
    }
}

/// What a trading PC's trade `k` wants, `w` 0-2.
fn wanted(x: &Ctx, t: &Trader, k: i32, w: i32) -> Item {
    match &t.offers {
        Offers::Tpc(row) => tpc_item(x, *row, k, 1 + w),
        Offers::Own(all) => own_item(all, k, 1 + w),
        _ => Item::NONE,
    }
}

/// A slot the lists take: a category, not a key item, and a row.
fn listed(it: Item) -> bool {
    it.cat >= 0 && it.cat != 15 && it.id >= 0
}

/// `tpcTradeListSW[id - 66][k]`.
fn trade_open(x: &Ctx, id: i32, k: i32) -> bool {
    let at = TPC_TRADE_LIST_SW as i64 + i64::from((id - 66) * 3 + k);
    (0..piney_data::save::SIZE as i64).contains(&at) && x.save.save.u8(at as usize) != 0
}

/// The offers' list: their indices, -1 after, and how many.
fn offer_slots(x: &Ctx, t: &Trader) -> ([i16; 16], i32) {
    let mut out = [-1i16; 16];
    let mut n = 0usize;
    for k in 0..16 {
        let take = if let Offers::Tpc(_) = t.offers {
            k < 3 && listed(offer(x, t, k)) && trade_open(x, t.id, k)
        } else {
            listed(offer(x, t, k))
        };
        if take {
            out[n] = k as i16;
            n += 1;
        }
    }
    (out, n as i32)
}

/// The bag's list: its slots (key items left out), -1 after, and how many.
fn bag_slots(x: &Ctx) -> ([i16; 40], i32) {
    let mut out = [-1i16; 40];
    let mut n = 0usize;
    for k in 0..items::ITEMS {
        if listed(items::save_item(x.save, 0, k)) {
            out[n] = k as i16;
            n += 1;
        }
    }
    (out, n as i32)
}

/// A list's entry `i` (-1 past the list, as its stack array is set).
fn slot_at<const N: usize>(l: &[i16; N], i: i32) -> i32 {
    usize::try_from(i).ok().and_then(|i| l.get(i)).map_or(-1, |&v| i32::from(v))
}

/// Kite's bag slot `k` (`itemList[0][k]`; -1 reads the word before).
fn bag_item(x: &Ctx, k: i32) -> Item {
    save_item_at(x, items::ITEM_LIST as i64 + 4 * i64::from(k))
}

/// `(category << 16) | id` with the row sign-extended, as the triangle
/// button's `itemNum` is made.
fn item_num(it: Item) -> i32 {
    (i32::from(it.cat) << 16) | i32::from(it.id)
}

/// `ccGetItemPrice(cat, id)` (main 0x00178eb0): equipment +0x40 (an
/// empty slot's the row before its table), items +0x0c; 0 past the
/// categories or a table's rows.
fn item_price(x: &Ctx, cat: i32, id: i32) -> i32 {
    match cat {
        0..=9 => x.texts.pers.equip_raw.price(cat, id),
        10..=15 => crate::menus::shop::price(x, cat, id & 0xffff),
        _ => 0,
    }
}

/// An equipment row's class (+0x38): which characters may wear it.
fn equip_class(x: &Ctx, cat: i32, id: i32) -> i32 {
    i32::from(x.texts.pers.equip_raw.level(cat, id))
}

/// `ccGetItemTradeRate(tbl, cat, id)` (main 0x00178fb0): the row's rate
/// for the item (0 past the table), 10 when it has none.
fn trade_rate(x: &Ctx, row: Option<&[i16; 14]>, code: i32) -> i32 {
    let (cat, id) = (code >> 16, code & 0xffff);
    let class = if (6..=9).contains(&cat) { equip_class(x, cat, id) } else { 0 };
    match bitem::trade_rate_slot(cat, class) {
        Some(k) => row.and_then(|r| r.get(k)).map_or(0, |&v| i32::from(v)),
        None => 10,
    }
}

/// Member `id`'s `ccSpcParam` at `field` (the target's `personality`,
/// MUT gcmn 0x0056ee74): `saveData.spcParam[id]`, from Mutation on 18-20
/// in the extension; `None` off the table.
fn spc_at(x: &Ctx, id: i32, field: usize) -> Option<usize> {
    let members = x.texts.volume.characters();
    usize::try_from(id).ok().filter(|&i| i < members).map(|i| by_id::spc_param(i) + field)
}

/// The worth of the trade: what the item is worth to the trader and what
/// each offered stack is, each times its rate (0x0054fdd4 - 0x005501ac).
fn values(x: &Ctx, t: &Trader, d: &[i32; 17], n: &[i32; 8]) -> (i32, [i32; 3]) {
    let price = |c: i32| item_price(x, c >> 16, c & 0xffff);
    let mut want = n[0].wrapping_mul(price(d[0]));
    let mut o = [0i32; 3];
    for k in 1..4 {
        if d[k] != d[0] {
            o[k - 1] = n[k].wrapping_mul(price(d[k]));
        }
    }
    if t.types & 4 != 0 && t.id == 1 {
        for k in 1..4 {
            if d[k] >> 16 == 14 && d[k] & 0xffff == 10 {
                o[k - 1] = n[k].wrapping_mul(50_000);
            }
        }
    }
    let mut r = [10i32; 4];
    if t.types & 4 != 0 {
        let rates = piney_data::tables::fieldui::of(x.texts.volume).spc_trade_rate;
        let row = usize::try_from(t.id - 1).ok().and_then(|i| rates.get(i));
        for k in 0..4 {
            r[k] = trade_rate(x, row, d[k]);
        }
        let f = spc_at(x, t.id, SPC_FRIENDSHIP).map_or(0, |a| i32::from(x.save.save.i16(a))) / 200;
        let b = if f < 6 { f } else { 5 };
        for v in r.iter_mut().skip(1) {
            *v += b;
        }
    } else if t.types & 0x0200_0018 != 0 {
        let rates = piney_data::tables::fieldui::of(x.texts.volume).npc_trade_rate;
        let row = usize::try_from(npc_row(x, t.id)).ok().and_then(|i| rates.get(i));
        for k in 0..4 {
            r[k] = trade_rate(x, row, d[k]);
        }
    }
    want = want.wrapping_mul(r[0]);
    for k in 0..3 {
        o[k] = o[k].wrapping_mul(r[k + 1]);
    }
    (want, o)
}

/// Whether a trading PC's trade `k` has all it wants offered, and how
/// many of the things it wants are (0x0054fc60 - 0x0054fd58).
fn wants_met(x: &Ctx, t: &Trader, k: i32, d: &[i32; 17], n: &[i32; 8]) -> (i32, i32) {
    let (mut all, mut met) = (0, 0);
    for w in 0..3 {
        let e = wanted(x, t, k, w);
        if e.cat < 0 || e.id < 0 || e.num <= 0 {
            all += 1;
            continue;
        }
        for j in 1..4 {
            if d[j] >> 16 == i32::from(e.cat) && d[j] & 0xffff == i32::from(e.id) && n[j] >= i32::from(e.num) {
                all += 1;
                met += 1;
                break;
            }
        }
    }
    (all, met)
}

/// `OpenInfo(l0, l1, l2, 0, -1, -1)`.
fn open_info(m: &mut MenuCtrl, x: &Ctx, lines: [Option<&[u8]>; 3]) {
    m.open_info(x, [lines[0], lines[1], lines[2], None]);
}

/// `ccMsg->Check(0)`.
fn check(m: &mut MenuCtrl, x: &mut Ctx) -> i32 {
    let mut req = Vec::new();
    let r = m.msg.check(x.pad.push.bits(), x.pad.repeat.bits(), x.save.ok(), &mut req);
    push_msg_requests(x, req);
    r
}

/// `tradeMenuHelp[k]` (empty lines past the table).
fn help(x: &Ctx, k: i32) -> [Vec<u8>; 3] {
    usize::try_from(k).ok().and_then(|k| x.texts.talk.trade.help.get(k)).cloned().unwrap_or_default()
}

/// A refusal's window: the dim in, the other tasks asleep, the help's
/// lines (0x0054f020 and its copies).
fn refusal(m: &mut MenuCtrl, x: &mut Ctx, lines: [Option<&[u8]>; 3]) {
    m.bg_status = 1;
    if m.still == 0 {
        talk::sleep_all(m, x);
    }
    open_info(m, x, lines);
    m.proccess += 1;
}

/// The refusal's window closed: out (proccess 100).
fn refusal_check(m: &mut MenuCtrl, x: &mut Ctx) {
    if check(m, x) != 0 {
        m.msg.close();
        m.proccess = 100;
    }
}

/// `proccess 1`: until the help is dismissed (the index 0), else six
/// frames on.
fn first_help(m: &mut MenuCtrl, x: &mut Ctx) {
    let i = m.cur();
    if m.lists[i].index == 0 {
        if check(m, x) == 0 {
            return;
        }
        m.msg.close();
        m.wait_count = 0;
        m.lists[i].index = 1;
    } else {
        m.wait_count = 6;
    }
    m.proccess += 1;
}

/// `proccess 100` (0x0054f3c8, 0x00551468): the window and dim out, the
/// target back, and (after a breath when the tasks slept) back to the list.
fn leave(m: &mut MenuCtrl, x: &mut Ctx, sub: bool) -> Flow {
    let i = m.cur();
    m.menu_status = 3;
    m.bg_status = 3;
    m.lists[i].index = 0;
    m.exception_disp = 0;
    if m.own_page(TRADE).is_none() {
        let prev = x.target_prev.clone();
        x.change_target(prev.as_ref());
    }
    if m.mode == 1 && m.still == 1 {
        x.req.push(Request::WakeAll);
        crate::disp::disp(m, x);
        return talk::breathed(talk::Tail::page(Tail::Leave { sub }));
    }
    back(m, sub);
    Flow::Done
}

/// Back to the list the page came from; 49 first takes 48's prev, so it
/// goes back to the PC's list.
fn back(m: &mut MenuCtrl, sub: bool) {
    let i = m.cur();
    if sub {
        let p = m.list_at(m.lists[i].prev);
        m.lists[i].prev = m.lists[p].prev;
    }
    let prev = m.lists[i].prev;
    m.back_to_prev(prev);
}

/// The pages' step with no `cmndTargetPrev`: out; Japan's Vols. 1 and 2
/// name a step `TradeMenu` does not have, and stay.
fn no_trader(x: &Ctx) -> i16 {
    if x.texts.volume.early() { 10 } else { 100 }
}

/// `TradeMenu` (gcmn 0x0054e720, menu 48).
pub fn trade_menu(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let i = m.cur();
    let (_, nb) = bag_slots(x);
    let t = trader(m, x);
    let (slots, nt) = t.as_ref().map_or(([-1; 16], 0), |t| offer_slots(x, t));
    if t.is_none() {
        m.proccess = no_trader(x);
    }
    let t = t.unwrap_or_default();
    match m.proccess {
        0 => {
            if !x.texts.volume.early() {
                m.talk.talk_trade_flag = 1;
            }
            m.lists[i].disp = 4;
            if nb == 0 {
                m.proccess = 20;
                return Flow::Done;
            }
            if nt == 0 {
                m.proccess = 30;
                return Flow::Done;
            }
            if m.lists[i].index == 0 {
                m.talk.temp = [0; 8];
                m.talk.drain_item[..4].fill(-1);
                let h = help(x, 0);
                open_info(m, x, [Some(&h[0]), Some(&h[1]), None]);
            }
            m.bg_status = 1;
            if m.still == 0 {
                talk::sleep_all(m, x);
            }
            m.lists[i].my = 0;
            m.lists[i].y = 0;
            m.exception_disp = 0;
            m.proccess += 1;
        }
        1 => first_help(m, x),
        2 => {
            let w = m.wait_count;
            m.wait_count += 1;
            if w >= 7 {
                m.lists[i].my = nt as i16;
                m.lists[i].y = nt.min(8) as i16;
                m.menu_status = 1;
                m.exception_disp = 1;
                m.cursor.init(false);
                m.cursor_pr.init(false);
                m.proccess += 1;
            }
        }
        3 => return offer_keys(m, x, &t, &slots),
        20 | 30 => {
            let h = help(x, 3);
            refusal(m, x, [Some(&h[0]), None, None]);
        }
        21 | 31 | 41 => refusal_check(m, x),
        40 => {
            let h = help(x, 4);
            refusal(m, x, [Some(&h[0]), Some(&h[1]), None]);
        }
        100 => return leave(m, x, false),
        _ => {}
    }
    Flow::Done
}

/// TradeMenu's `proccess 3` (0x0054ecc4).
fn offer_keys(m: &mut MenuCtrl, x: &mut Ctx, t: &Trader, slots: &[i16; 16]) -> Flow {
    let i = m.cur();
    m.lists[i].select = m.talk.temp[4] as i16;
    m.lists[i].dy = m.talk.temp[5] as i16;
    m.select_scr(0, 0, 0, x);
    m.talk.temp[4] = i32::from(m.lists[i].select);
    m.talk.temp[5] = i32::from(m.lists[i].dy);
    let it = offer(x, t, slot_at(slots, m.talk.temp[4]));
    if x.pad.push.bits() & 0x10 != 0 && (0..10).contains(&it.cat) {
        x.se(SE_OK);
        m.item_num = item_num(it);
        m.change_menu_to(64);
        return Flow::Done;
    }
    let key = x.pushed_key();
    if key == x.save.cancel() {
        m.init_cursors();
        m.proccess = 100;
    } else if key == x.save.ok() {
        m.init_cursors();
        m.talk.drain_item[0] = it.code();
        m.talk.temp[0] = i32::from(it.num);
        m.menu_status = 3;
        m.lists[i].index = 0;
        m.change_menu_to(49);
        // Japan's Vols. 1 and 2 still show the item's help on this frame.
        if !x.texts.volume.early() {
            return Flow::Done;
        }
    }
    if t.own() {
        own_help(m, x, t, slot_at(slots, m.talk.temp[4]))
    } else {
        under::item(m, x, it)
    }
    Flow::Done
}

/// What trade `k` of a rule's asks for, a line each under the item's name:
/// a trading PC has said it before, in Talk.
fn own_help(m: &mut MenuCtrl, x: &Ctx, t: &Trader, k: i32) {
    let it = offer(x, t, k);
    let wants: Vec<Vec<u8>> = (0..3)
        .map(|w| wanted(x, t, k, w))
        .filter(|&w| listed(w))
        .map(|w| {
            let mut s = x.texts.items.item_name(w.cat.into(), w.id.into());
            s.extend(own_line(x.texts.volume, &format!(" x{}", w.num)));
            s
        })
        .collect();
    if wants.is_empty() {
        return under::item(m, x, it);
    }
    m.pointed = super::quick::of_item(x, it);
    let name = x.texts.items.item_name(it.cat.into(), it.id.into());
    let names = x.save.names();
    m.msg.disp_msg(0x100, Some(&name), std::array::from_fn(|k| wants.get(k).map(Vec::as_slice)), &names);
}

/// `TradeSubMenu` (gcmn 0x0054f4b0, menu 49).
pub fn trade_sub_menu(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let i = m.cur();
    let (bag, nb) = bag_slots(x);
    let t = trader(m, x);
    let (slots, _) = t.as_ref().map_or(([-1; 16], 0), |t| offer_slots(x, t));
    if t.is_none() {
        m.proccess = no_trader(x);
    }
    let t = t.unwrap_or_default();
    match m.proccess {
        0 => {
            m.lists[i].disp = 4;
            if m.lists[i].index == 0 {
                let h = help(x, 1);
                let third = (!x.texts.volume.japan()).then_some(&h[2][..]);
                open_info(m, x, [Some(&h[0]), Some(&h[1]), third]);
            }
            m.lists[i].my = 0;
            m.lists[i].y = 0;
            m.exception_disp = 0;
            m.proccess += 1;
        }
        1 => first_help(m, x),
        2 => {
            let w = m.wait_count;
            m.wait_count += 1;
            if w >= 7 {
                m.lists[i].my = nb as i16;
                m.lists[i].y = nb.min(8) as i16;
                m.menu_status = 1;
                m.exception_disp = 2;
                m.init_cursors();
                m.proccess += 1;
            }
        }
        3 => return give_keys(m, x, &t, &bag, &slots),
        4 if m.menu_status == 0 => {
            m.exception_disp = 3;
            m.menu_status = 1;
            let l = &mut m.lists[i];
            l.disp = 11;
            l.x = 6;
            l.y = 2;
            l.select = 0;
            m.wait_count = 0;
            let d = x.texts.dialog_default.clone();
            extract_menu(m, d);
            m.init_cursors();
            let h = help(x, 2);
            open_info(m, x, [Some(&h[0]), None, None]);
            m.proccess += 1;
        }
        5 => {
            m.select(0, 0, false, x);
            let key = x.pushed_key();
            if key == x.save.cancel() {
                m.menu_status = 3;
                m.msg.close();
                m.init_cursors();
                m.proccess = 100;
            } else if key == x.save.ok() {
                m.msg.close();
                m.init_cursors();
                m.menu_status = 3;
                if m.lists[i].select == 1 {
                    m.proccess = 100;
                } else {
                    m.proccess += 1;
                }
            }
        }
        6 if m.menu_status == 0 => trade(m, x, &t, &slots),
        7 => {
            if check(m, x) == 0 {
                return Flow::Done;
            }
            m.msg.close();
            m.lists[i].index = 0;
            if t.types & 4 != 0 {
                m.bg_status = 1;
                m.wait_count = 0;
                m.proccess += 1;
            } else {
                return talk::close(m, x, Then::Nothing);
            }
        }
        10..=14 if x.texts.volume.first() => return hand_over_first(m, x, &t),
        8 | 12 | 17 => {
            let w = m.wait_count;
            m.wait_count += 1;
            if w >= 9 {
                m.proccess = if m.proccess == 17 { 15 } else { 10 };
            }
        }
        10 => books(m, x, &t),
        11 | 16 => {
            if check(m, x) != 0 {
                m.msg.close();
                m.wait_count = 0;
                m.proccess += 1;
            }
        }
        15 => return equipment(m, x, &t),
        19 => return rest(m, x, &t, 1),
        20 | 30 => {
            let h = help(x, 3);
            refusal(m, x, [Some(&h[0]), None, None]);
        }
        21 | 31 | 41 => refusal_check(m, x),
        40 => {
            let mut h = help(x, i32::from(m.wait_count));
            if m.wait_count == 5 {
                let most = room_after(x, &m.talk.drain_item, &m.talk.temp).most;
                h = h.map(|line| room::refusal(&line, most));
            }
            if h[2].first().copied().unwrap_or(0) != 0 {
                refusal(m, x, [Some(&h[0]), Some(&h[1]), Some(&h[2])]);
            } else {
                refusal(m, x, [Some(&h[0]), Some(&h[1]), None]);
            }
            m.wait_count = 0;
        }
        100 => return leave(m, x, true),
        _ => {}
    }
    Flow::Done
}

/// TradeSubMenu's `proccess 3` (0x0054f9f8).
fn give_keys(m: &mut MenuCtrl, x: &mut Ctx, t: &Trader, bag: &[i16; 40], slots: &[i16; 16]) -> Flow {
    let i = m.cur();
    m.lists[i].select = m.talk.temp[6] as i16;
    m.lists[i].dy = m.talk.temp[7] as i16;
    m.select_scr(0, 0, 0, x);
    m.talk.temp[6] = i32::from(m.lists[i].select);
    m.talk.temp[7] = i32::from(m.lists[i].dy);
    let it = bag_item(x, slot_at(bag, m.talk.temp[6]));
    let push = x.pad.push.bits();
    if push & 0x10 != 0 && (0..10).contains(&it.cat) {
        x.se(SE_OK);
        m.item_num = item_num(it);
        m.change_menu_to(64);
        return Flow::Done;
    }
    if x.texts.volume.early() {
        let key = x.pushed_key();
        if key == x.save.cancel() {
            m.init_cursors();
            if !take_back(m, it.code()) {
                m.proccess = 100;
            }
        } else if key == x.save.ok() {
            m.init_cursors();
            if balanced(m, x, t, slots) {
                m.menu_status = 3;
                m.proccess += 1;
                return Flow::Done;
            }
            offer_more(m, it);
        }
        under::item(m, x, it);
        return Flow::Done;
    }
    // The keys from the pad's repeat, OK over cancel.
    let (rep, cancel, ok) = (x.pad.repeat.bits(), x.save.cancel(), x.save.ok());
    let mut key = 0;
    if rep & cancel != 0 {
        key = cancel;
    }
    if rep & ok != 0 {
        key = ok;
    }
    if key == cancel {
        let took = take_back(m, it.code());
        if !took && push & cancel != 0 {
            m.proccess = 100;
        }
        if took || push & cancel != 0 {
            m.init_cursors();
            x.se(SE_BACK);
        }
    } else if key == ok {
        if balanced(m, x, t, slots) {
            if push & ok != 0 {
                m.init_cursors();
                x.se(SE_OK);
                m.menu_status = 3;
                m.proccess += 1;
                return Flow::Done;
            }
        } else if offer_more(m, it) {
            m.init_cursors();
            x.se(SE_OK);
        }
    }
    under::item(m, x, it);
    Flow::Done
}

/// Whether what is offered is enough for the trader.
fn balanced(m: &MenuCtrl, x: &Ctx, t: &Trader, slots: &[i16; 16]) -> bool {
    let (d, n) = (&m.talk.drain_item, &m.talk.temp);
    if t.trading() {
        return wants_met(x, t, slot_at(slots, n[4]), d, n).0 >= 3;
    }
    let (want, o) = values(x, t, d, n);
    o[2].wrapping_add(o[0].wrapping_add(o[1])) >= want
}

/// One fewer of an item offered, if it is.
fn take_back(m: &mut MenuCtrl, code: i32) -> bool {
    let (d, n) = (&mut m.talk.drain_item, &mut m.talk.temp);
    let Some(k) = (1..4).find(|&k| d[k] == code) else { return false };
    n[k] -= 1;
    if n[k] <= 0 {
        d[k] = -1;
        n[k] = 0;
    }
    true
}

/// One more of the bag's item in the offer (0x0055020c - 0x0055036c), if
/// it goes: its stack while below the count carried, else the first free
/// of three.
fn offer_more(m: &mut MenuCtrl, it: Item) -> bool {
    let code = it.code();
    let (d, n) = (&mut m.talk.drain_item, &mut m.talk.temp);
    let (d1, d2, d3) = (d[1], d[2], d[3]);
    if let Some(k) = [d1, d2, d3].iter().position(|&c| c == code).map(|k| k + 1) {
        let more = n[k] < i32::from(it.num);
        n[k] += i32::from(more);
        more
    } else if let Some(k) = [d1, d2, d3].iter().position(|&c| c == -1).map(|k| k + 1) {
        d[k] = code;
        n[k] = 1;
        true
    } else {
        false
    }
}

/// The room Kite has for what he is given once what he gives is gone.
fn room_after(x: &Ctx, d: &[i32], n: &[i32]) -> Room {
    let mut save = x.save.save.clone();
    for (&code, &count) in d.iter().zip(n).take(4).skip(1).filter(|&(&code, _)| code >= 0) {
        bitem::del_item(&mut save, 0, code >> 16, code & 0xffff, count);
    }
    x.save.rules.room_for(&save, 0, d[0] >> 16, d[0] & 0xffff)
}

/// TradeSubMenu's `proccess 6` (0x00550674): the trade.
fn trade(m: &mut MenuCtrl, x: &mut Ctx, t: &Trader, slots: &[i16; 16]) {
    let i = m.cur();
    let (d, n) = (m.talk.drain_item, m.talk.temp);
    let held = |x: &Ctx, c: i32| bitem::get_item_num(&x.save.save, 0, c >> 16, c & 0xffff);
    let (h0, h1, h2, h3) = (held(x, d[0]), held(x, d[1]), held(x, d[2]), held(x, d[3]));
    if h0.wrapping_add(n[0]) >= 100 || room_after(x, &d, &n).left < n[0] {
        m.lists[i].index = 0;
        m.wait_count = 5;
        m.proccess = 40;
        return;
    }
    // A full bag takes the item only onto its stack, or into a slot an
    // offered stack given whole leaves.
    let kept = |h: i32, k: usize| h == 0 || h - n[k] > 0;
    if bitem::get_item_slot(&x.save.save, 0) < 0 && h0 <= 0 && kept(h1, 1) && kept(h2, 2) && kept(h3, 3) {
        m.lists[i].index = 0;
        m.wait_count = 4;
        m.proccess = 40;
        return;
    }
    for k in 1..4 {
        if d[k] >= 0 {
            bitem::del_item(&mut x.save.save, 0, d[k] >> 16, d[k] & 0xffff, n[k]);
        }
    }
    let order = x.texts.talk.shop.order;
    bitem::add_item(&mut x.save.save, &order, 0, d[0] >> 16, d[0] & 0xffff, n[0]);
    crate::items::got(d[0] >> 16, d[0] & 0xffff, n[0], piney_events::Source::Trade);
    x.se(SE_TRADE);
    let k = slot_at(slots, n[4]);
    if !t.own() {
        add_trade_count(x, t.types, t.id);
        talk::affect(x, t.handle, 0);
    }
    // The trade off the trader's list.
    if t.own() {
        if let Some(Page::Trade(swaps)) = m.own_page(TRADE).map(|menu| &menu.page)
            && let Some(swap) = usize::try_from(k).ok().and_then(|k| swaps.get(k))
        {
            crate::menus::own::dealt(m, x, &swap.value);
        }
    } else if t.types & 4 != 0 {
        del_trade_list(x, spc_list(x, t.id) + 4 * i64::from(k));
    } else if t.types & 0x0200_0018 != 0 {
        if !t.trading() {
            del_trade_list(x, npc_list(x, t.id) + 4 * i64::from(k));
        } else {
            let at = TPC_TRADE_LIST_SW as i64 + i64::from((t.id - 66) * 3 + k);
            if (0..piney_data::save::SIZE as i64).contains(&at) {
                x.save.save.set_u8(at as usize, 0);
            }
        }
    }
    // "You now have #G<item>#W!"
    let name = x.texts.items.item_name(d[0] >> 16, d[0] & 0xffff);
    let s = about(x, &x.texts.talk.trade.get_item, &name, &x.texts.gi_bang);
    open_info(m, x, [Some(&s), None, None]);
    m.proccess += 1;
}

/// `ccSaveData::DelSpcTradeList` / `DelNpcTradeList` (main 0x00177f40,
/// 0x00177f70): the entry emptied (`{-1, -1, 0}`).
fn del_trade_list(x: &mut Ctx, at: i64) {
    if at < 0 || at as usize + 4 > piney_data::save::FULL {
        return;
    }
    let (s, a) = (&mut x.save.save, at as usize);
    s.set_u8(a + 2, 0xff);
    s.set_i16(a, -1);
    s.set_u8(a + 3, 0);
}

/// Item `k` of what was offered, for the member.
fn offered(m: &MenuCtrl, t: &Trader, k: usize) -> SpcItem {
    let c = m.talk.drain_item[k];
    SpcItem { member: t.handle, sid: t.id, cat: c >> 16, id: c & 0xffff, num: m.talk.temp[k] }
}

/// The first book offered, read by the member; false when there is none.
fn read_book(m: &mut MenuCtrl, x: &mut Ctx, t: &Trader) -> bool {
    let d = &m.talk.drain_item;
    let Some(k) = (1..4).find(|&k| d[k] >= 0 && d[k] >> 16 == 12) else { return false };
    let c = d[k];
    // Books go no further than their use (no breath).
    let item = offered(m, t, k);
    let _ = add_spc_item(m, x, item, true);
    tell_done(m, x, &t.name, USED, c);
    x.se(SE_BOOK);
    m.talk.drain_item[k] = -1;
    true
}

/// `proccess 10` (0x00550b2c): the books, one at a time.
fn books(m: &mut MenuCtrl, x: &mut Ctx, t: &Trader) {
    m.proccess = if read_book(m, x, t) { 11 } else { 15 };
}

/// What a member does with its goods on Japan's Vol. 1 (INFJ gcmn
/// 0x005002d8 - 0x00500780), without the other discs' waits: a book read
/// (10), the dearest piece of equipment tried on until one does not suit
/// it (12), the rest into its bag (14). The step after a book skips back
/// to the equipment, so a second book goes to the rest, which reads it
/// without a word.
fn hand_over_first(m: &mut MenuCtrl, x: &mut Ctx, t: &Trader) -> Flow {
    match m.proccess {
        10 => m.proccess = if read_book(m, x, t) { 13 } else { 12 },
        12 => {
            let d = m.talk.drain_item;
            let mut dearest = (0, None);
            for k in (1..4).filter(|&k| d[k] >= 0 && (0..10).contains(&(d[k] >> 16))) {
                let price = item_price(x, d[k] >> 16, d[k] & 0xffff);
                if dearest.0 < price {
                    dearest = (price, Some(k));
                }
            }
            match dearest.1 {
                Some(k) => return try_on(m, x, t, k),
                None => m.proccess = 14,
            }
        }
        14 => return rest(m, x, t, 1),
        _ => {
            if check(m, x) != 0 {
                m.msg.close();
                m.proccess -= 1;
            }
        }
    }
    Flow::Done
}

/// `proccess 15` (0x00550cf4): the first piece of equipment with a price
/// offered, equipped when the member takes it.
fn equipment(m: &mut MenuCtrl, x: &mut Ctx, t: &Trader) -> Flow {
    let d = m.talk.drain_item;
    let pick = (1..4).find(|&k| {
        let (cat, id) = (d[k] >> 16, d[k] & 0xffff);
        d[k] >= 0 && (0..10).contains(&cat) && item_price(x, cat, id) > 0
    });
    let Some(k) = pick else {
        m.proccess = 19;
        return Flow::Done;
    };
    try_on(m, x, t, k)
}

/// Offered piece `k` handed to the member, who may wear it.
fn try_on(m: &mut MenuCtrl, x: &mut Ctx, t: &Trader, k: usize) -> Flow {
    let item = offered(m, t, k);
    match add_spc_item(m, x, item, true) {
        Added::Done(r) => {
            equipped(m, x, t, k, r);
            Flow::Done
        }
        Added::Breathed(gift) => talk::breathed(talk::Tail::page(Tail::Spc { gift, then: SpcThen::Equip(k) })),
    }
}

/// After that `AddSpcItem`: "<name> equipped ..." when it did; when not,
/// the next piece, on Japan's Vol. 1 the rest.
fn equipped(m: &mut MenuCtrl, x: &mut Ctx, t: &Trader, k: usize, r: i32) {
    let c = std::mem::replace(&mut m.talk.drain_item[k], -1);
    if r == 1 {
        tell_done(m, x, &t.name, EQUIPPED, c);
        m.proccess += 1;
    } else if x.texts.volume.first() {
        m.proccess += 2;
    }
}

/// `proccess 19` (0x00550f1c; 14) from offered item `from`: the rest into the
/// member's bag, the target free, the member released, the menu shut.
fn rest(m: &mut MenuCtrl, x: &mut Ctx, t: &Trader, from: usize) -> Flow {
    for k in from..4 {
        let c = m.talk.drain_item[k];
        if c < 0 {
            continue;
        }
        let item = offered(m, t, k);
        if let Added::Breathed(gift) = add_spc_item(m, x, item, true) {
            return talk::breathed(talk::Tail::page(Tail::Spc { gift, then: SpcThen::Rest(k) }));
        }
    }
    x.req.push(Request::TargetFix(false));
    if let Some(p) = x.target_prev.as_ref() {
        let h = p.handle;
        talk::affect(x, h, 0);
    }
    talk::close(m, x, Then::Nothing)
}

/// The balance's gauge: `tradeMenuStr`'s first glyphs, `step` of them of
/// `wide` pixels for each quarter from `x`; in Japanese four stars.
struct Gauge {
    x: i32,
    step: i32,
    wide: i32,
}

impl Gauge {
    fn of(x: &Ctx) -> Gauge {
        match x.texts.volume.region() {
            Region::America => Gauge { x: 225, step: 2, wide: 8 },
            Region::Japan => Gauge { x: 228, step: 1, wide: 14 },
        }
    }
}

/// The gauge's glyphs of `tradeMenuStr`'s first row: `n` of them in
/// colour `c` from `dx` (SetClm(n)).
fn gauge(s: &mut Spr, n: i32, c: usize, dx: f32, a: i32) {
    set_clm(s, n, 1);
    s.set_colour(c);
    s.set_alpha(a);
    s.dx = dx;
    s.dy = 92.0;
    s.make_packet(0);
}

/// `TradeMenuDisp` (gcmn 0x00551570): the page `ExceptionDisp` draws for
/// menus 48 and 49: the trader's name and the item wanted (40, 24), the
/// offers (24, 128), Kite's name and the three offered (322, 24), the bag
/// (278, 128), and "Approve" over the balance gauge (214, 56). The font's
/// shadow bit (ctrl 0x10) is set and left set, as BuyMenuDisp does. The
/// layout is in docs/engine/field-ui.md (Trade).
pub fn trade_menu_disp(m: &mut MenuCtrl, x: &mut Ctx) {
    let texts = x.texts;
    let items = &texts.items;
    let a = m.alpha;
    font_type(&mut m.font, 1);
    m.font.shadow = true;
    m.font.set_colour(7);
    m.font.set_alpha(a);
    let (bag, nb) = bag_slots(x);
    let Some(t) = trader(m, x) else { return };
    let (slots, nt) = offer_slots(x, &t);
    let (d, n) = (m.talk.drain_item, m.talk.temp);
    let names = x.save.names();
    let kite = crate::disp::member_name(x, 0);
    let name_of = |c: i32| items.item_name(c >> 16, c & 0xffff);
    // settingKanji[0]'s rows.
    let mut buf = texts.talk.trade.menu_str.clone();
    push_slot(x.texts.volume, &mut buf, &t.name);
    push_slot(x.texts.volume, &mut buf, &kite);
    for &c in &d[..4] {
        if c < 0 {
            push_slot(x.texts.volume, &mut buf, b"");
        } else {
            push_slot(x.texts.volume, &mut buf, &name_of(c));
        }
    }
    m.setting_text[0] = buf;
    slot_rows(&mut m.setting[0]);
    m.setting[0].set_colour(7);
    m.setting[0].set_alpha(a);
    let japan = x.texts.volume.region() == Region::Japan;
    let name_y = if japan { 29.0 } else { 30.0 };
    // The trader's side.
    m.win.set_colour(7);
    m.win.set_alpha(a);
    m.win.dx = 40.0;
    m.win.dy = 24.0;
    disp_target(&mut m.win, piney_desktop::draw::kanji::str_len(x.texts.volume, &t.name, &names), 0);
    m.setting[0].dx = 65.0;
    m.setting[0].dy = name_y;
    m.setting[0].make_packet(2);
    set_type(&mut m.win, 1);
    m.win.dx = 24.0;
    m.win.dy = 56.0;
    disp_square(&mut m.win, 11, 2, None);
    if d[0] >= 0 {
        m.setting[0].dx = 38.0;
        m.setting[0].dy = 64.0;
        m.setting[0].make_packet(4);
        m.font.dx = 164.0;
        m.font.dy = 64.0;
        make_num(&mut m.font, 2, n[0]);
    }
    if m.exception_disp < 3 {
        m.win.set_colour(if m.exception_disp == 1 { 7 } else { 0 });
        m.win.set_alpha(a);
        m.win.dx = 24.0;
        m.win.dy = 128.0;
        disp_square_sb(&mut m.win, 12, 8, n[5], nt, None);
    }
    // Kite's side.
    m.win.set_colour(7);
    m.win.set_alpha(a);
    m.win.dx = 322.0;
    m.win.dy = 24.0;
    disp_target(&mut m.win, piney_desktop::draw::kanji::str_len(x.texts.volume, &kite, &names), 0);
    m.setting[0].dx = 347.0;
    m.setting[0].dy = name_y;
    m.setting[0].make_packet(3);
    set_type(&mut m.win, 1);
    m.win.dx = 306.0;
    m.win.dy = 56.0;
    disp_square(&mut m.win, 11, 2, None);
    let cur = bag_item(x, slot_at(&bag, n[6]));
    for k in 1..4 {
        let c = d[k];
        if c < 0 {
            continue;
        }
        let on = i32::from(cur.cat) == c >> 16 && i32::from(cur.id) == c & 0xffff && m.exception_disp < 3;
        let colour = if on { 22 } else { 7 };
        m.setting[0].set_colour(colour);
        m.setting[0].set_alpha(a);
        m.font.set_colour(colour);
        m.font.set_alpha(a);
        let y = from_int(64 + 18 * (k as i32 - 1));
        m.setting[0].dx = 320.0;
        m.setting[0].dy = y;
        m.setting[0].make_packet(4 + k as i32);
        m.font.dx = 446.0;
        m.font.dy = y;
        make_num(&mut m.font, 2, n[k]);
    }
    m.setting[0].set_colour(7);
    m.setting[0].set_alpha(a);
    m.font.set_colour(7);
    m.font.set_alpha(a);
    if m.exception_disp < 3 {
        m.win.set_colour(if m.exception_disp == 2 { 7 } else { 0 });
        m.win.set_alpha(a);
        m.win.dx = 278.0;
        m.win.dy = 128.0;
        disp_square_sb(&mut m.win, 12, 8, n[7], nb, None);
    }
    // The balance: "Approve" and its gauge.
    let bal = if t.trading() {
        let (all, met) = wants_met(x, &t, slot_at(&slots, n[4]), &d, &n);
        if all >= 3 { 4 } else { met }
    } else {
        let (want, o) = values(x, &t, &d, &n);
        if want == 0 {
            0
        } else {
            let v = o[2].wrapping_add(o[0].wrapping_add(o[1])).wrapping_mul(4).wrapping_div(want);
            if v >= 5 { 4 } else { v }
        }
    };
    let c = if m.exception_disp == 3 || bal == 4 { 7 } else { 0 };
    m.win.set_colour(c);
    m.setting[0].set_colour(c);
    m.win.set_alpha(a);
    m.setting[0].set_alpha(a);
    m.win.dx = 214.0;
    m.win.dy = 56.0;
    disp_square(&mut m.win, 4, 2, None);
    m.setting[0].dx = if japan { 242.0 } else { 228.0 };
    m.setting[0].dy = 72.0;
    m.setting[0].make_packet(1);
    let g = Gauge::of(x);
    let left = from_int(g.x);
    let s0 = &mut m.setting[0];
    match bal {
        4 => gauge(s0, 4 * g.step, 6, left, a),
        1..=3 => {
            let lit = g.step * bal;
            gauge(s0, lit, 6, left, a);
            gauge(s0, 4 * g.step - lit, 0, from_int(g.x + g.wide * lit), a);
            slot_rows(s0);
        }
        0 => {
            s0.set_colour(0);
            s0.set_alpha(a);
            s0.dx = left;
            s0.dy = 92.0;
            s0.make_packet(0);
        }
        _ => {}
    }
    if m.exception_disp >= 3 {
        return;
    }
    // The two lists.
    font_type(&mut m.font, 1);
    m.font.shadow = true;
    m.win.set_colour(7);
    m.win.set_alpha(a);
    slot_rows(&mut m.setting[1]);
    m.item_icon.set_grid(Grid::ITEM_ICONS);
    let up = from_int(crate::menus::shop::icon_up(x.texts.volume));
    let fr = x.frame_rate;
    let names = Names::listed(x, m.menu);
    let mut buf = Vec::new();
    let mut row = 0i32;
    for s2 in 0..nt {
        if s2 < n[5] {
            continue;
        }
        let it = offer(x, &t, slot_at(&slots, s2));
        let y = add(144.0, from_int(row * 20));
        if it.cat >= 0 && it.id >= 0 {
            let (cat, id) = (i32::from(it.cat), i32::from(it.id));
            push_slot(x.texts.volume, &mut buf, &items.item_name(cat, id));
            let c = if m.exception_disp != 1 { 0 } else { 7 };
            let shown = names.shown(x, (cat, id), c);
            (m.setting[1].rgb, m.item_icon.rgb, m.font.rgb) = (shown.rgb, shown.rgb, shown.rgb);
            m.setting[1].set_alpha(a);
            m.setting[1].dx = 52.0;
            m.setting[1].dy = y;
            m.setting[1].make_packet(row);
            m.item_icon.set_alpha(a);
            m.item_icon.dx = 36.0;
            m.item_icon.dy = sub(y, up);
            shown.beside(m, x, items.item_icon(cat));
            m.font.set_alpha(a);
            m.font.dx = 174.0;
            m.font.dy = from_int(144 + row * 20);
            let num = if it.code() == d[0] { i32::from(it.num) - n[0] } else { i32::from(it.num) };
            make_num(&mut m.font, 2, num);
        } else {
            push_slot(x.texts.volume, &mut buf, b"");
        }
        if row == n[4] - n[5] && m.exception_disp == 1 {
            m.cursor.disp(&mut m.win, SelectBox { x: 24.0, y, w: 12, sn: row, alpha: a, df: 3 }, fr);
        }
        row += 1;
        if row >= 8 {
            break;
        }
    }
    m.setting_text[1] = buf;
    slot_rows(&mut m.setting[2]);
    let mut buf = Vec::new();
    let mut row = 0i32;
    for s2 in 0..nb {
        if s2 < n[7] {
            continue;
        }
        let it = bag_item(x, slot_at(&bag, s2));
        let y = add(144.0, from_int(row * 20));
        if it.cat >= 0 && it.id >= 0 {
            let (cat, id) = (i32::from(it.cat), i32::from(it.id));
            push_slot(x.texts.volume, &mut buf, &items.item_name(cat, id));
            let c = if m.exception_disp != 2 { 0 } else { 7 };
            let shown = names.shown(x, (cat, id), c);
            (m.setting[2].rgb, m.item_icon.rgb, m.font.rgb) = (shown.rgb, shown.rgb, shown.rgb);
            m.setting[2].set_alpha(a);
            m.setting[2].dx = 306.0;
            m.setting[2].dy = y;
            m.setting[2].make_packet(row);
            m.item_icon.set_alpha(a);
            m.item_icon.dx = 290.0;
            m.item_icon.dy = sub(y, up);
            shown.beside(m, x, items.item_icon(cat));
            m.font.set_alpha(a);
            m.font.dx = 428.0;
            m.font.dy = from_int(144 + row * 20);
            let code = it.code();
            let num = match (1..4).find(|&k| d[k] == code) {
                Some(k) => i32::from(it.num) - n[k],
                None => i32::from(it.num),
            };
            make_num(&mut m.font, 2, num);
        } else {
            push_slot(x.texts.volume, &mut buf, b"");
        }
        if row == n[6] - n[7] && m.exception_disp == 2 {
            m.cursor.disp(&mut m.win, SelectBox { x: 278.0, y, w: 12, sn: row, alpha: a, df: 3 }, fr);
        }
        row += 1;
        if row >= 8 {
            break;
        }
    }
    m.setting_text[2] = buf;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npc_rows() {
        use piney_data::volume::Volume::{Inf, Mut, Qua};
        let row = bitem::npc_trade_row;
        assert_eq!(row(Inf, 30), 0);
        assert_eq!(row(Inf, 65), 35);
        assert_eq!(row(Inf, 145), 36);
        assert_eq!(row(Inf, 153), 44);
        assert_eq!(row(Inf, 154), 124);
        assert_eq!(row(Inf, 181), 151);
        // From Mutation on, the six later NPCs' rows are 48-53.
        assert_eq!([181, 180, 182, 183, 121, 120].map(|id| row(Mut, id)), [48, 49, 50, 51, 52, 53]);
        assert_eq!(row(Qua, 120), 53);
        assert_eq!(row(Qua, 30), 0);
    }

    #[test]
    fn slots_past_the_list() {
        let l = [3i16, 5, -1, -1];
        assert_eq!(slot_at(&l, 1), 5);
        assert_eq!(slot_at(&l, 2), -1);
        assert_eq!(slot_at(&l, -1), -1);
        assert_eq!(slot_at(&l, 9), -1);
    }
}
