---
number: 798
title: Shops sell what you sold: hooks on a shop's shelf and on a sale
date: 2026-12-26
area: ui, save
files: crates/piney-rules/src/bundled/buy_back.rs, crates/piney-rules/src/hook.rs, crates/piney-rules/src/happened.rs, crates/piney-fieldui/src/menus/shop.rs, crates/piney-events/src/lib.rs, crates/piney-game/src/session/tests/shops.rs
started: 2026-12-26T17:41:33-07:00
took: 9m
---

# 798. Shops sell what you sold: hooks on a shop's shelf and on a sale

The second idea of issue #92 was someone to hand rare items to, who then sells
copies for gold. The shops already are that someone: they take anything Kite
sells, and Buy is a list with prices. So it is two hooks on the shops and no new
person or window.

- `ItemSold`, from a new event `Sold` that `SellMenu` raises: the item, its count,
  the price a shop asks for one and the gold he got. The Recent tab has a line for
  it too ("Sold Magic Leg Mail x2 for 7,000 GP").
- `ShopListed`, on Buy: what the shop deals in (items, arms, magic), whose town it
  stands in, and its wares with their prices. `Sells(wares)` puts another list in
  its place. Scripts have `item_sold`, `shop_listed` and `sells(list)`.

The bundled rule **Shops sell what you sold** (off by default, under Cheats: it
gives copies of items the games have one of) remembers each kind sold, in its
state with the save and into the next volume, and puts it on the shelf of the
shop for its kind in every town, below the shop's own wares, for 300 % of its
price or 100 to 1000 by its setting. A shop gives half the price for an item, so
at 100 % and up no gold can be made of it.

`BuyMenu` read a list of item codes and asked for the price of each where it
needed one, five times over; it reads wares now, each with its price
(`shop::wares`). Every item a shop takes has a price: on Infection the lowest is
100, and only the key items (category 15), which Sell does not list, have 0.

## Checks

`buy_back::tests`, `happened::tests`, the script functions' table, and
`session::tests::shops::what_was_sold_is_sold_again` on Infection, Quarantine
and Japan's Vols. 1 and 3: one of two sold, the shelf one row longer, two bought
for six times the price, a third refused for want of gold. With no rule on, Buy,
Sell and Elf's Haven are the games' on the same discs (`test_fieldui_shop_rs`,
`test_fieldui_personal_rs`, `test_fieldui_rs`).

**Still unknown:** nothing
