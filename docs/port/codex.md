---
title: piney-codex, the player's reference
status: partial
volumes: all
covers: crates/piney-codex (Codex, items, keywords, enemies, members, skills, sources, trades, describe, text), the console's items and gate, piney_data::area::field_attr, piney_data::field::skies, piney_data::dungeon::story_floors, piney_data::dungeon::random_floors, piney_data::world::grown_grunty, piney_battle::param::job_weapon, piney_battle::item::stock_end, piney_battle::item::npc_trade_row, piney_battle::item::gift_wanted, piney_battle::item::trade_rate_slot, piney_battle::exp::area_entry, piney_battle::restock::town_pick_limit
worklog: 624, 625, 626, 627, 628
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
| a trade offer | `spcDefTradeList` (members 1-17, 1-20), `npcDefTradeList` | entries with a count above 0; a PC's row by `piney_battle::item::npc_trade_row(volume, id)` (from Mutation on the six NPCs 181, 180, 182, 183, 121, 120 rows 48-53, MUT main 0x0017aa60), for the ids of `npcTbl` from 30 that are not trading PCs |
| a trading PC | `tpcTradeList[id - 66]`, ids 66-79 | trade k: what it gives, then up to three items it wants; offered while the PC's first trade names an item (`InitTradeItem` sets every `tpcTradeListSW[j][k]` from trade 0) |

## What takes an item

| use | table |
| --- | --- |
| a trading PC's trade, as one of the items it wants | `tpcTradeList` |
| a member's wanted gift | `piney_battle::item::gift_wanted`: Infection's one written in its code (member 1, item 14 10); from Mutation on the wanted gifts, members 1-20 (MUT main 0x0035f850), worth 50000 unless it is equipment the member carries or wears (`weighed_worth`) |
| a Grunty's food: its six stats | `foodTbl`, key items 26 on |

## Keywords

`Keywords` holds the volume's keywords (`word_a1` .. `word_c4`, each with its
slot, group, priority and what it pins) and story areas (`eventAreaInfo`,
the rows the lookups search: each with its server, its address as word ids
where all three are keywords, and `IsProtectArea`). `Keywords::area(server,
[a, b, c])` makes an address's area as the game does:

| what | how |
| --- | --- |
| the attributes, the seeds, the story area | `piney_data::area::sim_generate_code` on the server, the save flag area 71 reads clear |
| the element | `GetFieldAttrb` (`piney_data::area::field_attr`, shared with the field UI and the world) |
| the weather and time | `GetWeather`, `GetTime` of the field type and sky (`piney_data::field::skies`, shared with the world) |
| the battle level | the gate screen's: `ccAnalyzeEnemyList` on list type 6 at the story area's `enemy` (by the level where it has none, held at 0), else on the element's list at `25 (areaLevel - 1) + 10 + enemyOfs` |
| the places | the field (`ccGame.floor` -1), or for field type 4 the lake its gate leads into (`game.dungeon` 0, floor 0, a lake type: one floor); then each floor of the dungeon below (`game.dungeon` 0, or 1 under a lake) |
| the floors | a story area's dungeon where `EditDungeon` has one for it (`DUNGEON::DUNGEON` clears `isEventArea` for a lake): floor 0 and each floor below one with stairs down, `MakeFloor` looking on every one of `edit_floor_count(event)` but the last (`piney_data::dungeon::story_floors`; area 108 has ten on every volume, area 125 fifteen from Mutation on); else `Generate`'s: `dungeonData[dungeonSize].levelMax`, four for the first word 131, one for the lake types (`piney_data::dungeon::random_floors`, which `generate` calls) |
| the enemies of each place | `ccRegisterDifficultyEnemy` then `ccRegisterEnemyList` (`piney_battle::entry::difficulty`, `list_rows`) with the place's `ccGame.area` and `floor` and `dungeonType[game.dungeon]` (`SetDungeonTypeFromField`'s, its save flag clear); past a list's end Infection reads on into the next list, the later volumes hold at its last three rows (`list_rows`) |
| the items of each place | `AreaItem` (`piney_battle::exp::area_entry`, `list_entry`, which `area_item` calls): entries `base + floor + 1 + rand() % 5` (at most 129) of each area list at `server * 6 + element` or `server`, 0 outside it; `base` the story area's `item` in a story area, else `25 (areaLevel - 1) + 10 + itemOfs` |
| the field | `piney_data::field::generate` from `fieldSeed`, the field type, the sky, ground, objects, the story area and `IsProtectArea`; none for field type 4 |

`field_map` draws a generated field's 80 x 80 height cells for the
launcher: shaded by height, objects' chips brown, the dungeon's entrance red,
the start yellow. It is the generator's output, not a picture the game
draws.

