---
number: 829
title: The cut scenes' finer people written out for Blender
date: 2026-12-27
area: render, content, tooling
files: crates/piney-render/src/shape.rs, crates/piney-render/src/rest.rs, crates/piney-render/src/figure.rs, crates/piney-game/src/figures.rs, crates/piney-game/src/extra/models.rs, docs/port/models.md
started: 2026-12-27T16:06:37-07:00
took: 48m
---

# 829. The cut scenes' finer people written out for Blender

`--export-models` writes the six finer people of the cut scenes out too, into a folder
`cutscenes`: whole, with the heads, hands and fingers that are models of their own, on
the skeleton of the body in play and called as it (`cutscenes/ctu1body.glb` is Kite). Put
into a mod's `models` as they are, they are what the mod Cut scene models draws; in Blender
they are something to change. On the way the finer Balmung's feathers turned out to be
drawn wrong since [[825]], and every body [[828]] writes to be turned to a side.

## At rest as the game's body is

A finer body has no animation in play, only its place in one scene, so what [[828]] finds
a body's rest by is missing. It is not needed: the figure is posed on the game's body at
rest, as it is drawn on it in any other pose, and written as it stands there
(`Figure::shape`). Read back, each bone is the game's own again, turned by nothing. Which
figure is for which body the rules of the program's own mods say, asked on the `draw` hook
with all of them on, so the export has no list of its own.

## Balmung's feathers

Under each arm of the finer Balmung hangs a sheet of feathers on three rows of bones. The
game's Balmung has the outer two (`ua wing`, `fa wing1` and `2`) and not the middle one
(`fa wing4`, `fa wing5`); a bone the game's body has not stayed where the scene has it on the
bone it is on, as a finger does. So the middle of the sheet stood still and its sides went
with the game's, and in play the feathers were folded and stuck out. [[825]] was looked at
from the front.

A bone the body has not now goes, each frame, where the vertices it shares with bones the
body has are, by the fit that finds a body at rest; the sums that fit asks for are made once,
however many vertices there are. One that shares none stays as it did. It holds for a
mod's own model as well: a coat's tail between two legs goes with both. In the pictures of
Mia, Elk and Helba no more than 411 of 3.7 million pixels changed.

## Facing ahead

A body's root says only how it stands in an animation, so the files of [[828]] stood as in a
stance: BlackRose 52 degrees to the side, Kite 21, `chb2body` 59, 63 of the 158 bodies with
thighs by more than 2. In Blender the one half of a body is made of the other
only if it looks along an axis. So the pose at rest is turned to have the thighs side by side
and put in the middle; all 158 are, and since a figure goes by what lies between its bones
and the game's, both at rest, nothing drawn changes.

## Measured

`a_model_comes_back_as_it_was` now holds the finer people to the mod's own drawing too:
928 to 1,580 of 917,504 pixels off by more than 24 of 255 on eight discs with both renderers,
the most of them where the ends of Balmung's feathers let his legs through, which are drawn
in another order; Blender in between (`PINEY_FINER`) makes it 930 to 1,593. The bodies of
the game's are at 273 to 510. Khronos's validator finds nothing wrong with the six files or the
176.

`a_bone_the_body_has_not_goes_with_those_beside_it` and `a_body_faces_straight_ahead` hold
the other two.

**Still unknown:** nothing
