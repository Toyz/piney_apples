//! Not the game's: the colours of the items' names in the menus' lists and of
//! the areas' words on the Chaos Gate's pages, and the pictures beside the
//! items', which the rules may give
//! (piney-rules' `ItemNamed` and `AreaNamed` hooks, docs/port/rules.md).

use piney_battle::param::Elm;
use piney_data::save::offset::SPC_JOB;
use piney_data::tables::kanji;
use piney_rules::hook::{Adds, AreaKey, AreaNamed, Item, ItemNamed, Power, Wearer};
use piney_rules::menu::Icon;
use piney_rules::{Action, Hook, HookKind};

use crate::ctrl::{Ctx, MenuCtrl};
use crate::icon;
use crate::items::{self, ITEMS};
use crate::menus::equip::{equipment_num, job_weapon};
use crate::menus::status::spc_i16;

/// `ccSpriteColorTable`'s greys, in which a list writes what is of no use
/// there.
const GREYS: [usize; 2] = [0, 8];

/// What a list tells the rules with each name.
pub struct Names {
    menu: i32,
    member: Option<i32>,
    worn: bool,
    wearers: Vec<Wearer>,
    bag: Vec<Item>,
}

/// How a name is shown: its colour, and the rule's picture beside it.
pub struct Shown {
    pub rgb: [u8; 3],
    pub icon: Option<Icon>,
}

impl Shown {
    /// The picture beside the name, where `m.item_icon` stands: `code` of the
    /// game's, or the rule's.
    pub fn beside(&self, m: &mut MenuCtrl, x: &Ctx, code: i32) {
        match &self.icon {
            None => m.item_icon.make_packet(code),
            Some(Icon::Item(category)) => m.item_icon.make_packet(x.texts.items.item_icon(*category)),
            Some(Icon::Picture(name)) => {
                let s = &m.item_icon;
                m.draws.push(icon::own(name, [s.dx, s.dy], s.rgb, s.alpha));
            }
        }
    }
}

impl Names {
    /// Of a list of items in menu `menu`.
    pub fn listed(x: &Ctx, menu: i16) -> Names {
        Names::new(x, menu, None, false)
    }

    /// Of the equipment on member `id`'s page: what they wear, or could.
    pub fn of_member(x: &Ctx, menu: i16, id: i32, worn: bool) -> Names {
        Names::new(x, menu, Some(id), worn)
    }

    /// Empty when no rule listens, which is then not asked.
    fn new(x: &Ctx, menu: i16, member: Option<i32>, worn: bool) -> Names {
        let (mut wearers, mut bag) = (Vec::new(), Vec::new());
        if x.save.rules.listening(HookKind::ItemNamed) {
            let party = x.world.party.iter().flatten().map(|c| i32::from(c.id));
            wearers =
                member.map_or_else(|| party.collect(), |id| vec![id]).into_iter().map(|id| wearer(x, id)).collect();
            let kite = x.world.player().map_or(0, |c| x.member(c.id.into()));
            let carried = (0..ITEMS).map(|k| items::save_item(x.save, kite, k)).filter(|it| it.cat >= 0);
            bag = carried.map(|it| item(x, i32::from(it.cat), i32::from(it.id))).collect();
        }
        Names { menu: menu.into(), member, worn, wearers, bag }
    }

    /// How to show `(cat, id)`: a rule's way, or the list's own colour,
    /// which is row `own` of `ccSpriteColorTable`, and the game's picture.
    pub fn shown(&self, x: &mut Ctx, (cat, id): (i32, i32), own: usize) -> Shown {
        let [r, g, b, _] = kanji::shared().sprite_color_table[own];
        let mut shown = Shown { rgb: [r, g, b], icon: None };
        if id < 0 || !x.save.rules.listening(HookKind::ItemNamed) {
            return shown;
        }
        let greyed = GREYS.contains(&own);
        let named = ItemNamed {
            menu: self.menu,
            item: item(x, cat, id),
            greyed,
            member: self.member,
            worn: self.worn,
            wearers: self.wearers.clone(),
            bag: self.bag.clone(),
        };
        for a in x.save.rules.hook(x.texts.volume, &Hook::ItemNamed(named), &mut x.save.save) {
            match a {
                Action::Colour(rgb) => shown.rgb = if greyed { dimmed(rgb, r) } else { rgb },
                Action::Icon(icon) => shown.icon = Some(icon),
                a => tracing::warn!("{a:?} is not taken at ItemNamed"),
            }
        }
        shown
    }
}

