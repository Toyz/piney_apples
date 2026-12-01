---
number: 626
title: Skills, enemies and characters in the reference: Data Drain, where enemies appear, growth
date: 2026-12-01
area: battle, ui, content
files: crates/piney-codex/src/enemies.rs, crates/piney-codex/src/members.rs, crates/piney-codex/src/describe.rs, crates/piney-codex/src/sources.rs, crates/piney-launcher/src/app/database.rs, crates/piney-launcher/src/app/database/view.rs
started: 2026-12-01T16:49:18-07:00
took: 8m
---

# 626. Skills, enemies and characters in the reference: Data Drain, where enemies appear, growth

The reference of [[624]] and [[625]] now has the rest a player looks up,
each its own tab on the Database page: Skills, Enemies (with the bosses)
and Characters. Everything is read from the tables the codex already
loads (`battle`, `fieldui`, `newgame`); nothing new is in memory but the
words.

An enemy is its `enemyTbl` row: level, HP, SP, protect (`maxPP`), the
battle abilities, elements and tolerances, its attacks' and skills' names
(`EnemySkillParam`), the two spells it casts (`mag0`, `mag1`, which are
`skillTbl` ids, so each skill now lists the enemies that cast it), and
`item[3]`, which is what a Data Drain gives: `piney_battle::drain::pick`
rolls `rand() % 100` plus half the infection (plus 60 for 2128 Drain and
Drain Heart) and gives the aimed target's `item[0]` below 50, `item[1]`
from 50, `item[2]` from 96; a boss always gives `bossTbl`'s `item[0]`. On
Infection the first of the three is a virus core for most rows (`15 0`
and on), the second a twin blade, the third armour. 46 of Infection's 303
rows have a code of 0 among them and 38 of its 49 bosses an `item[0]` of
0; `GetItemMenu` adds code 0 as category 0 row 0 like any other code, so
the reference lists it as that item rather than as none, which is what the
port's menu does. Each item's detail now names the enemies whose drain
gives it, by odds. The rows' own experience and gold are 0 for most (a
kill's experience is `expCalcTbl`'s by the level difference), so they are
said only where set.

Where an enemy appears: each story area's places (from its own area, as
[[625]] makes it), and each server's lists for fields of an element
(`ccEnemyListInfo` types 0-5) that hold it, which generated areas there
draw from by their level. On every volume more than 100 enemy rows are
placed so.

A character is its `charTbl` row with its `LevelUpParamTbl` row: class,
level, HP, SP and stats at a new game, what it wears, what each level adds,
and from the items' index its starting items, trade offers and wanted
gifts. The job order (0 Twin Blade, 1 Blademaster, 2 Heavy Blade, 3 Heavy
Axe, 4 Long Arm, 5 Wavemaster) was a guess from the armour comments in
[[624]] for jobs 0, 4 and 5 only; it is now settled for all six: the party
menu names a member's class by `statusClassStr[job]` (the save's +0xd8,
`piney_fieldui::menus::party`), and `statusClassStr`'s lines are in that
order.

Links on these tabs choose the row on the linked tab: an item's chip opens
it on Items, a skill's on Skills, an enemy's on Enemies, an area's on
Keywords; the skill and enemy views of [[625]] with a Back are gone.

Memory in the isolated nested KWin with the four-disc build (VmRSS,
RssAnon): 324.7 MB (80.6 MB) idle; 352.7 MB (100.5 MB) after the Items,
Skills, Enemies and Characters tabs were opened on Infection (each tab's
rows and detail built when it is shown; the codex itself is the one read
for Items). Checked there: the tabs under the title, an enemy's search
by name, its Data Drain chips and its places, a character's class and
growth, and Settings beside them, whose choices now draw with the shared
segmented control.

Tests: `enemies_skills_and_characters` (every volume: enemies placed,
an enemy's drained item lists it, bosses present, Kite a Twin Blade in a
twin blade, a spell's caster found, every enemy and character worded),
the launcher's `links_lead_to_rows_and_skills` (a skill's link opens the
Skills tab on it, its Given by leads back), and the earlier tests of the
codex and the page.

**Still unknown:**
- the enemies' drained forms (`ccGetDrainId`, in `piney_battle::enemy_ai`), which need `piney_battle::Tables` and are not listed
- items the event scripts give (`AddItem`) and the random equipment `SetTradeItemTown` adds to the walking PCs' offers, which are not in these tables
