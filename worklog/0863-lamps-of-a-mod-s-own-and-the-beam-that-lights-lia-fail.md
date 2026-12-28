---
number: 863
title: Lamps of a mod's own, and the beam that lights Lia Fail
date: 2026-12-28
area: world, script
files: crates/piney-world/src/world/lights.rs, crates/piney-world/src/world/people.rs, crates/piney-rules/src/put.rs, crates/piney-mods/src/placing.rs, crates/piney-world/src/town/lia_fail.rs, docs/port/spots.md
---

# 863. Lamps of a mod's own, and the beam that lights Lia Fail

Lamps a mod puts in the world, and what the light of Lia Fail really is.

The people of the town built around Lia Fail stood black against lit houses. The first
guess was the houses: a town's own model is not lit at all, its light is painted at the
corners. The people are lit, by the town's lights, and Lia Fail has one: `LGT_sr6lig1`.
Our comment and [docs/engine/root-towns.md](../docs/engine/root-towns.md) called it a
distant light. Read again from the disc's record (0x0605 of Quarantine's
`DATA/DATA.BIN::town06`) it is a direct one, a round beam from (0, 2650.8, 2500), 23
degrees off upright, whole to 2,300 from its middle and gone at 2,500. It lights the
plaza, which is all the disc has there, and nobody beyond it; the ambient light that is
left is 0x16233b, a quarter at the most. Both are corrected.

A thing a mod puts down can now shine ([spots.md](../docs/port/spots.md)): `shines` of
`put_spot`, a colour, how far it reaches and where it is from the thing, or a list of
such. Without a reach it is as bright everywhere, which is what a mod's sky wants. They
join the place's own lights in the group a figure picks from, as omnidirectional lights
that fall off to nothing at their reach (`Falloff::new(0, reach)`). At most three fall on
one figure (`SetLightMatrix`): the game's own come first, then the mods' in the order they
were put, those for everywhere last. With no lamp put the group is what it was.

A list because of the queue: 32 things at most wait to be put at once, and a street of 42
lanterns is one thing with 42 lights.

`a_lamp_shines_on_who_is_near` on all eight discs draws a figure without a lamp, inside
its reach, outside it, and with one for everywhere, and reads the colour off the pixels.

**Still unknown:** whether a model's own lights (glTF's `KHR_lights_punctual`) should be
read as its lamps, so that they are placed in Blender and not by numbers.
