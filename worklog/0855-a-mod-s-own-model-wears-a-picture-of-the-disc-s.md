---
number: 855
title: A mod's own model wears a picture of the disc's
date: 2026-12-28
area: render, content
files: crates/piney-render/src/shape.rs, crates/piney-game/src/figures.rs, crates/piney-glb/src/read.rs, docs/port/models.md
---

# 855. A mod's own model wears a picture of the disc's

A material of a mod's own model can have a picture of the disc's. Its name says which, the
file and the picture with a `+` between: `town01+TEX_sr1roa1` is the cobbles of Mac Anu. The
port reads it from the player's disc as the model is made
([[crates/piney-game/src/figures.rs#made]]), so that a house of a mod's stands in a town and
is of the town's stone, and no picture of the game's has to be in the mod.

It is what a town of a mod's own needs. A draft of more of Lia Fail was in plain colours at
first and looked like nothing of the game's beside the game's ([[851]], `plans/lia-fail.md`).
The mod cannot bring the pictures: they are not its author's to give away. A recipe could not
say it either, since that names pictures of a file for a model of the same file.

## The name, and not a recipe

Blender writes a material's name into a `.glb` and nothing else of it that the port could ask
for the disc's picture by, so the name it is, as with the words for what is solid ([[851]]):
`Awning town02+TEX_sr2obj_3 Wood.001` has all three, and the `.001` is Blender's
([[crates/piney-render/src/shape.rs#disc_picture]]). The picture itself is on the author's own
disk while they work, written out by `--export-textures`, and is left out as the model is
written out.

The picture comes with its palette and the least alpha its own material has, as one that is
changed for another does ([[837]]), and goes by its own name, so a texture pack that has it
changes the mod's houses with the town's. A material the disc has nothing for is drawn in its
own colour, with a line in the log: a mod may name a town another volume does not have.

## A picture that was there and not to be seen

The first test of it compared the picture the material was given with the disc's, and passed,
while the draft town stood in flat colours. The reader of `.glb` files took a UV map only for a
material that had a picture in the file, and these have none, so every corner was at the first
texel. Now a mesh keeps its first UV map whatever its material has
([[crates/piney-glb/src/read.rs#sts]]), and it is laid only where a picture comes to it: one in
a colour alone may have a map with anything in it, a triangle twenty repeats long too, and is
not refused for that. The test looks at the pixels now.

## What it holds for

`a_wall_wears_a_picture_of_the_discs` makes a wall of two materials on all eight discs, one
with the cobbles of Mac Anu and one that names a file no disc has: the first has the town's
picture, the second its red. On Infection both renderers draw it, and the half with the
cobbles is in more than a hundred colours. `a_material_names_a_picture_of_the_discs` has the
names, `a_uv_map_is_there_without_a_picture` the map.

**Still unknown:** how a mod's house gets the light that the disc's own have painted into the
colours of their corners. A `.glb`'s are not read.
