---
title: How Japanese Vol. 4 differs
status: partial
volumes: QUAJ
covers: QUAJ SLPS_252.02, DATA/GCMN.PRG, DATA/DEMO.PRG, DATA/DESKTOP.PRG, DATA/TOPPAGE.PRG; 0x001748a0 ccSaveData::NewGame, 0x0017c580 ccSndBgmCtrl (desktop), 0x0017e504 ccSndStreamCtrl, 0x0017fb30 skillVoicePlay, 0x001e8138 staff_roll, 0x001e88a0 ending_kanji; gcmn 0x004ae434, 0x004f6160 ccBossKyvia01::MegidFlame, 0x00500c20, 0x00509fa0, 0x00564434, 0x005a9960, 0x005d214c, 0x005d2520, 0x0061baa0
worklog: 758
---

# How Japanese Vol. 4 differs

Zettai Houi (`SLPS_252.02`) is the last of the Japanese discs, made after
[Japanese Vol. 3](japanese-vol3.md) and before American Mutation. Its rules are
nearly all American Mutation's. Its words, its menus' places and a few old rules
are Vol. 3's. It plays the fourth game: the bosses, areas, members and story of
American Quarantine, and is compared with that one there.

In the port a rule it brings, which every American disc after Infection keeps,
is `volume.later()`. One it still lacks is `volume.after_japan()`. What all of
Japan's discs do is `volume.japan()`, what both Quarantines do
`volume.game() == Game::Quarantine`. Addresses are QUAJ's.

## Whose code it is

The disc has no symbols. Its functions have the names of Vol. 3's, carried by
matching the code (`piney-gen syms --volume QUAJ`), and its tables are found
through the functions that read them (`crates/piney-gen/src/japan/carried.rs`,
the list in `quarantine-jp.tsv`). So a build needs Vol. 3's disc beside it once,
as the later American volumes need Infection's.

The named functions of the four programs, folded into statements
(`tools/fold.py sort`), that read the same as another disc's:

| | main | `GCMN.PRG` | `DEMO.PRG` | `DESKTOP.PRG` |
| --- | ---: | ---: | ---: | ---: |
| functions | 2261 | 2815 | 131 | 202 |
| the same on Vol. 3 | 1783 | 2248 | 127 | 141 |
| the same on American Mutation | 1862 | 2329 | 102 | 120 |
| like neither, nor American Quarantine | 302 | 251 | 2 | 25 |

Most of the last row differ from one of the two in a few lines.

## What it brings

These rules of American Mutation are first found here, and not on Vol. 3:

