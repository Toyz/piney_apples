---
number: 817
title: Fog, sky and light of a place as a mod wants them
date: 2026-12-27
area: world, render, script
files: crates/piney-rules/src/air.rs, crates/piney-mods/src/air.rs, crates/piney-world/src/town/mod.rs, crates/piney-world/src/draw.rs, crates/piney-world/src/systems/sky.rs, crates/piney-game/src/session/tests/own_air.rs, docs/port/air.md, mods/white-devil/devil.lua
started: 2026-12-27T05:50:47-07:00
took: 1h 20m
---

# 817. Fog, sky and light of a place as a mod wants them

A mod gives a place its own fog, hides the sky in it and changes the light on who stands
there ([air.md](../docs/port/air.md)): `air{ near, far, least, most, colour, sky, light }`, at
any hook, held until the place is left. Every field may be left out, and the place's own is
there then.

**One way to the fog.** The game sets a fog once a place (`SetFog`), and the port had it read
in five spots, each moving it out with the draw distance itself: towns, fields, rooms, story
maps and characters. They all ask `TownLights::depth_of` now, which moves the game's fog out
and lays a rule's over it; the effects' sprites take `TownLights::aired`. A rule's numbers are
not moved out: who wants thick fog wants it as thick at three times the draw distance.
`Air` lies beside the area's lights, written there each frame from the book, as the draw
distance is.

**The land has no light to change.** Fields and towns are lit in their vertices, so `light`
reaches characters alone; the page says so and gives the way round it: a fog that is there
from the camera on (`least`) darkens all there is.

**The sky** has no fog in the game. Its clumps are drawn with one amount of a rule's
(`Fogging::Sky`), as a character's hit is. The first pictures had a white sky over an
infected ice field: its lightning and its aurora are layers that add their light, and each
added the fog's colour once more. Such a layer has black there and goes out.

The frame is cleared to the same: a dungeon clears to its fog's colour, and so to a rule's.

mods/white-devil has its snow so thick now that its foe comes out of it.

## Checks

`session/tests/own_air.rs` on Infection, Japan's Infection, Outbreak and Japan's Quarantine: a
field's fog on all its models, the sky's, the light on Kite, a state file, the game's own back
with the rule off, a dungeon's rooms and its clear colour, and nothing left in the town after.
Pictures of each were looked at. `town::tests::a_rules_fog_lies_over_the_places` holds the
sums. `test_lights_rs`, `test_field_rs`, `test_field_ambient_rs`, `test_dungeon_rs`,
`test_town02_rs`, `test_town03_rs`, `test_gate_out_rs` and `test_world_rs` pass on Infection and
Japan's Quarantine.

**Still unknown:** nothing
