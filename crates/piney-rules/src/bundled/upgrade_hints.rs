//! "Upgrade hints": the field's menus colour equipment by whether it is
//! better than what is worn, in the green and orange the game compares
//! parameters with. Of two pieces the one of the higher level is better, of
//! one level the dearer. Off, the names are the game's.

use crate::action::Action;
use crate::book::State;
use crate::hook::{Hook, HookKind, Item, ItemNamed, Wearer};
use crate::{Cx, Manifest, Rule};

pub const ID: &str = "upgrade_hints";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Upgrade hints",
    about: "equipment better than what a party member wears is green in the menus, and a worn piece is orange when the bag holds a better one, by level and then by price",
    on_by_default: false,
    carries: false,
    hooks: &[HookKind::ItemNamed],
    settings: &[],
};

/// The game's own for a parameter a piece would raise and one it would lower
/// (`ccGetParamColor`).
const GREEN: [u8; 3] = [72, 128, 72];
const ORANGE: [u8; 3] = [128, 80, 16];

pub struct UpgradeHints;

impl Rule for UpgradeHints {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        match hook {
            Hook::ItemNamed(named) if cx.on => colour(named).map(Action::Colour).into_iter().collect(),
            _ => Vec::new(),
        }
    }
}

fn colour(named: &ItemNamed) -> Option<[u8; 3]> {
    let ItemNamed { item, wearers, bag, .. } = named;
    if named.worn {
        let outdone = |who: &Wearer| bag.iter().any(|b| b.cat == item.cat && better(who, b));
        return Some(if wearers.iter().any(outdone) { ORANGE } else { GREEN });
    }
    if wearers.iter().any(|who| better(who, item)) {
        return Some(GREEN);
    }
    // Side by side with what the page's member wears.
    let lesser = |who: &Wearer| who.worn_in(item.cat).is_some_and(|worn| rank(item) < rank(worn));
    (named.member.is_some() && wearers.iter().any(lesser)).then_some(ORANGE)
}

/// Whether `who` may wear the item and has none, or a lesser, in its place.
fn better(who: &Wearer, item: &Item) -> bool {
    who.may_wear(item) && who.worn_in(item.cat).is_none_or(|worn| rank(item) > rank(worn))
}

/// By level, then price, then row: the stronger comes later in a table.
fn rank(item: &Item) -> (i32, i32, i32) {
    (item.level, item.price, item.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Book, Config, Volume};

    const fn piece(cat: i32, id: i32, level: i32, weight: i32, price: i32) -> Item {
        Item { cat, id, level, weight, price }
    }

    /// Kite with knives of level 4 and a hood, nothing on his body.
    fn kite() -> Wearer {
        let worn = vec![piece(0, 5, 4, 0, 1400), piece(6, 2, 3, 1, 900)];
        Wearer { member: 0, weapon: 0, weight: 2, worn }
    }

    /// What the rule says of `item` in the party's bag, or on `member`'s page.
    fn says(on: bool, member: Option<i32>, worn: bool, item: Item, bag: &[Item]) -> Option<[u8; 3]> {
        let (mut book, mut config) = (Book::default(), Config::default());
        if on {
            config.apply_line("rule upgrade_hints on").unwrap();
        }
        book.configure(&config);
        assert_eq!(book.listening(HookKind::ItemNamed), on, "off by default");
        let (menu, wearers, bag) = (5, vec![kite()], bag.to_vec());
        let named = ItemNamed { menu, item, greyed: false, member, worn, wearers, bag };
        let mut said = book.hook(Volume::Inf, &Hook::ItemNamed(named), &mut piney_data::save::SaveData::new());
        assert!(said.len() < 2);
        said.pop().map(|a| if let Action::Colour(c) = a { c } else { panic!("{a:?}") })
    }

    /// By level before price, by price before row; nothing worn is less
    /// than anything.
    #[test]
    fn a_better_piece_is_green_wherever_it_is_listed() {
        let knives = [piece(0, 9, 7, 0, 2200), piece(0, 1, 5, 0, 10), piece(0, 6, 4, 0, 1500), piece(0, 6, 4, 0, 1400)];
        for item in knives.into_iter().chain([piece(7, 0, 1, 2, 1)]) {
            for member in [None, Some(0)] {
                assert_eq!(says(true, member, false, item, &[]), Some(GREEN), "{member:?}: {item:?}");
                assert_eq!(says(false, member, false, item, &[]), None);
            }
        }
    }

    /// A lesser piece is orange beside the one worn, not in the bag.
    #[test]
    fn a_lesser_piece_is_orange_on_the_members_page() {
        let lesser = piece(0, 1, 1, 0, 600);
        assert_eq!(says(true, Some(0), false, lesser, &[]), Some(ORANGE));
        assert_eq!(says(true, None, false, lesser, &[]), None);
        assert_eq!(says(true, Some(0), false, kite().worn[0], &[]), None, "the same piece");
    }

    /// Another job's weapon, armor too heavy, and what is no equipment.
    #[test]
    fn what_the_job_may_not_wear_is_no_upgrade() {
        for item in [piece(1, 60, 40, 0, 9000), piece(7, 60, 40, 3, 9000), piece(10, 0, 0, 0, 100)] {
            assert_eq!(says(true, None, false, item, &[]), None, "{item:?}");
        }
    }

    #[test]
    fn a_worn_piece_is_orange_while_the_bag_has_a_better_one() {
        let [knives, hood] = kite().worn[..] else { panic!() };
        let bag = [piece(0, 9, 7, 0, 2200), piece(6, 9, 9, 3, 2200), piece(10, 0, 0, 0, 100)];
        assert_eq!(says(true, Some(0), true, knives, &bag), Some(ORANGE));
        assert_eq!(says(true, Some(0), true, hood, &bag), Some(GREEN), "the better one is too heavy");
        assert_eq!(says(true, Some(0), true, knives, &[]), Some(GREEN));
    }
}
