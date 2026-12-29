---
number: 844
title: Letters of a mod's own, and the text drawn sharper
date: 2026-12-28
area: render, ui
files: crates/piney-render/src/letters.rs, crates/piney-render/src/canvas/textures.rs, crates/piney-render/src/canvas/resolve.rs, crates/piney-desktop/src/draw/kanji/sheets.rs, crates/piney-desktop/src/draw/kanji.rs, crates/piney-game/src/extra/export.rs
started: 2026-12-28T03:05:32-07:00
took: 56m
---

# 844. Letters of a mod's own, and the text drawn sharper

A texture pack leaves the game's text as it was (issue #94): the text is no texture of the
disc's. The game has two small fonts in its program and writes each line from them into a
picture of its own, 128 texels wide, that nothing has a name for. The port draws those lines
itself, so it can do what a pack cannot. Now a mod has sheets of letters
([textures.md](../docs/port/textures.md#letters)), and **Sharper textures** covers the text.

## A line tells its letters

`Kanji::upload` hands the renderer the picture `Extract` wrote. With it now goes a `Line`: the
size of the cells, and for each letter its number in the font, where its cell is in the picture
and how many columns of it are shown. That is known at one place only, inside `Extract`, for
both regions' fonts, so it is told from there. `a_line_has_the_sheets_letters_where_it_says`
holds every letter's cell in a line's picture, in all four kinds of text and on both regions'
discs, to the same cell of the font.

None of it is printed with a `Frame`. The harnesses compare the frames with what the game sent,
and the fixtures of the dungeon hash them.

## Laid out again, not enlarged whole

The first idea was to put the line's picture through the enlarger as a texture is. That makes
128 x 128 texels larger for a line of 16 rows, and a letter comes out otherwise beside another
one. So a line is laid out again from its letters (`Letters::written`): each from the mod's
sheet, or cut out of the picture, enlarged alone with clear texels round it and kept. Only the
rows that have letters are made.

A sheet may be 1, 2, 4 or 8 times the font's size and nothing between. Then each level of a
line, down to the game's own size, is laid out of the sheet's level of the same size, and a
level never mixes two letters.

A sprite is drawn from the larger picture only where all the rows it shows are in it. Its
coordinates are counted from the first of those rows; the rest is what enlarged textures had
already (`Params::MIDDLE` and `WITHIN`).

## Made beside the game

A line of sixteen letters already made is laid out in 8 us at twice its size and in 21 us at four
times, from a mod's sheet of 1024 x 2048 in 68 us. Enlarging sixteen new letters to four times
their size took 31 ms: a Japanese page of a hundred new signs would have held a frame for longer
than any texture does, and textures are made on threads. So letters are too, and on two threads
of their own, for a new area has hundreds of textures in the queue before them. A line stays the
game's until all its letters are there. Sheets are read there as well.

## Played

`the_text_is_written_with_a_mods_letters` opens PERSONAL on Infection, Outbreak and Japan's Vols. 1
and 4, which has both sizes of letters, and draws it in both renderers. Sheets painted green
write every line in green and change no pixel beside the lines. Made beside the game, the picture
ends as the same one, on this machine within 100 ms for the sheets. The sheets as they were exported write what the game does, with one
difference that is the game's: an American small line of n texels is drawn in n - 1 pixels
(`Kt::SmallProportional`). Unfiltered, each pixel shows a texel and the last texel is left out;
read smoothly the line is that much shorter, and its last letter comes a pixel to the left.

At first the help line kept the game's letters where the rows had the mod's: the second sheet to
be read threw away the lines written with the first in the same frame. All sheets of a frame are
now asked for before a line is written.

A sheet drawn from a real font at four times the size was looked at in play on Infection.

`--export-textures` writes the sheets with the textures, to draw over.

**Still unknown:**
- how it looks on a player's screen with a whole set of letters drawn for it: ours was made from a
  font by a script
- whether an alphabet the port has no signs for is wanted. A sheet gives other shapes to the
  signs there are, not other signs ([[789]])
