---
number: 811
title: A stick pushed exactly level is down to the game: keys and the mouse stand a step off it
date: 2026-12-27
area: ui, engine
files: crates/piney-controls/src/read.rs, docs/port/controls.md
started: 2026-12-27T02:30:50-07:00
took: 1m
---

# 811. A stick pushed exactly level is down to the game: keys and the mouse stand a step off it

With the port's own keys for the right stick, J and L zoomed the camera out in place of
turning it, and a left-stick key for left or right walked Kite down the screen. A mouse
moved exactly sideways did as J and L do. The camera and the walk are as on the disc: it is
the stick they are given.

`SetAnalogStick` (INF SLUS_202.67:0x00102390) turns a stick's two bytes into a direction
and a strength. Its first test is of the y byte alone: at 0x00102464 a y of exactly 128
branches to 0x001024c0, past the arc tangent, and leaves the direction 0, which is down.
The strength is still that of the push. So a stick pushed all the way to the left with y
at 128 is, to the game, all the way down.

On the console this hardly ever shows. A DualShock 2 pushed to the side is a unit or two off
level nearly always. A key is exactly level, always: `key_push` gives 0 or 255 in one byte
and 128 in the other. So is a mouse with no motion up or down in the frame, and a pad's
stick after a tuning that rounds a small push away.

The port's copy of the routine stays as it is, being the game's. `combine` in
piney-controls, the last step before the game's pad, now gives 127 for a y of 128 when x is
not 128: one unit up from level, half a degree at a full push. A stick at rest in both is
left alone. A replay feeds the bytes the log has, so an old one plays as it did.

[[427]] had met the same reading in a test of its own and gone round it there. It was met
again in [[810]], whose test pushed the stick right and saw Kite walk down.

`a_level_push_is_not_down` holds the left and the right, by the keys, the mouse and a pad,
on both sticks through the game's own reading.

**Still unknown:** nothing
