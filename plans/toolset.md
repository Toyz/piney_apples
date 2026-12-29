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
  The console's `fly` shows it under a mark now ([eye.md](../docs/port/eye.md), worklog 870);
  the toolset shows it under the pointer.
- **What is on top of what.** A chest on a lookout's deck needs the lookout's place, which
  a script knows only once it stands, and the deck's height, which only Blender knows.
  Things are put on things there, and the program does the sum.
- **What is solid.** Nothing shows it: whether a stair holds is found by walking up it. The
  console's `solids` draws floors, walls and what the camera passes in colours over the
  picture; it found in minutes that Lia Fail's Recorder stood behind a stone.
- **A model again.** Scripts are read again as they are saved, a model only at the next
  start.
- **A whole place.** The city of Lia Fail was laid out by a program of 450 lines that writes
  its models: a street, a house or a stall is a line in it and is moved by another number. In
  the toolset such a piece is picked from a list, put down and turned, and what it is made of
  can be told to it again later.
- **The ways.** 115 places and the ways between them, each tried against every wall by a second
  program. The toolset draws them on the ground and says at once which one goes through a
  house.
- **Two faces in one place.** The game shows a face from both of its sides, so a wall that
  has a second one behind it flickers. It is seen only in the picture; the toolset finds it.
- **Lamps by numbers.** A lantern is a model, and its light a line in a script somewhere else.
- **Letters the disc has not.** A Japanese text with a sign outside its 3,364 is refused as a
  whole, and the row shows the one before it. The toolset marks the sign as it is typed.
- **What a counter reaches.** One speaks to somebody no farther off than 300 and the widths of
  both: a keeper too far behind the counter cannot be spoken to, and nothing says why.

## The first step

In the game itself, and there: the eye that flies, the solid ground shown, the place under
the mark written as a script has it, and somebody set down there.

## The second

The same in a window of its own, with a pointer instead of a pad
([toolset.md](../docs/port/toolset.md)): `piney-apples --toolset` runs the game as a second
process that is asked for each frame, so that a mod which brings it down leaves the window
standing, and a tool of somebody else's could do the asking.

Next, what stands there is in a list beside the picture, by the mod that put it, and what is
under the pointer is named: a person, a spot, a piece of the scenery. Then one is picked up and
put elsewhere, and the line that does so is shown.
