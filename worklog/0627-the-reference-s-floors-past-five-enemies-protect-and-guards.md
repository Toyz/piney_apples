---
number: 627
title: The reference's floors past five, enemies' protect and guards, wanted gifts as the code reads them, and the town PCs' trades
date: 2026-12-01
area: world, battle, ui
files: crates/piney-codex/src/keywords.rs, crates/piney-codex/src/enemies.rs, crates/piney-codex/src/trades.rs, crates/piney-codex/src/describe.rs, crates/piney-codex/src/sources.rs, crates/piney-data/src/dungeon/story.rs, crates/piney-data/src/dungeon/random.rs, crates/piney-data/src/world.rs, crates/piney-battle/src/item.rs, crates/piney-battle/src/exp.rs, crates/piney-battle/src/restock.rs, crates/piney-fieldui/src/menus/trade.rs, crates/piney-fieldui/src/menus/talk.rs, crates/piney-launcher/src/app/database.rs, tools/test_fieldui_trade_rs.py
started: 2026-12-01T19:57:45-07:00
took: 1h 31m
---

# 627. The reference's floors past five, enemies' protect and guards, wanted gifts as the code reads them, and the town PCs' trades

Players sent four things about the Database page of [[624]]-[[626]]. Each
is answered from the port's own game code, and two port bugs in
`TradeMenu` turned up on the way.

## Floors past five

"Enemies and treasure stop at floor 5" was the codex's floor count:
`Keywords::area` took every area's floors from `dungeonData[dungeonSize]`
(`AreaCode::level_max`), whose largest row is five. That is what
`DUNGEON::Generate` makes of a generated dungeon only. A story area with
an `EditDungeon` row builds `edit_floor_count(event)` floors (ten, fifteen
for area 125 from Mutation on, [[550]]) and `MakeFloor` looks for stairs
down on every one but the last, so the floors a player walks are floor 0
and each one below a floor with stairs down. Every story area with an
`EditDungeon` row was wrong on every volume: area 108, the players'
example, has ten floors and was shown five; area 60 has rooms on three
and was shown four. Generated dungeons were off too: the first keyword
131 makes four floors whatever `dungeonData` says, a lake type one, and
field type 4 has no field but a lake (`game.dungeon` 0, one floor) whose
stairs lead into dungeon 1; the old list gave every floor the lake's type.

`piney_data::dungeon::story_floors` (from `real_map`'s down rooms, as the
runtime builds the story floors) and `random_floors` (which `generate`
now calls) give the count; the places are the field or the lake, then
each floor. A place's enemies are `ccRegisterDifficultyEnemy` with its own
`ccGame.area`, `floor` and `dungeonType[game.dungeon]`; its treasure is
`AreaItem` through `piney_battle::exp::area_entry` and `list_entry`,
which `area_item` calls too (the codex had its own copy of the index,
with a clamp at 0 the game does not have). Past a list's end the floors
show what the code reads: Infection reads on into the next list, the
later volumes hold at the last three rows (`list_rows`), so area 108's
floors 6-10 on Mutation repeat one set.

## Enemies' protect and the rest of a row

The page showed `maxPP` alone. `damage::protect` fills the gauge by
ceil(a² / 2d) times the hit rate over 100 (over 80 for a boss), at least
1, plus the elements' damage, times the skill's rate, `d` being `pDefPP`
or `mDefPP` by the hit's kind; full, it breaks for 300 frames, never on
an enemy's killing blow, and returns at half (a boss at half, three
quarters from its second return, `calc_real`); a drained form's never
fills. The Protect section says that with the gauge and both protect
defences. Also added: the guards (`exdefense`: no damage, hence no
protect, from a physical, magic or elemental attack while that defence is
not lowered below the row's; Infection's whole-mask rule and the later
volumes' held-bits rule give the same answer; bit 0x100, which turns them
off from Mutation on, is on no row), the added effects (`beff` as
`battle_effects` rolls them, `rand() % 100 <= value`: value + 1 in 100),
the behaviour (`ccEnemyThinkParam`: whom it goes for, sight, how far it
chases and where it returns, top speed, attack delay plus 8 frames per
enemy fighting), element and status resistances on lines of their own,
and the form a Data Drain leaves (`ccGetDrainId`, now `drain_id_of` over
the race counts; a middle boss's `gold` is its base form, so no gold is
printed for it). That closes [[626]]'s unknown on drained forms. Left
out: `anmSpd`, the attack ranges `atkRangeA`-`C` (world units a player has
nothing to compare with), the attacks' own skill rows, the spawn
constructor, and the bosses' AI, which is each boss's own code.

## Wanted gifts

