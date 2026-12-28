//! Not the game's: an item, a skill or an order a rule uses for the player in
//! play (piney-rules' `Action::UseItem` and `Action::UseSkill` at a chord,
//! `Action::OrderParty`, docs/port/rules.md), as Items (5), Skills (4) and
//! CHAT (3) use the row chosen there. The page is asked for without its window
//! and gives way on its first frame: to the use, to the menu that asks for the
//! target or, where the game would refuse, to a line at the side of the screen.

use piney_battle::rules::item::item_useful;
use piney_desktop::draw::kanji::written::own_words;
use piney_rules::Note;
use piney_rules::hook::{Carried, PartyOrder, Row};

use super::{item, order, skill, target};
use crate::ctrl::{Ctx, Flow, MENU_CHAT, MenuCtrl, SE_BACK, SE_OK};
use crate::items::{self, Item};
use crate::skills;
use crate::tables::MenuList;
use crate::world::CharInfo;

const SKILLS: i16 = 4;
const ITEMS: i16 = 5;
const TARGET: i16 = 65;
/// A member's own orders, and their skills.
const MEMBER: i16 = 71;
const THEIR_SKILLS: i16 = 72;
/// Items' step that asks before the Sprite Ocarina is played.
const ASKS: i16 = 10;

/// What is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum What {
    Item(i32, i32),
    Skill(i32),
    Order(PartyOrder),
}

impl What {
    pub(crate) fn page(self) -> i16 {
        match self {
            What::Item(..) => ITEMS,
            What::Skill(_) => SKILLS,
            What::Order(_) => MENU_CHAT,
        }
    }
}

/// What is used, and how.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Quick {
    pub what: What,
    /// Whether the player is asked for the target.
    pub ask: bool,
    /// Whether they pushed a button for it, which the menus' sounds answer.
    pub pushed: bool,
}

/// The page's list as it was before a quick use put its cursor elsewhere, and
/// the order a target is asked for.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Kept {
    n: usize,
    list: MenuList,
    order: Option<PartyOrder>,
}

impl MenuCtrl {
    /// The end of a quick use: the page's list as it was. False where the
    /// player opened the page.
    pub(crate) fn quick_done(&mut self) -> bool {
        let Some(Kept { n, list, .. }) = self.quick.take() else { return false };
        self.lists[n] = list;
        true
    }

    /// A quick use begins on the page open.
    fn begin_quick(&mut self, order: Option<PartyOrder>) {
        self.quick = Some(Kept { n: self.cur(), list: self.list().clone(), order });
    }

    /// The order the target is being asked for, without CHAT.
    pub(crate) fn quick_order(&self) -> Option<PartyOrder> {
        self.quick.as_ref()?.order
    }

    /// The row under the cursor of the Items or the Skills page, or of CHAT's,
    /// while the player moves it there.
    pub fn row(&self) -> Option<Row> {
        let moves = match self.menu {
            SKILLS | ITEMS | MEMBER | THEIR_SKILLS => self.proccess == 1,
            // In a town, and elsewhere.
            MENU_CHAT => matches!(self.proccess, 10 | 20),
            _ => false,
        };
        self.pointed.filter(|_| moves && self.menu == self.menu_next)
    }
}

/// Where a skill of Kite's is on the Skills pages, by page and row.
pub(crate) fn skill_place(x: &mut Ctx, n: i32) -> Option<(i16, i16)> {
    let pages = if x.save.save.u8(items::PLCOL) == 0 { 5 } else { 6 };
    (0..pages).find_map(|page| {
        let row = skills::listed(x, 0, page.into()).iter().position(|&s| s >= 0 && i32::from(s) == n)?;
        Some((page, row as i16))
    })
}

/// Where an item is on the Items pages, and the bag's place for it.
fn item_place(x: &Ctx, cat: i32, id: i32) -> Option<((i16, i16), Item)> {
    (0..5).find_map(|page| {
        let list = items::item_list(&x.texts.items, x.save, 0, page.into());
        let row = list.iter().position(|it| (i32::from(it.cat), i32::from(it.id)) == (cat, id))?;
        Some(((page, row as i16), list[row]))
    })
}

/// The row a page has its cursor on, for a rule's chord.
pub(crate) fn of_item(x: &Ctx, it: Item) -> Option<Row> {
    let (cat, id) = (i32::from(it.cat), i32::from(it.id));
    let item = Carried { cat, id, count: it.num.into() };
    (cat >= 0).then(|| Row::Item { item, usable: item_useful(x.texts.volume, cat, id) != 0 })
}

