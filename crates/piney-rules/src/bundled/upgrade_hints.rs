//! "Upgrade hints": the field's menus colour equipment by whether it is
//! better than what is worn, in the green and orange the game compares
//! parameters with. Of two pieces the one of the higher level is better, of
//! one level the dearer; or, by its setting `by`, the one that adds more.
//! Off, the names are the game's.

use crate::action::Action;
use crate::book::State;
use crate::hook::{Hook, HookKind, Item, ItemNamed, Wearer};
use crate::{Choice, Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "upgrade_hints";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Upgrade hints",
    about: "equipment better than what a party member wears is green in the menus, and a worn piece is orange when the bag holds a better one",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ItemNamed],
    settings: &[
        Setting {
            name: "by",
            label: "What makes a piece better",
            help: "its level and then its price, or its stats: a weapon's attack (a wand's magical attack), and armor's physical and magical defence together",
            kind: Kind::Choice(&[Choice { name: "level", label: "Level" }, Choice { name: "stats", label: "Stats" }]),
        },
        Setting {
            name: "lists",
            label: "In lists of items",
            help: "the bag, the shops and every other list show what is better for anyone in the party; off, only the pages of one member's equipment do",
            kind: Kind::Switch(true),
        },
        Setting {
            name: "lesser",
            label: "Lesser pieces too",
            help: "on a member's page a piece lesser than the one worn is orange; off, only the better ones have a colour there",
            kind: Kind::Switch(true),
        },
    ],
};

/// The game's own for a parameter a piece would raise and one it would lower
/// (`ccGetParamColor`).
pub(super) const GREEN: [u8; 3] = [72, 128, 72];
pub(super) const ORANGE: [u8; 3] = [128, 80, 16];

pub struct UpgradeHints;

impl Rule for UpgradeHints {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        match hook {
            Hook::ItemNamed(named) if cx.on && (named.member.is_some() || cx.switch("lists")) => {
                let by = if cx.choice("by") == "stats" { By::Stats } else { By::Level };
                by.colour(named, cx.switch("lesser")).map(Action::Colour).into_iter().collect()
            }
            _ => Vec::new(),
        }
    }
}

/// What makes one piece better than another of its category.
#[derive(Clone, Copy)]
enum By {
    Level,
    Stats,
}

/// The Wavemaster's weapons.
const WANDS: i32 = 5;

impl By {
    fn colour(self, named: &ItemNamed, mark_lesser: bool) -> Option<[u8; 3]> {
        let ItemNamed { item, wearers, bag, .. } = named;
        if named.worn {
            let outdone = |who: &Wearer| bag.iter().any(|b| b.cat == item.cat && self.better(who, b));
            return Some(if wearers.iter().any(outdone) { ORANGE } else { GREEN });
        }
        if wearers.iter().any(|who| self.better(who, item)) {
            return Some(GREEN);
        }
        // Side by side with what the page's member wears.
        let lesser = |who: &Wearer| who.worn_in(item.cat).is_some_and(|worn| self.rank(item) < self.rank(worn));
        (mark_lesser && named.member.is_some() && wearers.iter().any(lesser)).then_some(ORANGE)
    }

    /// Whether `who` may wear the item and has none, or a lesser, in its
    /// place.
    fn better(self, who: &Wearer, item: &Item) -> bool {
        who.may_wear(item) && who.worn_in(item.cat).is_none_or(|worn| self.rank(item) > self.rank(worn))
    }

