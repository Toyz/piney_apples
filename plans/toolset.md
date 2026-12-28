# A toolset for the world

A program beside the launcher in which anybody can look at the world and change it: every
town, field and dungeon to walk through or fly over, what stands there to be picked up and
put elsewhere, and the mod that comes of it written by the program and open to a text
editor. The user's idea of 2026-12-28. It comes after the town of
[lia-fail.md](lia-fail.md), which is made without it: what is tedious there is what it is
for, and is written down here as it is met.

## What is there already

- The renderers draw any town, field, room, model and effect without a game running
  (`--mode world:N`, `field:`, the viewer), and the launcher has the components of its pages.
- A mod is a folder of text files, models and pictures, and its scripts are read again
  while the game runs (`mods watch`, [mods.md](../docs/port/mods.md)).
- What a mod puts into the world is a list of plain actions (`put_spot`, `put_person`,
  `put_foe`, `clear_scenery`, `model`), so a scene laid out by hand can be written as them.

## What was tedious

- **Where something is.** A place is found by standing on it and printing `position(0)`.
  The toolset shows it under the pointer.
- **What is on top of what.** A chest on a lookout's deck needs the lookout's place, which
  a script knows only once it stands, and the deck's height, which only Blender knows.
  Things are put on things there, and the program does the sum.
- **What is solid.** Nothing shows it: whether a stair holds is found by walking up it. The
  toolset draws floors, walls and what the camera passes in colours over the picture.
- **A model again.** Scripts are read again as they are saved, a model only at the next
  start.

## The first step, when it is its turn

The viewer's scene and a fly camera in a page of its own, with the solid ground shown and
the pointer's place under it: useful by itself to who writes scripts by hand, and what
everything else stands on.
