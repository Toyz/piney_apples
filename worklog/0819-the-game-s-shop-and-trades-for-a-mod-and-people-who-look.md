---
number: 819
title: The game's shop and trades for a mod, and people who look like the party
date: 2026-12-27
area: ui, world, script
files: crates/piney-rules/src/menu.rs, crates/piney-rules/src/put.rs, crates/piney-mods/src/counters.rs, crates/piney-fieldui/src/menus/own.rs, crates/piney-fieldui/src/menus/shop.rs, crates/piney-fieldui/src/menus/trade.rs, crates/piney-world/src/world/people.rs, crates/piney-game/src/session/tests/own_counters.rs, mods/peddler/peddler.lua
started: 2026-12-27T07:45:27-07:00
took: 50m
---

# 819. The game's shop and trades for a mod, and people who look like the party

A person of a mod's own can have the looks of anyone in the party or the story, and any menu of
a mod's can be a shop or a set of trades on the game's own pages
([counters.md](../docs/port/counters.md), [people.md](../docs/port/people.md)): `shop`, `trade`
and `look = { member = 15 }`.

**The game's pages take a rule's goods; none are drawn anew.** `BuyMenu` (52) reads its stock
from the merchant the list before it was opened on, `TradeMenu` (48) and `TradeSubMenu` (49)
their offers from `cmndTargetPrev`. The rule's menu (100, 101) stands in as that list: it has its
say, goes on to the page, and is what the page goes back to. `own_page` tells the page whose
goods it has. A purchase and a trade are told to `menu_answered` as they are made, leaving as no
value, so a script knows a sale from a visit.

**An offer is written as the fourteen trading characters' are**, one item for up to three
(`tpcTradeList`), and goes through the same rows, stars and refusals. What is about the other
one is left out: the count of trades, what they think of Kite, and the entry taken off their
list. Those characters say what they want in Talk; a mod's trader may be nobody at all, so the
page's help says it under the offer.

**The party's files have steps of their own.** `npcTbl`'s rows for the story's characters name
one clip for standing, walking and running, since no event has them walk, and the .hack//SIGN
rows (159 to 167) on America's Infection name `nut0`, which their files there do not have. Every
one of those files has `nut2` or `nut4`, `wal0` and `run0`, but for Aura's, who has no steps. So a
row whose clips are all the same or missing gets the file's own. A member's look is `charTbl`'s file and size
with the weapon `spcParam` has in their hand, or their first one if they have not joined.

mods/peddler is Marl, in Mac Anu and Dun Loireag, with three things to buy and two trades that
can each be made once.

## Checks

`session/tests/own_counters.rs`:

- `a_rules_goods_are_on_the_games_pages`, on two American and two Japanese discs: bought, traded
  and left by the buttons, with the gold, the bag and all that the rule is told. An item no disc
  has is left out.
- `the_peddler_sells_and_trades`: the example played in a town on Infection and Japan's
  Mutation. The world goes on again after each page, and a trade made is not there the next
  time.
- `a_person_may_look_like_any_of_the_party`, on all eight discs: every member and every row
  128 to 137 and 159 to 174 stands in a field, each with clips its file has.

The harnesses of the shops, the trades, Talk and the towns against the discs' code pass as
before.

**Still unknown:** whether players want a mod's shop to buy from Kite as well, which the game's Sell page would do
