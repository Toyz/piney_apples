---
number: 864
title: A ranch of a mod's own
date: 2026-12-28
area: world, script, save
files: crates/piney-world/src/grunty/ranch.rs, crates/piney-world/src/world/ranch.rs, crates/piney-rules/src/ranch.rs, crates/piney-mods/src/ranch.rs, docs/port/ranches.md
took: 28m
---

# 864. A ranch of a mod's own

A mod can have a Grunty ranch in any town that has none.

The class was nearly free of its towns already. `ccPGuso` asks its town for five things:
the record in the save (`growth[town]`), which kinds and sizes go with it, the dummies of
the young one's route and of the three stalls, the fixed camera's row (`camPosDef`,
`camViewDef`, `inuPos`, `playerPos`), and the place a second one of a kind runs away to.
In the port these came straight from the town's file and the save. Now a Grunty is made
from a `Pen` with a `Ground`, which is a town's file or a rule's ranch, and a record, and
keeps the rule's places and record with it (`grunty::ranch::Own`). A town's own is made as
before: the harness over `ccSetChibiGuso`, `setDog` and the class (`tools/test_grunty_rs.py`)
is unchanged and sees no difference on any of the eight discs.

A ranch of a mod's is like one of the four, by its town: that says the kinds, the sizes and
the diet, which are tables of the game. The feeding place is Dun Loireag's, turned and moved
as a whole, so a script says one place and one heading and not four points. Net Slum's could
not serve: Kite stands 20 lower there than the Grunty.

The record is kept beside the save, by rule and by the ranch's name, and not in one of the
save's five. Lia Fail is on the server of Net Slum, and its own number, 5, is past them:
`growth[town]` clamped would have been Net Slum's. The menus that show the six stats read
the save by server (`BreedingMenu`) or by town (`InuMenu`); they take the ranch's record
with the Grunty they are open on.

The Grunty Flute asks `ccPgAdultCheck(game.server, k)` for three pens. A pen that is empty
there is filled with one from a rule's ranch on that server, the game's own first, so a
Grunty raised in Mac Anu can be ridden in Δ's fields, where the game has none to call.

All nine grown kinds are on every disc, Infection's too:
`DATA.BIN` holds `cdogbod0` to `cdogbod9`. Japan's Vol. 1 cries and speaks for the
first five only, in the code.

The hook `grunty_fed` tells of every meal, on the game's ranches too.

`a_young_one_grows_up_on_a_rules_ranch` on all eight discs, `the_flute_calls_them_too` on
Mutation, and [docs/port/ranches.md](../docs/port/ranches.md).

**Still unknown:** whether anyone wants the Flag Race on such a ranch, or a mix of kinds that
no town of the game has.
