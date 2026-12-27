---
title: The game's words in your own, translations
status: solid
volumes: all
covers: piney_data::words (Words, Place, Room, use_words), piney_data::letters, piney_desktop::draw::kanji::letters (letters/small.txt, letters/large.txt), piney_desktop::draw::kanji::written (own_words), the store marks of piney-derive (text, lines, page), piney_gen::shown, piney_event::official::said, piney_game::extra::texts (--export-text), piney_game::extra::po, the mod_text settings row, piney_mods::Mod::text
worklog: 787, 789, 795
---

# The game's words in your own

Not the game's. A [mod](mods.md) can say what the game says in other words: a
translation into another language, a better one, or an English Parody Mode for
a Japanese disc. The words are in **translation files** (`.po`, as gettext has
them), which every translator's tool reads and writes, Poedit and Weblate among
them; a text editor does too. The game's files are not touched, and one mod
serves every volume.

## A first one

1. Get the game's texts:

   ```
   piney-apples --start 1 -- --export-text my-words
   ```

   writes those of every part you have built and ends;
   `piney-game --iso infection.iso --export-text my-words` does one disc's.
   There is a file for each disc, with every text once: what `infection.po` has
   is not in `mutation.po` again. The four American discs have 15,495 texts,
   10,120 of them in Infection's file. A file that is there already is left as
   it is, so one you have worked on is safe.
2. Make a folder in the mods folder (the launcher's **Rules** page, **Open mods
   folder**), `french`, with a `mod.toml`:

   ```toml
   api = 1
   name = "The game in French"
   version = "1.0"
   author = "you"
   ```

3. Make a folder `text` in it and put your files there, under any names ending in
   `.po`, in folders of their own if you like.
4. Start the game again.

An entry is the game's text and yours:

```
#. from Orca
#. room for 3 lines
#: event.2.messages.0.lines
msgid "Hey. You made it!"
msgstr "Eh bien, te voilà !"
```

The first lines are notes for you: who says it, how much room there is, and where
it is in the game. An entry whose `msgstr` is empty, or that is marked
`#, fuzzy`, is passed over and the game's own words are shown, so a translation
can be played long before it is done.

**Settings**, **Texts of mods** switches all of them off and on
(`--no-mod-text` for one run). The game reads its texts as it starts, so a change
is seen the next time.

Give away files with your own words in them. The exported ones have the game's in
full, which are Bandai's; every `msgid` you share is a line of them, so leave out
the entries you have not translated.

## Finding the text

A text is found by what it says, wherever the game says it: "Orca" need be
translated once for all his lines, his mails and his posts.

Where the same words want two translations, `msgctxt` before the `msgid` names
the place an entry is for, as the note `#:` gives it:

```
msgctxt "title"
msgid "NO"
msgstr "Non"
```

A place may be the beginning of a longer one, by whole steps: `mail` is every
mail, `mail.mails.12` one of them, `event.22` one scene. The closest entry is
taken, then one without a place. Two mods may both have words for a text: the
later in the order of their folders' names wins.

| a place begins | what it is |
| --- | --- |
| `event.N.messages` | the lines of scene N, `lines` what is said and `name` who says it; `event.N.parody` the same in Parody Mode |
| `talk`, `party_chat` | what people in town say; what the party says in the field |
| `mail`, `toppage` | the mails; the board |
| `desktop` | the desktop, with the news' headlines |
| `battle` | items, skills, monsters and their descriptions |
| `fieldui`, `combat`, `world` | menus and messages in The World |
| `stream` | the subtitles of cut scenes |
| `title`, `newgame`, `nameentry`, `dtmenu`, `loaddisp`, `book` | the title, a new game, the options, the loading screens, the books |
| `staffroll`, `stfroll` | the credits |

A place's number is the row of its table, so it may be another in another volume.

## What a text may be

**Its lines.** The game does not break lines: a line goes on until it leaves its
window. Keep about as wide as the original; a window of dialogue takes some 40
characters on the American discs. The note says how many lines there may be: a
text with none stands in one line, those of a mail or a post in as many as you
need. Lines past the room are not shown, and the log says which file and line had
them (`piney-apples-data/logs`).

**Its codes** are drawn as something else and go into your text as they are:

| code | |
| --- | --- |
| `#0`, `#1` | the character's name, the player's own |
| `#a`, `#b` | in what the party says: names and elements that are put in |
| `#Y`, `#R`, `#G`, `#B` | what follows is yellow, red, green, blue |
| `#W` | the end of a colour |
| `%0` to `%9`, `%A` to `%Z` | signs of the font's: `%B%C` a crossed circle, `%E` the registered mark |
| `%%`, `%#` | a percent sign, a `#` |

