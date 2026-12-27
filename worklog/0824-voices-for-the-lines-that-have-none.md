---
number: 824
title: Voices for the lines that have none
date: 2026-12-27
area: audio, script, tooling
files: crates/piney-data/src/sound/voice.rs, crates/piney-data/src/words.rs, crates/piney-game/src/extra/lines.rs, crates/piney-game/src/mode/area/sounds.rs, crates/piney-game/src/mode/heard.rs, crates/piney-game/src/session/tests/own_sounds.rs, crates/piney-game/src/session/tests/voices.rs, crates/piney-mods/src/sounds.rs, crates/piney-sound-classic/tests/brought.rs, crates/piney-sound/src/brought.rs
started: 2026-12-27T10:55:09-07:00
took: 55m
---

# 824. Voices for the lines that have none

A mod can give a voice to any line the game has none for: the shopkeepers'
and the passers-by's talk, the party's balloons, the story's few silent ones.
No script is needed. A recording lies in the mod's `sounds` under the line's
name (docs/port/voices.md), `--export-lines` writes the list to record from,
and the hook `line_said` tells a script of each line. A player on Discord
asked for it: could the PCs of the towns have voices.

## What there is to say

Counted with `--export-lines`, each line once for who says it:

| from | INF, voiced / not | QUA | Japan's Vol. 1 |
| --- | --- | --- | --- |
| the events' scripts | 535 / 38 | 781 / 12 | 779 / 397 |
| members joining and leaving | 54 / 0 | 63 / 0 | 51 / 0 |
| talk in the towns | 368 / 1,916 | 449 / 3,300 | 356 / 962 |
| party balloons | 0 / 1,853 | 0 / 2,277 | 0 / 981 |
| balloons of the towns' people | 0 / 93 | 0 / 93 | 0 / 56 |

Nearly all of the talk with a voice is the members' and the Grunties'. The
story's silent lines are what Kite thinks, choices, and notices of an item.
Japan's Vol. 1 has 346 lines of side events (150 on) with no voice table:
their texts are on that disc, their recordings are not. Parody Mode's lines
are voiced there, 261 of 270.

## A line's name

The name is the CRC-32 of the speaker, a line feed and the text, or of the
text alone for whoever says it. Not a table and row: the same words stand in
several tables, at other places on each disc, and one recording should do for
all of them. Three things had to be undone for that to hold.

- A translation changes the words. `Words::meant` goes back from what is
  shown to what is on the disc, so voices do not depend on the texts' mod.
- `ccAI::ChatMessageModify` writes names into a member's balloon before it is
  shown, which made a line a different one for each name. The balloon now
  brings its table's row along (`Ai::chat_row`), from before.
- The windows ask for a voice by event and message, not by words. What the
  window says and what it asked for are put together in `mode::heard`, which
  asks the driver's own tables whether there is a voice (a row whose `ofs` is
  not -1).

## What went wrong on the way

"A help text has 0x100 in its mode" was the first rule for what is not said,
and it silenced the shopkeepers: their greetings have that flag as well, and
so have Orca's hints in the first dungeon. A help text is one with the flag
that names nobody.

The American discs still hold Japanese texts, most of Parody Mode's, which
nobody can come to hear there. They are left out of the list, as they are of
the list for translations.

## The sound

In the window there is one voice at a time, which ends as the window goes on,
as the game's do. A balloon's comes from who it is over and plays to its end.
Both are as loud as the player has the voices. The order goes out whether or
not a mod has a recording, so what the game does never depends on what the
player has installed, and a run plays back the same.

`the_discs_have_lines_with_no_voice` counts the lines on every disc,
`every_text_of_the_discs_can_be_said` holds that each text finds its way back
from a translation, `session/tests/voices.rs` goes and talks to a shopkeeper,
a passer-by and the party, and `a_voice_at_a_time` listens to the result.

**Still unknown:** how a town sounds with several people's balloons voiced at once, which takes a mod with recordings to hear
