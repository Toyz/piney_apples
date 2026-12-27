---
number: 823
title: What a button is shown as, for a mod to say
date: 2026-12-27
area: ui, script
files: crates/piney-controls/src/keyboard/mod.rs, crates/piney-controls/src/pads/mod.rs, crates/piney-demo/src/dataload.rs, crates/piney-desktop/src/draw/kanji/japan.rs, crates/piney-desktop/src/draw/kanji/letters.rs, crates/piney-desktop/src/draw/kanji.rs, crates/piney-desktop/src/draw/own.rs, crates/piney-desktop/src/draw/signs.rs, crates/piney-desktop/src/event/name_entry/frame.rs, crates/piney-desktop/src/event/name_entry.rs, crates/piney-desktop/src/save.rs, crates/piney-fieldui/src/notes.rs, crates/piney-fieldui/src/render.rs, crates/piney-fieldui/src/spr.rs, crates/piney-fieldui/src/window.rs, crates/piney-game/src/extra/hands.rs, crates/piney-game/src/lib.rs, crates/piney-game/src/mode/mod.rs, crates/piney-game/src/session.rs, crates/piney-game/src/session/tests/own_signs.rs, crates/piney-mods/src/actions.rs, crates/piney-mods/src/lib.rs, crates/piney-mods/src/signs.rs, crates/piney-mods/src/tests.rs, crates/piney-rules/src/action.rs, crates/piney-rules/src/book.rs, crates/piney-rules/src/lib.rs, crates/piney-rules/src/sign.rs, crates/piney-stream/src/subtitle.rs, docs/port/buttons.md
started: 2026-12-27T10:09:59-07:00
took: 40m
---

# 823. What a button is shown as, for a mod to say

A mod can say what each of the pad's eight buttons is shown as: the key the player has for
it, words, or a picture of the mod's own, at all times or only while the keyboard or a pad is
played with (`show_button`, the action `ShowButton`; docs/port/buttons.md). The port brings
no such mod. The page's first script, seven lines, is a whole one.

## Two places show a button

**The texts.** America's have a sign as `%5` to `%8`, which `ccKanji` turns into ○△□×, or as
the Shift-JIS letter itself. By the exported texts Infection has △ in 593 lines, × in 7 and □
in 1, Mutation △ in 198 and ○ in 1 of those Infection has not, Outbreak ○ in 1; all of them
are buttons. Japan's are not to be read so: there `%5` to `%8` are other marks of the font, set
after a line for its mood, ○ stands for the letters a riddle leaves out and × is "times". What
is a button there is a sign with ボタン right behind it, and nothing else.

`Signs::told` puts the words in before the game's own passes see the text, so they are drawn,
measured and typed out as any others. A line of 73 glyphs or more (37 in Japan) is dropped by
`SetMsg`; with the names of the keys none comes near it. With no rule that asks, the text is
handed on as it was, borrowed.

**The windows.** `disp_button` makes the round buttons and the shoulder buttons of cells of
`TEX_xwindo00`. The packets it makes now carry their button, and the frame's drawing puts a
key's cap or the mod's picture in the place of them, on their layer. The next thing to the
right of a round button is what it does, so a cap wider than the button ends where that did
and grows to the left; a shoulder button's is about its middle.

`DispButton` of the desktop and of the title is another matter, though the name is the same.
Its cell, (448, 0) of 16 by 16 in `TEX_xgtcur00` and `TEX_xddcurs1`, is the yellow arrow under
a message that waits, looked at on both discs of Infection and Japan's Mutation. A first
version showed that one as a key too, and is taken out.

## What the script does not learn

A script asks for "the key" and is never told which. What it answers may depend only on what
it is told, or a pad log played on another machine would part from the one written. The keys
and the device in use go from the program to the drawing alone (`Mode::set_hands`), beside
the save state and not in it; the state holds what the rule asked for.

The device in use is the one something was last pressed on, a key or a pad's button; a stick
that lies a little off its middle does not count.

## Checks

- `buttons_are_shown_as_a_rule_has_them` (piney-game) on Infection, Japan's Infection,
  Outbreak and Japan's Quarantine: the game's own signs, then the rule's, a pad in hand again,
  and a save state, which has the wish and not the keys.
- `a_page_s_buttons_are_caps`: three caps on the status page of one of a party of three, one
  with a pad in hand, none without the rule.
- `draw/signs.rs`: what is a button in a text of each region and what is not.
- `the_pages_scripts_work` (piney-mods) runs the page's script.
- `mode_off_plays_as_main_did`: nothing changes without a mod.

**Still unknown:** whether players want the caps in the look of the game's own buttons rather than a key's