Real data, but shown as if every volume read it. Infection's `inf_worth`
weighs a gift by its price at the member's rate and has one wanted gift
in its code (member 1, item 14 10); only from Mutation on does
`weighed_worth` read `gift_wants`. `piney_battle::item::gift_wanted` is
that check now, shared by both worths and the codex. In the bytes, unused
entries are `ff ff ff 00` (id -1, category -1) and match nothing, but rows
18-20 on Mutation and Outbreak are all zero (MUT main
0x0035fc90-0x0035fd4f; the table ends at the next symbol, 0x0035fd50;
Outbreak's three rows likewise), and the check compares category and id
alone, so item 0 0 is wanted by those members. The page says so once, as
a blank row's quirk, with what a wanted gift does (worth 50000 unless it
is equipment the member carries or wears). Quarantine fills those rows.
On Infection the one member with a wanted gift says it is worth 50000,
the most thanks, and how any other gift is weighed; the rest show
nothing.

## The town PCs' trades

A Trades tab lists every PC with a Trade, with where it stands, its
offers (back on each arrival in a town, or once), its rate per kind of
item, or its three swaps; and Random offers. Both gaps of [[624]]-[[626]]
are closed from the code:

- Where: `ccRegisterRandomNpc` draws a root town's walking PCs at random
  on each visit among the fifty (ids 30-79, the trading PCs among them)
  and, from Mutation on, the rows past them once their event is done
  (`EXTRA_WALKER_EVENTS`, moved to `piney_data::world`); no walking or
  trading PC has a town of its own. `ccSetChibiGuso` puts a grown Grunty
  in the pens of its kind's towns (`grown_grunty`, moved there and called
  by the world). Who has a Trade at all is `PcMenu`'s rule (`pc_trades`,
  shared with the menu): menu 22's items are Talk 47 and Trade 48, and any
  PC but the walking and trading ones gets one row, Talk.
- The random piece: `set_trade_item_town`'s pick on every `npcTradeList`
  row (the grown Grunties' too), with its odds (1 in 2 a row, the kind 1
  in 10, Kite's place moved -1 to +2 at 1 in 4, held at `f_limitTbl`'s
  count, `town_pick_limit`) and each kind's ladder (`feTbl[cat]`) as a
  table with a mark per server.

The bug: from Mutation on `TradeMenu` finds the six NPCs 181, 180, 182,
183, 121, 120 at rows 48-53 (MUT main 0x0017aa60; Outbreak and Quarantine
have the same code, found by its words) and reads their lists, and
members 18-20's, from the save's extension (`GetNpcTradeList` 0x0017ab30,
`GetSpcTradeList` 0x0017aa20), and a member's friendship through the
target's `personality` (0x0056ee74), which for 18-20 is the extension's
`spcParam`. The port used Infection's `id - 30` and the main save's
offsets everywhere: those six read past the table and members 18-20 read
the NPCs' rows. `npc_trade_row` takes the volume now, `TradeMenu` reads
the lists and `spcParam` through `by_id`, and
`tools/test_fieldui_trade_rs.py` has `test_later_npcs`, the six traded
with against the game in eemu (it fails with the old row, passes now).
The rates' slot (`ccGetItemTradeRate`), written in both `TradeMenu` and
Gift, is `trade_rate_slot` for both.

## Checked

In an isolated nested KWin (own Xwayland, home and DBus) against a
four-disc build made with this branch's binary in scratch: area 108 on
Quarantine with the field and F1-F10 each with enemies and treasure; an
enemy's Protect, Guards, Added effects, Behaviour and Data Drain with its
drained form; member 18 on Mutation with the blank-row line; member 1 on
Infection with its wanted gift; the Trades tab's walking PC, trading PC,
grown Grunty and Random offers with the ladders. Resident memory (VmRSS,
RssAnon) at 1400 x 1000: 390.8 MB (114.6) on Items, Infection read; 417.8
MB (137.9) with the Trades tab opened on all four volumes; 478.8 MB
(198.9) after the ten ladders (about 600 rows of chips) were drawn, kept
after leaving them.

Tests: `every_floor_has_its_enemies_and_treasure` (every volume: each
story area's and a sample of generated addresses' floors equal the
game's count, a lake first for field type 4, every place with enemies
and treasure, areas 108 and 125), `enemies_protect_guards_and_forms`,
`wanted_gifts_as_the_code_reads_them` (every member and item against
`gift_wanted`; blank rows exactly 18-20 on Mutation and Outbreak),
`town_pcs_and_their_trades`, the launcher's `trades_list_the_town_pcs`,
piney-fieldui's `npc_rows`; the piney-battle, piney-data, piney-fieldui,
piney-world, piney-codex and piney-launcher suites; piney-game's Grunty
and trade tests; `test_fieldui_trade_rs.py` on all four volumes, its
gift and PC-list pages (`test_fieldui_talk_rs.py GiftPages NpcPages`) and
`test_dungeon_rs.py` on all four.

**Still unknown:**
- the ladders' 61 MB: drawing the ten tables at once costs that and GPUI
  keeps it; whether it is the text layouts or the elements is not
  measured
- members 18-20's Trade on the later volumes is fixed by the code read
  above but not compared with the game: the harness's `Member` puts a
  member's records (trade list, bag, `spcParam`, skills) in the main save
  only, and whether `AddSpcItem` reaches their bags in the extension is
  not checked either
