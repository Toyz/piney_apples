---
number: 867
title: Rows of the tables by a name, and a save that keeps them
date: 2026-12-28
area: format, save, script
files: crates/piney-data/src/edits.rs, crates/piney-data/src/save/rows.rs, crates/piney-rules/src/sidecar.rs, crates/piney-desktop/src/card/mod.rs, docs/port/tables.md, mods/lantern-word/lantern.lua
started: 2026-12-28T15:56:31-07:00
took: 42m
---

# 867. Rows of the tables by a name, and a save that keeps them

A mod can add a row to the game's tables by a name, and a save keeps it whatever other mods
are on.

A row could be added by its number, `[battle.item_r.24]`, if the numbers went on without a
gap (822). That works for one mod on one disc. The drinks end at 23, on Japan's Infection at 22;
two mods that both take 24 are one row made of both, and a mod that takes 25 to be polite
is left out when the other is off. And the save has the number, so with other mods in
use a drink in the bag was another's drink.

So a row can have a name, `[battle.item_r.cold-drink]`. All of them, of all the mods, get their
numbers together when the first changed table is read: after the disc's own and after the
numbered ones, in the order of the names. It is not the order the mods are loaded in, since that
changes with what they need of each other. A row's place in quotes stands for its number
in the tables, with `item ` before it for an item's code, and scripts ask `row(place)`.

In eight lists each row says its own number in a field (`id`, `code` or `no`: the keywords, the
story's areas, the walls, waves and news of the desktop, the mails, the sounds' waves). It is found by looking: a
field whose values are 0 to n - 1 in any order, none twice. A new row's is filled in there.

**The save.** The sidecar beside a slot has the names of those rows the save has, with the
numbers they had; a save with nothing of a mod's gets no file for it. A load goes
through everything in the save that has a row's number: the bags, Elf's Haven and what it
has beside the save, the trades of the party and of the townspeople, what is worn, the
skills, the areas gone to last. The keywords are bits by their number and the key items bytes,
so those are taken out at the old number and put in at the new.
What was of a mod that is gone gets a number from 0x7000 on, which is in no list, and
the bag's sort puts it last (it dropped what has no place in the order). The launcher's save
editor reads and writes a slot the same way, what Elf's Haven has beside it too.

**The areas.** The number of a keyword is also what the area is drawn from: the three together
are the seed. A mod's word at another number would have been another area for each player. For a
word with a name the seed takes 1000 and 20 bits of the name's hash; the game's own words keep
theirs, so no area of the game is another.

**The Item List** of the later parts has a bit for each item seen, and gives the drinks and the tools
one row of them, the tools from 24 on. A drink added as row 24 was entered as the first tool, and an
item from 0x7000 would have been written far past the registry. What a mod has added is on no list
of the game's and is not entered now.

`mods/lantern-word` is a keyword that is on no disc and the mail that brings it.

`a_save_keeps_the_rows_of_mods` is four runs of the program, since a table is read once in a run: the
word comes by its mail, is on the gate's list and leads to a field by night; the save has it with a
drink, a key item, blades and a skill; another mod moves every number by one, then the mod
is gone, then it is back. On two discs of America and Japan's first. The parts of it are held by
`a_row_has_a_name`, `a_new_row_has_its_own_number`, `a_list_has_as_many_as_a_save_has_room_for`
and `a_save_keeps_its_rows`. [docs/port/tables.md](../docs/port/tables.md).

**Still unknown:** whether what a rule saves for itself should have its rows' numbers put right
as well. Only three `words` are found in it; a script is told to keep names.