- **The party**: everything [Vol. 3's page](japanese-vol3.md#the-party) lists as
  missing there. Members weigh a skill for everyone, look whether a buff or a
  cure is needed, and stand back at a gate.
- **Foes** are chosen by rank within their list, and by difficulty in dungeons of
  types 8 and 9.
- **Net Slum** has its 19 lights. The five Event NPCs of the towns (175 to 179)
  stand there, with their menu and their list of items.
- **An event's marker of 99** leaves the character where it stands.
- **The skills' voices** are looked up in 21 rows, those of members 18 to 20 too
  (`skillVoicePlay`, 0x0017fb30).
- **The save** has its [extension](../formats/save.md#the-extension-mutation-on):
  0x8d84 bytes to a slot, with members 18 to 20 and the race's records in it.

## What it still lacks

American Mutation changed these after it:

- **An arrival by warp** ends at frame 40, its fade with it. America fades to 50
  and ends after 60.
- **L2** does nothing in the saddle, as on Vol. 3.
- **Key Items** in PERSONAL are refused in field 8 alone (0x00564434), in America
  in field 13 too.
- An item thrown away stays in the list for one more frame.
- The desktop's `desktop_item` line ends one frame sooner.
- After a save the menu holds its input for 10 frames, whether or not a
  controller is there. No Japanese disc pauses for one.
- **The [Ryu Books](field-ui.md#the-later-volumes-books)** keep Vol. 3's keys and
  window for book IV. Their counters and rewards are American Quarantine's.
- The words of an item's use stand on one line with the number inside it, as on
  Mutation (0x005a9960); from Outbreak on they are two.

## Bosses

Tarvos, Cubia's fourth fight and Corbenik are fought here. They are American
Quarantine's, but for these:

- **Cubia** locks the party before his stop is counted, in every fight
  (0x00500c20, 0x00509fa0). In America he does so after it.
- His core is out 5400 frames, in America 3000, and each ring of Gomoras cleared
  takes 1200 of them away, in America 1800.
- His first fight is in the program and nothing starts it. Its fire does not wait
  for the menu (`MegidFlame`, 0x004f6160).
- **Tarvos** never sets a vector of his phantom's, which so holds what the stack
  has there: here a return address, 0x004ae434, in America the address of the one
  he aimed at.

## The party

Tsukasa, Subaru and Sora (18 to 20) join as on American Quarantine: their rows in
the tables, their remarks on a crowd (0x005d214c) and their voices.

Character 1 has a second set of lines on the other discs, garbled, while the
save's byte +0x220d is set (row 18, on American Quarantine 21). Vol. 4 looks it up
by the number alone, as Vol. 1 did (0x005d2520).

## The desktop and sound

- Music row 47 starts its second sequence on the desktop (0x0017c580), as from
  American Outbreak on.
- Before stream 126 the battle's music is faded if that is what plays
  (`ccSndStreamCtrl`, 0x0017e504). American Mutation fades the field's always, and
  America's last two look before stream 131 too.
- A new game's town is its server's number, without a table for it.

## The story

The 206 scripts are written in American Quarantine's instructions, 170 of them.
Its ending is event 314, with [the roll in the field](stfroll.md):

- The credits move 0.52 a frame, in America 0.55 (0x0061baa0).
- It adds no wallpapers to the desktop; America's adds ten (0x001e8138).
- Neither the roll nor anything else sets `game.pauseFlag`, which has nothing to
  hold off here.

There are 140 streams, numbered as Vol. 3's. The table misspells one file:
stream 89's second is `str206xe` there and `str2062xe` in the archive. The game
opens files by place, so nothing comes of it; the port's reader compares the
names and knows this one.

Parody Mode has its own voices, scenes and archive (`STR4P.BIN`). Of the scenes
77 to 91, 93 and 94, 77 and 94 are the story's own copied, and the rest are spoken
anew, each as long as the story's. The board has 63 threads for it.

## A new game

Kite starts at level 70 with American Quarantine's attributes and gear, and 6000
GP where America gives 15000. He gets important items 5, 70 and 285, and none of
the two and five of each consumable America adds (`NewGame`, 0x001748a0).

A save that cleared Vol. 3 comes over by CONVERT. It has no extension; members 18
to 20 and the later trade lists are filled in from the disc's tables.

## Checks

Every harness that runs the disc's own code beside the port takes
`PINEY_VOLUME=quarantine-jp`. `tools/test_stfroll_rs.py` runs the whole roll,
12,100 frames. CONVERT is `outbreak_and_quarantine_convert_the_part_before`.

The story is played in three pieces. The autopilot goes from the first mail through
event 311 in one run (`japans_vol_4_whole_story`), then meets the fourth Cubia in
event 312, whose healing gomoras give back more than it takes, as on America's
disc. `kyvia_s_fourth_fight_to_its_end` plays that fight with the core worn down by
the test, and the event goes on at the same frame on both discs.
From event 313's start the autopilot beats Corbenik's forms and goes on through
event 314 and the staff roll to the desktop (`japans_vol_4_story_survey` with
`PINEY_SURVEY_ONLY=313`, `PINEY_SURVEY_GOD=1` and `PINEY_SURVEY_FRAMES=150000`).

## Unknown

- Which voice lines of `VOICE/EVVOL4S.BIN` no message plays, and what they were
  for: one is at 0x1371000.
