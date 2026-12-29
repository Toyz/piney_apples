---
number: 876
title: The bag drops what the game drops
date: 2026-12-29
area: save
files: crates/piney-data/src/save/bag.rs
started: 2026-12-29T07:32:34-07:00
took: 16m
---

# 876. The bag drops what the game drops

The bag's sort kept slots the game throws out. The sweep before 0.1.19 found it:
`test_battle_items_rs` runs the game's own `AddItem` and `AddPlItem` beside the port's on random
lists, and 21 of 150 went otherwise.

Both sort a list anew with each item that is added, category by category, and what is in no list
is dropped by that. Since [[867]] an item of a mod that is not there now waits in the bag by a
number from 0x7000 on, and the sort puts such ones last where the game would drop them. It went by
the number alone. The harness puts a slot of any bytes here and there among the others, and
one of category 112 with a number that high was kept as well.

What waits is now told by all three things a load leaves it with: a category the bag has, a
number from 0x7000 on, and a count from 1 to 99 (`Slot::waits`). Everything else goes as in the
game. It is in 0.1.19-beta.1, where no play should show it: the game's own rows end far below
0x7000.

`test_battle_items_rs` is at 0 again on all eight discs, unchanged. `what_waits_for_its_mod_stays`
has a mod's item among five that are nearly one, in the bag and in Elf's Haven, and
`a_save_keeps_its_rows` holds what 867 was for.

A run of the harnesses before that beta had failed here already, and it was overlooked. A change to
the bag has to run this one, and a run is through when each of its lines has been read.

**Still unknown:** nothing.
