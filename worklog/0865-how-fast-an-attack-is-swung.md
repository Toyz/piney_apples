---
number: 865
title: How fast an attack is swung
date: 2026-12-28
area: battle, script
files: crates/piney-battle/src/pace.rs, crates/piney-mods/src/harm.rs, docs/port/blows.md, mods/sharp-edges/edges.lua
took: 20m
---

# 865. How fast an attack is swung

How fast a plain attack is swung, as a mod says.

The most asked for change of a balance pass that had to be made in the engine was the pace
of the fights. A clip goes on by a step a frame (256 is one of the clip's frames), and a
swing's blow lands at a note in its clip (event 0x8005). So the step is the one number to
scale, and the blow comes sooner by itself. `scale_pace({ who, percent })` does
that in the three places a plain attack is played: `anim_ctrl` for Kite's two swings, the
fellows' `action`, and `anim_enemy` while the act is an attack. The 50 frames Kite waits
before he swings on by himself go with it.

The arts were tried on paper and left. What a skill does is timed by its effect and not by
the clip of who does it: the harm, the lights and the end come from the effect's own count,
so a faster clip would only have the figure stand and wait. The bosses' attacks are the
same. A fight where these are faster too needs the effects' count scaled as a whole, which
is another thing to ask for and would have another name.

From 25 to 400 per cent, all the rules' together. At 400 a clip passes four of its frames in
a step, and `NoteProcess` takes every note the step went past, so no blow is missed.

`attacks_are_swung_at_the_pace_of_a_rule` counts how many frames a swing of Kite's, of
Mia's and of a Goblin's lasts at 100 and at 200 per cent, on three discs. Sharp edges has
a setting for the party's pace. With no rule the step is the game's to the bit.

**Still unknown:** whether anyone wants the arts and the bosses faster as well.
