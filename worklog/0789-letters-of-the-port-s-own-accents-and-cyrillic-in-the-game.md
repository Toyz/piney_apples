---
number: 789
title: Letters of the port's own: accents and Cyrillic in the game's font
date: 2026-12-26
area: ui, content
files: crates/piney-data/src/letters.rs, crates/piney-desktop/src/draw/kanji/letters.rs, crates/piney-desktop/src/draw/kanji/letters/small.txt, crates/piney-desktop/src/draw/kanji/letters/large.txt, crates/piney-game/src/extra/texts.rs, docs/port/text.md
started: 2026-12-26T14:12:51-07:00
took: 22m
---

# 789. Letters of the port's own: accents and Cyrillic in the game's font

A mod's translation ([[787]]) could say only what the American discs' two fonts
hold: ASCII. "voilà" was drawn as "voila" and Cyrillic as question marks. The
port now has letters of its own beside the game's, in both sizes and in the
game's look: the accents of the European languages in Latin letters, their
special letters, Cyrillic for Russian, Ukrainian, Belarusian and Bulgarian, and
the quotation marks, dashes and signs that go with them.

## How the game's letters are made

The black round a letter is not free drawing. In `ef8x16` (INF
SLUS_202.67:0x002f5600) it is the white moved one pixel right and down; in
`ef12x20` (0x002f2180) it is every pixel beside a white one, over, under, left
or right of it. Worked out that way and compared with the bitmaps, 90 of the 95
characters of ASCII come out exactly in the small font and 80 in the large; the
rest differ by one to four pixels. So a letter needs its white drawn and no
more, and the port's stand in a text file of `#`, `+` and `.` for each size.

## Accents

An accent is put over the disc's own letter as the font is first read. A small
letter has four empty rows over it in the small font and five in the large. A
capital begins at the top of its cell, so it gives up three rows, each time one
like its neighbour out of the longest run of such rows, and keeps its foot on the
line: `É` is nine rows high under its accent, where `E` is twelve. Unicode's own
decomposition says which letter and which marks a character is, but for a few
that are written another way: the caron of `ď`, `ť`, `ľ` and `Ľ` is a tick beside
them, and the cedilla Unicode gives Latvian's letters is a comma below, which `ģ`
has above.

## How the game's code draws them

A text is bytes, two for a character of Shift-JIS, and the fonts' own routines
turn ten such codes into `%x` escapes (`ccGetExtendedCode`, 0x0015d390) and any
other into `_`. The letters take codes from 0xF040 on, which Shift-JIS leaves to
its users, and their glyphs stand in the row after the last the game reads
(glyph 130, `%Z`). `Disp`, `Extract`, `StrWidth`, `Strlen` and `Strcat` know the
codes, so the text's packing, its measuring and the counts of letters typed out
hold for them. The codes are fixed by the character, not handed out as letters
come, since a save state holds texts as the game does.

`ccFont` draws a cell to a byte (the pause, two labels of the options and "Lv" of
the save files), and the credits compose their lines a byte to a column. Those
keep to ASCII, with the accents left out as before.

The tests are `accents_leave_the_letter`, `a_letter_is_one_of_the_texts`,
`whose_alphabets_there_are` and `the_files_are_whole` in
`crates/piney-desktop/src/draw/kanji/letters.rs`, `a_code_is_one_letters` in
`piney-data`, and `a_text_is_written_in_the_discs_letters` in the game.

**Still unknown:** how the accented capitals read to those who read such languages every day; whether anybody wants Greek, or a mod to bring a font of its own for other alphabets.