Two things the tables do that a reader may not expect: a few story areas
share their address and server with an earlier row, and the address makes
the earlier one (`ccCheckEventAreaNum` takes the first); and a few slots
hold one keyword's text twice under two ids, which make different areas
(the code is made of ids). `Keywords::parse_address` takes three keywords
in order (a keyword may be two words, so every split is tried; the first
id of a text wins) or three ids; `Area::console` writes the console line
with ids where a text is held twice.

Each story area's lists, at each place, are in the items' index as
`Source::StoryArea`, linked to the area.

## Enemies, skills and characters

`Codex::enemies` is `enemyTbl`'s rows (an enemy's index is its row, as the
area lists name it) then `bossTbl`'s, each with its level, HP, SP, protect
(`maxPP`, broken before a Data Drain), the non-zero battle abilities,
elements and tolerances, its attacks' and skills' names
(`EnemySkillParam`), the two spells it casts (`mag0`, `mag1`, `skillTbl`
ids) and its Data Drain items (`item[3]`). `piney_battle::drain` picks
among those by a roll of `rand() % 100` plus half the bracelet's infection
(plus 60 for 2128 Drain and Drain Heart): the target aimed at gives
`item[0]` below 50, `item[1]` from 50, `item[2]` from 96 (common,
uncommon, rare); a boss always `item[0]`. The game gives code 0 as the item
it codes (category 0 row 0); a code below 0 is none. The rows' own
experience and gold are mostly 0 (a kill's experience is `expCalcTbl`'s by
the level difference), and are said only where set.

What the battle code reads of a row beyond those, and the page says:

| field | rule (crates/piney-battle) |
| --- | --- |
| protect | `maxPP` (below 0: no gauge), `pDefPP`, `mDefPP`: a live hit fills the gauge by ceil(a² / 2d) times the hit rate over 100 (a boss: 80), at least 1, plus the elements' damage, times the skill's rate, with `a` the attack plus the skill's and `d` the protect defence of the hit's kind (`damage::protect`); full, it breaks for 300 frames, not on an enemy's killing blow; it returns at half (a boss at half, from its second return three quarters, `calc_real`); a drained form's never fills (`check_drain_enemy`, the first row of its race) |
| guards | `exdefense` bits 0x1 physical, 0x2 magic, 0x4-0x80 the six elements: no damage, so no protect, from a skill of a guarded kind while the defence against it is not lowered below the row's (`CalcBattleDamage`; Infection keeps the whole mask while one guard holds, the later volumes the held ones, the same answer for the damage); bit 0x100 turns them off from Mutation on (no row sets it) |
| added effects | `beff`: on a physical hit by an attack that costs no SP, critical (double), dying (at least three quarters of the target's HP, not a boss), drain HP and SP (half the damage), each at `rand() % 100 <= value`; no damage reads the attacker's own value when the target has it (`battle_effects`) |
| behaviour | `ccEnemyThinkParam`: `targetType` (0 nearest in sight, 1 least HP, 2 lowest level, else the first), `viewRange`, `area` and `territory` (how far from where it appeared it turns back, and to where), `maxSpd`, `attackDelay` plus 8 frames for each enemy fighting (`setInterval`) |
| drained form | `ccGetDrainId`: a middle boss's base form (`gold`, which is then no gold), else the first row of its race, rows 203-206 row 203 (`enemy_ai::drain_id_of`) |

Left out: `anmSpd` (an animation rate), `atkRangeA`-`C` (when it
closes in and strikes, units of the world with no reference a player
has), the attacks' own skill rows (`EnemySkillParam`'s `atc`/`ski`
`SkillParam`s past their names), `entry` (the spawn constructor) and the
bosses' AI (each boss has its own code, docs/engine/boss.md).

Where an enemy appears (`Codex::seen`): each story area's places, from its
own area, and each server's lists by element (`ccEnemyListInfo` types 0-5)
that hold it, which generated areas on that server draw from by their
level. Each enemy's Data Drain items are in the items' index
(`Source::Drain`), and each skill's casters are found from the enemies
(`enemies_with_skill`).

`Codex::members` is `charTbl` (0 Kite): class (`job`, which the game's
party menu names by `statusClassStr[job]`, the order of `Job`), level, HP,
SP, stats, what it wears (head, body, hands, legs, then its class's
weapon), and what each level adds (`LevelUpParamTbl`); its starting items,
trade offers and wanted gifts come from the items' index.

## Wanted gifts

