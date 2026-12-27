---
number: 777
title: A texture pack for PCSX2 becomes a mod, each picture known by its looks
date: 2026-12-26
area: render, ui, tooling
files: crates/piney-game/src/extra/convert.rs, crates/piney-game/src/extra/convert/look.rs, crates/piney-game/src/extra/convert/dds.rs, crates/piney-game/src/extra/export.rs, crates/piney-launcher/src/app/packs.rs, crates/piney-launcher/src/job.rs, docs/port/textures.md
started: 2026-12-26T05:53:47-07:00
took: 48m
---

# 777. A texture pack for PCSX2 becomes a mod, each picture known by its looks

A texture pack made for PCSX2 becomes a mod: `--convert-textures PACK`, or
**Add PCSX2 texture pack** on the launcher's Rules page ([[776]] and [[775]] made
the format it is converted to; GH 94). Such a pack names its files by sums the
emulator takes over the console's memory. The port has no such memory, and how
those sums are taken is another project's, so the names are not used at all: **a
picture is known by its looks**, as the texture it was made from.

## How

Every texture of the discs and every picture of the pack is made 32 x 32 cells
small, each its mean colour weighed by the alpha, and its alpha as a share of the
picture's greatest. The distance is the root of the mean square between two, of
255. A picture goes to the nearest texture of its proportions, if that is within
10, and to those within 1 of the nearest; a texture takes the nearest picture,
of those as near the largest.

Two things a pack may have either way are worked out and not assumed. Whether its
rows begin at the bottom, as the console's memory has them, is decided by the
most of the pack's pictures, as one alone may look the same both ways. Whether
128 or 255 is opaque is decided for each by which of the two its texture's mean
alpha is nearer.

## Measured, on Infection's 4,899 different pictures

400 of them at twice the size (Lanczos), at 16 cells a side, looked for among all:

| the picture is | from its own texture: half, 99 % within | the nearest other: 5 %, half within | its own is nearest |
| --- | --- | --- | --- |
| only larger | 0.3, 2.9 | 2.3, 19.9 | 99.5 % |
| lighter or darker by a little, with noise | 4.0, 11.1 | 3.7, 20.0 | 94.8 % |
| in other colours, more contrast, much noise | 12.1, 25.0 | 6.5, 23.9 | 83.5 % |

So 10 takes nearly every picture that was only made larger, and one painted anew
in other colours is left out and listed. It cannot be told by the distance alone
that a picture is of no texture: were the right one not there, a fifth of these
would have found another within 10. Those are twins and colour variants, which
the eye hardly tells apart. 32 cells tell more of them apart than 16, so 16 are
for finding the sixteen nearest and 32 for choosing.

The real command on a pack of 400 made that way, bottom row first and 128 for
opaque: all 400 back under their own names in 3 seconds, and 115 files more. 92
of those are the very same picture under a second name, and 23 are twins: the same
rays, puddles and rocks, looked at side by side and alike.

A second pack was not made for this: 4,394 pictures the old Python tools had
written, textures of several volumes and screenshots among them, under names of
their own. 3,903 found a texture of Infection's in 8 seconds. A dungeon drawn with
the mod that made is the game's own frame to 0.38 of 255 a channel, one pixel in
ten thousand off by more than 40.

## Reading

Packs come as PNG and as DDS, mostly BC7. The blocks are read by `bcdec_rs` (MIT,
no code marked unsafe, no dependencies); BC1, BC2, BC3 and plain RGBA and BGRA are
read too. What is written is PNG, the one format of [[775]]. A PNG that is
already the right way up and as clear as it should be is copied as it is.

## Tests

`a_pack_for_an_emulator_is_known_by_its_looks` remakes 330 of the disc's textures,
half as PNG and half as DDS, larger, lighter, upside down and with half the alpha:
329 come back under their own names (one under a twin's), the right way up and as
clear as they were; noise and a torn file are left out and said.
`what_is_no_pack_is_refused`, `a_look_is_the_same_at_any_size`,
`a_surface_is_read`, `a_mod_is_made_for_pictures` and `a_conversions_log_is_read`
hold the parts. The launcher's page was looked at in a window of its own, the
folder chosen in the desktop's dialog, the progress, the result and a dialog that
does not open.

**Still unknown:** how many pictures of a pack that has been published find their textures: only packs made here the same way were tried
