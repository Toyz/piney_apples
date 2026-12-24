---
number: 747
title: Parody Mode's cutscenes, Japan's staff roll and four options its save has not
date: 2026-12-24
area: video, script, save, volumes, test
files: crates/piney-stream/src/table.rs, crates/piney-stream/src/load.rs, crates/piney-desktop/src/event/staffroll.rs, crates/piney-game/src/settings/table.rs, crates/piney-gen/src/manifest.rs, tools/test_stream_rs.py, tools/test_staffroll_rs.py
took: 35m
---

# 747. Parody Mode's cutscenes, Japan's staff roll and four options its save has not

Parody Mode has cutscenes of its own on the Japanese discs, and they are the
story's cutscenes spoken anew: the same staging, frame for frame as long. The
port plays them now, sets the staff roll in Japan's letters, and leaves alone the
four options its save has no byte for.

## Parody Mode's scenes

`ccStreamInit` (INFJ SLPS_251.21:0x00192310) reads `streamTblp` (0x002fefd0)
while `parodyFlag` is set, where America's reads no table at all and goes on
with what its register held. `ccCdInit` (0x00157f70) opens `STREAM/STR1P.BIN` in
the place of America's `STR1E.BIN`. Each Japanese volume has the parody archive
of its own volume only.

84 of the 106 lists are the story's. `STR1P.BIN` holds scenes 2 to 16 anew and
byte for byte copies of 0, 1, 17, 18 and 20. To see what is new, both versions of
each scene were unpacked and compared by object name and frame:

- No actor, mouth, light or material moves otherwise. Comparing chunk by chunk
  had shown up to half of a scene's transforms as different; that was only
  the order of the exported objects.
- The voice differs in every scene but 10, whose one caption is reworded over
  the same sound.
- The captions come at other frames, to fit the new lines.
- The camera differs in two scenes. In 4 it stands 2 units aside, cuts to Aura's
  face at frame 1033 for 1001, and the book is held another way for 290 frames.
  In 7 the cuts are the same, the sway is within a degree of the story's, and it
  looks 4.5 degrees higher at Kite's face for frames 752 to 762.
- 3 and 7 name one object more, a weapon with a constant transform: nothing to
  see.

The tables' own test did not find that the scenes would not open. The members of
`STR1P.BIN` are named `str0110p.tmp` where the table says `str0110`, and the
port checks the name inside the gzip header against the table, which the game does
not. The member now goes by the table's name, as Outbreak's do.

In the port, `piney_stream::table::Version` (Japanese, English, Parody) picks the
table and the archive together, by the disc's region; `Def` carries it in the
place of a flag for English.

## The staff roll

`ccThStaffRollCtrl` is America's but for its letters: 26 of two bytes and 20 dots
to a line, from x -256, where America has 44 of 12 dots from -262. The random
ones come from `ccGetRandomSJIS` (INFJ DESKTOP.PRG:0x003f2910), which draws on
`rand` and not on `ccRand`.

One slip of the disc is kept. A credit's space gives way to a random letter, and
the test for it reads the bytes signed, so its comparison with 0x81 never holds:
every letter whose second byte is 0x40 gives way as well.

## The options

Japan's `ccSaveData` ends its options at `parodyFlag` (+0x842b). `voice`, `mapMode`,
`strWinMode` and `cameraMode` have no byte, so the port neither takes them from
such a save nor writes them, and `--voice` does nothing there. The offsets of
Vols. 2 and 3 are in `plans/japanese.md`.

## Checked

- `the_other_discs_tables_match_the_game` and
  `japans_gate_hack_matches_request_str_play_gh`: Japan's fixtures hold both
  versions now, 212 lists and 768 gates, from the disc's own code
  (`tools/test_stream_rs.py tables` and `gatehack`).
- `parody_modes_scenes_are_the_storys_spoken_anew`: scenes 2 to 16 played to the
  end both ways, equal in frames and not in sound.
- `tests/staffroll.rs`: Japan's roll, 7,262 frames of state, letters and draws, the
  same on the port's first run. `tools/test_staffroll_rs.py` runs on all five
  discs, having failed on Japan's until now.
- `japans_vol_1_leaves_the_four_options_it_has_not` (piney-game).

**Still unknown:** nothing.
