//! "Shops sell what you sold" (issue #92): an item Kite has sold once is on
//! the shelf of the shop that deals in its kind from then on, in every town,
//! as many as he likes. It costs more than the game's price, so the gold has a
//! use late in the game, and a find there is one of can go to the whole party.

use crate::action::Action;
use crate::book::State;
use crate::hook::{Hook, HookKind, ItemSold, Shop, ShopListed, Ware};
use crate::{Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "buy_back";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Shops sell what you sold",
    about: "what Kite sells to a shop can be bought again, as many as he likes, for more than its price",
    on_by_default: false,
    cheat: true,
    carries: true,
    hooks: &[HookKind::ItemSold, HookKind::ShopListed],
    settings: &[Setting {
        name: "price",
        label: "Price",
        help: "in per cent of what the item is worth; a shop gives 50 for one",
        kind: Kind::Number { default: 300, from: 100, to: 1000, step: 50 },
    }],
};

/// The shop that deals in an item's category.
fn deals_in(cat: i32) -> Shop {
    match cat {
        0..=9 => Shop::Arms,
        11 => Shop::Magic,
        _ => Shop::Items,
    }
}

pub struct BuyBack;

impl Rule for BuyBack {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        if !cx.on {
            return Vec::new();
        }
        // What was sold, at the price the game has for it.
        let mut sold: Vec<Ware> = state.saved();
        match hook {
            Hook::ItemSold(ItemSold { item, price, .. }) => {
                let key = |w: &Ware| (w.cat, w.id);
                if let Err(k) = sold.binary_search_by_key(&(item.cat, item.id), key) {
                    sold.insert(k, Ware { cat: item.cat, id: item.id, price: *price });
                    state.set_saved(&sold);
                }
                Vec::new()
            }
            Hook::ShopListed(ShopListed { shop, sells, .. }) => {
                let new = |w: &Ware| deals_in(w.cat) == *shop && !sells.iter().any(|s| (s.cat, s.id) == (w.cat, w.id));
                sold.retain(new);
                if sold.is_empty() {
                    return Vec::new();
                }
                let of = |price: i32| (i64::from(price) * cx.number("price") / 100).try_into().unwrap_or(i32::MAX);
                let again = sold.into_iter().map(|w| Ware { price: of(w.price), ..w });
                vec![Action::Sells(sells.iter().copied().chain(again).collect())]
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::Carried;
    use crate::{Book, Config, Volume};

    const HERB: Ware = Ware { cat: 10, id: 0, price: 100 };

    fn sell(book: &mut Book, cat: i32, id: i32, price: i32) {
        let item = Carried { cat, id, count: 1 };
        let hook = Hook::ItemSold(ItemSold { item, price, gold: price / 2, at: None });
        assert!(book.hook(Volume::Inf, &hook, &mut piney_data::save::SaveData::new()).is_empty());
    }

    fn sells(book: &mut Book, shop: Shop) -> Option<Vec<Ware>> {
        let hook = Hook::ShopListed(ShopListed { shop, server: 0, sells: vec![HERB] });
        match &book.hook(Volume::Inf, &hook, &mut piney_data::save::SaveData::new())[..] {
            [] => None,
            [Action::Sells(all)] => Some(all.clone()),
            a => panic!("{a:?}"),
        }
    }

    #[test]
    fn what_was_sold_is_on_its_shops_shelf() {
        let (mut book, mut config) = (Book::default(), Config::default());
        config.apply_line("rule buy_back on").unwrap();
        book.configure(&config);
        assert_eq!(sells(&mut book, Shop::Arms), None, "nothing sold yet");
        for (cat, id) in [(6, 3), (1, 40), (11, 2), (10, 0), (1, 40)] {
            sell(&mut book, cat, id, 1000);
        }
        let arms = [HERB, Ware { cat: 1, id: 40, price: 3000 }, Ware { cat: 6, id: 3, price: 3000 }];
        assert_eq!(sells(&mut book, Shop::Arms).unwrap(), arms, "the game's first, each once");
        assert_eq!(sells(&mut book, Shop::Magic).unwrap(), [HERB, Ware { cat: 11, id: 2, price: 3000 }]);
        assert_eq!(sells(&mut book, Shop::Items), None, "it sells that one anyway");
        config.apply_line("rule buy_back price 150").unwrap();
        book.configure(&config);
        assert_eq!(sells(&mut book, Shop::Magic).unwrap()[1].price, 1500);
        // Off, the shelves are the game's, and what was sold is remembered.
        config.apply_line("rule buy_back off").unwrap();
        book.configure(&config);
        assert!(!book.listening(HookKind::ShopListed) && !book.kept().is_empty());
    }
}
