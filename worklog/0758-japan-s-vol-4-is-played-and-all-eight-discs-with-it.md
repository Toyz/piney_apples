---
number: 758
title: Japan's Vol. 4 is played, and all eight discs with it
date: 2026-12-25
area: volumes, content, test
files: crates/piney-gen/src/japan/carried.rs, crates/piney-data/src/volume.rs, crates/piney-fieldui/src/book/pages.rs, crates/piney-game/src/session/tests/kyvia_fourth.rs, tools/fold.py
started: 2026-12-25T02:08:07-07:00
took: 4h 6m
---

# 758. Japan's Vol. 4 is played, and all eight discs with it

Zettai Houi (`SLPS_252.02`), the last Japanese disc, plays from its first mail
to its staff roll. `Volume::PLAYED` is now all eight discs. What it does
otherwise than American Quarantine is on
[its own page](../docs/engine/japanese-vol4.md).

## Reading a program without names

It is the only Japanese disc that was stripped. American Mutation, Outbreak and
Quarantine are read with Infection's names carried to them; Vol. 4 is read the
same way with Vol. 3's (`Volume::donor`), since the two were made one after the
other: 79% of its field overlay's runs of 12 instructions are Vol. 3's, 59% are
American Infection's. A build therefore needs Vol. 3's disc beside it once.

Of the tables the generator asks for, 961 were found through the functions that
read them, matched to Vol. 3's. 47 are written by hand in
`crates/piney-gen/src/japan/carried.rs` with the reason, and 17 Vol. 3 has not.
Editing the list alone is caught by `the_list_is_what_the_finder_finds`. The
list had 59 threads for Parody Mode's board at first; the table has 63.

Four tables had grown by so little that nothing behind them moved: their new rows
fill what is padding in Vol. 3. The finder took them for unchanged or cut a last 0
off. So the last three members (18 to 20) had no rows in `debuffTableIndex` (QUAJ
gcmn 0x0069DFA0), and members 19 and 20 cursed in another member's order;
`buffTableIndex` (0x0069DFD0) only lost member 20's 0. The finder now refuses such
a table and asks for a row by hand. The other two, `serverNameTbl` and
`skillMenuHelp`, were read right. `every_volume_loads` found the fault once the
disc was in `Volume::PLAYED`. The harness of the party's rules had not: it drew the
counts American Infection acts on, every 55th and 90th, where Japan's Vol. 3 and
all after it act each 35th.

## Mostly Mutation, in Vol. 3's words

`tools/fold.py sort` puts each of its 5409 functions beside Vol. 3's, American
Mutation's and Quarantine's. 4299 read the same as Vol. 3's, 4413 the same as
Mutation's, 580 like none of the three. So the port's `later()`, which asked for
American Mutation or newer, begins with this disc, and only a dozen rules begin
one disc later. Those are `after_japan()`: how long a warp's arrival takes, L2 in
the saddle, Cubia's timers, a few frames of the menus.

Where the two Quarantines share a rule the port asks for the game, not the disc.
A few such places had asked for America's disc alone.

## What the comparison found on other discs

- **The flute** was not refused in story field 91 on American Mutation, Outbreak
  and Quarantine.
- **Ryu Books III and IV** on Quarantine stopped counting at Outbreak's cap. They
  have none: they stop with everyone met, everyone traded with and every enemy
  slain, and give a reward for each (QUA gcmn 0x00316258, 0x003167e8). The port
  never gave the first two.
- Stream 89's second file is misspelt in this disc's table (`str206xe` for
  `str2062xe`). The game reads by place; the port compared the names and refused
  to play it. Every file each disc's stream table lists is now opened by a test
  (`every_listed_file_is_where_the_table_says`), which also showed ten streams
  American Mutation lists and does not have.

## Tests that were not testing

Two of the game's tests built an image's file name from the volume's title, which
for a Japanese disc is no file, and so skipped all of Japan's
(`each_ryu_book_plays_its_own_cover`,
`every_hash_object_resolves_where_its_stream_plays`). They take the folder now.
The harness of the event instructions neither reset nor compared the save's
extension, so the friendship of members 19 and 20 leaked from one case into the
next; both sides do now, and the other four fixtures came out as they were.
`test_area_rs.py` asked Japan's code with volume number 3 where it meant 4.

## Checks

- All 91 harnesses that take a disc agree on this one, and the nine touched on
  the way on the older discs too.
- `test_stfroll_rs.py` runs the whole roll, 12,100 frames, on both Quarantines.
- `japans_vol_4_whole_story` plays events 301 to 311 in one run, 438,000 frames
  under the autopilot. It does not get past event 312's fight with the fourth
  Cubia, and neither does it on American Quarantine ([[597]]): the healing gomoras
  of the last place give back more than the party takes. Raising the party from
  level 85 to 99 changed nothing in 200,000 frames.
- `kyvia_s_fourth_fight_to_its_end` wears the core down itself and now runs on both
  Quarantines: the same acts and places, the body gone at frame 23,004 and the
  event on at 26,924 on both.
- `japans_vol_4_story_survey` with `PINEY_SURVEY_ONLY=313`, `PINEY_SURVEY_GOD=1` and
  `PINEY_SURVEY_FRAMES=150000`: the autopilot beats Corbenik's forms, from 2,950 to
  about 76,000, and goes on through event 314 and the roll to the desktop. America's
  does the same some 3,000 frames sooner.
- So the only stretch no autopilot has played by itself is the fourth Cubia, on
  either disc.

**Still unknown:**
- which voice lines of `EVVOL4S.BIN` no message plays, and what they were for
  (one is at 0x1371000)
