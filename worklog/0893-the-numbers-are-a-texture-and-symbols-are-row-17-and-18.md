---
number: 893
title: The numbers are a texture, and symbols are row 17 and 18
date: 2027-01-01
area: ui, content, tooling
files: docs/port/textures.md, docs/port/mods.md, docs/engine/field-ui.md
started: 2027-01-01T21:27:02-07:00
took: 15m
---

# 893. The numbers are a texture, and symbols are row 17 and 18

Three things players asked on the same day (issues 94 and 132). None of them was a fault in the program;
two were holes in the pages.

## The numbers are a texture

A player drew both of the game's fonts larger ([[844]]) and the numbers stayed in squares: prices, levels,
HP and SP, the cost of a skill. They are no text. `ccFont` cuts them out of `xasc00::TEX_xasc00`, 256 x 256,
with four grids in it ([the fonts](../docs/engine/font.md)), and that is a texture a mod can replace like
any other. The page said so in half a sentence, and named the buttons, which are not in it.

A sheet with each grid in a colour of its own shows who uses which: the menus the one of 12 x 16 at (0, 0),
HP and SP the one of 10 x 12 at (128, 96); `damupr` takes the one of 14 x 16 for what rises over a head. A
sheet four times the size, as a mod, makes the numbers smooth. So does **Sharper textures** without one.

The four American discs have the same texture, checksum `4a6e0736`. Japan's first has another
(`921cb053`, no 14 x 16 grid) and its other three a third (`90ffa41c`), with the grids in the same places.

## A pack's floor, and its maker's video

Another player set a picture from the pack maker's video beside one of their own: the same scene at Mac
Anu's gate, sharp and bright in the one, soft and dull in the other. The pack is at work in both.

- The player's picture is, detail for detail, the one the port draws with that pack. Of each picture of that
  floor the pack has one version, and the converted one is it (0.5 in 255 apart).
- Nothing is lost in the drawing: a board of 2 x 2 pixel squares in place of the floor's 1024 x 1024
  picture comes out square by square.
- The pack's picture of this floor is a soft one. That of the same floor in the fallen town is drawn in
  hard lines, and that is the style the video has here. So the video was made with other pictures than the
  published ones.
- It also has a filter over it: colours twice as strong at the same brightness (159 against 77 of 255), and
  light rims along the edges, as sharpening leaves them.

## Symbols among a mod's things

The page of the mods' hooks gave the rows of a chest, a spring and the statues, and left out the symbols.
They were always told. Row 17 is one in a dungeon of the story, 18 one in a field or a lake's dungeon. In
eight fields gone through by a script, `field_left` told of 5 to 22 of row 18 each time, and the dungeon of
story area 18 of one of row 17. The page now has all the rows and how to get a row's name. [The field
objects](../docs/engine/field-ui.md) had row 18 in the lakes alone; `WORLD::SetSpecialObj` puts it in the
fields, at 59 in 100 of the objects that have a place for one.

`tools/test_battle_spawn_rs.py`'s `field_gims` holds the fields' rows to the game's own code, and
`event_17s_symbol_casts_its_skill` the story's.

**Still unknown:** nothing
