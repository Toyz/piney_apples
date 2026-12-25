---
number: 756
title: Japan's Vol. 3 is played: its saves and the launcher
date: 2026-12-25
area: volumes, save, build
files: crates/piney-data/src/volume.rs, crates/piney-game/src/host/story.rs, crates/piney-gen/src/text.rs, crates/piney-codex/src/sources.rs, crates/piney-rules/src/bundled/old_worlds.rs, tools/test_save_init_rs.py
resolves: 754
started: 2026-12-25T01:03:38-07:00
took: 55m
---

# 756. Japan's Vol. 3 is played: its saves and the launcher

Japan's Vol. 3 (OUTJ `SLPS_251.58`) is in `Volume::PLAYED`. A release builds it
from the player's disc, alone or beside Vols. 1 and 2, and its story plays from the
first mail to the staff roll ([[754]]). Vol. 4 is still named and refused.

## Saves

- **The save itself** is Infection's in size, with the race's records inside.
  `Init`, the boot, `NewGame` and the save The World is entered with are the disc's
  own byte for byte (`test_save_init_rs`).
- **CONVERT** takes a save that cleared Vol. 2. [[751]] said Vol. 2's does what
  America's does, from reading it; now both discs' `ccStartEventConvert` and
  `ConvGame` have run beside the port on random records and agree in every byte
  (`ConvGameLaterVolumes`, with `PINEY_VOLUME` one of Japan's). In the port's title
  screen `outbreak_and_quarantine_convert_the_part_before` has a Japanese row.
- **A slot file on its own** goes by `SaveData::story`, as Vol. 2's does. Event 201
  begins before the player can save, in Japan as in America
  (`a_carried_save_goes_on_into_the_later_games_story`, now of both regions' second
  and third games).

## Parody Mode

`ccCdInit` (0x00159620) opens `STR3P.BIN` alone, beside all three volumes' own
archives, as Vol. 2 opens `STR2P.BIN` alone. Scenes 53 to 65 are spoken anew, each
as long as the story's; the opening (52) and what follows the story (66 on) are
copies (`parody_modes_scenes_are_the_storys_spoken_anew`).

## Tests that ask every played disc

Three Japanese discs join tests that knew only America's:
`every_ending_plays_over_no_desktop_theme` plays each volume's ending to the menu
after the staff roll, `japans_story_starts_open_their_event` starts every event of
the three stories, and the pin of the game with every rule off has a seventh
fixture.

Three older tests stated America's split, Infection against the rest, where the
code goes by the build: the bag's extra twin blade, heavy axe and staff, the gifts
the codex lists and the gift a script hands over are all as in the later discs from
this one on.

What the wider run found wrong in the port:

- **`desktop_item`** ("a wallpaper was added to the book") gives `DispInfo` two
  lines on this disc: `strcpy`, `dec2sjis`, `strcat`, then `bookItemAddMsg` as the
  second (`Execute` 0x001c9b10). America's joins all three into one, and so did the
  port here. Vols. 1 and 2 have no such instruction
  (`announcements_match_the_game`, 159 cases of this disc).
- **The codex** listed no Flag Race for Vol. 3, though its Grunty breeders run it.
- **Two townspeople** (`npcTbl` rows 54 and 63) said the red error text for one line
  each. Their texts (`OUTJ` gcmn 0x006f3920, 0x006f8060) hold a 0x0B byte, a line
  break left inside by whoever typed them, and the generator took a text with a
  control byte for none. The byte stays: the game draws it and the byte after it as
  one character outside its font. No other text of the eight discs has one but the
  same two on Vol. 4 (`every_walking_pcs_every_box_is_a_line_on_every_volume`).
- **Helba's mail**, the port's own, reached a new game of America's later volumes
  only. A new game of Japan's Vols. 2 and 3 has it now, read, like theirs; the pin
  of Vol. 2 with every rule off changes by that mail and nothing else.

And in two harnesses: `grunty_probe` gave a grown Grunty the later discs' dummy name
on Vols. 1 and 2 and on America's Infection, and `test_effect_skill_rs` could not
compare an answer without elements on Vol. 1.

## Looked at

Stills drawn headless on the CPU driver (`piney-apples --play --iso .. --mode ..
--shot`): the title menu with Vol. 3's own logo and CONVERT, the desktop's first
message, two Root Towns and a field. Words, HUD, maps and lights are the disc's, and
nothing is missing from them. The launcher's window was not opened for this volume;
its page is the one Vols. 1 and 2 use.

**Still unknown:** nothing.
