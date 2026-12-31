---
title: piney-codex, the player's reference
status: partial
volumes: all
covers: crates/piney-codex (Codex, items, keywords, enemies, members, skills, sources, trades, describe, text, spring, story), the console's items and gate, piney_data::area::field_attr, piney_data::field::skies, piney_data::dungeon::story_floors, piney_data::dungeon::random_floors, piney_data::world::grown_grunty, piney_battle::param::job_weapon, piney_battle::rules::item::stock_end, piney_battle::rules::item::npc_trade_row, piney_battle::rules::item::gift_wanted, piney_battle::rules::item::trade_rate_slot, piney_battle::rules::exp::area_entry, piney_battle::rules::restock::town_pick_limit, piney_battle::rules::spring, piney_battle::boss::fight_rows, piney_event::official::read_events, piney_data::store::disc, piney_data::store::work_image
worklog: 624, 625, 626, 627, 628, 640, 718, 748, 891
---

# piney-codex, the player's reference

`piney-codex` turns a volume's tables, as the build holds them
(`PINEY/TABLES`, read through `piney_data::store`), into a typed,
cross-linked reference for players: every item and piece of equipment with
the ids the console's `item CAT ID [N]` takes, what it does, where it comes
from and what takes it. The launcher's Database page
([launcher](launcher.md#database)) and the game console's `items [TEXT]`
read it. It depends on `piney-data`, `piney-battle` (whose only
dependencies are `piney-data` and `piney-input`) and `piney-event` (for
the event scripts' IR); it holds no game text: every name and line comes
from the build.

## Entry points

```
Codex::of(volume)          the volume's, from the tables the store reads
                           and the events of the registered disc (else
                           work/NAME/NAME.iso; none without either)
Codex::with_events(v, ev)  the same with the event scripts given
Codex::open(volume, disc)  a build's .disc registered first, its events
                           read (PINEY/EVENTS.EVS); Err for a disc
                           without PINEY/TABLES/battle.bin, events that do
                           not read, or a table that does not load (the
                           panic caught)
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
| a town's item, weapon or magic shop | `itemShopItemList`, `equipShopItemList`, `magicShopItemList`, by server | stock up to the first code of 0 or below on Infection, below 0 from Mutation (`piney_battle::rules::item::stock_end`); server n is town n (`@1489`) |
| an area list | `ItemBoxList`, `DangerItemBoxList`, `areaItemList`, `idolItemList` by `server * 6 + element`; `SukaItemBoxList`, `idolSubItemList` by server | the positions (0-129) the item fills; `AreaItem` takes the area's item level plus the floor plus `rand() % 5` |
| an area list of Japan's Vol. 1 | `areaItemList` by `server * 7 + element` for whatever is opened, its seventh row the story areas'; `idolItemList` by `server * 6 + element` | a story area's item level names the entry itself; elsewhere as above (`piney_battle::rules::exp::first_area_entry`, which the menus use too) |
| a time attack idol | `timeIdolItem` | by place |
| a new game | `playerDefaultItemList`, `playerDefaultImportantItemList` (Kite), `spcDefaultItemList` rows 1-17 | entries with a count above 0 |
| a trade offer | `spcDefTradeList` (members 1-17, 1-20), `npcDefTradeList` | entries with a count above 0; a PC's row by `piney_battle::rules::item::npc_trade_row(volume, id)` (from Mutation on the six NPCs 181, 180, 182, 183, 121, 120 rows 48-53, MUT main 0x0017aa60), for the ids of `npcTbl` from 30 that are not trading PCs |
| a trading PC | `tpcTradeList[id - 66]`, ids 66-79 | trade k: what it gives, then up to three items it wants; offered while the PC's first trade names an item (`InitTradeItem` sets every `tpcTradeListSW[j][k]` from trade 0) |
| a story event | the event scripts (`piney_event`'s IR) | each `item_add` and `item_add_menu` of the volume's own events (`n / 100` its index) and the mail events (400 on), to Kite or a member, with the place its block plays (below) |
| the Spring of Myst | `feTbl`, `f_limitTbl` | each piece it gives back for a known one, by the step of the sky; the Golden and Silver Axes for any piece (below) |
| a field, for a Grunty food | `GetFood()` by the kind of field (`piney_battle::enemy::entry::field_food`) | lies about its scenery (`WORLD::SetFood`); one food a kind (below), none with a lake for a field or on a story map |
| a dungeon's box place, for a Grunty food | `GetFood()` by the dungeon's type (`dungeon_food`) | of 100, 10 the Golden Egg and 20 the dungeon's food; in a lake 30 the lake's (`DUNGEON::SetItemBox`) |
| the Flag Race | `race::prizes`, `race::prizes_gone`, by server and result | from Mutation on, in the open towns with a ranch: ranks 1-3, a time less than a second behind the third (4), any other (0); once a rank's three are given, its other prize ([flag-race.md](../engine/flag-race.md)) |
| a breeder | `BreederMenu` (`breeder::PG_GIFT`) | the Grunty Flute (15 49), when a Grunty grows into a kind the town does not have while Kite has no flute |

## What takes an item

| use | table |
| --- | --- |
| a trading PC's trade, as one of the items it wants | `tpcTradeList` |
| a member's wanted gift | `piney_battle::rules::item::gift_wanted`: Infection's one written in its code (member 1, item 14 10), the same in Japan's Vol. 1; from Mutation on the wanted gifts, members 1-20 (MUT main 0x0035f850), worth 50000 unless it is equipment the member carries or wears (`weighed_worth`) |
| a Grunty's food: its six stats | `foodTbl`, key items 26 on |

## The kinds of field

`FieldKind` names `fieldType` for a player, after what stands in it (the
names are the port's), with its food and the food of the dungeon under it:

| type | name | food in the field | in its dungeon (type) |
| ---: | --- | --- | --- |
| 0 | lava field | 27 Grunt Mints | 40 Invisible Egg (2) |
| 1 | scorched battlefield | 28 Twilight Onion | 39 Bear Cat Egg (1) |
| 2 | cactus land | 29 Snaky Cactus | 41 Bloody Egg (3) |
| 3 | desert | 30 Oh No Melon | 41 Bloody Egg (3) |
| 4 | forest lake | the lake's boxes: 37 Piney Apple (8) | 40 Invisible Egg (2) |
| 5 | snowfield | 31 Cordyceps | 39 Bear Cat Egg (1) |
| 6 | ice field | 32 White Cherry | 39 Bear Cat Egg (1) |
| 7 | ruined fortress | 33 Root Vegetable | 38 Immature Egg (0) |
| 8 | red badlands | 34 La Pumpkin | 41 Bloody Egg (3) |
| 9 | autumn wood | 35 Mushroom | 40 Invisible Egg (2) |
| 10 | green meadow | 36 Mandragora | 38 Immature Egg (0) |

The foods are key items (category 15). A story area whose dungeon has a type
of its own (120, 66, 91, 16, 18, 21) has that type's food: the area's page
says which.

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
| the enemies of each place | `ccRegisterDifficultyEnemy` then `ccRegisterEnemyList` (`piney_battle::enemy::entry::difficulty`, `list_rows`) with the place's `ccGame.area` and `floor` and `dungeonType[game.dungeon]` (`SetDungeonTypeFromField`'s, its save flag clear); past a list's end Infection reads on into the next list, the later volumes hold at its last three rows (`list_rows`) |
| the items of each place | `AreaItem` (`piney_battle::rules::exp::area_entry`, `list_entry`, which `area_item` calls): entries `base + floor + 1 + rand() % 5` (at most 129) of each area list at `server * 6 + element` or `server`, 0 outside it; `base` the story area's `item` in a story area, else `25 (areaLevel - 1) + 10 + itemOfs` |
| the field | `piney_data::field::generate` from `fieldSeed`, the field type, the sky, ground, objects, the story area and `IsProtectArea`; none for field type 4 |

`field_map` draws a generated field's 80 x 80 height cells for the
launcher: shaded by height, objects' chips brown, the Spring of Myst blue,
the dungeon's entrance red, the start yellow. It is the generator's output, not a picture the game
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
ids) and its Data Drain items (`item[3]`). `piney_battle::rules::drain` picks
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
own area; each open server's lists by element (`ccEnemyListInfo` types
0-5) that hold it, which generated areas on that server draw from by their
level; each of the volume's events' `entry` of type 5 or 6 (PARAM enemies
of row CODE); each boss fight an event starts (`entry` type 7, its
`bossFunc` code) for every `bossTbl` row the fight reads
(`piney_battle::boss::fight_rows`: the constants its classes pass
`ccGetBossParam`, the same on every volume: Skeith 0; Innis 1, its
illusion 10; Magus 2, its leaf 11; Fidchell 3; Gorre 4, the brothers 40
and 41; Macha 5; Tarvos 6, its guards 42 and 43; Corbenik 7, 8, 9, its
seeds 44, barrier 48 and killer eyes 45-47; Cubia 12, 13, 13, 15 with
its level's cores 32 + 2 (level - 1) and gomoras 16 + 4 (level - 1) on);
and what a Data Drain leaves of a placed one. A row none of those reaches
says "Not placed in this volume's game" on its page.

Data Drain sources (`Source::Drain`) are only of enemies a player meets
and can drain (`sources::can_drain`: a protect gauge, `maxPP` 0 or more,
and not the first of its race, whose gauge never fills). The item's page
has them as a Data Drain section: a table, a row per name (rows sharing a
name merged, linked by the first, their levels listed), the odds as
marks, rare first, and where each is met in a few words. Item 0 0, which
the game gives for a drain list's 0, is said in one line with the count
should a drainable enemy hold it (none does on any volume). Each skill's
casters are the placed enemies among `enemies_with_skill`, each name
once; a list of more than eight names (casters, items, traders) is a
table of names.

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

Who has a Trade at all is `PcMenu`'s rule (`piney_battle::rules::item::pc_trades`,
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

## Servers

`Codex::servers` is the servers the gate can reach on the volume: Mac Anu
(a new save's `townMoveFlag`, `ccSaveData::Init`) and the town of every
`town_move` in the volume's events and the earlier volumes' (server n's
root town is town n, `@1489`; `GtTownMenu` lists `townMoveFlag`'s towns).
Infection opens Δ and Θ, Mutation Λ, Outbreak Σ, Quarantine Ω. Shops,
area lists, the servers' enemy lists and the spring's answers are of
those servers alone. A server is named by its symbol and root town
(`server_label`, "Δ Mac Anu", the town's name from `townNameTbl`); in a
sentence "the Δ Mac Anu server". The game's own gate list says " Δ
Server" (`gtTownMenuStr`).

## The Spring of Myst

`piney_battle::rules::spring` is `FountainMenu3`'s rule (gcmn 0x00548a00, steps
7 and 15), shared with `piney-fieldui`'s menu: the spring knows the first
`f_limitTbl[server + 10 from area level 4 + 5 for category 2]` rows of
`feTbl[category]` (the first equal id), and only the bag's categories 0-9
can be thrown in (`FountainMenu2`), so only equipment. Answered Neither, a
known piece comes back moved along its ladder by the area's `bgnum`
(weapons + 2 at 0 or 3, + 1 at 1 or 2, else - 1; armour - 1 at 0 or 3,
+ 1 at 1 or 2, else + 2), held within 0 and the limit, so the row at the
limit can come back though it is not known; an unknown piece comes back
with the Golden and Silver Axes (Heavy Axe 60 and 61, `0x3003c`,
`0x3003d`). Answered with an axe, the spring gives that axe alone.

| what | rule |
| --- | --- |
| in a lake | field type 4, the only one whose dungeon types are the lake's (`random[4]` 8, 2; `story[4]` 8, 2; `story_e[4]` 9, 6; types 8 and 9); the spring stands in the lake (`Area::spring`, `Place::Lake`), the dungeon is below it; the fixed types of events 120, 66, 91, 16, 18 and 21 are no lake |
| in a field | types 2, 3, 8, 9 and 10, which `WORLD::Generate` gives a lake (`Tables::lake_fields`): `WORLD::SetFood` puts the spring at it ([battle.md](../engine/battle.md)). A story area's field has it too, but not a map of the story's own |
| `bgnum` | `WORLD_MAN::GetBG`, the area's weather after `clamp_weather`: field types 2, 3 and 4 keep 0-3 and make the rest 0, types 8, 9 and 10 keep 0-7. The sky reads 0 fine by day, 1 fine by evening, 2 fine by night, 3 cloudy by day, 4 rain by day, 5 rain by night, 6 storm by day, 7 storm by night, the same for all six types; so weapons down and armour + 2 is rain and storms |
| story lakes | `eventAreaInfo`'s weather before the clamp: every story lake (33, 48, 70, 72, 89, 103, 111 where the volume has them) is 0 |

An item's Spring of Myst section says where it is known (servers and level
halves), what it gives back under each sky (links, with where it differs),
or that it brings both axes; an area's says where it stands and its sky, the steps, and each
ladder's known rows there with the furthest it gives back. Both the item
and what comes back are in the index (`Source::Spring`, `Source::SpringAxe`).

## Events

`Story::of` walks the volume's own events (and the mail events) as
`piney_event::Vm::set_current` applies their settings: `game_status` but
5 clears the scene; `scene`, `in_town`, `in_field` and `in_dungeon` set
the area, town (a field's or dungeon's server), field (the story area),
dungeon and floor; `in_point` names a room, not a place. A block's place
is its own scene or mode conditions, else the settings in force, else the
event's open conditions: a town, a story area's field, its lake or the
dungeon below it and a floor, the desktop (status 2) or the board (3).

- **Given** items: each `item_add` and `item_add_menu` (to Kite or a
  member, with its count), said on the item as "Given to Kite in story
  event N, in Mac Anu".
- **Placed** PCs: each `entry` of type 3, its code the PC's `npcTbl` id
  (type 2 a member, 4 the Administrator). `Codex::story_pcs` lists them;
  `pc_sections` says where each event stands one and links its trades;
  a trader's Where says it too. A PC that does not trade links as
  `Link::Pc`.
- **The Book of 1000** (the Ryu Books, key items 273-280) gives no bag
  item: its rewards are `bookItemList[hyItem]` through `BookAddItem`
  (category 1 a BGM, 2 a wallpaper, 4 a movie, and from Mutation on the
  last entry, 80), which ignores its `BOOKITEM` argument; no `GetBook*`,
  `GetBookItem` or `BookAddItem` (nor Outbreak's 0x0041e040 and
  Quarantine's 0x00310940, which call it) calls `AddItem` on any volume.

## Wording

Names are the tables' own: the corrupted rows' names (`EUCX1` and
`EUCX2`'s "Maga*umk\ro", the "X" rows' scrambled names) are bytes the
game keeps and draws as they are (ASCII `c` is glyph `c - 0x20`; the
font has `*` and `\`), not a decoding fault.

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

`gate A B C` runs the Chaos Gate's own warp (`SceneTo::Words`,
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

- A generated area's lists are given forward (an address's area lists its
  items); only the story areas, which are fixed, are listed from the item.
  The positions a random address reaches depend on its words' area level
  and item offset and the seeded draws.
- Area 71's other record (the save flag) and the dungeon types' save flag
  are read clear.
