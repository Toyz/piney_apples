---
number: 751
title: Japan's Vol. 2 is played: its story, its saves and the launcher
date: 2026-12-24
area: volumes, save, build
files: crates/piney-data/src/volume.rs, crates/piney-data/src/save.rs, crates/piney-desktop/src/card/mod.rs, crates/piney-game/src/session/tests/survey.rs, crates/piney-game/src/session/tests/convert.rs, crates/piney-stream/tests/stream.rs, crates/piney-world/src/story_map/disc.rs
resolves: 750.1, 750.2
started: 2026-12-24T15:42:05-07:00
took: 3h 11m
---

# 751. Japan's Vol. 2 is played: its story, its saves and the launcher

Japan's Vol. 2 (MUTJ `SLPS_251.43`) is in `Volume::PLAYED`. A release builds it
from the player's disc, alone or beside Vol. 1, and its story plays from the first
mail to the staff roll. Vols. 3 and 4 are still named and refused.

## The story

`japans_vol_2_whole_story` plays one game through under the autopilot: 16 events
(101 to 116) in 408,300 frames, the staff roll the last. It stopped nowhere, so
nothing was changed for it; the rules had been read first ([[750]]). As on Vol. 1
the pilot plays with its aids: it cannot die, the infection is held at 0, it has the
cores its hacks need, and it is levelled for each boss.
`japans_vol_2_story_survey` starts each of the 16 on its own.

## Parody Mode

`ccCdInit` (0x001596f0) opens `STR2P.BIN` and no other parody archive, though the
disc has Vol. 1's scenes in `STR1.BIN` and rows for them in `streamTblp`. In
Parody Mode such a scene would read from the disc's first sectors. Nothing asks
for one: of the 187 scripts only Vol. 1's own story names streams 2 to 17, and it
does not open here.

Of Vol. 2's scenes, 24 to 35 are spoken anew, each as long as the story's. The
opening (23) and those from 36 on are copies
(`parody_modes_scenes_are_the_storys_spoken_anew`, now of both volumes).

## Saves

- **A slot file on its own.** A Vol. 1 and a Vol. 2 slot have one size and names in
  one alphabet, and [[749]] had filed both under Vol. 1. The save itself knows:
  `SaveData::story` is the last game of which a main event has begun, by the
  event flags. Vol. 2's first (101) opens as
  soon as event 100 is done and has the name entry in its first block, so no save
  is older (`a_carried_save_goes_on_into_the_second_games_story`).
- **CONVERT** takes a Vol. 1 save that cleared its game into Vol. 2, by America's
  code and with America's effects: the name, the levels of who was in the party,
  the clear flag and the time kept, and event 100 done
  (`convert_carries_infection_s_clear_data_into_mutation`, now of both regions).

## Tests that spoke of America

Adding the volume to `PLAYED` asked every such test at once. Five stated
America's numbers and none found a fault:

- the bag's order of items: Vol. 2 has 81 twin blades for Infection's 82, and fewer
  of four other kinds of weapon
- the friendship cap, 250 times `volumeNum`, so 500 on Vol. 2
- the discs of story maps 9 to 11: they step once a frame, from where the path
  stands, and their clouds stand still
- Kite in a new game's town, who has the bracelet's colours on every volume but the
  first; the test had asked `later()`, which is about the program's age
- `--start 6` was a refused number

The whole `piney-game` suite ran with the volume in the list: 436 passed, and the two
that did not were the bracelet's, since corrected and run again.

The pin of the game with every rule off has a sixth fixture; the other five are
unchanged.

## Seen in the window

A build of both volumes through the launcher: 4.5 GB read, 2.9 GB written, under
two minutes. In the isolated desktop the Library lists both with a row for the
game's own menu, Play opens the title, CONVERT lists カイト's cleared save, asks,
loads it and goes to the desktop. The title's menu is in English
(NEWGAME, DATALOAD, OPTION, CONVERT) on the Japanese disc as well.

The Library's line and `--volume`'s error still spoke of Japan's first alone.

**Still unknown:** nothing
