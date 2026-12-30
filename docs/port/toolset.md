---
title: The toolset
status: partial
volumes: all
covers: piney-apples --toolset (crates/piney-launcher/src/toolset.rs and toolset/world.rs), piney-game --stage (piney_game::stage: Ask, Move, Held, Told, Under, Here, answer), Session (fly_by, look_at, flies, here, under), piney_world::eye (through, met, upright), piney_world::world::stood (Stood, Pointed, World::stood, pointed_at)
worklog: 870, 873, 879
---

# The toolset

Not the game's. A window that shows the running world to whoever makes a [mod](mods.md):
one flies through it with the pointer, and it says of any place of the picture what is
there and where, as a script has it. It is the [flying eye](eye.md) with a mouse, and the
first piece of a tool to make mods with ([plans/toolset.md](../../plans/toolset.md)).

```
piney-apples --toolset        the first volume that is built
piney-apples --toolset 4      Quarantine; 1 to 4, or infection-jp and the other three
```

It needs a volume the launcher has built. Kite stands in its first town with a new game's save, and
nothing is written but a log: no memory card, no settings. The mods are those in
`piney-apples-data/mods` with the switches they have on the launcher's Mods page.

## The picture

| | |
| --- | --- |
| drag | turns the eye, as if the picture were held |
| wheel | ahead and back, 200 units a step |
| W A S D, arrows | ahead, back and to the sides |
| E, Q | straight up, straight down |
| shift with them | four times as fast |
| a click | takes the place under the pointer |

The eye opens at the first of these, where the camera is, and Kite stands from then on.

## Beside it

At the top is where the game is and what the pointer is on, with its three numbers:

| the pointer is on | it says | the place is |
| --- | --- | --- |
| someone, or a thing | their name, and what they are to a script: `person keeper of my-mod`, `look 29` (a row of `battle.npcs`), `foe 130`, `member 0`, a chest or a trap | where they stand |
| something solid | `Floor`, `Wall`, `Wall the camera passes` or `Ceiling`, and which spot of which mod it is where a mod has put it there | the point itself |

**What is solid** lays the faces over the picture as the console's `solids` does. Below are
four tabs:

- **Here** has everyone and everything in the place by the mod that put it there, the game's
  own last. A click takes the eye before it. What cannot be seen is in it too, as a spot that
  only waits for the player or a lamp.
- **Places** has those that were taken, the newest first. One taken is on the clipboard as
  `{ x = 1240, y = -560, z = 0 }`; a click copies it again.
- **Go** has the Root Towns, and closes the eye behind Kite. **Read the scripts again** is
  `mods reload`; **Start anew** ends the world and begins another, which a changed model needs.
- **Console** takes any line of the console: `gate Hidden Forbidden Holy Ground` goes to an
  area, `rule my-mod off` ends a mod. The keys go to its line as the tab is opened, and to the
  eye again after a click in the picture. Under it is every command there is; as one is typed
  those are left that it can still become, and the last one says all there is to know of it. A
  click on a command says it, or types it where something has to follow. Tab completes it, Up
  and Down go through the lines said before, and `help` clears the answers away.

## How it is done

The world is a second process, the same program in game mode with `--stage`: what a mod
brings down is that, and the window says so and can begin it again. It draws without a
window at twice the game's size and has no sound.

Nothing moves in it until it is asked. The window writes a line of JSON to its standard input
for each frame (`piney_game::stage::Ask`), of which every field may be left out:

| field | what |
| --- | --- |
| `lines` | lines of the console, before the frame |
| `eye` | `{ "turned": [left, up], "flown": [ahead, right, up] }`, in radians and units; the eye is opened by it |
| `look` | `[x, y, z]`: the eye is opened before a place, looking at it |
| `here` | true: who and what is there |
| `point` | a place of the picture, 0 to 1 across and down, to be told of |
| `pad` | `{ "buttons": n, "left": [x, y], "right": [x, y] }`, the game's pad while no eye is open |

The answer on its standard output is eight bytes `\0pineyA1`, the length of what follows as
four bytes, the least first, that many bytes of JSON (`Told`: the console's answers, where the
game is, who is there when it was asked, what is under the place, how many vertical blanks the
frame is for, the picture's size) and the picture, four bytes to a point. Whatever else a program prints there, its
version for one, is passed over by looking for the eight bytes. When no more lines come it
ends. A tool of somebody else's can talk to it likewise.

What is under a place is found as the eye's mark is, by the first solid face on a line. The
line goes from the eye through the place: the matrix that brought the world onto the picture,
the other way round (`piney_world::eye::through`). Who stands before that face is met by the
same line as an upright round body, as wide and high as the game has them
(`upright`). A thing of a mod's without a shape has the body its spot was given, not that of
its model; one that is solid by its shape is known by its faces, and one that is as large as a
place (`far`) not at all. Someone is named as a rule is told of them ([rules.md](rules.md)).
