---
number: 814
title: Spots of a mod's own, to come to and to examine
date: 2026-12-27
area: world, script
files: crates/piney-rules/src/put.rs, crates/piney-rules/src/book.rs, crates/piney-rules/src/hook.rs, crates/piney-world/src/world/people.rs, crates/piney-world/src/world/encounters.rs, crates/piney-mods/src/placing.rs, crates/piney-game/src/session/tests/spots.rs, docs/port/spots.md
started: 2026-12-27T03:57:19-07:00
took: 15m
---

# 814. Spots of a mod's own, to come to and to examine

A mod is told as the player comes to a place it has chosen, and can put something there to
look at with the action button ([spots.md](../docs/port/spots.md)). With the people of
[[813]] that is what a mod needs for a hint in a field, a trap, or someone who calls out as
Kite walks by.

**A circle** is the rules' own business and nothing of the game's: `Book::tread` has the
player's place once a frame, after the people have moved, and tells `SpotEntered` and
`SpotLeft` to the rule whose circle it is. A circle round a person goes with them, so the
two hooks also say that someone has been caught up with. It is the one under the pad who
counts. The circles are in the save states with the rest of the book, and go with the
place, as what waits to be put there does.

**Something to examine** is one of the last entry's people with nobody to be seen. An
event hides a townsman with `evActNum` 6: transparency 0 and no body in the way (on Japan's
Vol. 1 the body stays, so it is taken off by hand). With a treasure box's type flag, 0x4000,
the game's display writes "Investigate" under the name, in the disc's language, and points
its cursor in the boxes' colour. `ccEntryCmnd`, which acts 2 and 3 do and 6 does not, puts
it on the list the button's target is chosen from. Its height is 60, so the cursor is near
the ground.

The other way was a gimmick of the entry control's (`gimTbl`), as chests are. In a town a
rule can put none ([[810]]), and each row brings its own model and its own menu.

`session/tests/spots.rs` walks it on both Infections, Japan's Outbreak and Quarantine, in
towns and in fields: the stone looked at, the well come to and left, someone who runs up
to Kite as he reaches it, and all of it gone with the rule. Pictures were looked at.

**Still unknown:** nothing
