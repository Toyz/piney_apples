---
number: 885
title: Thin lines beside the signs of a pack
date: 2026-12-30
area: render
files: crates/piney-render/src/canvas/textures.rs, crates/piney-render/src/canvas/pixel.rs, crates/piney-game/src/session/tests/mod_textures.rs
started: 2026-12-30T15:35:29-07:00
took: 2h 52m
---

# 885. Thin lines beside the signs of a pack

EndtimeWarrior reported lines all over the interface on issue 94, with a published pack of enlarged
textures. Without the pack there were none, in 0.1.18 and 0.1.19, in both renderers.

The interface's sheets have their parts side by side with no space between them. Our own enlarging
(**Sharper textures**) smears a part over its neighbour as any does, and for that a read ended half a
texel of the game's inside the part it shows (`Params::WITHIN`, `Params::DOUBLED`). A mod's picture was
taken to be drawn by hand, true to its last pixel, and read up to half a pixel of its own from the edge.
An enlarged pack is not. In the reporter's `TEX_xwindo00`, four times the size, the HP frame ends at
texel 84 and white begins: the last pixel before the edge is (126, 124, 154), the one before it (0, 0, 16).

`Textures::doubled` now takes a mod's picture by how much larger it is than its texture, up to the eight
times the two bits hold, and ours comes out by the same sum. The two are read alike.

What it costs: of a picture drawn by hand, what is only in the outermost half texel of a sign is not
seen. [textures.md](../docs/port/textures.md) tells their authors, and no longer says that the lines are
in the pack and nothing can be done.

## Checked

`an_enlarged_pack_is_read_as_the_games_enlarged`: the sheets of the windows enlarged by our own code and
given as a mod's make the same picture, to the pixel, as with the enlarging on. A dungeon at four times
the size was 14,378 pixels off without the fix and is 0 off with it, as is a town, in both renderers.
With the reporter's pack the lines are gone from the party's panel in both.

**Still unknown:** nothing
