---
number: 892
title: Chance for mods: dice that a replay repeats, and numbers that go with a seed
date: 2026-12-31
area: tooling, engine
files: crates/piney-rules/src/chance.rs, crates/piney-rules/src/book.rs, crates/piney-mods/src/questions.rs, crates/piney-mods/src/script.rs, mods/randomizer/randomizer.lua, docs/port/mods.md, docs/port/classes.md
started: 2026-12-31T20:12:28-07:00
took: 1h 16m
---

# 892. Chance for mods: dice that a replay repeats, and numbers that go with a seed

A modder asked for a random function, and a randomizer is what one is wanted for. Scripts had none on
purpose: Lua's `math.random` is seeded by the run and a replay would not repeat it. Two functions are there
now, in Lua and in Rhai.

## Two, since they are two things

`random(from, to)` throws. Each rule has dice of its own (`piney_rules::chance::Dice`, SplitMix64), one word
in its `State` beside `run`: save states and the rewind take it, the sidecar does not. The first throw begins
from the rule's id and the frames since power-on, as the game's `ccInitRand` begins from `ccSys.count`, so a
replay from power-on repeats it and two games a player begins differ. A call that fails has thrown nothing. A
rule called by another (`call_rule`) throws its own, which `Action::As` hands back with the rest of its state.

`random_for(key, from, to)` looks up: 64 bits of the BLAKE3 hash of the key, scaled into the range. It has no
state at all. A randomizer needs this one: with the seed in the key, what stands for what follows from the
seed, need not be kept, and is the same for whoever is handed the seed. So its answers must never change, and
`a_text_keeps_its_number` holds five of them, which a second BLAKE3 written from the paper gave as well.

Neither draws from `rand()`, `ccRand` or `fieldrand`. A rule that throws leaves the game's own draws as they
were.

Rejected: `math.random` put back over the port's dice. It would have been Lua's alone, and its three forms
are not Rhai's.

## The example

`mods/randomizer` has what is found replaced by another item of its kind at between half and twice its price,
and each foe of an area by another within three levels. What the tables taught on the way:

- `level` of a piece of equipment is its weight (`EquipParam::level`), 0 for all of a Twin Blade's weapons.
  The level it is for stands only in its text. The price goes with that, so the price is what is compared.
- `battle.enemies` has plain rows that no area draws: 99 on Infection, 29 on Mutation, 27 on Outbreak and on
  Quarantine. Most of the hunts' goblins (131 to 157) are among them on every disc, and rows 203 to 206 are
  named `AAAAAAA` to `DDDDDDD` on Infection and Mutation. So the mod takes its foes from
  `battle.enemy_lists` alone, the game's own lists by server and element.
- The equipment has such rows too. Infection (US) ends its first list with two blades that have only a
  Japanese name, 80 and 81, and the first version of the mod would have handed them out. It takes its items
  from the six lists of what chests and statues hold (`fieldui.item_box_list` and the others). On Infection
  none of these has a book (category 12), so one found stays the one it is; the other discs have six.

`a_seed_says_what_a_chest_holds` opens the same chest of the running game on Infection and on Japan's
Outbreak: four seeds give items of the game's kind and not all its own, one seed the same twice, and a game
that is given a seed of its own gets the same one when it is played the same.

## On the page

[Mods](../docs/port/mods.md#chance) has the two functions and how a randomizer is built, and, since the same
letter asked how to tie a class to the story, which numbers the events have.
[Another class](../docs/port/classes.md#a-class-that-has-to-be-earned) has a script that opens the classes one
by one. `the_pages_scripts_of_chance_and_of_events_work` runs the pages' scripts as they stand there.

**Still unknown:** nothing
