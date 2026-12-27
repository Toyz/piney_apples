---
number: 776
title: Sharper textures: the game's own enlarged as they are drawn
date: 2026-12-26
area: render
files: crates/piney-render/src/enlarge.rs, crates/piney-render/src/canvas/pictures.rs, crates/piney-render/src/canvas/textures.rs, crates/piney-render/src/canvas/pixel.wgsl, docs/port/textures.md
started: 2026-12-26T04:56:18-07:00
took: 52m
---

# 776. Sharper textures: the game's own enlarged as they are drawn

The port can now draw the game's own textures at two or four times their size
(`enlarge_textures`, off unless asked), for all that no mod has a picture for:
the second half of what GH 94 asks. They are made on the three threads that
read mods' pictures, while the game draws its own, and kept the same way
([[775]]). What it does and what it costs is in
[docs/port/textures.md](../docs/port/textures.md).

## Which way comes closest

INF textures of 64 texels a side and more were halved, each four texels to their
mean, enlarged again and held to what they had been. 160 of them, in decibels, the
mean over the textures, more being closer:

| | dB |
| --- | --- |
| each texel four times | 27.32 |
| straight between texels, as the graphics card reads | 27.60 |
| Catmull and Rom's cubic | 28.54 |
| Lanczos, three lobes | 28.69 |
| straight, the parts' mean brought back to the texel's | 29.00 |
| the cubic, the same | 29.02 |
| one filter of 6 x 6 learned from 160 other textures | 29.01 |
| 192 such, one for each kind of slope | 29.15 |

So the largest step is keeping each texel's mean, and it is free. Learning adds
an eighth of a decibel: these textures are drawn to the texel and hold little
that their halves tell. A filter learned from the disc would have been the disc's
data in the port as well, so that way ended here.

What the numbers do not show is the outlines, and there the cubic keeps a texel's
stairs. Smoothing along an edge and drawing together across it, with the mean
brought back after each step, takes them out, and gains besides. On 60 other
textures (straight 28.63):

| | dB |
| --- | --- |
| the cubic and the mean | 30.04 |
| with edges drawn, twice | 30.28 |
| and each colour held between those of the 3 x 3 texels round it | 30.31 |
| three rounds of it | 30.25 |
| no smoothing along the edge | 30.17 for 30.18, one round |

The holding came from looking: without it Kite's ear had a bright rim against his
hair, the cubic's overshoot made sharper. The smoothing along the edge is worth
nothing in decibels and stayed for the outlines. Stronger settings look crisper
still and fall behind: at 0.6 of the way across in place of 0.35, 30.03 for 30.18.

The Rust gives the prototype's numbers (30.30). `tanh`, which is another function
on each system's library, was replaced by `x / (x + 8)`, no worse. A texture of 256
texels a side takes 0.12 s to double and 0.5 s to double twice, on one core.

## Seams in the sheets

At a render scale of 4 the name bar and the town map had thin lines where parts of
a sheet meet, two faults of [[775]]'s rule for where a read ends:

- It ended half a screen pixel inside the part. Drawn large, that is less than
  half a texel of the picture, and the neighbour was in it still. It is now the
  larger of the two.
- An enlarged sheet has a hair of the neighbour in its last parts, the edge being
  sharpened and the mean kept: 85 for 135 in the last of four, 144 in the one
  before. Together they are the texel, so an enlarged sheet is read from half a
  texel of the game's inwards.

`enlarged_textures_make_the_games_picture` draws the dungeon and the town so, in
both renderers: at the PS2's size the frames are 1.23 and 3.14 a channel from the
game's, a little more than its own textures read smoothly (0.96 and 2.65), and the
game's to the byte once it is off. `an_enlarged_texture_is_close_to_the_real_one`
holds 53 textures to 1 dB better than straight; they are at 1.83.

**Still unknown:** how it looks in motion on a real card, where the pictures come in one by one over the first seconds of a place; it was looked at in single frames.
