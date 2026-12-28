---
number: 856
title: Light painted at the corners of a mod's own model, and none that falls on it
date: 2026-12-28
area: render
files: crates/piney-render/src/shape.rs, crates/piney-render/src/figure.rs, crates/piney-glb/src/read.rs, crates/piney-render-classic/src/convert.rs, crates/piney-render-modern/src/mesh.wgsl, docs/port/models.md
resolves: 855
---

# 856. Light painted at the corners of a mod's own model, and none that falls on it

The towns' houses are not lit. Their light is painted into the colours of their corners, where
128 is the picture as it is, and nothing else falls on them. Counted over the models of the
four towns: Mac Anu's corners are 66 on average (from 8 to 222), Dun Loireag's 94, Carmina
Gadelica's 58, and of Lia Fail's 10,380 corners 8,338 are 128 exactly, 119 on average. A house of
a mod's own beside them was lit as a person is, by the place's lamp and its shade, and looked
pasted in, whatever picture it wore ([[855]]).

So a `.glb`'s colours at the corners (`COLOR_0`) are read and drawn, and a material can have no
light fall on it.

## How it is said

glTF has a word for the second, `KHR_materials_unlit`. Blender 5.3 writes it for no material one
can make there with a picture: a plain Emission comes out lit and without its picture. So the
name says it: a material with the word `Unlit` in it, as `Stone` and `Grass` say what is under
foot ([[crates/piney-render/src/shape.rs#unlit]]). The standard's own mark counts too, for
whoever makes the file with something else. The colours come out of Blender where the material
multiplies the picture by a Color Attribute, which is how the light looks right there as well.

glTF's colours are linear and the game's are not: 0.5 at a corner is 0.21 of light in the file.
They are bent back as they are read (`kept_colour`), and `--export-models` bends them the other
way, so a town's house written out and read in again has the numbers it had.

## How it is drawn

A model of the disc's is lit or it is not, by a flag of its own. A mod's has both in one file, a
wall and the lamp before it, so what is unlit is a piece of its own
([[crates/piney-render/src/figure.rs#own]]). A mesh that is lit and has colours too is
multiplied by both, in both renderers; the game never does that, so it is only done where the
mesh is a mod's (`fine`). A body that bends keeps its colours in the file and is drawn without
them: the game's own way of drawing skin has no place for one at a corner.

`a_wall_is_painted_with_light` puts up a wall whose corners go from dark to light, one half
unlit and one lit, and reads the pixels in both renderers. `a_name_says_that_no_light_falls_on_it`
and the tests of `piney-glb` have the file.

**Still unknown:** whether anybody wants a body that bends painted at its corners.
