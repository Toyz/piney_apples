---
number: 830
title: A hat for a body: models beside the game's
date: 2026-12-27
area: render, content
files: crates/piney-render/src/canvas/figures.rs, crates/piney-render/src/frame.rs, crates/piney-mods/src/models.rs, crates/piney-mods/src/actions.rs, crates/piney-rules/src/action.rs, mods/straw-hats, docs/port/models.md
started: 2026-12-27T16:56:46-07:00
took: 21m
---

# 830. A hat for a body: models beside the game's

A mod can put a model beside the game's instead of in its place: a hat, a pair of wings,
a ribbon on a sword. A recipe in the folder `models` says what it is `on`
(`on = ["ctu1body", "chb1body"]`), or a rule asks for it on the `draw` hook with the new
function `wear(name, shape)`. It hangs on the bones of what it is on, and that is drawn as
ever, or as another shape that stands for it, with the same hat on
([models.md](../docs/port/models.md#a-hat-a-pair-of-wings)).

[[828]] had fitted a shape to a body by the bones the two have in common, so one with a
single bone, the head's, was a whole shape already. Two things are other than for one in a
body's place. It is put after the body in the frame instead of in it, once, however many
commands the body's meshes take. And it asks for no picture: where a body is shown in
another, Kite in green, a shape of the disc's that has none for it gives way to the game's
([[825]]), and a hat has nobody to give way to.

The example is `mods/straw-hats`: one hat, made in Blender by a script of its own on a
skeleton of one bone, on fifteen of the bodies in the party, those without a helmet. The
joint of the head is 0.17 to 0.24 m under the top of it on all of those, so one hat
is right for them all.

`a_hat_is_worn_beside_the_body` puts it on in Mac Anu on every disc with both renderers: on
three heads, on Kite's alone, on nobody's where only a body is named that is not there (the
picture is then the game's, byte for byte), and on the finer bodies of the cut scenes.

**Still unknown:** nothing
