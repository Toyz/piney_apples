---
title: piney-codex, the player's reference
status: partial
volumes: all
covers: crates/piney-codex (Codex, items, skills, sources, text), the console's items, piney_battle::param::job_weapon, piney_battle::item::stock_end, piney_battle::item::npc_trade_row
worklog: 624
---

# piney-codex, the player's reference

`piney-codex` turns a volume's tables, as the build holds them
(`PINEY/TABLES`, read through `piney_data::store`), into a typed,
cross-linked reference for players: every item and piece of equipment with
the ids the console's `item CAT ID [N]` takes, what it does, where it comes
from and what takes it. The launcher's Database page
([launcher](launcher.md#database)) and the game console's `items [TEXT]`
read it. It depends on `piney-data` and `piney-battle` (whose only
dependencies are `piney-data` and `piney-input`); it holds no game text:
every name and line comes from the build.

## Entry points

```
Codex::of(volume)          the volume's, from the tables the store reads
Codex::open(volume, disc)  a build's .disc registered first; Err for a disc
                           without PINEY/TABLES/battle.bin or a table that
                           does not load (the panic caught)
Codex::item(ItemId)        a row; items are kept in ItemId's order
Codex::search(text, cat)   by name (any case) or CAT ID, in a category or all
Codex::sources(id)         where an item comes from
Codex::uses(id)            what takes it
Codex::describe_*          a source, use or detail as a line of Pieces
                           (text, or a Link to an item or skill)
```

## Items

| category | rows | table |
| ---: | --- | --- |
| 0-5 | weapons by job: Twin Blade, Blademaster, Heavy Blade, Heavy Axe, Long Arm, Wavemaster | `equipmentWeapon1Tbl`-`6Tbl` |
| 6-9 | head, body, hand and leg armour | `equipmentHeadTbl`, `BodyTbl`, `ArmTbl`, `LegTbl` |
| 10 | recovery | `itemTblR` |
| 11 | scrolls | `itemTblD` |
| 12 | books | `itemTblU` |
| 13 | tools | `itemTblX` |
| 14 | treasure (trade items; using one does nothing) | `itemTblT` |
| 15 | key items, counted in `impItemList` (the console's `item 15 ID` adds there) | `itemTblE` |

The job names are the port's labels in the order of the game's class
table; the armour's comment lines name the classes that cannot wear a
level 2 piece (Wavemaster) and a level 3 one (Twin Blade, Long Arm,
Wavemaster), which is that order under the wearing rule below.

Each row: `name`, `price` (`ccGetItemPrice`), the comment's three lines
(`str`, empty ones at the end dropped), and

- **equipment** (`ccEquipmentParam`): `level` (+0x38), the classes that
  wear it, the non-zero stats of `elm` (+0x0a: the eight battle abilities,
  the six elements, the two tolerances), the non-zero added effects of
  `beff` (+0x2a: life drain, skill drain, critical hit, death, no damage)
  and the skills of `skillID[3]` (+0x3a, -1 none);
- **items** (`ccItemParam`): the skill `skillID` (+0x08, -1 none) casts,
  and `ccCheckItemUseful`'s answer (never, on a target, at once).

A class wears a piece whose `level` is at most its own (`EquipmentMenu`,
`piney_battle::param::job_weapon`: 2, 3, 3, 3, 2, 1 for jobs 0-5); a weapon
only in its own job's category. A shop pays half the price, toward zero
(`SellMenu`); key items are not in the bag a shop buys from.

## Where an item comes from

| source | table | rule |
| --- | --- | --- |
| a town's item, weapon or magic shop | `itemShopItemList`, `equipShopItemList`, `magicShopItemList`, by server | stock up to the first code of 0 or below on Infection, below 0 from Mutation (`piney_battle::item::stock_end`); server n is town n (`@1489`) |
| an area list | `ItemBoxList`, `DangerItemBoxList`, `areaItemList`, `idolItemList` by `server * 6 + element`; `SukaItemBoxList`, `idolSubItemList` by server | the positions (0-129) the item fills; `AreaItem` takes the area's item level plus the floor plus `rand() % 5` |
| a time attack idol | `timeIdolItem` | by place |
| a new game | `playerDefaultItemList`, `playerDefaultImportantItemList` (Kite), `spcDefaultItemList` rows 1-17 | entries with a count above 0 |
| a trade offer | `spcDefTradeList` (members 1-17, 1-20), `npcDefTradeList` | entries with a count above 0; a PC's row by `piney_battle::item::npc_trade_row(id)`, for the ids of `npcTbl` from 30 that are not trading PCs |
| a trading PC | `tpcTradeList[id - 66]`, ids 66-79 | trade k: what it gives, then up to three items it wants; offered while the PC's first trade names an item (`InitTradeItem` sets every `tpcTradeListSW[j][k]` from trade 0) |

## What takes an item

| use | table |
| --- | --- |
| a trading PC's trade, as one of the items it wants | `tpcTradeList` |
| a member's wanted gift (worth 50000 unless it is equipment the member has) | the wanted gifts, members 1-20 (MUT main 0x0035f850) |
| a Grunty's food: its six stats | `foodTbl`, key items 26 on |

## Text

The generated tables hold the game's text as Rust strings
(`piney_data::tables::sjis`); `text::Text` reads what `ccKanji::Disp`
makes of the escapes ([font](../engine/font.md)): `#R #G #B #Y` colour
what follows until `#W` (any other `#x` ends the colour), `#0` is Kite and
`#1` the player's name, `%0`-`%8` are Δ Λ Σ Ω Θ ○ △ □ ×, `%9%A` one ★,
`%B%C` one ⊘, `%D` ‘, `%E` ®, `%F` and `%G` blanks, `%%` and `%#`
themselves, any other `%x` nothing. Full-width letters read as ASCII and
the ideographic space as a space; a glyph of the game's font that Unicode
does not assign (kept as U+F0000 plus its code) reads as `_`, as the game
draws it. `Text::ascii` gives the console's font a near ASCII letter or
`?`.

## The console's items

`items` with no text lists the sixteen categories with their row counts;
`items N` (0-15) a whole category; `items CAT ID` the row with its comment;
any other text the rows whose name has it. Rows are two columns, the
console line and the name with its price, at most 40 at a time. The codex
is built at the first `items` from the tables the game has loaded.

## Unknown

- Items given by events (the scripts' `AddItem`), by enemies and Data
  Drain, by the random equipment a town's walking PCs add to their offers
  (`SetTradeItemTown`, from Kite's own gear) and by the Book of 1000's
  rewards are not listed: they are not in these tables.
- Which town each walking or trading PC stands in is not in these tables;
  a PC is named by `npcTbl` and its id.
- The area lists are given by server, element and position, not yet by the
  areas (keyword addresses) whose item level reaches those positions.
