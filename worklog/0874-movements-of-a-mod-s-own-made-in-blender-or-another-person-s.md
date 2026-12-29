---
number: 874
title: Movements of a mod's own, made in Blender or another person's
date: 2026-12-29
area: tooling, engine, render
files: crates/piney-data/src/anim/write.rs, crates/piney-data/src/archive.rs, crates/piney-glb/src/moves.rs, crates/piney-glb/src/write.rs, crates/piney-render/src/moves.rs, crates/piney-mods/src/moves.rs, crates/piney-game/src/moves.rs, mods/good-manners
started: 2026-12-29T00:56:20-07:00
took: 3h 42m
---

# 874. Movements of a mod's own, made in Blender or another person's

A mod could give a body another look ([[828]]), and it went on moving as the disc has it: a
Kite in plate still ran as a boy with two knives. The folder `moves` of a mod now says how a
body moves. A file of glTF animations made in Blender takes the place of the movements of the
same names, and a line of text has somebody move as somebody else does. The page is
[moves.md](../docs/port/moves.md).

## Where it goes in

Everything that plays a movement finds it as a clip in the body's file: by its place there, by
its name, by how many frames it has, and by the notes on it, which say when a step is heard and
when a blow lands. So nothing that plays was changed. The clip is written again into the file's
bytes as the archive hands them out, in the place it had, and town, field, battle, cut scene and
kept state all read the one file. `Archive` takes several such versions one after another now
(`Versions`), so that a mod's version of a file from its `disc` folder comes first and another's
movements go into that.

Rejected: a table of movements beside the file, asked at every place that plays one. There are
many such places, each with its own idea of a clip, and a state would have had to say which of
the two it meant.

## A bone that was moved twice

The reader and the writer each had their tests, and those were green. Then the smallest example
was played, a bow of two bones, the back's and the head's. Kite bent his back, and his head lay
at his left foot with his coat drawn out to it.

A clip's records do not name the bones. Each clip has objects of its own, one there for every
bone (`ExtObj`: 618 for 36, the head), and its records name those. The writer looked for a
record of object 36, found none, left the game's in, and put a second one behind it. To the game
that is a second head, on a neck that nothing had made. With every bone in the file there was a
whole second skeleton, which hung together, and so an exported file changed and brought back
looked right. The writer's test had a file in which the records named the bones, as none of the
disc's does. It has a stand-in now (`who_is_there_for_a_bone_moves_as_it_is_told`).

With that right the head would still have been bent too far, which the reading of it showed. The
neck between the two bones is not in the file, goes along with the back, and takes the head with
it; then the head was turned by all it does in the file, in which the back's bend is once more. It
now goes from the neck by what it does from the back only.

Then he bowed in the air: the movement whose place the bow takes is a jump on the spot, and two
bones leave him the legs of it. That is what is wanted of a nod and not of a bow, so the example
is a skeleton of nineteen bones now, hips and legs among them. And hips that are in a file stand
where the file has them: the two bones above them, which carry the whole body through the jump,
are nobody's joints and are left out of it.

The same tests showed that a movement put in the place of another was 81 units from where it
should have been. It is 0.03 now.

## What was measured

- Written out and read back, all movements of Kite, a Blademaster, a Wavemaster and a Goblin
  leave their files as they were, to the byte, on all eight discs.
- Into Blender 5.3 and out again, at 30 frames a second, none of Kite's 22 counts as changed. At
  the 24 Blender begins with all 22 do, though it looks much the same; the guide says so.
- The nod of two bones: the head 14.4 units to the front and 3.7 lower, the pelvis and the feet
  where the game has them. The example's bow: hips and toes within 0.1 of one height all through,
  where the game's jump moves them by 46 and 24.
- Kite with a Heavy Axeman's run is at the same places at every frame as with his own, on all
  eight discs, and a state kept in the middle of it goes on without the mod
  (`he_runs_as_the_mod_has_it`).
- With a Heavy Axeman's run and BlackRose's swing every bone of his is turned as theirs within
  0.08 degrees. His legs are of another build, and bent alike they put his toes 7 units under the
  ground, where the Axeman's go 1. The whole is set down by his feet now: 0.7 to 0.9 in the run,
  7.1 to 7.2 in the swing, which goes that deep on the disc as well.
- `--export-models` writes Infection's 175 bodies with 1,326 movements in 67 seconds, the whole
  683 MB.

A rule cannot yet choose a movement while the game runs, and Kite's class is Twin Blade whatever
he looks like. That is the next step in [plans/modding.md](../plans/modding.md).

The clock of this entry ran through a night in which checks took turns.

**Still unknown:** nothing.
