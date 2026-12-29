---
number: 873
title: A window to see the world and point at it, for making mods
date: 2026-12-29
area: tooling, ui, engine
files: crates/piney-launcher/src/toolset.rs, crates/piney-launcher/src/toolset/world.rs, crates/piney-game/src/extra/stage.rs, crates/piney-game/src/session/fly.rs, crates/piney-world/src/eye.rs, crates/piney-world/src/world/stood.rs, crates/piney-render/src/figure.rs
started: 2026-12-28T22:00:07-07:00
took: 2h 49m
---

# 873. A window to see the world and point at it, for making mods

`piney-apples --toolset` opens a window that shows the running world to whoever makes a mod.
The pointer flies through it, and says of any place of the picture what is there, whose it is
and where, as a script has it. It is the second step of
[plans/toolset.md](../plans/toolset.md); the first was the eye in the game itself ([[870]]).
The page is [toolset.md](../docs/port/toolset.md).

## Two processes

The window does not play the game, it asks for it. It starts the same program again in game
mode with `--stage`, which has no window and no sound: for each line of JSON on its standard
input it plays one frame and answers with what there is to say of it and its picture
(`piney_game::stage`). A mod that brings the game down so leaves the window standing, which says
why and can begin the world again, and a tool of somebody else's can do the same asking.

Rejected: the session inside the window's own process. A panic in a mod's model would have
taken the window with it, and the two would have had to share one graphics device, the
window library's and ours.

The answers go over standard output, where a program may print a line at any time. Each begins
with eight bytes that are looked for, so that such a line is passed over; the test writes one
that has half of them in it.

## What is under the pointer

[[870]] has the mark in the middle of the picture by a line straight ahead of the eye. For any
other place the line needs the lens, and the game has no lens as such: it has one matrix from
the world to the frame buffer. That one the other way round, applied to the place at the depth
of a point ahead, gives a second point of the line. It is done in 64 bits, since the matrix
holds depths of 16 million beside places of 48,000. In a field, at three places of the picture,
the eye turned to what it found has the same place under its mark within 3 units.

People and things have no faces. They are met by the same line as upright round bodies, as wide
and high as the game has them, and named as a rule is told of them
(`rules_target`). A mod's thing that is solid by its shape has faces, and those know whose they
are: a kerb of Lia Fail's plaza is told as the spot `ground` of `lia_fail`. The list beside
the picture has everyone and everything by the mod that put it there.

## What holds it

- `another_program_flies_it`: the asking, a line nobody understands, the picture, the three
  places, Kite in the list and under the pointer, and the end of it by the console's `fly`.
- `its_pieces_are_known_by_name` (in `lia_fail_is_a_city`): a person of the city's and the
  ground of its plaza.
- `a_place_of_the_picture_is_a_way`, `who_stands_there_is_met` in piney-world, and in the
  launcher the asks that add up, the picture's colours and the list by mod.
- `the_window_can_ask_while_a_frame_is_drawn`: see below.

## What only the real window showed

The window was played on a desktop of its own, by its pointer and its keys, on Quarantine: a
drag and W fly, a click takes a place, a row of the list turns the eye to who it names, Lia Fail
is a press away, what is solid is laid over it, and the console answers.

The first drag froze the picture for good, with every test green. The thread that asks for
frames took its next question out of a lock in the head of a `while let`, and the guard of such
a head lives as long as the body, here the whole frame. The window waited for the lock to say
where the pointer had gone, a frame was always being drawn, and so it never got its turn. The
question is now taken in a line of its own, and the test plays a game that answers only once the
window has asked again.

## The guide to models

Beside it the page of a mod's models ([models.md](../docs/port/models.md)) says what was asked
for most: that a body moves by the clips of the figure whose place it takes, which of Kite's 22
there are and which file is which class, and how a rule gives him a look for every class. The
example was played as it is written there, on Infection's first day, and did not hold twice.
Its manifest had no `about`, so it did not load. Then it did, and Kite was Kite as ever, with
nothing in the log.

He wears green in his first hours, which is his model drawn with another picture than its own.
A shape of the disc's for which nothing is said of that picture was left alone, so that the
finer people of the cut scenes are never seen in the wrong clothes. That is right where a
recipe names some pictures and not this one. Where it names none at all, whoever wrote it wants
the one model for the other, and it now keeps its own pictures, as a model made in Blender
always did (`a_stand_in_is_drawn_whatever_kite_wears`). The six finer people all name theirs, so
nothing changes for them. A model that is not in its file is now told with those that are: Elk's
is `MDL_wm1body` in `cwm1body`, which nobody can guess.

The clock of this entry ran through the release of 0.1.19-beta.1 too.

**Still unknown:** whether what a mod has put there is to be moved by the pointer in the script
itself, or whether the line to write is enough.
