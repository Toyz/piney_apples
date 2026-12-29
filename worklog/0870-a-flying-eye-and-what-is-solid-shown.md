---
number: 870
title: A flying eye, and what is solid shown
date: 2026-12-28
area: world, tooling, render
files: crates/piney-world/src/eye.rs, crates/piney-game/src/session/fly.rs, crates/piney-battle/src/camera.rs, crates/piney-data/src/field/render.rs, crates/piney-game/src/session/tests/fly.rs, docs/port/eye.md, plans/toolset.md
started: 2026-12-28T18:37:41-07:00
took: 1h 7m
---

# 870. A flying eye, and what is solid shown

The console has `fly`, an eye that goes through any place by itself while Kite stands still and
the game goes on, and `solids`, which lays everything solid over the picture: floors green, walls
red, walls the camera passes yellow. In the middle is a mark with the numbers of the place it is
on, for a script to put something there. It is the first piece of the toolset of
`plans/toolset.md`, and the page is [eye.md](../docs/port/eye.md).

## An eye beside the game's cameras

Everything that asks who is in view asks `CamList::active`: people's and shopkeepers' cones, the
fades near the edge of sight, the fog, where a sound comes from. The eye stands in that one's
place (`set_aside`), and the steps that move the game's cameras ask for `driven`, the one the game
has active. So nothing has to be put back when the eye closes, a boss or an event may take the
camera meanwhile, and with no eye open the two are one. A field's land and the hits of what stands
on it are laid round the eye too, which the game does round Kite; people stay where they are, and
the game draws none of its keepers past 4,600 of Kite.

## What its pictures showed

The tests counted the triangles in the frame and passed. The pictures showed the mark and not
one colour, for three reasons, each found on them:

- The depth of a vertex has four bits of fraction, as its x and y (`sceVu0RotTransPers` ends in
  `vftoi4`), and the faces went without, sixteen times too far away. The test compares pixels now
  with and without the faces, in both renderers (`covered` in `session/tests/fly.rs`).
- A field's ground was drawn from the two faces `FIELD::InitQuad` makes its normals of, whose
  diagonals cross: a quarter of every cell had nothing under it, and the first cell tried was one
  of those. One stands on the two of `WORLD::GetHeight`, both along the diagonal that the drawn tile
  has too (`MDL_sf?5tur1`, read from four field types). `Field::ground_in` gives those, and none
  where the ground is hidden under a thing, whose own model has the floor there.
- Some cells stayed bare. They have a cover (grass, snow), a tile laid 2.5 over the ground
  ([field.md](../docs/engine/field.md)). The faces are drawn 4 off themselves now, on the eye's
  side.

A place asked for in the harnesses' way (`in_dungeon` with words that make no area) is no place;
the pictures take theirs from `candidates`.

## Its first use

A player asked why the Recorder of Lia Fail stood in an odd place, and I had taken the shops
beside the gate for empty from a picture. The eye found him in a minute, behind one of the plaza's stones with
his sign before his face. He has a desk beside the gate now ([[869]]).

`session/tests/fly.rs`: `an_eye_flies_over_a_field` on three discs (Kite and the game's camera stay
as they were, he is set down at the mark, the camera is his again),
`an_eye_flies_over_a_fields_edge` (there is ground under it, and its place is told as on the map),
`a_town_is_shown_with_what_is_solid`, and `fly_shots` for pictures. `town 5` in the console
goes to Lia Fail on Quarantine.

**Still unknown:** whether who makes mods wants round bodies (people, chests, foes) shown as well
as faces.
