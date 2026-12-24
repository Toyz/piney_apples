---
number: 746
title: The sound of Japan's Vol. 1, and the church's music through its door
date: 2026-12-24
area: audio, iop, volumes, test, tooling
files: crates/piney-sound/src/driver.rs, crates/piney-sound/src/scene.rs, crates/piney-sound/src/se3d.rs, crates/piney-data/src/sound/mod.rs, tools/sound_ee.py, tools/iopemu.py
took: 55m
---

# 746. The sound of Japan's Vol. 1, and the church's music through its door

Japan's Vol. 1 sounds as its own code sounds, and reading its driver beside
America's turned up one thing the port had wrong on every disc.

## The church, on every disc

`ccSound::gameInterrupt` (INF main 0x001811f0, MUT 0x00184a30, OUT 0x001849a0,
QUA 0x00184a50) clears `gameStart` as a mode is asked for, unless the scene's
own sound is area 15's and `CheckSceneReplace` says the scene stays. The page
said so; the port cleared it always. So the church's music stopped and began
again as Kite went in or out, where the game lets it run through the door.
`Driver::game_interrupt` and `game_over` now take whether the scene is replaced,
and the session hands it on. `tools/sound_ee.py` has a new step, `request`, which
runs `ccGame::ChangeRequest`, and three scenarios with it on each disc.

The other end of a sound was wrong too: `bgmPlay` stops as the last packet of a
track would start, as `wordPlay` does. The staff roll's music loses 329 samples in
America, and from Mutation on tracks 2, 3, 4 and 6 (the last a Flag Race's end)
lose 15,401, 5,632, 14,336 and 17,664, a third of a second at most. Mutation's
and Outbreak's modules are other builds than Infection's and do the same.

## What is older in Japan's Vol. 1

Shared with Japan's Vol. 2, against every American disc:

- the towns' second layer plays in Dun Loireag only, and none is added for the
  crisis;
- `gameStart` is always cleared, and BGM's volume always set on ports 1 to 3;
- `BGM.BIN` ignores BGM's volume;
- the church's music comes in over 10 frames;
- a sound with no camera is panned to 99, and the eye view has no rule of its
  own;
- `ccSetMainVol` compares the option it holds with the volume the new one would
  make, so the same option is sent again and 1 after 63 is ignored.

Vol. 1 alone:

- Piros brings his music into dungeons too;
- `sound 10` holds the music of the next desktop only;
- the Grunty Flute leaves the battle's switch set;
- the crisis has no gate hack movie of its own (`str7000TblTownC` is not there);
  the port asked for it and failed, and now takes the town's;
- the jukebox's row 47 names no bank (-1; America's 8). The game reads the words
  before `sqDataEvent`, a bank and sequences of no size, and falls silent. The
  Ryu Books do hand it out, as their 168th reward. The port kept the bank
  it had and could start its second tune; it falls silent now;
- SEWORDS.IRX is an older build. It writes each voice volume twice and plays
  the same samples; `BGM.BIN` goes in packets of 0x12c00 bytes instead of
  0x12800, so the staff roll ends 17,481 samples early.

The other sound modules are the same files on Japan's Vols. 1 and 2 and on
America's Infection, except SNDBASE.IRX, whose differences (interrupt masking
round a load, load errors, the size of a MIDI buffer) change nothing heard.

Two of my first readings were wrong. The hold does exist on Vol. 1, in the
desktop's case alone; and what `wavPlay` leaves out is BGM's volume, not the
main one.

## Lines nothing plays

`tools/sound.py` lays every line a table names over the voice files. On Japan's
Vol. 1, 4,508 lines cover them but for:

- 46 lines at the end of `VOICE/PGUSO.BIN`: the Aqua (24) and Milk (22)
  Grunties. The disc's code has no groups for them; America's Infection has.
- two lines of `VOICE/EVVOL1P.BIN`, Parody Mode's: 1,037,669 bytes where event
  1's messages 1 and 2 have no voice, and event 3's line 58, the story's own,
  past the end of the parody table.

## Checked

Fixtures made by running the disc's own code, each played by the port:

| what | from | cases on Japan's Vol. 1 |
| --- | --- | ---: |
| the driver | `tools/sound_ee.py fixture` | 694 |
| event, field and food voices, skill words | `voice-fixture` | 7,723 |
| the skill words, whole | `words-fixture` | 5,364 |
| voice lines as heard | `tools/iopemu.py voice-fixture` | 65 |
| the music round the streams | `tools/test_stream_rs.py music` | 1,119 |
| the streams' tables, the story's | `tables` | 106 |
| the gate hack's stream, the story's | `gatehack` | 384 |

`tools/test_sound_rt.py`, `test_sound_rs.py` and `test_sound3d_rs.py` run on the
disc, and still on the American four. The American fixtures kept every line they had and gained seven.
The two pins that hash a dungeon walk with the events' text
(`mode_off_plays_as_main_did`, `no_rule_on_plays_as_main`) were rewritten: three
events have a new field. With its text left out the old ones held on all four
American discs, picture, save, random numbers and sound.
`tools/iopemu.py` had not run since `eemu` learned to grow its memory (`a87d95ed`:
it reads a `ram` that class never set); that is mended.

**Still unknown:** nothing.
