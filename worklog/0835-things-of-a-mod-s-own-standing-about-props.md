---
number: 835
title: Things of a mod's own standing about: props
date: 2026-12-27
area: world, render, script
files: crates/piney-world/src/world/people.rs, crates/piney-world/src/draw.rs, crates/piney-render/src/figure.rs, crates/piney-render/src/canvas/figures.rs, crates/piney-rules/src/put.rs, crates/piney-mods/src/placing.rs, crates/piney-game/src/session/tests/props.rs, mods/signposts/signposts.lua
started: 2026-12-27T19:33:43-07:00
took: 1h 1m
---

# 835. Things of a mod's own standing about: props

A mod can now put a thing of its own into the world: a signpost, a crate, a
statue, any shape made in Blender or any model of the disc's, in a town, a field
or a dungeon's room. It is a spot ([[814]]) that has something standing in it:

```lua
put_spot({ who = "post", name = "Signpost", says = "To the dungeon.",
           model = "signpost", turn = heading, size = 100, solid = 20 },
         { ahead = 350, aside = 130 })
```

`model` is a name the mod's `models` folder has (a `.glb`, or a recipe of a file
of the disc), `turn` a heading in degrees (without one it looks at the player as
it is put), `size` per cent, `solid` how near anyone comes to its middle. `solid`
is the spot's and not the model's, so that a wall can be made of spots nobody
sees.

## How it is drawn

A thing is a `ModelDraw` with no file and only a shape
([[crates/piney-render/src/frame.rs#alone]]): the canvas puts the figure there
once it is made and draws nothing until then, or without mods. A figure used to
be fitted onto a model's bones; by itself it needs none
(`Piece::of`, `Figure::alone`): a shape of a mod's stands as it was made, one of
the disc's with its middle over the place and its lowest point on the ground,
because the disc's weapons are made about the hand and lie half under it. It is
lit as the people are, by the town's or the field's lights, without its size in
the light's matrix, and fogged by depth. It is drawn over the field's edge as
people are ([[820]]).

The body it hangs on is a `ccRtownPC` in its hidden act, as a spot's is. Hidden
ones take their body off the list as that act begins at process 0, so a thing's
begins at 1. The body's kind is a chest's (`gimmickTbl` type 0x4000): the kind of
a townsperson's is 2 on the first discs, which `HitCheck`'s mask for a party member
an AI moves (0xfffffff8) leaves out, so the party walked through it.

## A question more

`entrance()` answers where the field's dungeon is, as `position(0)` does for the
player. The example [signposts](../mods/signposts) puts one post by the way in
every field and turns it there, the shorter way round the field; its model is 344
triangles made in Blender.

## Checked

- `session::tests::props`: on all eight discs in Mac Anu and in two fields, in
  both renderers: the post and a blade of the disc's three times its size are
  drawn, and with no models of mods the picture is what it was; after a save
  state Kite comes to 162 (155 on one disc) of the middle of what is `solid = 90` (he is 72.5 wide as
  he runs) and the button is on it; put again it is at its new place alone and in nobody's
  way; with the rule off both are gone.
- `a_signpost_shows_the_way` plays the example, `they_are_seen_over_the_edge` has
  one past a field's edge as deep in the picture as a person there.
- `piney-render`'s `a_figure_stands_by_itself`, `piney-mods`'
  `a_spot_is_known_by_something` and `signposts_point_to_the_dungeon`.

A test that loads a save state has to switch its rule on again: with it off its
people and things go on the next frame, as they should, and Kite walked through
where the post had been. That looked like a body that was not solid for five
runs.

**Still unknown:** whether players want what is solid of a thing to follow its shape, where it is round now
