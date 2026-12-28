---
number: 857
title: Root Towns by their names on the Chaos Gate, and tables for the discs of a region
date: 2026-12-28
area: script, ui, content
files: crates/piney-mods/src/tables.rs, crates/piney-mods/src/tests/tables.rs, mods/town-names/mod.toml, docs/port/tables.md
---

# 857. Root Towns by their names on the Chaos Gate, and tables for the discs of a region

The Chaos Gate can list the Root Towns by their names, "Δ Mac Anu" and not "Δ Server". The
example mod **Town names** does it with nothing but tables ([mods/town-names](../mods/town-names)):
the rows are `fieldui.gt_town_str`, five texts of the disc's. The fifth is Net Slum by its name.
The disc itself says "Relic City Lia Fail" of that server, the town that was there before
([[713]]), and with [Back to Lia Fail](../mods/lia-fail) that one has a row of its own below.

It wanted one thing of the port. A mod's tables could be for all discs or for one, and what is
written in letters is for neither: America's four want one text and Japan's four another. A folder
of a region does for its four now, `tables/america` and `tables/japan`. What is said for all goes
first, a region's over it, a disc's own over both
([[crates/piney-mods/src/tables.rs#Discs]]).

`the_gate_names_the_towns` looks at all eight discs' rows: each keeps its sign and none says
"Server". `tables_alone_are_a_mod` has the folders.

**Still unknown:** whether the loading card should drop its "Server" as well: that is one word for
all of them, and the town's name is on the card already.
