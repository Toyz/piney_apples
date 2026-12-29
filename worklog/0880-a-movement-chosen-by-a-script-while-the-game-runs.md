---
number: 880
title: A movement chosen by a script while the game runs
date: 2026-12-29
area: script, world, content
files: crates/piney-desktop/src/assets.rs, crates/piney-world/src/chara/char.rs, crates/piney-game/src/moves.rs, crates/piney-mods/src/moves.rs, crates/piney-rules/src/book.rs, mods/other-schools
started: 2026-12-29T07:49:43-07:00
took: 2h 54m
---

# 880. A movement chosen by a script while the game runs

Since [[874]] a mod could say how a body moves, once and for as long as the game runs. A folder in
its `moves` is now a set of movements, and `move_as(0, "heavy_blade")` in a script has Kite go by it
from that frame on ([moves.md](../docs/port/moves.md#sets-chosen-while-the-game-runs)). The example,
`mods/other-schools`, has him move as a Heavy Blade, a Blademaster, a Heavy Axeman or a Long Arm by a
setting.

## Where the sets are

874 changed the file as it is read, so that all that plays a movement plays the mod's without
knowing. That cannot be done in the middle of a run: the file is read once, and everybody with that
body holds it, as a kept state does by its name.

So each set is the whole file made again, and its movements stand behind the file's own in the one
list, all of them for each set, in the file's order. A movement is told by its place in that list
everywhere, in a state too. The one of a set is the game's place for it and so many files on
(`SceneFile::in_set`), and its name is still the game's, so nothing that asks for a movement by its
name had to change. The list is made when a file is read, which costs a mod with four sets four
more files' worth of movements, and one without sets nothing.

Rejected: another file for the body when the set changes. Everything that holds the old one would
have had to be found and told, in the middle of a frame.

## Going over

What goes round, a run or a stand, goes over at once and at the same part of the stride, so his legs
do not jump from one end of it to the other. What ends, a swing or a fall, is seen through as it was
begun, for the blow lands by the movement's own notes, and half of one and half of another would
land twice or never.

What the rules have asked for is in a state, by the set's name, and which of the file's movements that
means is worked out from it each frame. A state kept while a set was on names a place that is not
there once the mod is gone, and that place is taken as the file's own (`SceneFile::clip`).

## What was looked at

- He gets to the same places at each frame as ever, over 120 frames with a set put on and taken off
  in them, and goes on from a state with the mod and without
  (`a_rule_has_him_run_by_a_set`, on Infection, Quarantine and Japan's Infection).
- The stride and the swing on every disc (`a_set_is_chosen_while_he_moves`).
- Pictures of all four in Mac Anu, every seventh frame of a run and standing. The Axeman holds both
  knives to one side, as his axe would be, and the Long Arm has his hands together on a lance that is
  not there.

The first pictures of a run showed a boy at one spot: he had run into the camera. The test in the town
was wrong twice, and failed both times where nothing was wrong with the sets. It counted strides from
the 30th frame of a loaded state that has him standing, and he runs from the 44th on. Then no set was
ever put on: which rules are on is the player's setting and not in a state, so in the loaded game the
test's own rule was off.

His weapons, his armour and his arts are a Twin Blade's still. That is the next step in
[plans/modding.md](../plans/modding.md).

**Still unknown:** nothing.