`△`, `□`, `○`, `×` and the servers' `Δ`, `Θ`, `Λ`, `Σ`, `Ω` can be written as
themselves.

**Its letters.**

- An American disc has the plain letters, digits and signs of an English
  keyboard, and the signs above. piney apples adds letters of its own in the
  same look ([below](#letters-of-the-ports-own)): those with accents of the
  languages of Europe that are written in Latin letters, `ß`, `æ`, `œ`, `ø`, `ł`
  and their like, Cyrillic for Russian, Ukrainian, Belarusian and Bulgarian, `¿`
  `¡` `«` `»` `„` `“` `”` `–` `—` `…` `€` `£` `§` `°`. A letter with two accents
  one over the other, as Vietnamese has, is drawn without them. Any other, of
  Greek or Hebrew for one, becomes `?` and is told in the log.
- The credits, PAUSE and its line, and "Lv" beside a saved file are drawn a cell
  to a byte by the game, on every disc, and have the keyboard's letters alone:
  accents are left out there, and Cyrillic is `?`.
- A Japanese disc has kana, the 2,965 everyday kanji (JIS level 1) and some 90
  more, and the letters, digits and signs of a keyboard, all as wide as a kanji.
  Plain letters are drawn so, which leaves room for about half as many; accents
  are left out (`voilà` as "voila"), and `ß` is "ss". It has no Cyrillic, and no Greek but the servers'.

Keep an eye on three kinds of text:

- **Columns.** Some choices are one text whose words stand in columns of sixteen
  characters, `Continue        Quit   `. Keep each where it begins.
- **Pieces.** Some sentences are put together from several texts around a name or
  a number, in an order that is the game's.
- **The first number** in the description of a weapon or a piece of armour is
  read as its level. Keep it first.

## What stays the game's

The words of an area's name, since a gate matches them, so a mail's keywords are
best left in the game's words too; the names a save keeps; what words you may
not be called. Words that are in a picture, such as the desktop's menu and the
pages of the news, are [textures](textures.md). What piney apples says itself, in
the launcher, the console and the pause menu, is English.

## Letters of the port's own

The game's text is bytes: one for a letter of ASCII, two for a character of
Shift-JIS. Shift-JIS leaves the codes from 0xF040 on to whoever needs some, and
no text of the discs has one, so the port's letters take those
(`piney_data::letters`): a fixed code for each character of U+00A0 to U+024F,
U+0370 to U+052F, U+1E00 to U+1EFF and U+2010 to U+20CF, in that order. A save
state holds text as the game does, so the codes never change.

Their shapes (`piney_desktop::draw::kanji::letters`) are made as the fonts are
first read, for the small font (8 x 16) and the large (12 x 20):

- **An accent** goes over the disc's own letter. A small letter has room; a
  capital gives up three of its rows, each time one that is like its neighbour,
  and stands on the same line. The dot of `i` and `j` gives way.
- **What no accent makes** is drawn in `letters/small.txt` and
  `letters/large.txt`: a text file of `#`, `+` and `.` with a few letters side by
  side, whose first lines say how to read it. Only the white is drawn there. The
  black round it follows from it as in the game's own letters: one pixel down
  and right of the white in the small font, at all four sides in the large.
- Some are another letter: Cyrillic `Р` is `P`, `Є` is `Э` mirrored.

They stand past the game's glyphs in both bitmaps, so the game's own routines
place, measure and count them. A letter moves the text on as far as the one it
is made of (`é` as `e`), so a line is no longer for its accents.

A letter more, or a better one, is a change to those two files alone; a letter
must be in both.

## How it works

The types of the game's tables mark what a player reads
(`#[store(text)]`, `lines` and `page`; `piney_gen::shown` is the list the
generator marks them from), and everything else that is text, the name of a file
or a clip, is not marked. As a table is read out of the build, each marked field
is asked about with its place and its room (`piney_data::words`), and the scripts'
messages in the same way; what a mod says takes the place of the text there, once
and for the run. The game's code is none the wiser: it draws, measures and counts
what its tables have. The export asks about every text in the same way, and writes
them down.

Without a mod nothing is asked and the tables are what they were. A save has
nothing of a translation in it.

`every_text_of_the_discs_can_be_said` holds it: every text of the eight discs,
written into a file, read back and said in its own place, is the same to the
character. `the_messages_can_be_said_in_other_words` does so for the scripts, and
`crates/piney-data/tests/words.rs` for places and rooms.
