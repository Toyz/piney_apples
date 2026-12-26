---
number: 781
title: Kite's outfit as a rule: a look that recolours any picture (#104)
date: 2026-12-26
area: render, ui, content
files: crates/piney-render/src/paint.rs, crates/piney-render/src/assets.rs, crates/piney-rules/src/action.rs, crates/piney-rules/src/bundled/kites_outfit.rs, crates/piney-game/src/session/tests/kites_outfit.rs
started: 2026-12-26T08:14:34-07:00
took: 54m
---

# 781. Kite's outfit as a rule: a look that recolours any picture (#104)

Issue #104 asks for Kite in his first green, and for a colour wheel. Both are one
rule on the `Draw` hook, by a new look that is about pictures and not about Kite.

## What the disc has

Kite's body is one texture, `TEX_ctu1body`, with two palettes: `CLT_ctu1body` in
red and `CLT_ctu1bodyc1` in green, which `ccPlayer` swaps in while
`saveData.plcol` is 0 ([[419]]). His face in the menus is two textures of
`xwin_f00`, one drawn by hand after the other: `TEX_xwin_f00` with a red cap and
`TEX_xwin_f18` with a green one. The latter is the last row of `menuFaceCcsList` on
all eight discs, row 18 or 21, but its name is the same: the three characters
Mutation adds have `f19` to `f21`. No other picture of the 5,189 on Infection's disc shows
him in his outfit, by a search for his hair beside red or green cloth, the scene
streams included. The films are pictures already and stay as they are.

So the same person is there in two outfits, twice, and the outfit is where the
two differ.

## The look

`Look::Picture { name, paint }` names a picture as the texture packs do
([[775]]), and `Paint` says how it is drawn: as another picture of its file and
size, with its hue turned and its saturation and lightness scaled, and only where
it is unlike another picture of its file. The renderer applies it where a texture
is read for the GPU (`Assets::image`), so models, sprites, the enlarged textures
([[776]]) and both renderers have it from one place. When the looks change, what
was read is read again. A mod's picture for the one shown is drawn as it is: the
mask is of the disc's texels.

"Unlike" is soft and relative: the largest channel difference over the brighter
texel's strongest channel, 0 up to 0.3 and 1 from 0.45. The palettes differ in
the cloth alone, but the two faces differ a little nearly everywhere (16,142 of
16,384 texels), and a mask of all that differs turned his hair and
skin too.

On Japan's Infection the face with the green cap also has other hair, blue-grey
and not teal. So a paint can be kept to a range of hues as well, and the rule's
leaves out 160 to 250 degrees, his hair and his eyes in every picture.

## The rule

**Kite's outfit**: green, red, or each in its time, and its colour turned in steps
of 15 degrees, with saturation and brightness. The save is not touched: `plcol`
also opens Data Drain's gauge.

## Checked

`session::tests::kites_outfit`, on all eight discs: a frame of Mac Anu in a new
game is the game's own by the outfit the story has him in there, green on
Infection and red on the others, and by "each in its time". With the red turned by
240 degrees some 2,850 pixels change (3,415 on Japan's Infection), his clothes and the cap in the HUD, nearly
all to blue, and no pixel the two outfits have alike but one on two discs, where
red and green happen to light to one colour. Off again, the frame is the game's.
The colour arithmetic is held by the tests of `piney_render`'s `paint`.

**Still unknown:** nothing
