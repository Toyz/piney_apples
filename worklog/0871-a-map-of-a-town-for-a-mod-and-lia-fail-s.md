---
number: 871
title: A map of a town for a mod, and Lia Fail's
date: 2026-12-28
area: world, script, render, ui
files: crates/piney-world/src/map/given.rs, crates/piney-rules/src/town_map.rs, crates/piney-mods/src/town_map.rs, crates/piney-render/src/packs.rs, mods/lia-fail/city/town.lua, crates/piney-game/src/session/tests/town_maps.rs
started: 2026-12-28T19:47:33-07:00
took: 1h 44m
---

# 871. A map of a town for a mod, and Lia Fail's

A mod can give a Root Town a map: `town_map{ }`, a picture of its own that goes up and down
under the towns' red arrow, and balloons at the places to know. Lia Fail has one now, for which
the disc has none: the class of the town, `ROOTTOWN06`, returns from its `DrawMap` at once
(QUA gcmn 0x004ecdd0). The user asked for one "like the original design".

## Drawn beside the game's, not through it

The first plan was to let the ported `DrawMap` ([[494]], [[592]]) draw a mod's map too, with a
table of its own numbers. It has a dozen oddities, each of one town (a sign turned the wrong
way, a fade held through a race, an arrow on another layer), and is compared with the game call
by call. A mod's map wants none of them, and some things it has not: any number of signs, a
balloon under its place, a side to hang to. So `piney_world::map::given` is a second, plain one
of 200 lines that sends the same sprites, and not a line of the ported one is changed.

What it takes from the disc is Mac Anu's sheet `TEX_sr1map1`, which all eight discs have: the
balloon, the six icons, the riders' flags and the dark shade for the two ends. Three numbers
are the disc's as well: the box in which the arrow dims a sign (Fort Ouph's), the four steps a
frame of a fade, the balloon's place beside its dot. Two are not. The arrow stands in the
middle of the piece that is seen, at row 80, where the game's towns have it at 66; and a balloon
that hangs down waits until all but 20 of its rows are over the map, else it would hang over the
field.

## Lia Fail's picture

It is painted by a program and holds no pixel of the disc's. The city's models are looked at
from straight above, 8 x 8 samples to a texel, which gives for each what is on top there, a
street, a roof, a stair or grass, and how high. A second program lays that on crumpled paper:
gold streets with a dark hem, houses as dark blocks, the land's slopes by a light from the upper
left, the deep round the islands darker, a torn margin. Beside Fort Ouph's and Carmina Gadelica's
sheets it passes for a third. It is 280 x 512, two pixels to a texel, 51 KB.

The city is 11,000 units wide and the map 140 texels, so a hundred units are 1.12 texels, against
0.8 in Fort Ouph and 1.6 in Mac Anu. Six kinds of sign fit without lying on each other because
two of them hang down; what the city sells twice has its sign where there is room, and its dots
at both.

The seventh is the Grunty Ranch, and for that the disc has no sign: the five towns' sheets have the
same six, Dun Loireag's too, whose ranch is on none. The only pictures of a Grunty in two dimensions
found on Quarantine's disc are the relief on the Flag Race's cups (`xp_cup::TEX_xp_cup01`) and the
skins of the animals themselves. The sign is drawn after the skin of the Noble Grunty (`cdogbod0`), in
profile as the disc's Elf's Haven has its head.

## Pictures of the mods the program brings

Lia Fail's mod is in the program itself, and until now such a mod could bring models and tables
but no pictures. `Mod::pictures` has them and `piney_render::Given` hands them to the renderer.
They are found by their names alone and never looked for in the place of a texture: the look-up
sums every texture that is drawn, and nobody without a mod should pay for that.

## What holds it

`map::given::tests` (the ends, the fades, a sign over and one under its place, the dimming, a
race's flags) without a disc. `town_maps::a_rules_map_takes_the_place_of_a_towns` in Mac Anu on
three discs: through a save state, and the town's own again with the rule off.
`its_map_is_drawn` in the city on both Quarantines, by both renderers: the picture's own colours
at the right places of the screen by the gate, in the market and on the hill, the signs there,
the map button. `test_map_rs`, the game's maps against the disc's code, has no difference.

Two tests of the entries before this one failed on a machine with none of the game's data, and
are put right: `which_mods` compared names in an order that depends on what else is built, and
the ranch's feeding place read a table that is not there.

**Still unknown:** whether a mod wants a map for a field or a dungeon of its own as well.
