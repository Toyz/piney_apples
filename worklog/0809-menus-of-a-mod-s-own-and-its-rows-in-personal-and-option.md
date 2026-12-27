---
number: 809
title: Menus of a mod's own, and its rows in PERSONAL and OPTION
date: 2026-12-27
area: ui, content
files: crates/piney-rules/src/menu.rs, crates/piney-rules/src/book.rs, crates/piney-fieldui/src/menus/own.rs, crates/piney-fieldui/src/menus/system.rs, crates/piney-game/src/mode/area/chords.rs, crates/piney-mods/src/menus.rs, crates/piney-game/src/session/tests/own_menus.rs, mods/supplies/supplies.lua, docs/port/menus.md
started: 2026-12-27T01:24:26-07:00
took: 15m
---

# 809. Menus of a mod's own, and its rows in PERSONAL and OPTION

A mod can now ask the player something in the game's own windows, and have rows of
its own in PERSONAL and OPTION. It is the fifth step of plans/modding.md. The page for
those who write mods is docs/port/menus.md.

## What there is

`menu{ }` can be called at any hook. The menu waits until the player could open
PERSONAL and comes up as PERSONAL does: the world still, the panels gone, the cursor
and the sounds the game's. The answer goes to `menu_answered`, told to the rule that
asked and to no other, so two mods may both have a menu called `shop`. A menu asked for
in the answer takes the place of the one that is up, which is all a tree of menus or a
shop needs. A row has a text, something at its right, an item's picture, a line of
help, grey or not, and a value of any shape that the answer hands back.

`menu_opened` tells that PERSONAL or OPTION comes up, and `add_row{ }` puts a row below
the game's there.

## How it stands in the menus

The game's task goes by menu numbers, 0 to 91, each with a list in `menuList`. The
port's own are menu 100 and 101, with one handler and one page. There are two numbers
because the task only fades a menu out and the next one in when the number changes. They
have no list of the game's: `list_at` holds a number past the end to the last list, the
one that stands for "changing" and has no rows, and the cursor is the page's own.

The rows in PERSONAL and OPTION do lengthen the game's list. Its size is kept beside
the rows and put back the next time the list comes up, before the rules are asked
again, so nothing is left of a rule that was turned off. A list longer than the ten
rows that fit above the help window scrolls, as the game's own long lists do.

The first way of drawing those rows, a slot each in `menuKanji` as the game's own rows
have, showed `Skills` in the ninth row: that texture has room for eight slots of 16
letters (9 characters in Japan), and a slot past them is the first again. A rule's row is
free text now, as in a menu of its own, so it may be longer than 16 letters and have a
picture and something at its right, and the game's rows are drawn as they were.

## Held by

`a_rules_menus_answer_and_its_row_is_in_personal` (piney-game) pushes the buttons
through it on Infection, Quarantine, Japan's Vol. 1 and Japan's Vol. 3: a grey row, a
list longer than its window, one menu after another, back, the row in PERSONAL and the
way back to it, and the list as the game has it with the rule off. The unit tests of
`menus::own` hold the lines of the help and the cursor, those of `piney_mods::menus`
what a script may hand in, and `supplies_sells_from_afar` the example mod.

**Still unknown:** whether players want such a menu on the desktop too, where none comes up now
