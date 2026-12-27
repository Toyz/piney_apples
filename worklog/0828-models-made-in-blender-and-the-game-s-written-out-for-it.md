---
number: 828
title: Models made in Blender, and the game's written out for it
date: 2026-12-27
area: render, content, tooling
files: crates/piney-glb/src/lib.rs, crates/piney-render/src/shape.rs, crates/piney-render/src/rest.rs, crates/piney-render/src/figure.rs, crates/piney-mods/src/models.rs, crates/piney-game/src/extra/models.rs, mods/wooden-swords, docs/port/models.md
started: 2026-12-27T14:49:05-07:00
took: 1h 27m
---

# 828. Models made in Blender, and the game's written out for it

A mod can bring a model made in Blender: a `.glb` in its folder `models`, called as the
game's file or model it is drawn in place of. `--export-models` writes the game's own out
to begin from, 176 bodies on their skeletons and 7,462 rigid models for `INF`, in 10
seconds. Both renderers draw them ([models.md](../docs/port/models.md)); [[825]] had
only models of the disc.

## The pose at rest is not on the disc

A `.glb` has its skeleton at rest, and a program bends the skin from there. The game's
bodies have no such pose: a vertex is kept in the space of each bone that moves it, and the
nodes only stand anywhere in an animation. But a vertex on two bones is in the file twice,
and at rest, only there, both have it in one place. So each bone is turned, from the one it
is on outwards, until what they share meets: the best turn for two sets of points (Horn's
quaternion, the largest axis of a symmetric 4 x 4, by Jacobi's rotations), the joint fixed
where the animations never move it. Three vertices on a line do not hold a turn, so it is
pulled towards the one the animations agree on. Pulled once, that left about a degree of the
animation's in a bone that its vertices do hold; from where it came to, eight times over,
it leaves none and still holds the undecided ones. Under 10 ms a body.

## Measured

`every_body_stands_as_it_did` writes all 176 out, reads them back and poses both in the
first frame of every animation they have: 3,858,789 vertices, half of them within 0.003 of
the game's place, 99 % within 1.43, the furthest 15.2 (`field_k`), where Kite is 160 high. What
is off is on two bones, whose two places are one in a `.glb`.

`a_model_comes_back_as_it_was`: BlackRose, Balmung, Mia and Elk beside Kite in Mac Anu, on
eight discs with both renderers, 303 to 649 of 917,504 pixels off by more than 24 of
255, all at edges. With files that Blender 5.3.1 had read and written in between
(`PINEY_MODELS`), 304 to 685.

Khronos's validator found four faults in what the writer made, which our own reader had
passed over: a last row of a bind matrix of 1.0000001, the number of a bone that
has no weight, a bone twice in one vertex (`cnw1`), a skinned mesh under another node. None
is left in the 38,194 files of `INF`, `MUT`, `OUT`, `QUA` and Japan's Infection.

## What was decided

- The joints are the game's, not the shape's: the sword is put in the hand by the game,
  and would hang beside a shorter arm. So a model is fitted to the skeleton.
- A skeleton that lies as ours does but for right angles is taken as exactly ours. Programs
  name a bone's axes as they like (Blender's importer offers three ways), and what a body
  of another volume differs by at rest must not bend a mod's.
- Where the game shows a body in a picture the shape has none for, the shape stays as it
  is; one of the disc's gives way to the game's, as before. Else a Kite of one's own would
  be gone for the green hours of Infection.
- A `.glb` that needs an extension (compression) or a file beside it is refused in words.

`mods/wooden-swords` is the example: two swords and a knife made in Blender by a script,
none of the game's in them, for every pair of twin blades
(`twin_blades_are_wooden_swords`, eight discs). There are two sorts of those: `cwdhsw00` to
`08`, one mirrored for each hand, and `cwdhkn00` to `08`, which stand straight off the fist;
`MUT` begins with a pair of these.

## A name that was none

[models.md](../docs/port/models.md), the comments and two tests named a sword `w011+MDL_w011`
since [[825]]. No disc has such a file; a test that looked for it said so. It is
`cw1hsw00+MDL_cw1hsw00`, and Kite's first pair on `INF` is `cwdhsw02`.

**Still unknown:** whether players want a model with proportions of its own, whose joints lie elsewhere than the game's; what the game puts in its hands would have to follow