`gift_wanted` is the game's check, shared with `PresentMenu`
(`piney-fieldui`'s `inf_worth` and `weighed_worth` call it). Infection's
weighs a gift by its price at the member's rate (in tenths) and has one
wanted gift in its code; from Mutation on a wanted gift is worth 50000
unless it is equipment the member carries or wears. The table's unused
entries are id -1, category -1 (`ff ff ff 00`), which match nothing; but
members 18-20's rows on Mutation and Outbreak are all zero bytes (MUT
main 0x0035fc90-0x0035fd4f, up to the next symbol at 0x0035fd50; OUT the
same three rows), and the check compares category and id alone, so item
0 0 is wanted by them. The page says so on the member instead of listing
it as chosen (`sources::blank_gift_row`). Quarantine fills those rows.

## Trades

`Codex::traders` holds every PC with something to trade, by `npcTbl` id,
and `Codex::ladders` what a town's pick reads:

| kind | who | list | where |
| --- | --- | --- | --- |
| walking PC | ids 30-65, and from Mutation on the rows past the fifty (`walk_extra_rows`: 180-183, 120, 121) | `npcTradeList[npc_trade_row]`, offered when it holds an item; `sw` puts an entry back on each `SetTradeItemTown`, else it is traded once; the trade is made when the offer's price times count times the PC's rate for its kind (`npcTradeRateTbl`, `trade_rate_slot`'s order) is at least the taken item's | `ccRegisterRandomNpc` draws a root town's walking PCs at random on each visit among the fifty (`WALKING_PCS`, 30-79) and, from Mutation on, the extra rows whose event is done (`EXTRA_WALKER_EVENTS`): any town |
| trading PC | 66-79 | `tpcTradeList[id - 66]`: three swaps, each what it gives and up to three items it wants; each once (`tpcTradeListSW` cleared), all open from a new game when the first gives an item | among the fifty, as above |
| grown Grunty | 145-153 | rows 36-44, as a walking PC's (`OtonainuMenu`'s Trade) | the pens of the towns `ccSetChibiGuso` places it in (`grown_grunty`: 145 in towns 1-4, 144 + 2t and 145 + 2t in town t) once a Grunty raised there has grown into it |

Who has a Trade at all is `PcMenu`'s rule (`piney_battle::item::pc_trades`,
shared with the menu): Talk and Trade for the walking PCs 30-65, the
trading PCs and, from Mutation on, 120, 121 and 180-183; one row, Talk,
for anyone else (its list is never offered, though from Mutation on ids
80-83 would read rows 50-53, which are the later NPCs'); a grown Grunty's
`OtonainuMenu` has Talk and Trade.

The town's pick (`set_trade_item_town`, `town_pick`): on each scene set-up
that restocks the trades (entering a town; leaving one for a field or
dungeon) each `npcTradeList` row, on an odd `rand()`, gets in slot 15 a
piece of category `rand() % 10`: Kite's own (his weapon's row in `feTbl[0]`
for any weapon, his armour's in `feTbl[cat]`) among the first
`f_limitTbl[10 + server]` rows (`[15 + server]` for category 2,
`town_pick_limit`), moved by `rand() % 4 - 1`, held within 0 and that
count; `feTbl[cat]`'s piece there, unless slots 0-14 have it. So rows 0 to
the count can be given; the page shows each category's ladder with a mark
per server.

## Wording

`describe` words each detail for players as `Section`s of `Part`s: lines
of `Piece`s (text, or a `Link` to an item, skill, enemy, area, trading PC or character) and
`Table`s (a row per thing, a column per place, a mark where it is). What
repeats is folded: an item's six element lists of a server are one line,
a story area's places one line with their floors as ranges ("the field
and floors 1-4"), every start and every trader one line; an area's
enemies one table, each kind of box's treasure one table. Words a player
does not know are left out or said plainly: no table names, row numbers or
offsets (an area's field is its hills and scenery, a word's pins are "the
area level (2)", "the enemies' strength (-6)").

## The console's gate

`gate A B C` runs the Chaos Gate's own warp (`Pending::Words`,
`WORLD_MAN::SetGenerateCode`, the change of scene a gate's Warp makes)
to the area the address makes on the server the party is on, from any
town, field or dungeon. It skips what the gate's menu checks first: that
the player holds the words, and `ccEvent::CheckAreaCode`.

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

- Items given by events (the scripts' `AddItem`) and by the Book of
  1000's rewards are not listed: they are not in these tables.
- Which event places a story PC, and so in which town or area it stands:
  that is in the event scripts' `entry` instructions (type 3, the PC's id
  as the code) and the event's own place, which the reference does not
  read (it reads `PINEY/TABLES` only); `piney_event`'s IR of each script
  holds both.
- A generated area's lists are given forward (an address's area lists its
  items); only the story areas, which are fixed, are listed from the item.
  The positions a random address reaches depend on its words' area level
  and item offset and the seeded draws.
- Area 71's other record (the save flag) and the dungeon types' save flag
  are read clear.
