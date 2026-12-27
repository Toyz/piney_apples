---
number: 787
title: Text in a mod: the game's words in a player's own
date: 2026-12-26
area: script, ui, tooling
files: crates/piney-data/src/words.rs, crates/piney-data/src/store.rs, crates/piney-gen/src/shown.rs, crates/piney-game/src/extra/texts.rs, crates/piney-game/src/extra/po.rs, crates/piney-event/src/official/mod.rs, crates/piney-desktop/src/draw/kanji/japan.rs, docs/port/text.md
started: 2026-12-26T12:22:15-07:00
took: 51m
---

# 787. Text in a mod: the game's words in a player's own

A mod's folder can hold `text/`: gettext translation files (`.po`) whose words
are shown in place of the game's, in its menus, its scenes, its mails and its
board. `--export-text` writes all the game says into such files. The page is
[docs/port/text.md](../docs/port/text.md).

## Which strings are texts

The tables have strings a player reads beside names of files, clips and textures,
and nothing in the data says which is which. The generator now has a list
(`piney_gen::shown`, 395 fields by type) and marks the fields it writes:
`#[store(text)]` a line, `lines` a list that is one text, `page` one of any
length. The derived `Load` asks for a mod's words at each mark, with the text's
place (`mail.mails.12.title`) and its room. The list was checked by dumping
the tables' strings and looking at those no mark covers: names of files and
objects, the music's debug names, one unused address. The event scripts' messages are asked about where they are read.
`piney-gen gen --check` finds the marked tables equal to its output.

Left out on purpose are strings that are keys as well: the words of an area's
name (a gate matches them), the ranking's names and Kite's (they go into the
save), the forbidden names.

## Found by what it says

An entry's `msgid` is the game's text, whole, not a number: one entry serves every
place and every volume that has the text, and an export of the four American discs
is 15,495 texts, 10,120 of them in Infection's file. Where the same words want two
translations, `msgctxt` names a place or the beginning of one, and the closest
wins.

A window's lines are one text, which may have more lines than the game's as long
as the window has room. The first form kept a window's empty last lines in the
`msgid`; they say nothing, and are now cut off before asking.

## The fonts

America's font has 112 glyphs: ASCII and the signs. A letter with an accent is
written without it, one with no plain form becomes `?` and the log says so.

Japan's sheets have no half-width letters at all, so ASCII in a translation came
out as boxes. It is written in full width there, unless the game's own text is
ASCII in that place. The sheets also skip the JIS rows from Greek on
(`japan::has`): Cyrillic, which Shift-JIS has a code for, would have been drawn as
some other glyph, and is told as missing instead.

## Checked

Every text of the eight discs, written into a file, read back and said in its own
place, is the same to the character (`every_text_of_the_discs_can_be_said`), and
the scripts' messages likewise
(`the_messages_can_be_said_in_other_words`). Looked at in the running game with a
pretend translation (every letter's case swapped): a scene, the item and skill
windows, a mail with its colours; with a French one on America's disc and an
English one on Japan's; and with the setting off, where the game's own words are
back.

**Still unknown:** how a whole translation reads in play: which lines are too long for their windows is not told, and accents and other scripts would need glyphs of the port's own
