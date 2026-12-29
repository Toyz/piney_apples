---
number: 851
title: A thing of a mod's own is solid as its model says: floors, stairs and walls
date: 2026-12-28
area: world, script, render
files: crates/piney-world/src/shape.rs, crates/piney-world/src/hit.rs, crates/piney-world/src/world/people.rs, crates/piney-rules/src/ground.rs, crates/piney-rules/src/put.rs, crates/piney-mods/src/models.rs, crates/piney-game/src/figures.rs, mods/lookout/lookout.lua
resolves: 835
started: 2026-12-28T09:28:57-07:00
took: 2h 20m
---

# 851. A thing of a mod's own is solid as its model says: floors, stairs and walls

A thing of a mod's own was solid as a ring round its middle ([[835]]). With
`solid = "Shape"` it is solid as its model says: one walks on its floors, goes up its
stairs, walks against its walls and in under its roof. It is what a house, a bridge or a
town of a mod's own needs, and the first step to Lia Fail as a town to live in
(`plans/lia-fail.md`).

## How it is done

The game has all of it for a town already: a Hit chunk of triangles that
`ccHitCtrl::ccSetHitData` makes into planes with edges, which the query for walls and the
query for the ground go over ([[crates/piney-world/src/hit.rs#HitModel]]). A mod's shape is
made into one of the same ([[crates/piney-world/src/shape.rs#solid]]), put at its place and
turned, and kept on a list of its own, since a field makes the game's list anew every frame.
Nothing in the queries is new, so that a mod's stair is gone up as Mac Anu's is: steps up to
50 high are in nobody's way, a floor is what is no steeper than some 50 degrees, one lands on
what is no more than 105 above the feet, and at most 32 triangles are felt at once.

A Hit triangle has a word of bits for what it is made of: the sound of the steps, the dust,
shade, whether the camera looks past it. The bits of each kind are those the discs' towns and
fields have, and the words in a material's name choose them: `Stone`, `Grass`, `Earth`,
`Sand`, `Snow`, `Wood`, `Shade`, `Rail`, and `Nothing` for what is seen and not solid. A
recipe says the same under `[ground]`, for models whose materials cannot be renamed: the
game's own, whose materials go by the names of their pictures.

Two things came with it:

- **A place has a height.** What a script is told has a `z`, and `{ x, y, z }` puts something
  on a mod's deck. `{ x, y }` is on the ground there now; it was as high as Kite stood, which
  on a slope was in the air or in the hill.
- **`unseen`**: a plainer shape in the same place as a finer one, up to 8,192 triangles.

## A field goes round, and people of a mod's did not

The example put its lookout 1,200 ahead of who comes into a field, which in the first one
tried was over the field's edge, at 47,400 with Kite at 600. It was on the list and not one
point of the picture was its. [[835]] said a thing is drawn over the edge "as people are",
with a test that a person and a post there are both less than 3,000 deep in the picture. Deep
is measured along the view, and he looked along that edge: at 47,000 to his side they were as
deep as beside him. Neither had ever been seen from over there.

The game sees to it for its own by where they are: a fellow, a foe, a chest and a circle each
begin a frame with their place taken into Kite's frame and back (`ccTransPosP2W` of
`ccTransPosW2P`, INF gcmn 0x0059b980, called from `ccFellow::Main` 0x0041b738,
`ccEnemy::checkEnemy` 0x0043373c, `ccGimBox::boxMain` 0x00453ecc and `ccMagicCircle::main`
0x00455cd0), so that who is over the edge stands at -600 and not at 47,400. A mod's people and
things do so now too, a spot's body with them
([[crates/piney-world/src/world/people.rs#rules_people]]), and scripts are told of them where
they are on the map. What is solid by its shape stays where it is and is taken to the side of
who asks (`HitModel::beside`). `they_are_seen_over_the_edge` looks at the picture now, and
walks into the post.

## What it holds for

`one_goes_up_the_steps_of_a_thing` plays all eight discs: Kite goes up steps of 20 to a deck
120 high, is on wood there, is held by the wall behind it, stands where he stood after a save
state, and on the ground once the rule is off. `a_lookout_is_climbed` plays the example,
`mods/lookout`: round to the stair of a wooden lookout in a field, up to the chest on its
deck 240 up, and against its rail, with pictures from both renderers. The unit tests of
`shape.rs` have the bits, a step that is no wall, a thing's size, and a field's edge.

Being told of who has come in the frame they come, and not in the next, moved
`someone_is_met_in_a_field` by one: in Mutation's field a fight then began on the very frame of
the button, and nobody but a foe is a target while one is on (`select_target`). The press does
nothing there, as in the game; the test presses again once the fight is over.

Of Lia Fail the disc has only a flat square of two triangles as ground, but the town that is
seen is whole: with its plaza and hill taken as ground, and the leaves left out, all of the
39,644 places on a grid of 20 that have a floor under them can be walked to from the gate, up
the long stair to the summit at 1,216. Only a rim is missing.

The time below has the start of the next pieces in it: the clock ran on while this one's
harnesses did.

**Still unknown:** whether a mod wants more than 32 triangles felt at once.
