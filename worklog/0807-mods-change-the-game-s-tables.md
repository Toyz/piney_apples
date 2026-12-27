---
number: 807
title: Mods change the game's tables
date: 2026-12-27
area: format, script, tooling
files: crates/piney-data/src/edits.rs, crates/piney-data/src/store.rs, crates/piney-derive/src/lib.rs, crates/piney-mods/src/tables.rs, crates/piney-mods/src/questions.rs, crates/piney-game/src/extra/tables.rs, crates/piney-data/src/save/bag.rs, mods/tougher-foes/mod.toml, plans/modding.md
started: 2026-12-26T23:44:03-07:00
took: 50m
---

# 807. Mods change the game's tables

A mod can change any value the port reads of a disc's tables: what an item costs, what
a foe has, a shop's shelf, an area's foes, a keyword. It says only what differs, in
TOML files of its `tables` folder, by the value's place
(`[battle.item_r.0]`, `price = 10`). This is the third step of `plans/modding.md`; how
to write one is [docs/port/tables.md](../docs/port/tables.md).

**Where it goes in.** Every group of tables is read through `Load`, and the reader has
known the place of each value since the texts could be translated ([[787]]). `piney_data::edits`
is a tree of the changes with the same steps, and the reader goes down it as it goes down
the file. So nothing had to be written for a table by itself, all 31 groups can be
changed on all eight discs, and a new one can be with nothing more to do. With no change
for a group nothing is looked up.

**What a line may say** is a value of the kind that is there; a share or a difference
(`"150%"`, `"+20"`); an enum's name; a whole list. `all` is every row of a list. A list grows by rows that follow
on its last, each like the last or the one `like` names. A value that does not fit is told in the log
with the mod, the file, the place and what it wants, and the game's stays.

**`--export-tables`** writes the groups out as such files, 5.6 MB for Infection, with
the names of the rows beside their headings. Read again as a mod's folder the export changes nothing on
any of the eight discs (`an_export_is_a_mods_tables_and_changes_nothing`), which is
what shows that each value stands at the place it is read from. Whole numbers that are a fraction's
bits are written as the fraction.

**What trying it out showed.**

- An item added to a list did not go into the bag: `addItemCategoryTbl` counts the
  rows of each category, and `AddItem`'s sort drops what is past the count. On all eight
  discs its counts are the lists' lengths, so `bag::category_order` takes the longer of
  the two now, and nothing changes without a mod.
- Eleven lists of the battle's and five of the menus' are taken by the port as so many rows, and one said
  shorter kept the game from starting with "the port's data for this disc cannot be used".
  They are marked (`#[store(fixed)]`, by `piney-gen`): their rows change, their number does not.
- The question for a script was first called `table(place)`, which hid Lua's own
  `table` library from every script. It is `game_table(place)`, and a test keeps the names
  Lua has free.
- A save with items that no table has, as one is once such a mod is taken away, opens
  and is played: in the bag, worn, and in a party member's hands
  (`items_no_table_has_do_no_harm`).

A number that leads somewhere, a skill or a model by its name, is not checked: one that is not
there can end the game. The page says so.

**Still unknown:** nothing
