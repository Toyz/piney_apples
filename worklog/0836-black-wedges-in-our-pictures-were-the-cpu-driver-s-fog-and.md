---
number: 836
title: Black wedges in our pictures were the CPU driver's fog, and VU1's edge rule run
date: 2026-12-27
area: render, test
files: crates/piney-render/src/near.rs, crates/piney-render/src/canvas/pixel.wgsl, crates/piney-render-classic/src/convert.rs, crates/piney-render-modern/src/mesh.wgsl, tools/test_near_rs.py
resolves: 283.29
started: 2026-12-27T20:45:49-07:00
took: 1h 9m
---

# 836. Black wedges in our pictures were the CPU driver's fog, and VU1's edge rule run

Pictures drawn without a graphics card had black wedges at their edges: the
near floor in Mac Anu, a corner of Carmina Gadelica, a wall's end in a dungeon.
The maintainer asked why, of one of ours. They looked like holes, and I took them
for the console's own, since VU1 does drop triangles at the camera. That was wrong.

## What it was

A ray through a black pixel meets a triangle of the floor whose three corners are
all in view (`MDL_sr3flo1_1` in Carmina Gadelica, 567 to 1161 deep), and behind it
the water and the sky. A hole would have shown those. So the triangle was drawn, and
drawn black: Mesa's CPU driver (lavapipe), which our tests and pictures use, gets
`@interpolate(linear)` wrong on some triangles the screen's edge cuts. `fog_f`, the
fog's share by each vertex's depth, was the one value read so. [[716]] had seen it and
left it, because a graphics card has it right.

A vertex now hands on F times its w, and the pixel divides by the w there. That is
the same straight line across the screen, by the interpolation every driver has
right. F is rounded down with a 32nd to spare, so that a constant one stays exact, as
the vertex alpha is.

Pixels in which the two renderers were apart in one picture of each scene, of 229,376:

| | before | now |
| --- | --- | --- |
| a field | 33,071 | 0 |
| Carmina Gadelica | 13,751 | 1 |
| Fort Ouph | 6,531 | 103 |
| a dungeon of Theta | 4,999 | 0 |
| a high field | 3,917 | 0 |
| Lia Fail | 3,651 | 7 |
| Mac Anu | 1,267 | 53 |

`two_renderers::towns_and_fields_are_the_same_picture` holds three of them to it.
Over 20 scenes of 20 pictures each the most in one is 253, but for Macha's arena with
3,436 on the floor under a spell's light (66,841 before).

## What VU1 drops

On the way the rule for triangles not wholly in view, until now read from the
microcode ([[61]]), was run. `tools/test_near_rs.py` puts random strips through
`mc_DrawTriSFast` and `mc_DrawTriLC` and compares what they send with the port, 1,500
strips on each of the eight discs, with one outcome on all:

- a vertex is inside when 0 < x, y < 4095 in the primitive space and 8 < w < 2^20,
  for the lit and boned programs as for the plain one. The port had 0 <= x, y < 4096,
  and any w over 0 for the former;
- the plain program cuts one when its last vertex is nearer than `divZ` **and at
  least one of the three is inside**. The port did not have the second half, and drew
  some the game leaves out.

Both are `piney_render::near::Edge` now, which both renderers go by. A wide picture
still has them cut ([[764]]).

A setting that cuts all of them was written and taken out again: in 60 pictures of 20
scenes, towns, fields, dungeons and bosses, it changed not one pixel.

A stream's lit models and the opening demo's plain ones were drawn by the other
program's rule; they have their own now. The desktop's plain ones still say the lit
program's: the fixtures of a dungeon played from the title hash a frame with that
field, and the desktop's models stand in the middle of the picture.

**Still unknown:** why the floor of Macha's arena still speckles between the two renderers under a spell's light (3,436 pixels of one picture)
