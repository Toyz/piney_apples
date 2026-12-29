---
number: 810
title: A rule chooses an area's foes, what a portal brings out, and puts things in the world
date: 2026-12-27
area: world, battle, engine
files: crates/piney-rules/src/put.rs, crates/piney-rules/src/action.rs, crates/piney-rules/src/hook.rs, crates/piney-battle/src/enemy/entry.rs, crates/piney-world/src/world/encounters.rs, crates/piney-fieldui/src/menus/getitem.rs, crates/piney-mods/src/placing.rs, crates/piney-game/src/session/tests/encounters.rs, docs/port/encounters.md, mods/last-portal
started: 2026-12-27T01:39:21-07:00
took: 51m
---

# 810. A rule chooses an area's foes, what a portal brings out, and puts things in the world

Step 6 of plans/modding.md, and what a player asked for: a field with one or two special
foes in it, or a rare thing for whoever does something there. A rule, and so a mod, now
chooses the foes of an area, says what a portal brings out, puts a foe, a chest or a
portal of its own there, and gives another item than the one a chest had
(docs/port/encounters.md, `last-portal` under mods/).

## Where the game leaves room for it

- **The foes of an area.** `ccRegisterDifficultyEnemy` registers a few rows of
  `enemyTbl`, three as a rule, by the server, the element and the rank of the place, and
  everything random there is drawn from these. That one list is what a rule is asked about
  (`EventRegistry::drawn_from`, hook `FoesChosen`) and what it can put another in the
  place of (`ruled`). A story field that registers none does not ask. The list is asked for
  as the `World` is made, before the looks of the foes are read, so a row chosen has its
  model in memory by the time a portal opens.
- **A portal.** A magic circle's `param` says what it holds: a row and a number for the
  story's foes, a row for its thing, or neither, which is drawn at the end of act 2. A
  circle leaves act 0 as the player comes within 3000 units; `PortalOpened` is told in
  that frame, some two seconds before the foes come. `Bring` keeps its rows with the
  circle until then.
- **A chest, a portal or a foe put there** goes through the game's own `entryObject`,
  with `land` -1 for the ground and `entRoot` 2, which goes with the room: nothing of it is
  in a dungeon's standing nor on a card. The rows of a portal stand in the ring
  `entryObject` puts so many of a kind in, 300 units round, and a single one in the middle.
- **`Instead`** is taken where the get-item window reads its item, so that the window, the
  bag and the line at the side agree.

Nothing here draws from the game's `rand()` where no rule asks for it. What an area's
foes would be with no rule is what it was, on each disc's spawn harness.

## What went wrong on the way

`entryObject` hands back the circle it made on Japan's first volume alone; on the others
the caller gets nothing, and the port's copy did the same. The one just put is the last of
the circles' list.

The place `{ ahead, aside }` needs to know which way is ahead: a heading `d` looks along
(sin d, -cos d), and right of it is (-cos d, -sin d). The test walks Kite up the screen,
takes the way he then looks for ahead, and pushes the stick right from there. With the
stick exactly level he walked down the screen instead. That is the game's own reading of
a stick byte of exactly 128 (`SetAnalogStick`, INF SLUS_202.67:0x00102464), which the port
copies; the test leans the stick by one step. What it means for keys and the mouse is
work of its own.

How many foes a portal gives depends on the row (`esize`), so a field of goblins and the
plain one beside it do not have the same number of foes. The test compares the boxes and
the portals by number, and the foes by their rows.

The test, `a_rule_peoples_a_field`, plays a field on Infection, Quarantine and Japan's
Vols. 1 and 4 with a rule that makes all its foes goblins and puts one of each thing
before Kite, beside the same field with no rule. `last_portal_leaves_a_book` in
piney-mods is the example mod's.

**Still unknown:** nothing
