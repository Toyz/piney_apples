---
number: 624
title: An item reference for players: piney-codex, the launcher's Database page and the console's items
date: 2026-12-01
area: ui, battle, content, tooling
files: crates/piney-codex/src/lib.rs, crates/piney-codex/src/items.rs, crates/piney-codex/src/sources.rs, crates/piney-codex/src/text.rs, crates/piney-launcher/src/app/database.rs, crates/piney-game/src/session.rs
started: 2026-12-01T15:25:18-07:00
took: 40m
---

# 624. An item reference for players: piney-codex, the launcher's Database page and the console's items

GitHub issue #82 asked where the ids for the console's `item CAT ID [N]`
are. There was nowhere: the console took two numbers and the tables behind
them were only in the build. A new crate, `crates/piney-codex`, now reads a
volume's item and equipment tables from the build into a typed, linked
reference; the launcher shows it on a new Database page and the game's
console lists it with `items [TEXT]`. The reference is
[docs/port/codex.md](../docs/port/codex.md); the page is in
[docs/port/launcher.md](../docs/port/launcher.md#database).

## The crate

`piney-codex` depends on `piney-data` and `piney-battle` only (the latter on
`piney-data` and `piney-input`, so nothing of the renderer). It reads the
generated tables straight from the store (`battle`, `fieldui`, `newgame`,
`loaddisp`), not through `piney_battle::Tables::of`, which would also load
`party_chat` and build the rules' copies. The text in those tables is
already UTF-8 (`piney_data::tables::sjis`); no Shift-JIS decoder was
needed. What was missing is what `ccKanji::Disp` makes of the escapes, and
`text::Text` reads them as docs/engine/font.md's glyph table has them:
across the four volumes' item, equipment and skill text the escapes met are
`#Y` and `#W` (827 each, the comment lines' highlighted words), `#e` (4, in
one row's scrambled comment) and `%B%C` (744, the prohibition sign before
the classes a piece of armour is not for).

`Codex` holds every row of the sixteen categories in `ItemId` order (1,199
rows on Infection, a few more from Mutation on), the skills, and an index of
sources and uses built once. The categories are an enum (`Weapon(Job)`,
`Armour(Part)`, `Item(Kind)`); category 15, the key items, is listed, since
the console's `item 15 ID` adds to `impItemList` there. The job order was
checked against the tables rather than assumed: `charTbl` gives Kite job 0
and BlackRose job 2, and the armour comments' `%B%C: Wavemaster` on the
level 2 rows and `%B%C: Twin Blade/Long Arm/Wavemaster` on the level 3 rows
are exactly the classes `EquipmentMenu`'s limits (2, 3, 3, 3, 2, 1) leave
out. That limit table moved from piney-fieldui into
`piney_battle::param::job_weapon` so the codex and the menu share it; so did
`BuyMenu`'s end-of-stock rule (`piney_battle::item::stock_end`) and the
walking PCs' trade rows (`npc_trade_row`).

Sources read: the three shops' stock by town; the six area item lists by
server and element (or server), with the positions each item fills; the
time attack idols' rewards; a new game's bag for Kite and members 1-17; the
trade lists a new game copies and the trading PCs' (ids 66-79) trades.
Uses: the trading PCs' wants, the members' wanted gifts and the Grunties'
food (key items 26 on). Three things the first dump showed had to be
filtered to match the game: the default lists pad their unused entries with
`(0, 0, 0)` rather than -1, which read as "Amateur Blades x0" until entries
with a count of 0 were dropped; `tpcTradeList` has 24 rows but `TradeMenu`
reads it for ids 66-79 only, so rows 14-23 trade nothing; and an
`npcTradeList` row is listed only for an id `npcTbl` has. The wanted gifts
were left literal: `weighed_worth` compares category and id only, so the
zero padding there does make cat 0 id 0 a wanted gift, as the game has it.

## The page

The launcher's Database page has a button per built volume, a category
stepper, a search box, a virtual list (`uniform_list`) and the detail: the
console line with Copy, the comment in the game's colours, price and sell
price, what it does, where it comes from and what takes it, with every item
and skill named a link (`InteractiveText` ranges; for the pad, the links are
focus targets lit in place). The codex is built on a thread by
`Codex::open`, which checks the `.disc` has `PINEY/TABLES/battle.bin` and
catches a panic in the tables' reading, and kept for the run.

Checked in an isolated nested KWin (its own Xwayland, home and DBus; keys
by xdotool to `:2` only) against a fresh four-disc build made with this
binary in `/mnt/data/claude/scratch/items` (about two minutes by its files'
times): the page opens on Infection, the keys move the list, typing
searches, Copy put `item 10 1` on the clipboard, which Ctrl+V pasted back
into the search box inside the session, finding the row; a skill link
showed the skill and its "Given by" link came back to the item; the volume
buttons and the category stepper took clicks. Resident memory of the
launcher (VmRSS, RssAnon):

| state | resident | anonymous |
| --- | ---: | ---: |
| idle on the Library | 318.8 MB | 80.5 MB |
| Database open, Infection read | 329.1 MB | 85.9 MB |
| Mutation read too | 333.7 MB | 90.4 MB |
| Outbreak too | 338.2 MB | 94.9 MB |
| all four | 343.0 MB | 99.7 MB |
| 30 s later | 343.6 MB | 100.3 MB |

So a volume's reference costs about 4.5 MB, nearly all of it the store's
tables, which the store keeps for the run as it does in the game.

## The console

`items` lists the sixteen categories with their counts, `items N` a
category, `items CAT ID` one row with its comment, any other text the rows
whose name has it (any case), 40 at most, in `help`'s two columns: the
console line, then the name and price in ASCII for the console's font. The
codex is built at the first `items`.

Tests: `piney-codex` (`every_volume_reads`, `search_by_name_and_id`, the
text decoder's and the categories' own), the launcher's `database` tests
(`filtering_keeps_the_choice`, `links_lead_to_rows_and_skills`) and its
others, `session::tests::items_lists_the_ids`, and piney-fieldui's shop,
trade, equipment and new game tests and piney-battle's item tests after the
moves. The data tests skip on a machine without the tools' tables.

**Still unknown:**
- the items events give (the scripts' `AddItem`), enemies drop and Data Drain gives, which are not in these tables; the enemy side comes with the enemies' kind
- which town each walking and trading PC stands in; the tables name a PC only by `npcTbl` and its id
- which keyword addresses reach each area list position, which needs the area generator's item level per address (the keywords' kind)
