//! What a page has its cursor on: an item's or a skill's name and its three
//! lines, written into the window at the foot of the screen each frame by every
//! page that lists them (`DispMsg({0x100, name, comment}, 0)`). And, not the
//! game's, the same as facts for the rules (`ScreenDrawn`, docs/port/screen.md):
//! which page is up, what the cursor is on and whose page it is.

use piney_rules::hook::{Page, Row};

use super::quick::of_item;
use crate::ctrl::{Ctx, MenuCtrl};
use crate::items::Item;
use crate::world::{CharInfo, World};

/// The Equipment menu, and a piece's own page, which it leads to.
const EQUIPMENT: i16 = 63;
const DETAILS: i16 = 64;

/// The cursor is on `it`; the window is empty where the row has none.
pub(super) fn item(m: &mut MenuCtrl, x: &Ctx, it: Item) {
    m.pointed = of_item(x, it);
    let listed = it.cat >= 0 && it.id >= 0;
    let p = x.texts.items.item(it.cat.into(), it.id.into()).filter(|_| listed);
    written(m, x, p.map(|p| (&p.name, &p.comment)));
}

/// Likewise on skill `n`, -1 for none.
pub(super) fn skill(m: &mut MenuCtrl, x: &Ctx, n: i16) {
    m.pointed = (n >= 0).then(|| Row::Skill(n.into()));
    let p = x.texts.items.skill(n.into()).filter(|_| n >= 0);
    written(m, x, p.map(|p| (&p.name, &p.help)));
}

fn written(m: &mut MenuCtrl, x: &Ctx, of: Option<(&Vec<u8>, &[Vec<u8>; 3])>) {
    let lines = of.map_or([None; 3], |(_, lines)| lines.each_ref().map(|l| Some(&l[..])));
    m.msg.disp_msg(0x100, of.map(|(name, _)| &name[..]), lines, &x.save.names());
}

/// What the rules call menu `n`; none for one the game opens for a scene.
fn page(n: i16) -> Option<Page> {
    Some(match n {
        0..=2 | 75 | 80 => Page::Personal,
        3 | 71..=73 | 83 => Page::Chat,
        4 | 81 => Page::Skills,
        5 => Page::Items,
        6 => Page::KeyItems,
        7 => Page::Discard,
        8 | 31 => Page::Status,
        9 | 68..=70 | 76 | 77 => Page::Party,
        10 | 11 | 86 => Page::Leave,
        12..=20 => Page::Options,
        21..=23 | 47 | 90 => Page::Talk,
        24..=26 => Page::Merchant,
        27 | 56 | 88 | 89 => Page::Ranch,
        28 | 57..=62 | 78 | 79 | 87 => Page::Gate,
        29 | 30 | 32 | 33 | 38 | 67 | 84 | 85 => Page::Found,
        34..=37 | 39 | 43 => Page::Object,
        40..=42 => Page::Spring,
        44..=46 => Page::Grunty,
        48 | 49 => Page::Trade,
        50 => Page::Gift,
        51 => Page::Sell,
        52 => Page::Buy,
        53 => Page::Save,
        54 => Page::Deposit,
        55 => Page::Withdraw,
        EQUIPMENT => Page::Equipment,
        DETAILS => Page::Details,
        65 | 82 => Page::Target,
        66 => Page::DataDrain,
        91 => Page::ItemList,
        n if super::own::MENUS.contains(&n) => Page::Own,
        _ => return None,
    })
}

impl MenuCtrl {
    /// Not the game's: the page that is up, once its window is there and until
    /// it goes.
    pub fn page(&self) -> Option<Page> {
        page(self.menu).filter(|_| self.stands())
    }

    /// Not the game's: the row its cursor is on, where that is an item, a skill
    /// or an order. It stays while the page asks how many.
    pub fn under_cursor(&self) -> Option<Row> {
        self.pointed.filter(|_| self.stands())
    }

    /// Not the game's: whose page it is, where it is one character's.
    pub fn whose(&self, w: &World) -> Option<i32> {
        let nth = |n: i32| w.party.iter().flatten().nth(usize::try_from(n).ok()?);
        let id = |c: &CharInfo| i32::from(c.id);
        match self.menu {
            _ if !self.stands() => None,
            4..=7 | 81 => Some(0),
            8 => nth(self.list().page.into()).map(id),
            31 => nth(self.temp[0]).map(id),
            71 | 72 => nth(i32::from(self.chat_member()) + 1).map(id),
            EQUIPMENT => Some(self.equip_spc_num().into()),
            DETAILS if self.list().prev == EQUIPMENT => Some(self.equip_spc_num().into()),
            _ => None,
        }
    }

    /// Whether a menu is up and does not give way to another.
    fn stands(&self) -> bool {
        self.menu >= 0 && self.menu == self.menu_next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every menu the game opens by a button or by what one speaks to has a
    /// name, and the stream over the field none.
    #[test]
    fn the_menus_have_names() {
        let without: Vec<i16> = (0..=91).filter(|&n| page(n).is_none()).collect();
        assert_eq!(without, [74]);
        assert_eq!(super::super::own::MENUS.map(page), [Some(Page::Own); 2]);
    }
}
