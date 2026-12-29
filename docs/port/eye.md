---
title: A flying eye and what is solid
status: solid
volumes: all
covers: the console's fly and solids, piney_game::session::fly, piney_world::eye (Eye, Face, Stands, Seen, seen), Hits::faces, World (see_by, show_solids, eye, looked_at, set_down, on_the_map), CamList (set_aside, is_aside, active, driven)
worklog: 870
---

# A flying eye and what is solid

Not the game's. For whoever makes a [mod](mods.md): a place can be flown through while the
game goes on, what is solid there can be seen, and the program tells the numbers of any
place looked at, for a script to put something there. It is two commands of the console
(F1 or `` ` ``), `fly` and `solids`, and works in every town, field and dungeon on every
disc.

## Flying

`fly` opens an eye where the camera is. Close the console and the pad is the eye's; Kite
stands where he is and the game goes on round him, without a pad. `fly` again ends it, and
so does going to another place.

| the pad | |
| --- | --- |
| left stick, arrows | ahead, back and to the sides, the way it looks: ahead with its head down goes down |
| right stick | turns it, left and right, up and down |
| L1, R1 | straight down, straight up |
| R2, L2 held | four times as fast; a fifth, for the last few steps |
| cross | the one under the pad is set down at the mark |
| square | the place at the mark is written to the console and the log |
| triangle | what is solid shown, or no longer |
| circle | ends it: the camera is behind him again |

In the middle of the picture is a mark, and under it what it is on and where:

```
Floor
x 1240  y -560  z 0
```

Square writes the same as a script has it, `{ x = 1240, y = -560, z = 0 }`, to be copied
into `put_spot`, `put_person` and the others ([spots.md](spots.md), [people.md](people.md)).
The numbers are the game's units, of which Kite is 160 high: x and y over the ground, z up.
In a field they are those of its map, which goes round at 48,000: just over its edge x is
47,900 or 100 and never less than 0.

The land of a field is drawn round the eye, not round Kite, so that it can be flown over as
far as one likes; people and foes are where they are, near him, and those over some 4,600 from
him the game does not draw. Cross brings him after it.

## What is solid

`solids` lays every solid face within 9,000 units over the picture, whether one flies or
walks. What is behind something else is hidden by it.

| colour | |
| --- | --- |
| green | a floor: one stands on it. In a field this is the ground as the game has it, cells of 600 units with two faces each |
| red | a wall that stops the camera too |
| yellow | a wall the camera passes |
| blue | a ceiling, which stops nobody |

A mod's own faces ([spots.md](spots.md#solid-by-its-shape)) have the same colours, paler, and the
mark's text says `Floor of a mod`. A round body, as people, chests and a mod's things without a
shape have, is no face and is not shown.

## How it is done

The game's cameras are kept in one list whose active one everything asks for: who is in
view, what fades near the edge of sight, the fog, where a sound comes from. The eye stands
in that one's place (`CamList::set_aside`) and the game's own go on being moved as they
would be; the steps that move them ask for `driven`, the one the game has active. So the
camera needs no putting back, an event or a boss may take it meanwhile, and with no eye
open the two are the same.

With a mouse, in a window beside a list of the places taken, it is the
[toolset](toolset.md).

The faces are those a step is tried against (`Hits`): the collision model of the place,
what the mods have put there, and a field's height map. The mark is where a line from the
eye meets the first of them. They are drawn from their own numbers a hair nearer than they
are, over what is there, and write no depth.

Neither is kept in a save state, and a pad log plays a flight again as it does
the rest.
