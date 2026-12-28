---
number: 847
title: A mod's menus, rows and lines on the desktop
date: 2026-12-28
area: script, ui
files: crates/piney-fieldui/src/desk.rs, crates/piney-fieldui/src/menus/own.rs, crates/piney-desktop/src/event/dtmenu/own.rs, crates/piney-desktop/src/draw/rows.rs, crates/piney-game/src/mode/rules_menus.rs, crates/piney-rules/src/book.rs, crates/piney-rules/src/menu.rs, mods/travel-notes/notes.lua, docs/port/menus.md
resolves: 809
started: 2026-12-28T05:15:34-07:00
took: 54m
---

# 847. A mod's menus, rows and lines on the desktop

A mod's `menu{ }` had to wait for The World, since the desktop and the title page of The
World have not the field's menu task (`ccMenuCtrl`), only the small one behind the START
button (`ccDtMenu`). It comes up there too now, a mod can put rows of its own in the START
button's list, and its lines (`note`) show there.

**The field's menu code runs beside the page.** `piney_fieldui::desk::Desk` is a
`FieldUi` with nobody in its world, made when a rule first has something to show, so a
desktop without mods reads and runs nothing more. The desktop runs at 60 frames a second
and that code at 30, so it makes every other frame, with the buttons of both. What it
draws goes over the page's picture.

**`ccDtMenu` keeps the stage still.** A rule's menu is its menu 14, one number past the
game's, with the page asleep and dim as under the START button's list. The list itself is the
game's: the rules' rows are counted in it, so its cursor, its sounds and its going round the
ends are the ones it has. With more than ten rows it shows a window of ten and scrolls,
with the bar the field's lists have, and it is as wide as its widest row. The title's own
menu and the question on leaving take no rows.

**An old fault in The World found on the way.** A menu with both `says` and `text`, or with a
help on its first row, opened the window of what is said and in the same frame wrote the
list's help into it, which closed it a frame later: nobody could read what was said, and
the list waited for an OK nobody knew of. No mod in the repository had both, so no test
had.

The lines of `note` wait while the desktop's opening, a menu or someone who speaks has the
screen, and then stand for their four seconds as in The World.

[mods/travel-notes](../mods/travel-notes) is the example: it keeps the areas the player has
been to and lists them out of the START button's menu, each with how often, and crosses
one out on the player's word.

`a_rules_menus_come_up_on_the_desktop` plays it with the pad on Infection, Outbreak and
Japan's Quarantine: a menu asked for as the desktop begins, with someone speaking first;
the list with six rows more, a grey one refused; a second menu out of it and back; a line
at the side; and the game's own list again once the rule is off, all of it on the desktop
and again on the title page. `travel_notes_are_read_and_crossed_out` plays the mod and
`travel_notes_are_read_on_the_desktop` holds what it keeps. For the list without rows of a
rule's, `tools/test_desktop_menu_rs.py` and `tools/test_toppage_rs.py` compare it with the
game's code as before, on America's four discs, Japan's Infection and Japan's Quarantine.

The pages of goods, `shop{ }` and `trade{ }`, still wait for The World: they show the
party's bags and purses as the field has them.

**Still unknown:** whether anybody wants a shop on the desktop, which has none of the game's to go by.
