---
number: 843
title: Where a dungeon's statue is, and a guardian before it
date: 2026-12-28
area: script, world
files: crates/piney-rules/src/hook.rs, crates/piney-rules/src/lib.rs, crates/piney-rules/src/book.rs, crates/piney-world/src/rules.rs, crates/piney-world/src/world/encounters.rs, crates/piney-world/src/combat/mod.rs, crates/piney-mods/src/questions.rs, crates/piney-game/src/session/tests/own_statue.rs, mods/guardian/guardian.lua, crates/piney-data/tests/dungeon.rs
started: 2026-12-28T02:37:06-07:00
took: 28m
---

# 843. Where a dungeon's statue is, and a guardian before it

A script could already keep a statue's menu shut (`taken()` at `operate`), change its prize
(`instead` at `item_shown`), and put a foe of its own anywhere. What it could not do was find
the statue: `dungeon_entered` says which room is being set up and whether the dungeon has
one, not where. So "what waits at the end of a dungeon" was the last piece missing of what a
mod can do in the world. One question closes it.

## statue()

It answers in every room of the dungeon with the kind, the floor and the block, the place, the
way it looks and whether it has been opened, and with nothing where there is none. It needs no
work of its own: `SetIDOL` has put the idol on the entry control's list when the party comes in
from outside, and the list goes from room to room with every object of the dungeon in it, each
switched on only in its own (`entry.floor` and `entry.block`, [[550]]). An opened one
stays there at act 1 or 2, so `opened` holds after leaving the room and coming back.

`SetIDOL` makes one for each slot of its kind. A random dungeon has one at most, since
`MakeRoom` gives the statue's room away once. The story's own dungeons were counted on all
eight discs (`a_storys_dungeon_has_one_statue_at_most`): 67 of Infection's 88 have a statue
room, always on the last floor and never two, except one. On Japan's Infection the dungeon of
area 69 (`D0491_room`) has type 14 in rooms 3 and 4 of its last floor; the American disc and
all six later ones have type 0 in the second. There the answer is the statue of the room the
player is in, or else the first.

The answer is there at `dungeon_entered` already. The hook is told from the middle of the entry
control's set-up, before the frame that tells the rules everything else, so the book gets the
statue once more just before it.

## The guardian

[mods/guardian](../mods/guardian) is the example: a foe three times as tough, half as large
again, 900 units before the statue, the menu shut while it stands, and two chests with the
dungeon's own things once it has fallen. The story's dungeons are left alone.

What a rule puts in a room has `entRoot` 2 and goes as the room is left. The pages said that it
goes with the field or the floor; they say the room now. The mod does the same each time the
room is set up, for as long as it has not been beaten.

`a_guardian_keeps_the_statue_shut` plays it on all eight discs. From the entrance the statue is
told as on the dungeon's last floor. There the guardian stands before it once, on each of two
visits, and does not come along when the room is left. The button says "It is guarded." and
the statue stays shut. The foe felled, two boxes stand 500 units to its sides, and the same
button opens it and gives its prize. It is told as opened from another floor and after coming
back, and no second guardian comes. The button reaches 300 units on America's discs and 250 on
Japan's first two, so the test stands at 230.

With this step 6 of [the modding plan](../plans/modding.md) is done.

**Still unknown:** whether anybody wants the same for a Zeit statue or a lake's spring. The question tells
both, but only a Gott statue has been played with a foe before it.
