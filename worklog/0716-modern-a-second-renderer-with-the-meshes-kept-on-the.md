---
number: 716
title: Modern, a second renderer with the meshes kept on the graphics card
date: 2026-12-23
area: render, test
files: crates/piney-render-modern/src/lib.rs, crates/piney-render-modern/src/meshes.rs, crates/piney-render-modern/src/mesh.wgsl, crates/piney-render/src/canvas/mod.rs, crates/piney-game/src/session/tests/two_renderers.rs, docs/port/renderers.md
started: 2026-12-22T17:31:55-07:00
took: 3h 50m
---

# 716. Modern, a second renderer with the meshes kept on the graphics card

The second renderer, `piney-render-modern`, draws the game's frames with the
meshes kept on the graphics card and VU1's programs run there. Its pictures
are Classic's to within the GPU's rounding, and encoding a frame takes the
CPU between a third and a fifteenth of Classic's time. `--renderer modern`
picks it; Classic stays the default. How the two are put together is on
[docs/port/renderers.md](../docs/port/renderers.md).

## What had to be split first

[[706]] made the `Renderer` trait, but everything behind it was one renderer:
the frame buffer, textures, copies, shadow packets and the GS's pixel stage
sat beside the CPU's vertex work. The first piece of this was moving all but
the vertices into `piney_render::canvas`, which both draw on. A second copy of
the pixel stage would have been the easy way and the wrong one: that shader is
where the GS's rules are, and two would have drifted.

What is left to a renderer is a draw's vertices. Classic works them out in
`convert` and sends them each frame, as [[708]] measured: 39 to 54% of the
draw's time working them out and 24 to 40% copying them. Modern sends a mesh
once, and each frame only matrices, lights and 64 bytes a draw.

## Are they one picture

`session::tests::two_renderers` draws each frame with both and counts the
pixels with a channel more than 2 off. The 20 places of the timing test, 20
pictures each over 200 frames, at 512 x 448 on Mesa's CPU driver:

| scene | the same, of 20 | pixels off: median, most |
| --- | --- | --- |
| mac-anu | 10 | 1, 253 |
| dun-loireag | 10 | 1, 209 |
| carmina-gadelica | 9 | 1, 20 |
| fort-ouph | 7 | 3, 196 |
| net-slum | 7 | 3, 73 |
| lia-fail | 1 | 12, 38 |
| field | 16 | 0, 1 |
| field-high | 15 | 0, 2 |
| dungeon | 0 | 18, 186 |
| dungeon-theta | 16 | 0, 1 |
| skeith | 9 | 1, 66 |
| innis | 13 | 0, 5 |
| magus | 13 | 0, 3 |
| fidchell | 14 | 0, 14 |
| gorre | 18 | 0, 1 |
| macha | 5 | 2, 29 |
| tarvos | 8 | 1, 28 |
| kyvia-fourth | 10 | 1, 4 |
| corbenik | 19 | 0, 1 |
| corbenik-third | 7 | 1, 4 |

What differs is two things, looked at in the pictures: edges that fall on a
pixel's centre (a dungeon floor's seam along one row), and surfaces at one
depth (the ornaments on the towns' gates, which speckle in both renderers,
each its own way).

## A fault that was not ours

The first comparison had a black triangle in the top right of Mac Anu that
the other renderer did not have, and two explanations of it were wrong: the
triangles VU1 drops, and those cut at the near plane. Classic had black
triangles too, elsewhere. It is Mesa's CPU driver: `fog_f`, which is
`@interpolate(linear)`, comes out wrong on some triangles the screen's edge
cuts, and they come out black. With `perspective` in that one
place both renderers' black triangles were gone. The table above was made
that way. The shader keeps `linear`, as the GS interpolates F; the test
allows for the driver.

The release program's walk through Infection's gate room showed it at its
worst: 26,722 of 229,376 pixels apart in one picture, Classic's floor half
black and Modern's whole. With the one word swapped the same 35 pictures were
at most 189 apart.

## What a frame costs

`session::tests::frame_times`, 300 frames, thread CPU time, the median of the
draw's encode:

| scene | commands | Classic, ms | Modern, ms | times less |
| --- | --- | --- | --- | --- |
| mac-anu | 83 | 3.11 | 0.53 | 5.9 |
| dun-loireag | 137 | 4.49 | 0.56 | 8.0 |
| carmina-gadelica | 119 | 2.94 | 0.46 | 6.4 |
| fort-ouph | 108 | 2.91 | 0.38 | 7.7 |
| net-slum | 80 | 5.01 | 0.33 | 15.2 |
| lia-fail | 49 | 0.63 | 0.15 | 4.2 |
| field | 436 | 2.32 | 0.53 | 4.4 |
| field-high | 449 | 1.89 | 0.57 | 3.3 |
| dungeon | 138 | 1.31 | 0.41 | 3.2 |
| dungeon-theta | 123 | 1.77 | 0.31 | 5.7 |
| skeith | 77 | 2.23 | 0.22 | 10.1 |
| innis | 49 | 3.09 | 0.21 | 14.7 |
| magus | 149 | 1.82 | 0.25 | 7.3 |
| fidchell | 79 | 2.11 | 0.32 | 6.6 |
| gorre | 89 | 3.32 | 0.24 | 13.8 |
| macha | 167 | 2.99 | 0.53 | 5.6 |
| tarvos | 194 | 2.85 | 0.37 | 7.7 |
| kyvia-fourth | 284 | 3.46 | 0.54 | 6.4 |
| corbenik | 197 | 2.38 | 0.31 | 7.7 |
| corbenik-third | 185 | 2.38 | 0.26 | 9.2 |

Modern's slowest frame is a scene's first, when it sends the meshes and makes
the pipelines; on this driver that is compiling shaders for the CPU.

Two costs both renderers had went too: each frame-buffer copy was a new
texture every frame, and each shadow pass made its own uniform buffers,
vertex buffers and bind groups. Copies now serve again when the size is the
same and the copy fills them (one that hangs over the frame buffer's edge
must show zeros there, so it is still made anew), and a frame's shadow passes
share one buffer of each. Classic's pictures did not change by a byte:
1,928 pictures of 52 scenes on the four discs, the same as before.

## The finest models

Asked whether Modern could use finer models, the discs were counted: every
model in all four. There is one model a character, the same in the fields,
the cut scenes and on every disc; nothing finer was left on them. The only
lighter copies are two of Mac Anu's own pieces, `MDL_obj_02lod` and
`MDL_obj_05lod` (3,879 and 1,062 triangles for 6,777 and 3,676), which the
game swaps in when the camera is far to the north, the gate one arrives at
included. Files named `_h` in the fields
are the shapes things are hit by, and an enemy's `x` file is a Data Bug's
second overlay, not a finer body. The plan has what follows from it
(plans/modern.md, Rendering 8).

**Still unknown:**
- what a frame costs a real graphics card: every time here is the CPU's
- whether the towns' gate ornaments speckle on a PS2, which depends on which of two surfaces at one depth its Z puts in front