/// The colour a rule gives the area `words` make on the current server, on
/// the gate's page `menu`; None for no such words, or no rule that has one.
pub fn area_colour(x: &mut Ctx, menu: i16, words: [i32; 3]) -> Option<[u8; 3]> {
    if words.iter().any(|&w| w < 0) || !x.save.rules.listening(HookKind::AreaNamed) {
        return None;
    }
    let server = x.world.game.server;
    let area = AreaKey { server, words, field: x.texts.words.event_number(words, server) };
    let named = Hook::AreaNamed(AreaNamed { menu: menu.into(), area });
    let mut colour = None;
    for a in x.save.rules.hook(x.texts.volume, &named, &mut x.save.save) {
        match a {
            Action::Colour(rgb) => colour = Some(rgb),
            a => tracing::warn!("{a:?} is not taken at AreaNamed"),
        }
    }
    colour
}

/// `rgb` no brighter than the grey of `grey`, in its own hue: a name in it
/// still looks out of use beside the grey ones.
fn dimmed(rgb: [u8; 3], grey: u8) -> [u8; 3] {
    let [r, g, b] = rgb.map(u32::from);
    let light = (299 * r + 587 * g + 114 * b) / 1000;
    let grey = u32::from(grey);
    if light <= grey { rgb } else { rgb.map(|c| (u32::from(c) * grey / light) as u8) }
}

fn item(x: &Ctx, cat: i32, id: i32) -> Item {
    let row = x.texts.items.item(cat, id);
    let equipment = (0..=9).contains(&cat);
    Item {
        cat,
        id,
        level: row.filter(|_| equipment).and_then(|r| piney_battle::param::named_level(&r.comment[0])).unwrap_or(0),
        weight: if equipment { i32::from(x.texts.pers.equip_raw.level(cat, id)) } else { 0 },
        price: row.map_or(0, |r| r.price),
        adds: if equipment { adds(x.texts.pers.equip_raw.elm(cat, id)) } else { Adds::default() },
    }
}

fn adds(elm: Elm) -> Adds {
    let [p_atk, p_def, p_hit, p_eva, m_atk, m_def, m_hit, m_eva, elements @ .., mind, body] = elm.map(i32::from);
    Adds {
        physical: Power { attack: p_atk, defence: p_def, accuracy: p_hit, evasion: p_eva },
        magical: Power { attack: m_atk, defence: m_def, accuracy: m_hit, evasion: m_eva },
        elements,
        mind,
        body,
    }
}

fn wearer(x: &Ctx, id: i32) -> Wearer {
    let (weapon, weight) = job_weapon(i32::from(spc_i16(x, id, SPC_JOB)));
    let worn = [weapon, 6, 7, 8, 9].map(|cat| (cat, equipment_num(x, id, cat)));
    let worn = worn.into_iter().filter(|&(_, n)| n >= 0).map(|(cat, n)| item(x, cat, n)).collect();
    Wearer { member: id, weapon, weight: i32::from(weight), worn }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The menus' green over their grey keeps its hue at the grey's
    /// brightness; what is darker already stays.
    #[test]
    fn a_colour_over_grey_is_as_dark_as_the_grey() {
        assert_eq!(dimmed([72, 128, 72], 72), [49, 88, 49]);
        assert_eq!(dimmed([128, 128, 128], 72), [72, 72, 72]);
        assert_eq!(dimmed([8, 8, 96], 72), [8, 8, 96]);
    }

    /// Every piece of equipment on every disc names a level, and a dearer
    /// one of its kind never a lower.
    #[test]
    fn every_piece_of_equipment_names_its_level() {
        use piney_data::volume::Volume;
        for volume in Volume::PLAYED.into_iter().filter(|&v| piney_data::store::has_tables(v)) {
            let tables = piney_battle::Tables::of(volume);
            for (cat, rows) in tables.weapons.iter().chain(&tables.armor).enumerate() {
                let mut by_price: Vec<_> = rows.iter().collect();
                by_price.sort_by_key(|e| e.price);
                let level = |e: &&piney_battle::param::EquipParam| {
                    piney_battle::param::named_level(&e.str[0]).unwrap_or_else(|| panic!("{volume}: {e:?}"))
                };
                let levels: Vec<i32> = by_price.iter().map(level).collect();
                assert!(levels[0] >= 1 && levels.is_sorted(), "{volume}, category {cat}: {levels:?}");
            }
        }
    }
}
