---
number: 723
title: One bag, sorted by the disc's own table
date: 2026-12-23
area: battle, script, ui, volumes
files: crates/piney-data/src/save/bag.rs, crates/piney-event/src/vm/exec.rs, crates/piney-fieldui/src/menus/getitem.rs, crates/piney-fieldui/src/menus/drain.rs
started: 2026-12-23T12:40:13-07:00
took: 13m
---

# 723. One bag, sorted by the disc's own table

On Mutation, Outbreak and Quarantine a script's gift, a chest, a drop or a
Data Drain's reward threw three items out of Kite's bag: "Last Betrayal"
(category 0, row 82), "Fate Encounter" (3, 75) and "Ludicrous" (5, 76).
Buying, selling, trading and equipping kept them.

`ccSaveData::AddItem` (`INF SLUS_202.67:0x00177730`) empties a bag into a
copy, adds the item, and puts the copy back category by category in the order
of `addItemCategoryTbl`. Each row of that table is a category and how many
rows of it there are, and an item past the count is not put back. The table
is not the same on every disc:

```
                 VA           0    3    5   (the other twelve alike)
INF SLUS_202.67  0x00307140   82   75   76
MUT SLUS_205.62  0x0031caf0   83   76   77
OUT SLUS_205.63  0x003147f0   83   76   77
QUA SLUS_205.64  0x00208770   83   76   77
```

The port had the bag three times: in the battle rules, which read the table
from the volume's data, in the event interpreter, which carried Infection's
table as a constant for every volume, and in the field menus, which had their
own `DelItem`, `GetItemNum` and `GetItemSlot` and used the interpreter's
`AddItem` for chests, drops and the Data Drain. It turned up on the Japanese
Vol. 1, whose table is smaller than Infection's and whose own event code
disagreed with the port over bags.

There is one bag now, [[crates/piney-data/src/save/bag.rs]], next to the save
it works on. [[crates/piney-data/src/save/bag.rs#add_item]] takes the order,
[[crates/piney-data/src/save/bag.rs#category_order]] reads it from the
volume's tables, and the other two copies are gone.

Nothing on any of the four discs gives any of the three items, as far as the
Database's list of sources knows, so a player met this only with one put in
the bag by the save editor or the console.

`each_disc_has_its_order` holds the four tables, and
`a_gift_keeps_the_later_discs_items` runs a script that gives a potion to a
Kite who carries the three, on every volume's rules. Infection drops them, as
its own code does.

**Still unknown:** nothing.
