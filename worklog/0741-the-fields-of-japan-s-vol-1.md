---
number: 741
title: The fields of Japan's Vol. 1
date: 2026-12-24
area: world, volumes, test
files: crates/piney-world/src/area/mod.rs, crates/piney-world/src/combat/gate_out.rs, crates/piney-world/src/story_map/boss_arena.rs, crates/piney-world/src/systems/tobj.rs, tools/test_field_rt.py, tools/test_world_rs.py
took: 51m
---

# 741. The fields of Japan's Vol. 1

The fields of Japan's Vol. 1 are made and drawn by American Infection's rules
but for some numbers. They are listed in
[Japan's Vol. 1](../docs/engine/japanese-vol1.md#fields).

- The last six keywords and the story areas 118 to 125 do not exist.
- `GO` never reads `saveData.crisis`, so the network crisis corrupts the Root
  Towns alone. The port corrupted every field and dungeon there too.
- `TOBJ::Generate` (gcmn 0x00572b20) has the travellers of the first three
  servers. On Sigma and Omega nothing crosses the sky.
- Smoke, steam, the heat haze and thunder have other constants.
- Skeith's arena keeps its clouds still and never draws the reflection it
  builds. The port has it as a map of its own, `ARENA_FIRST`.

`gateHackingOut`'s cameras end after 13 rows, and an area without a row gets the
first. The search leaves its result at 0 there, where America sets -1 first. So a
gate-hacked arrival at an area that has no camera borrows the first one's.

## Different and out of reach

Carmina Gadelica draws its floor and its water in another order, and story maps
9 to 12, 43, 66, 67 and 91 differ too. Vol. 1 has no way to any of them. The
port keeps America's there.

## What the harnesses took for granted

`tools/test_field_rt.py` disagreed about the eye view's camera on frame 71 of its
first random field. The port was right. This disc puts that camera on the bone
of Kite's head, which the harness has the port's own model work out, from the
root and the pose it had noted itself. In a field its hook on the root is not
there and its hook on the animation was another, so both stayed as they were at
the start. The root is read from the player's own place now, which nothing moves
between `SetMatrix_PosRotZYX` and `CameraPosCalc`.

## Checked

On `infection-jp`: `test_areas.py`, `test_area_rs.py`, `test_field.py`,
`test_field_rs.py`, `test_field_rt.py`, `test_field_ambient_rs.py` and
`test_gate_out_rs.py`. The same on the four American discs.

**Still unknown:** nothing.
