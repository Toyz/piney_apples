---
number: 831
title: A model for one alone: a mod's own person or foe
date: 2026-12-27
area: render, world, script
files: crates/piney-desktop/src/draw/layers.rs, crates/piney-render/src/canvas/figures.rs, crates/piney-render/src/frame.rs, crates/piney-world/src/world/people.rs, crates/piney-world/src/world/encounters.rs, crates/piney-battle/src/enemy/own.rs, crates/piney-mods/src/placing.rs, crates/piney-mods/src/foes.rs, mods/scarecrow, docs/port/people.md, docs/port/foes.md, docs/port/models.md
started: 2026-12-27T17:26:53-07:00
took: 44m
---

# 831. A model for one alone: a mod's own person or foe

Someone a mod puts in the world, and a foe it makes its own, can have a model that nobody else has: `model = "scarecrow"` in `put_person`, `put_foe`, `bring` and `make_foe` is a shape out of the mod's `models` folder. Until now a mod's own shape stood in the place of a model of the game ([[825]], [[828]]), and so on everybody who had that model.

## How it is drawn

A frame's model has a `shape`, the figure this one alone is drawn as. The world sets it around the person's or the foe's draw, with [[crates/piney-desktop/src/draw/layers.rs#in_shape]], because the see-through parts of a body go to the layer's sorted list and could not be found again afterwards. The renderer's wardrobe takes that name before it looks for one in the place of the file. It is put on the bones of the look, by their names, as [[828]] does it: how they stand and walk and what they carry stay the look's.

A foe keeps its shape when another rule makes it over, and in Data Drain's movie. What the drain makes of it looks as the game has it.

With **Models of mods** off, and until the shape is read, they have the look of the game's.

## The example

`mods/scarecrow`, made in Blender for this and with nothing of the game's in it, is a scarecrow in one field of four who asks three riddles, pays for the right answers and leaves at a wrong one. The shape was tried on ten looks at once, from the counter's merchants to Benkei and Aura (rows 0, 4, 10, 29, 33, 35, 36, 40, 47 and 136 of `battle.npcs`), and sits on the bones of all of them. Row 35 was taken: those of `CTWIT.CCS` (35, 75 and 89) walk about with empty hands, where the first choice, row 41, had a blade in them.

The page had said that a look's file is its `param.base.ccsname`. It is not: that is a name of the program's (`PC11` for row 41). The file is `entry.file_list.name`, and a test holds the page to it.

## Checked

`a_person_has_a_model_nobody_else_has` and `a_foe_has_a_model_no_other_has` draw both on all eight discs with both renderers: BlackRose beside someone with her looks and a shape of their own, one goblin of two. Without the one that has the shape, the picture is the same to the byte with and without the mod's models, and with them off it is as it was. The first goes through a save state too. `the_scarecrow_asks_riddles` plays the example: the drinks are in the bag, and he goes at the wrong answer.

**Still unknown:** nothing
