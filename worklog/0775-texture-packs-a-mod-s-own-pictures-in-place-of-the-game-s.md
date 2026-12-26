---
number: 775
title: Texture packs: a mod's own pictures in place of the game's
date: 2026-12-26
area: render, tooling, content
files: crates/piney-render/src/packs.rs, crates/piney-render/src/canvas/pictures.rs, crates/piney-render/src/canvas/textures.rs, crates/piney-render/src/canvas/pixel.wgsl, crates/piney-game/src/extra/export.rs, docs/port/textures.md
started: 2026-12-26T03:58:13-07:00
took: 57m
---

# 775. Texture packs: a mod's own pictures in place of the game's

A mod can now bring pictures that are drawn in place of the game's own
textures (GH 94), PNG files of any size in a folder `textures`, and
`--export-textures DIR` writes the discs' own out under the names such
pictures have. What it is and how to make one is in
[docs/port/textures.md](../docs/port/textures.md).

## What a picture is known by

The first design had pictures lie as the disc's files do, `FILE/TEX_name.png`.
A count of every texture in the four `DATA/DATA.BIN` spoke against it:

| | INF | MUT | OUT | QUA |
| --- | --- | --- | --- | --- |
| textures | 4,306 | 4,333 | 4,389 | 4,390 |

They have 2,640 to 2,717 names a volume and about 3,500 different contents.
A file and a name are one texture inside a volume, but 179 such pairs are
another picture in another volume, the same picture is in many files, and the
cut scenes' files (`STREAM/*.BIN`) hold copies again: on Quarantine every one
of them is called `tmp`. So the file says nothing worth typing. A picture is
known by its texture's name, and where that is not enough (some 800 names have
more than one content) by the CRC-32 of the texture's own pixels.

Palettes gave the names for colour variants: every texture `TEX_x` has its own
palette `CLT_x`, and all 1,232 palettes no texture names are `CLT_<x>cN`, the
colours of foes and dungeons. No picture's name comes out twice, so
`TEX_eud1bodyc1` is `TEX_eud1body` through `CLT_eud1bodyc1`.

The export was held to Python's own reading of the archive
(`tools/gzarc.py`, `tools/ccstex.py`): all 4,945 pictures it finds on INF, 5,050
on QUA and 4,961 on the Japanese Vol. 3 are there with the same checksums
(three names with bytes that are no letters are written `%82%8c`), and 244, 825
and 428 more come from the cut scenes. A volume takes 6 to 10 seconds.

## Held beside the texture, not in its place

The first version put the picture where the texture was kept. A cut scene drops
the files' textures, so after each one every picture was read again. Pictures are
now kept by their paths, one for all the textures it stands for, and a texture
only points at its own. Its size stays the disc's, so no coordinate changes.

## Two faults the pictures showed

The game's own textures, exported and brought back, ought to make the game's
picture. They did not at first, in two ways, both from reading smoothly what the
GS reads unfiltered:

- **Half a pixel.** The GS takes the texel at a pixel's top left corner. A
  smooth read there lies half a pixel off and blurs the HUD. The coordinate is
  moved to the pixel's middle for these draws (`Params::MIDDLE`).
- **A line across the town maps.** I took it for the texture's opposite edge,
  brought in by the repeating sampler, and clamped it: the line stayed. The
  map's sprites are parts of one sheet (`TEX_sr3map1`), one
  ending at row 197, where the next begins. A smooth read at that edge takes a
  quarter of the row before. Every read now ends where the part a primitive
  shows does, by half of what the pixel covers (`Params::WITHIN`).

Digits read at one texel a pixel came out about 8 % duller in one round of
pictures and not in another. Neither change was to blame: the later round
was drawn by Mesa's CPU driver, whose anisotropic read blurs even there.

`the_games_own_textures_brought_back_make_its_picture` holds a dungeon and a
town with its map open, in both renderers: a mean of 0.99 and 2.68 a channel
from the game's picture with its own textures brought back; green all over with
green ones, but for text, marks and fog; the same picture whether a frame
waits for its pictures or they are read beside the game; and the game's to the
byte once they are gone. The real program was run with a mod that has Kite in
green, on and off, and the launcher's Rules page looked at with it.

A test failed on the way that has nothing to do with it:
`memory_says_what_is_held` counts what a device holds, and the tests share one
([[467]]), so it counted its neighbours' too whenever they ran beside it. It has a
device of its own now (`Gpu::alone`).

**Still unknown:** what a pack of large pictures costs a real graphics card, in time and in memory; the pictures here were drawn on Mesa's CPU driver.
