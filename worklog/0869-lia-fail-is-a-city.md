---
number: 869
title: Lia Fail is a city
date: 2026-12-28
area: world, script, content, render
files: mods/lia-fail/lia-fail.lua, mods/lia-fail/city/town.lua, mods/lia-fail/city/shops.lua, crates/piney-mods/src/shipped.rs, crates/piney-mods/src/tables.rs, crates/piney-rules/src/action.rs, crates/piney-render/src/shape.rs, crates/piney-game/src/figures.rs, crates/piney-game/src/session/tests/lia_fail.rs, docs/port/lia-fail.md
started: 2026-12-28T17:01:25-07:00
took: 1h 1m
---

# 869. Lia Fail is a city

Back to Lia Fail builds a city round the plaza that the disc left empty: a hill with two
streets and a gate for the moon, a market over a bridge, a lighthouse, a ranch, twenty-seven
houses, eight stalls and a desk, five people who live there and sixteen players who come and go.

Until now the mod gave the disc's town a ground (854) and nothing else. The setting **The town**
has it as it was; the city is the first choice. The page
[lia-fail.md](../docs/port/lia-fail.md) says what is there and which function each part is made
with. All of them were there for any mod since 849 to 868, except one: a mod could draw a model
of the game's as another and not leave it out, and the disc's hill stands where the city's
is. A model of one triangle under the ground did for a trial. Now
`model("town06+MDL_sr6obj1", false)` says it, for both renderers (`Look::Model` with nothing
`instead`), and with the models of mods switched off in the settings the game's is there again.

## What the disc had for it

The disc's texts know more of this town than its scene shows, and the city uses what they have.
`talk.records` 6 to 9 are what a Grunty Ranch's keeper says in four towns, and the fourth is Lia
Fail's: "Welcome to the Lia Fail Grunty Ranch.", 「リア・ファイルのプチグソ牧場へようこそ」. No
ranch stands there. The list is read by the server (`base->msg[game.server]`), and on Ω that is
Net Slum, whose keeper greets one with the name of the town that was there before. The breeder
in the east of the city says it where it is true. CC Corporation's first mail, "Thank You", on
all the discs, has the history: Lia Fail means the Stone of
Destiny, it was the holy ground of the Tartarga before the Great War, and Carmina Gadelica's
army destroyed it. The one who watches the moon at the summit tells the rest of it, that the
stone cries out under a true king, and three of the city's keywords lead to the hill it is
from.

Everything has a Japanese text. The names of the shops and the rows of their menus come from the
disc in either language; `fieldui.elements` has them two rows further up on Japan's discs (868).

## In the program itself

The mod is one of the three the program brings (`piney_mods::shipped`), and those were text
alone: scripts and recipes for the disc's models. The city is seven `.glb` files and two tables. Now a
file of such a mod is its bytes (`include_bytes!`), a recipe takes a model or a picture
from a folder or from the program (`OwnFile`), and `use_tables` takes the program's mods too,
before the player's. `the_program_has_the_folders_files` compares the list with the folder, every file
and every byte, so one that is forgotten fails.

A mod's tables are in use whether its rule is on or not, and the program's rules are off until a
player wants them. So what the program brings may add rows by a name and change none of the
game's (`the_programs_tables_change_nothing_of_the_games`), and a save has a word about such a row
only if it has the row (867). The game's own tests take these three from the program too, and no
longer from the folder: the folder was gone by the time the first model was drawn, and on
the first pictures the people of the city stood in the sky.

## What was wrong on the way

- Every keeper stood 355 from where Kite comes to the counter. `ccCheckTargetRange` reaches 300 and
  the widths of both, some 380, and only within 1.2 of where he looks, so from a corner nobody
  answered. They stand right behind the counter now, at 235.
- The Recorder had a stall like the others, past the ring of stones: from the gate one of the stones
  stood before it and his scroll hung before his face, and a player asked what he was doing there. In
  the first four of the disc's towns he has a desk of drawers with an open book on it (Dun
  Loireag's is in `TEX_sr1sav1`). He has one like it now, beside the gate, the scroll over his
  head (`its_recorder_is_in_sight`), and the stall is a second Elf's Haven.
- The leaves of the disc's hill were solid and its grass was stone. A recipe names the surfaces to walk on
  by the picture on them (`TEX_sr6obj_7`), and since solid shapes went by the names of a model's
  materials (851) none of them was found: the disc's materials are called `MAT_/#37`. A
  disc's triangle goes by its picture again. `the_ground_of_lia_fail_is_where_it_is_drawn` counts
  the faces now, 2,176 of which would be leaves.
- The stone was made from the strongest row of `battle.enemies` that is no boss, and that is a data bug
  (rows 58, 78, 112 and 302 at level 95): its HP stop at half ([[299]]), only a Data Drain gets past
  that, and what it leaves is another monster. It could not be felled. It is a menhir of the game's now (182), 220 per
  cent high, at level 99.
- The setting is read as the party comes there and kept (`this.saved.town`): the disc's hill has to
  stay away as long as the city stands, whatever the player has switched meanwhile.

`session/tests/lia_fail.rs`, on both Quarantines: the ground is under every one of the players'
ways, tried at twenty points each, and Kite walks from the gate to the summit
(`a_city_stands_round_the_plaza`); each keeper is spoken to over the counter and opens both
pages, the Recorder his one (`its_counters_are_open`); the five tell their keywords, the
address leads to the stone, it leaves its blades and does not come again
(`its_people_tell_of_keywords`). `a_model_of_the_games_is_left_out` holds the new `false` by the
picture: as if Kite's body had not been in the frame, to the byte.

**Still unknown:**
- how the Japanese lines of the city read to a native reader
- whether players want the city's houses to be gone into
