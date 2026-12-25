---
number: 762
title: The shadow volumes cost two fifths less: each vertex worked out once, and no render graph to build
date: 2026-12-25
area: render, engine
files: crates/piney-desktop/src/draw/shadow/vu1.rs, crates/piney-desktop/src/draw/shadow/draw.rs, crates/piney-data/src/shadow.rs, crates/piney-data/src/model.rs, crates/piney-data/src/field/ee.rs, plans/modern.md
started: 2026-12-25T10:46:06-07:00
took: 32m
---

# 762. The shadow volumes cost two fifths less: each vertex worked out once, and no render graph to build

Modern's plan asked for a render graph next: the frame-buffer tricks as
passes that name what they read and write, with no ad-hoc copies. Counted
first, over 20 scenes at 150 frames each, there is nothing for one to do.
What a frame does spend time on, beside its draws, is the shadow volumes,
so those were made cheaper instead, with every bit the same.

## What a frame's passes are

`Canvas::steps` already resolves a frame to its draws with the copies and
the shadow passes as named steps between them.

| scenes | passes | copies of the frame buffer |
| --- | --- | --- |
| Mac Anu, Dun Loireag, Carmina Gadelica | 2 to 3 | one, 128x128, the water's |
| the other towns | 2 to 3 | none |
| fields | 4 | two, shrunk to 256x128 and 128x64 |
| dungeons | 2 | none |
| bosses | 2 | none; the last frame is read as it is |

Each has one shadow pass. Every copy is read by a draw after it and holds
what no other copy does, so a graph could merge no pass and drop no copy.
(The streams' raster noise copies up to eight bands of 512x32, each from
a picture the last band has changed.)

## Where the time went

`shadow::kicks`, VU1's programs, was 28 to 57% of a frame's step. It cannot follow the lighting to the GPU and
stay exact: a draw reads what the one before left in VU1's memory (the
clip buffers' w, vf18, the MAC flag; [[708]] has the frame's other costs),
so the volumes run in order, and a saved state holds that memory.

But most of it was the same sum again. VU1 takes each triangle's three
vertices and each edge's four through the matrix, the divide, the
conversion and the guard band's test, and a vertex of a closed volume is on
six or so of them. The port did as VU1 does. Now:

- a vertex is worked out once a draw where the mesh has it, and once where
  the stretch moves it, and kept (`Run::corner`);
- the directions' floats are made with the mesh, not each draw;
- so are the box's extremes, which are integers (`VertexBox::extremes`);
  the draw only scales them, as `ccBbox_SetBox` does;
- the box's 16 corners and the clip programs' distances use the four-wide
  arithmetic (`ee::Wide`) that the matrices already did, and the clip works
  each vertex's distance out once, not as the end of one side and again as
  the start of the next. (The second is of the vertex's `ADDx` copy, which
  differs only in a -0, and the distance has 0 added itself.)

Release build, 300 frames a scene, median step in ms, and in brackets what
the VU1 half and the EE half take of it a frame:

| scene | triangles | before | after |
| --- | --- | --- | --- |
| Mac Anu | 2,399 | 1.76 (0.61, 0.17) | 1.44 (0.32, 0.14) |
| Dun Loireag | 4,219 | 1.94 (1.07, 0.32) | 1.37 (0.55, 0.26) |
| a field | 1,858 | 1.40 (0.51, 0.13) | 1.23 (0.27, 0.11) |
| a dungeon | 1,225 | 1.15 (0.66, 0.09) | 0.82 (0.37, 0.08) |
| Kyvia, his fourth phase | 1,907 | 1.35 (0.50, 0.17) | 1.04 (0.24, 0.12) |

The dungeon's gain is half the clip's: 193 of its polygons a frame are cut,
0.30 ms before and 0.19 after. The machine was busy with other work while
these were taken, so the last digit is worth little.

`tools/test_shadow_rs.py` holds it: the box, the check, vf21 and every word
of every kick against the game's own code run in eemu and on the VU model,
on all eight discs.

**Still unknown:** nothing.
