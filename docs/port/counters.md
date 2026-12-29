---
title: A mod's own shop and trades
status: solid
volumes: all
covers: piney_rules::menu (Page, Counter, Swap, Sold), piney_mods::counters (shop, trade, open_page), piney_fieldui::menus::own (own_page, passed, dealt), piney_fieldui::menus::shop (wares), piney_fieldui::menus::trade (Trader::of_rule), mods/peddler, mods/pocket-haven
worklog: 819, 868
---

# A mod's own shop and trades

Not the game's. A [mod](mods.md) can open the page the game's shops sell on with goods and
prices of its own, and the pages on which Kite trades with a player character, with what it
gives and what it asks for. It can open the game's other counters too: where Kite sells,
where Elf's Haven keeps his things and where the Recorder saves. They look and work as the
game's do, on every disc.

```lua
function operate(e)
    if e.target.what == "Person" and e.target.who == "peddler" then
        shop({
            name = "goods",
            speaker = "Marl",
            says = "Have a look.",
            sells = { { 10, 5 }, { cat = 13, id = 2, price = 80 } },
        })
    end
end
```

They can be opened wherever a [menu](menus.md) can, by [someone](people.md) or by nobody at
all, and like a menu they come up as soon as the player could open PERSONAL. An item is its
category and its number; `game_table("battle.item_r.*.name")` and its like
([tables.md](tables.md)) list them.

[mods/peddler](../../mods/peddler) is a whole one.

## A shop

| field of `shop{ }` | |
| --- | --- |
| `sells` | what is for sale, from the top, at most 256: `{ cat, id }` for what the game asks for it, or `{ cat = , id = , price = }` |
| `name` | what `menu_answered` calls it. Without one the mod is told nothing |
| `speaker`, `says` | what is said before the page comes up, as in [a menu](menus.md#menu) |

`menu_answered` is told of everything that is bought, with `value` a table of `cat`, `id`,
`count` and `price`, the whole sum; and with no value as the player leaves. The gold and the
item have changed hands by then.

Other mods and rules hear of the page as of any shop's: `shop_listed`, whose `shop` is
`"Own"`, and `item_got`.

## Trades

| field of `trade{ }` | |
| --- | --- |
| `offers` | the trades, from the top, at most 16, each a table as below |
| `speaker` | the name over the offers. Without one it is that of whom the player has spoken to |
| `name`, `says` | as for a shop |

| field of an offer | |
| --- | --- |
| `gives` | what Kite gets: `{ cat, id }`, or `{ cat, id, count }` |
| `wants` | what it takes, a list of up to three such items. With none it is a present |
| `value` | what `menu_answered` is told: a text, a number or a table. Without one, the offer's place in the list, 1 for the first |

The player picks an offer, puts what is asked for on the other side and agrees. Under the
offer's name stands what it asks for; the game has its trading characters say so when they
are spoken to. Once a trade is made the page closes and `menu_answered` is told its `value`;
when the player leaves without one, it is told none.

An offer is there again the next time the script gives it. To have one only once, note it in
`this.saved` and leave it out.

An item the disc does not have is not shown, nor a trade that has one in it. Key items
cannot be traded, as in the game.

## The game's own counters

```lua
open_page({ page = "Deposit", speaker = "Marl", says = "I will look after it." })
```

| field of `open_page{ }` | |
| --- | --- |
| `page` | `"Sell"`; `"Deposit"` and `"Withdraw"`, Elf's Haven's Store Items and Withdraw Items; `"Save"`, the Recorder's |
| `name`, `speaker`, `says` | as for a shop |

The page is the game's, with what Kite has and what is kept for him; nothing of it is the mod's
to say. `menu_answered` is told of everything that is sold, as of what is bought in a shop (`price` is
what Kite got), and of everything put in or taken out, a table of `cat`, `id` and `count`;
and with no value as the player leaves. That a game was saved is not told.

A page is opened for one errand. A keeper who offers several has a [menu](menus.md) with a row
for each, and opens the page in `menu_answered`; the game's own names of them are
`game_table("fieldui.elements.54.name")` and the like (51 to sell, 53 to save, 54 and 55 for Elf's
Haven; 49, 51, 52 and 53 on Japan's discs), in the disc's language. [mods/pocket-haven](../../mods/pocket-haven) puts three such
rows into PERSONAL, so that things can be kept and a game saved in the middle of a dungeon. The
save is the one a Recorder writes: it loads on the desktop.

## In the port

A shop and a trade are menus (`Action::Menu`) with a `page` that is not their own rows. The
rule's menu speaks, then goes on to the game's: `BuyMenu` (52) or `TradeMenu` (48) with
`TradeSubMenu` (49), whose list it stands in as the one they came from. So their cancel leads
back to it, and it tells the rule and closes, or goes back to PERSONAL where the menu was
opened from there. `own_page` is how the two know: `BuyMenu` takes its stock from it in place
of the merchant's (`wares`), and `TradeMenu` its trader, whose offers are written as the
fourteen trading characters' are (`tpcTradeList`: one item for up to three).

The other counters (`Page::Counter`) are the game's `SellMenu` (51), `RecordMenu` (53),
`ItemDepositMenu` (54) and `ItemDrawMenu` (55), opened the same way. Each has the one it was
opened on for the target again as it closes; for a rule's there is nobody (`target_again`).

What the game does with the one it trades with, the count of trades and the offer taken off
their list, is left out: there is nobody it could be about. The world stands still behind
the pages, also where someone of the rule's was spoken to with the world going on.

`session/tests/own_counters.rs` buys, trades and leaves by the buttons on four discs,
and plays mods/peddler in a town. `own_pages.rs` keeps things, takes them out and saves by the
rows of mods/pocket-haven in a field, and sells to a rule.