/// The use instead of the page.
pub(crate) fn run(m: &mut MenuCtrl, x: &mut Ctx, q: Quick) -> Flow {
    let aimed = x.target.clone();
    let japan = x.texts.volume.japan();
    let help = |of: &[[Vec<u8>; 2]], n: i16| of.get(n.max(0) as usize).cloned();
    let (place, it, refused) = match q.what {
        What::Order(o) => return ordered(m, x, (o, aimed), q),
        What::Item(cat, id) => match item_place(x, cat, id) {
            Some((place, it)) => (place, Some(it), item::refused(x, (cat, id)).map(|n| help(&x.texts.item_help, n))),
            None => {
                let name = x.texts.items.item_name(cat, id);
                return refuse(m, x, &name, if japan { "は残っていない。" } else { ": none left" });
            }
        },
        What::Skill(n) => match skill_place(x, n) {
            Some(place) => {
                let refused = skill::refused(x, n as i16).map(|no| match no {
                    skill::No::Help(n) => help(&x.texts.skill_help, n),
                    skill::No::Shut => None,
                });
                (place, None, refused)
            }
            None => {
                let name = x.texts.items.skill(n).map(|p| p.name.clone()).unwrap_or_default();
                return refuse(m, x, &name, if japan { "は今使えない。" } else { ": not with this equipment" });
            }
        },
    };
    x.req.push(crate::Request::TargetFix(true));
    x.change_target(None);
    if let Some(help) = refused {
        return told(m, x, &help.unwrap_or_default());
    }
    m.begin_quick(None);
    let l = m.list_mut();
    (l.page, l.select, l.dy) = (place.0, place.1, 0);
    let flow = match it {
        Some(it) if item_useful(x.texts.volume, it.cat.into(), it.id.into()) == 2 => {
            x.se(SE_OK);
            item::use_at_once(m, x, it, q.ask)
        }
        _ => match target::quick(m, x, aimed, q.ask) {
            Ok(flow) => flow,
            Err(lines) => told(m, x, &lines),
        },
    };
    // A question first: the list is its own until it is answered.
    let asks = m.menu_next == TARGET || (m.menu_next == ITEMS && m.proccess == ASKS);
    if !asks {
        m.quick_done();
    }
    flow
}

/// An order instead of CHAT.
fn ordered(m: &mut MenuCtrl, x: &mut Ctx, (o, aimed): (PartyOrder, Option<CharInfo>), q: Quick) -> Flow {
    m.begin_quick(Some(o));
    let given = order::quick(m, x, (o, aimed), q.ask);
    if q.pushed {
        x.se(if given.is_ok() { SE_OK } else { SE_BACK });
    }
    let asks = given == Ok(false);
    if let Err(lines) = given {
        say(m, x, &lines);
    }
    if asks {
        return Flow::Done;
    }
    m.quick_done();
    m.close_menu(x)
}

/// Lines at the side.
fn say(m: &mut MenuCtrl, x: &mut Ctx, lines: &[Vec<u8>]) {
    for l in lines.iter().filter(|l| !l.is_empty()) {
        crate::notes::tell(m, x, l.clone());
    }
}

/// The game's own help for why not, a line each.
fn told(m: &mut MenuCtrl, x: &mut Ctx, lines: &[Vec<u8>]) -> Flow {
    say(m, x, lines);
    x.se(SE_BACK);
    m.close_menu(x)
}

/// `name` and why it cannot be used, in the port's words.
fn refuse(m: &mut MenuCtrl, x: &mut Ctx, name: &[u8], why: &str) -> Flow {
    let line = [name, &own_words(x.texts.volume, why)].concat();
    told(m, x, &[line])
}

/// Whether what a rule offers could be used now: an item in the bag, a skill
/// Kite has and the SP for it, an order there is someone for.
pub(crate) fn at_hand(x: &mut Ctx, what: &Note) -> bool {
    match what {
        Note::Item(it) => piney_data::save::bag::get_item_num(&x.save.save, 0, it.cat, it.id) > 0,
        Note::Skill(n) => {
            let cost = x.texts.items.skill(*n).map_or(0, |p| p.cost);
            let sp = x.world.player().map_or(0, |p| p.sp);
            i32::from(sp) >= cost && skill_place(x, *n).is_some()
        }
        Note::Order(o) => order::whom(x, *o).is_ok(),
        Note::Text(_) | Note::Pictured { .. } => true,
    }
}
