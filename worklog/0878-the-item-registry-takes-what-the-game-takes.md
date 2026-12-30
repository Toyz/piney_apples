---
number: 878
title: The item registry takes what the game takes
date: 2026-12-29
area: save
files: crates/piney-data/src/edits.rs, crates/piney-data/src/save/rows.rs, crates/piney-fieldui/src/menus/registry.rs
started: 2026-12-29T10:40:14-07:00
took: 2m
---

# 878. The item registry takes what the game takes

The comparison that was run for [[877]] failed on Mutation and Outbreak, and not over a gift. From
Mutation on the Event NPC has an Item List, a registry of all that Kite has ever held.
`test_random_item_list` gives him random items by numbers up to 89, some of them past the end of
their list. The game counts those as new and registers them, and the port had begun to pass over
them.

It is the fault of [[876]] in another place. Since [[867]] a mod can add items to the lists, and the
registry has no room for them: its bits go as far as the game's own items, and a mod's 25th drink
would have been the first of the tools. So 867 left out every number past the list's end. It took a
high number for a mod's, and in the harness it was not.

What a list has of its own and what was added is known as the list is read, and is kept now
(`edits::added`). `is_a_mods` asks that of an item in a save, or whether it has one of the numbers
of those that wait for their mod. The registry passes over these, and does everything else as the
game does.

The fault is in 0.1.19-beta.1, where no play should show it, as no item of the game has such a
number. `test_fieldui_talk_rs` is at 0 on all eight discs, unchanged. A mod's drink stays off the
list with the mod in use (`a_drink_of_a_mods_is_not_on_the_list`), and
`the_event_npc_registers_the_bag` has one whose mod is gone.

**Still unknown:** nothing.