    /// By stats if that is asked, then level, then price, then row: the
    /// stronger comes later in a table.
    fn rank(self, item: &Item) -> (i32, i32, i32, i32) {
        let adds = &item.adds;
        let stats = match (self, item.cat) {
            (By::Level, _) => 0,
            (By::Stats, WANDS) => adds.magical.attack,
            (By::Stats, 0..WANDS) => adds.physical.attack,
            (By::Stats, _) => adds.physical.defence + adds.magical.defence,
        };
        (stats, item.level, item.price, item.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Book, Config, Volume};

    use crate::hook::{Adds, Power};

    fn piece(cat: i32, id: i32, level: i32, weight: i32, price: i32) -> Item {
        Item { cat, id, level, weight, price, adds: Adds::default() }
    }

    /// `item` with a physical and a magical attack, or defence for armor.
    fn adding(item: Item, physical: i32, magical: i32) -> Item {
        let of = |n: i32| {
            if item.cat < 6 {
                Power { attack: n, ..Power::default() }
            } else {
                Power { defence: n, ..Power::default() }
            }
        };
        Item { adds: Adds { physical: of(physical), magical: of(magical), ..Adds::default() }, ..item }
    }

    /// Kite with knives of level 4 and a hood, nothing on his body.
    fn kite() -> Wearer {
        let worn = vec![piece(0, 5, 4, 0, 1400), piece(6, 2, 3, 1, 900)];
        Wearer { member: 0, weapon: 0, weight: 2, worn }
    }

    /// What the rule says of `item` in the party's bag, or on `member`'s page.
    fn says(on: bool, member: Option<i32>, worn: bool, item: Item, bag: &[Item]) -> Option<[u8; 3]> {
        said(if on { &["on"] } else { &[] }, kite(), member, worn, item, bag)
    }

    /// The same with the rule's `lines` given, of what `who` wears.
    fn said(lines: &[&str], who: Wearer, member: Option<i32>, worn: bool, item: Item, bag: &[Item]) -> Option<[u8; 3]> {
        let (mut book, mut config) = (Book::default(), Config::default());
        for l in lines {
            config.apply_line(&format!("rule upgrade_hints {l}")).unwrap();
        }
        book.configure(&config);
        assert_eq!(book.listening(HookKind::ItemNamed), lines.contains(&"on"), "off by default");
        let (menu, wearers, bag) = (5, vec![who], bag.to_vec());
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

    /// By stats a weapon goes by its physical attack, whatever it does to
    /// the magical one, and armor by both its defences; of equal stats the
    /// higher level is better.
    #[test]
    fn by_stats_the_piece_that_adds_more_is_better() {
        let (level, stats): (&[&str], &[&str]) = (&["on"], &["on", "by stats"]);
        let mut who = kite();
        who.worn = vec![adding(piece(0, 5, 4, 0, 1400), 40, 20), adding(piece(6, 2, 3, 1, 900), 8, 3)];
        let say = |lines, item| said(lines, who.clone(), Some(0), false, item, &[]);
        let strong_of_low_level = adding(piece(0, 2, 2, 0, 700), 90, -50);
        assert_eq!(say(level, strong_of_low_level), Some(ORANGE));
        assert_eq!(say(stats, strong_of_low_level), Some(GREEN));
        let weak_of_high_level = adding(piece(0, 40, 30, 0, 9000), 12, 90);
        assert_eq!([say(level, weak_of_high_level), say(stats, weak_of_high_level)], [Some(GREEN), Some(ORANGE)]);
        assert_eq!(say(stats, adding(piece(0, 9, 7, 0, 2200), 40, 0)), Some(GREEN), "equal, of a higher level");
        assert_eq!(say(stats, adding(piece(6, 1, 1, 1, 100), 4, 9)), Some(GREEN), "13 over 11");
        assert_eq!(say(stats, adding(piece(6, 9, 9, 1, 2000), 9, 1)), Some(ORANGE), "10 under 11");
    }

    #[test]
    fn by_stats_a_wand_goes_by_its_magical_attack() {
        let elk = Wearer { member: 7, weapon: 5, weight: 1, worn: vec![adding(piece(5, 3, 6, 0, 900), 10, 30)] };
        let say = |item| said(&["on", "by stats"], elk.clone(), Some(7), false, item, &[]);
        assert_eq!(say(adding(piece(5, 1, 1, 0, 10), 2, 31)), Some(GREEN));
        assert_eq!(say(adding(piece(5, 9, 9, 0, 1000), 90, 29)), Some(ORANGE));
    }

    /// Off, `lists` leaves the lists of everyone's things to the game.
    #[test]
    fn lists_off_colours_the_members_pages_alone() {
        let better = piece(0, 9, 7, 0, 2200);
        let say = |member| said(&["on", "lists off"], kite(), member, false, better, &[]);
        assert_eq!([say(None), say(Some(0))], [None, Some(GREEN)]);
    }

    /// Off, `lesser` leaves a lesser piece alone, not a worn one outdone.
    #[test]
    fn lesser_off_colours_the_better_pieces_alone() {
        let (lesser, better) = (piece(0, 1, 1, 0, 600), piece(0, 9, 7, 0, 2200));
        let say = |worn, item, bag: &[Item]| said(&["on", "lesser off"], kite(), Some(0), worn, item, bag);
        assert_eq!([say(false, lesser, &[]), say(false, better, &[])], [None, Some(GREEN)]);
        assert_eq!(say(true, kite().worn[0], &[better]), Some(ORANGE));
    }
}
