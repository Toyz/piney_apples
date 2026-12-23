---
number: 718
title: Where the Grunty foods, the Flag Race's prizes and the breeder's flute come from
date: 2026-12-23
area: content, world, ui
files: crates/piney-codex/src/sources.rs, crates/piney-codex/src/describe.rs, crates/piney-codex/src/keywords.rs, crates/piney-battle/src/enemy/entry.rs, crates/piney-world/src/dungeon/mod.rs
started: 2026-12-23T02:06:06-07:00
took: 31m
---

# 718. Where the Grunty foods, the Flag Race's prizes and the breeder's flute come from

The launcher's Database had no source for three groups of items, and
`examples/unreached.rs` filled them in by hand ([[715]] left that as a gap).
`Codex::sources` now has them, so an item's page says where they come from:

- **The sixteen Grunty foods** (key items 26-41). `GetFood()` answers by the
  kind of field in a field and by the dungeon's type in a dungeon. The
  dungeon half was a number on each of piney-world's `DungeonDef`s; it is now
  `piney_battle::enemy::entry::dungeon_food`, beside `field_food`, and both
  piney-world and the codex call it. Of 100, a box place gives 10 Golden Eggs
  and 20 of the dungeon's food; in a lake, 30 of the lake's.
- **The Flag Race's prizes**, from Mutation on, by town and result. Ranks 1-3
  have a prize that runs out after three and another after it. Result 4 is a
  time less than 30 frames behind the third, and any other time gets result
  0's, the Fortune Wire, in every town. A town its volume never opens is
  dropped, as its shops are.
- **The Grunty Flute** (15 49), the breeder's gift.

The area page now names the kind of field and links the area's foods, and a
keyword that sets the kind says which.

## The eleven kinds of field

Nothing on the discs names `fieldType` 0-10, so the names are ours, from
pictures of each drawn with `--mode field:14/TYPE,WEATHER,0,SEED` on
Infection: lava field, scorched battlefield, cactus land, desert, forest lake
(4: no field), snowfield, ice field, ruined fortress, red badlands, autumn
wood, green meadow. The foods fit them: the Snaky Cactus lies in the cactus
land, the White Cherry on the ice, the Mushroom in the autumn wood.

## The Piney Apple

It looked for a while as if the Piney Apple (15 37) was in no field and no
dungeon: `field_food(4)` is its row, but kind 4 has no field, and the first
lake generated had no box place. That was one seed. Of forty lakes 36 have
box places (`OBJ_0ppi*` dummies whose roll is kept), up to six, where a lava
field's dungeon has 7 to 24. So the Piney Apple stands in the forest lakes,
at 30 in 100 of their box places, and nowhere else but in Outbreak, whose
event 265 gives one too. No story dungeon on any disc has a `GIMMICKDATA` row
of type 3 and kind 5 (the area's food).

Held by `grunty_foods_by_field_and_dungeon` and `race_prizes_and_the_flute`
(piney-codex) and `lakes_have_box_places` (piney-world), on the four volumes.
The example's counts are Infection 392 of 1199, Mutation 366, Outbreak 346
and Quarantine 337 of 1202, and its list of what no volume gives is the page's.

**Still unknown:** nothing.
