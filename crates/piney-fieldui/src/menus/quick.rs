//! Not the game's: an item or a skill a rule uses for the player in play
//! (piney-rules' `Action::UseItem` and `Action::UseSkill` at a chord,
//! docs/port/rules.md), as Items (5) and Skills (4) use the row chosen there.
//! The page is asked for without its window and gives way on its first frame:
//! to the use, to TARGET (65) or, where the game would refuse, to a line at
//! the side of the screen.

use piney_battle::rules::item::item_useful;
use piney_desktop::draw::kanji::written::own_words;
use piney_rules::Note;
use piney_rules::hook::{Carried, Row};

use super::{item, skill, target};
use crate::ctrl::{Ctx, Flow, MenuCtrl, SE_BACK, SE_OK};
use crate::items::{self, Item};
use crate::skills;
use crate::tables::MenuList;

const SKILLS: i16 = 4;
const ITEMS: i16 = 5;
const TARGET: i16 = 65;
/// Items' step that asks before the Sprite Ocarina is played.
const ASKS: i16 = 10;

/// What is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum What {
    Item(i32, i32),
    Skill(i32),
}

impl What {
    pub(crate) fn page(self) -> i16 {
        match self {
            What::Item(..) => ITEMS,
            What::Skill(_) => SKILLS,
        }
    }
}

/// What is used, and whether the player is asked for the target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Quick {
    pub what: What,
    pub ask: bool,
}

/// The page's list as it was before a quick use put its cursor elsewhere.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Kept(usize, MenuList);

impl MenuCtrl {
    /// The end of a quick use: the page's list as it was. False where the
    /// player opened the page.
    pub(crate) fn quick_done(&mut self) -> bool {
        let Some(Kept(n, list)) = self.quick.take() else { return false };
        self.lists[n] = list;
        true
    }

    /// The row under the cursor of the Items or the Skills page, while the
    /// player moves it there.
    pub fn row(&self) -> Option<Row> {
        let up = matches!(self.menu, SKILLS | ITEMS) && self.menu == self.menu_next && self.proccess == 1;
        self.pointed.filter(|_| up)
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
    x.req.push(crate::Request::TargetFix(true));
    x.change_target(None);
    let japan = x.texts.volume.japan();
    let (place, it) = match q.what {
        What::Item(cat, id) => match item_place(x, cat, id) {
            Some((place, it)) => (place, Some(it)),
            None => {
                let name = x.texts.items.item_name(cat, id);
                return refuse(m, x, &name, if japan { "は残っていない。" } else { ": none left" });
            }
        },
        What::Skill(n) => match skill_place(x, n) {
            Some(place) => (place, None),
            None => {
                let name = x.texts.items.skill(n).map(|p| p.name.clone()).unwrap_or_default();
                return refuse(m, x, &name, if japan { "は今使えない。" } else { ": not with this equipment" });
            }
        },
    };
    let help = match q.what {
        What::Item(cat, id) => item::refused(x, (cat, id)).map(|n| x.texts.item_help.get(n.max(0) as usize).cloned()),
        What::Skill(n) => skill::refused(x, n as i16).map(|no| match no {
            skill::No::Help(n) => x.texts.skill_help.get(n.max(0) as usize).cloned(),
            skill::No::Shut => None,
        }),
    };
    if let Some(help) = help {
        let lines = help.unwrap_or_default();
        return told(m, x, &lines);
    }
    m.quick = Some(Kept(m.cur(), m.list().clone()));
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

/// The game's own help for why not, a line each.
fn told(m: &mut MenuCtrl, x: &mut Ctx, lines: &[Vec<u8>]) -> Flow {
    for l in lines.iter().filter(|l| !l.is_empty()) {
        crate::notes::tell(m, x, l.clone());
    }
    x.se(SE_BACK);
    m.close_menu(x)
}

/// `name` and why it cannot be used, in the port's words.
fn refuse(m: &mut MenuCtrl, x: &mut Ctx, name: &[u8], why: &str) -> Flow {
    let line = [name, &own_words(x.texts.volume, why)].concat();
    told(m, x, &[line])
}

/// Whether what a rule offers could be used now: an item in the bag, a skill
/// Kite has and the SP for it.
pub(crate) fn at_hand(x: &mut Ctx, what: &Note) -> bool {
    match what {
        Note::Item(it) => piney_data::save::bag::get_item_num(&x.save.save, 0, it.cat, it.id) > 0,
        Note::Skill(n) => {
            let cost = x.texts.items.skill(*n).map_or(0, |p| p.cost);
            let sp = x.world.player().map_or(0, |p| p.sp);
            i32::from(sp) >= cost && skill_place(x, *n).is_some()
        }
        Note::Text(_) | Note::Pictured { .. } => true,
    }
}
