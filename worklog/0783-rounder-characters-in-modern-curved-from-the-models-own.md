---
number: 783
title: Rounder characters in Modern, curved from the models' own normals
date: 2026-12-26
area: render
files: crates/piney-render-modern/src/round.rs, crates/piney-render-modern/src/mesh.wgsl, crates/piney-render-modern/src/meshes.rs, crates/piney-render-modern/src/lib.rs, crates/piney-game/src/session/tests/rounder.rs, crates/piney-game/src/settings/table.rs
started: 2026-12-26T10:08:47-07:00
took: 37m
---

# 783. Rounder characters in Modern, curved from the models' own normals

Issue #105 asks for the cut scenes' models in play. There are none to use:
[[716]] and [[717]] counted one model a character on all four discs, the same
in a field, a town and an engine-drawn cut scene, and the finer figures people
remember are in the recorded movies. So the Modern renderer makes the models
there are rounder. It is a setting, `rounder_characters`, off by default.

## How

Each triangle of a lit body, a bone's or a skin's mesh, becomes a cubic patch
over its three corners and their normals (Vlachos and others, "Curved PN
Triangles", 2001). `mesh.wgsl` already worked out all three corners for every
vertex, to know whether VU1 would drop the triangle, so the patch needed no
new stage and no new buffer: the draw asks for n x n times the vertices, and
each finds its place on the patch from its number.

A bent side follows the normals at its ends, so two triangles with one side
between them open a crack where their normals differ. The usual cure averages
the normals, which would turn a sword's edge into a sausage. Here a side bends
only when every triangle on it has the same normals at both ends, or opposite
ones, and stays straight otherwise (`piney_render_modern::round`). It is worked
out by place, not by vertex number, as a texture's seam doubles its vertices.
The discs' models are nearly all smooth, so that costs little
(`sides_that_bend`):

| disc | bodies | sides | may bend |
| --- | --- | --- | --- |
| INF | 190 | 737,967 | 92 % |
| MUT, OUT, QUA, Japan's Vol. 4 | 194 | 758,178 | 92 % |
| Japan's Vol. 1 | 167 | 651,162 | 91 % |
| Japan's Vol. 2 | 189 | 727,953 | 91 % |
| Japan's Vol. 3 | 189 | 733,539 | 92 % |

The two triangles of a side also have to get the same points on it to the last
bit, so both work it out from the same end.

n follows the pixels a side of the model covers, 1 to 5.

## What went wrong on the way

Orca's upper arm swelled through the plate he wears on it: the plate's sides
are hard edges and stay flat, the arm under it does not. Holding the bulge
back would have flattened every arm. Instead a new corner moves on the picture
only and keeps the depth of its place on the flat triangle, so what lies over
what is as the game has it.

## What it does

Frames of the timing test's 20 places, the bodies alone, at twice the PS2's
size (`rounder_measured`, Mesa's CPU driver):

| | flat | rounder |
| --- | --- | --- |
| vertices, Mac Anu | 34,032 | 62,382 |
| vertices, a dungeon | 16,902 | 67,608 |
| vertices, the most (Dun Loireag) | 55,446 | 112,380 |
| pixels covered, Mac Anu | 11,910 | 12,035 |
| pixels covered, Skeith | 22,547 | 23,253 |

Pixels of the background with a body on both sides, which is what a crack
would add, went down in 12 of the 19 places with a body in view and up by 19 at
most (Macha). Those were looked at one by one: hair and thin textures shifted
by a pixel, and one pixel at a boot's cuff in two places.

`rounder_characters_have_no_gaps` holds this for a town and a field, and that
switching it off again gives the game's picture to the byte.

The renderer itself is now a choice on the Settings page, where it was only a
flag, as rounder characters need Modern. Classic is still the default.

**Still unknown:** what the extra vertices cost a real graphics card; only the CPU's driver has drawn them
