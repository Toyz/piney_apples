---
number: 759
title: Every scene's effects, on every disc, against its own code
date: 2026-12-25
area: render, volumes, test
files: crates/piney-stream/src/script.rs, crates/piney-stream/src/script/table.rs, crates/piney-stream/src/event.rs, crates/piney-stream/src/opening.rs, crates/piney-desktop/src/draw/fade.rs, crates/piney-desktop/src/draw/noiz.rs, crates/piney-render/src/frame.rs, crates/piney-stream/examples/task_probe.rs, tools/test_stream_tasks_rs.py
resolves: 284.27, 289.6, 289.28, 289.34, 715.2
started: 2026-12-25T06:15:38-07:00
took: 3h 18m
---

# 759. Every scene's effects, on every disc, against its own code

The port drew no fade, fog, letterbox, flash, text, transfer or hit mark for
47 scene functions of Mutation, Outbreak and Quarantine, on America's discs as
well as Japan's. The question was only whether the scenes of Japan's Vols. 1
and 2 have the effects of America's; the harness written to answer it runs
every task of every disc, and found the rest.

## The tasks are lists

`StreamDemoFuncTbl` (INF SLUS_202.67:0x0034f420) names a function for a scene.
Infection's has 21 functions, Mutation's 38, Outbreak's 58 and Quarantine's 81,
for 118 names. Read side by side, all but four are one loop with other numbers
in it: what is set at the start, at a scene frame, on a cue, on a cue's last
digit. So the eighteen structs the port had became rows of one table,
`SCRIPTS`, and the 47 missing functions are more rows ([[crates/piney-stream/src/script.rs#Script]],
`crates/piney-stream/src/script/table.rs`). The four with parts flying about
(`str0580`, `str0581`, `str0710`, `str1070`) stay written out. What a disc
holds itself is read from it: which scenes its table names, the hit marks'
rotations, the texts, the banners' rows.

## Held against each disc

`tools/test_stream_tasks_rs.py` plays every stream that has such a scene in the
port, then runs the function the disc's own table names over the same cues in
eemu. Every pass must send the same primitives, leave `rand` alike, start the
same marks and transfers, and set the same fog, `divZ`, texts and `scFadeDef`.
None differ:

| disc | scenes | passes |
| --- | ---: | ---: |
| Infection, America and Japan | 32 | 42,008 |
| Mutation, America and Japan | 63 | 96,011 |
| Outbreak, America and Japan | 92 | 151,990 |
| Quarantine | 131 | 215,380 |
| Japan's Vol. 4 | 130 | 215,027 |

## What it found besides

- **Between two scenes** the game has two frames with nothing of either: the
  decoder calls `ccEndStreamDemoThread` when a scene is over and
  `ccSetStreamDemoThread` when the next is there (INF 0x00198a18, 0x00198a58,
  0x00198cc8). `Func_str0580` and Quarantine's `Func_str2031` (QUA
  SLUS_205.64:0x001a35f0) go on passing through them, so their white covers the
  gap. The port started the next scene a frame after the last.
- **A scene's own words** were never on the screen but in Mutation's opening:
  "The relationship between me and the game, "The World," has gone beyond pure
  amusement." of Outbreak's stream 53, and those of streams 31, 60, 78 and 83.
  The port read its fonts for the opening alone, and drew the opening's in the
  small letters. The tasks ask for the large ones: `ccKanji` +0xd4 is 2 (MUT
  SLUS_205.62:0x0019c670, OUT SLUS_205.63:0x00188040), and 1 on Japan's discs,
  whose large that is (MUTJ SLPS_251.43:0x00195db8). The harness compares the
  letters and the colour too, and
  [[crates/piney-stream/tests/words.rs#a_scenes_own_words_are_drawn]] looks for
  them in the frame.
- **`scFadeDef`**, the game's one screen fader, is what Quarantine's ending
  carries its white on from scene to scene (`str2021`, `str2062` to `str2070`).
  The port had three copies of `ccScFade`; there is one now
  ([[crates/piney-desktop/src/draw/fade.rs#ScFade]]), and a stream takes the
  area's in and gives it back. The Spring's white flashes go on it too (INF
  gcmn.prg:0x004570e8, 0x004579cc): they were drawn behind the characters.
- **The raster noise** of Mutation, Outbreak, Quarantine and Japan's Vol. 4
  keeps its bands inside the picture: `SetYH` and `SetY` pull one up to end at
  row 448, and a copy that would pass the last row is taken 32 rows higher (MUT
  SLUS_205.62:0x0010684c). The port drew Infection's on all.
- **The fog** is worked out in the EE's arithmetic, where 2.55 x 100 falls
  short of 255: a model no fog reaches has F 254, not 255.
- **`Func_str0710`** sets the scene view's `divZ` to 3000, and a scene's start
  sets it back to 1000. A task's first pass, in the frame before its scene's
  first, was run and not drawn when a scene followed another.
- **Tasks ran for scenes the disc's table does not name.** The table is asked
  first now.
- **`StreamMenu`'s flash** at frame 106 is drawn by the stream's fader.

## Japan's Vols. 1 and 2

- **Vol. 1's feedback** lies half a pixel lower and to the right
  (`ccBufferSampling::MakePacket`, INFJ SLPS_251.21:0x001069f0, without
  America's step at 0x00106d70), and its clip box is not rounded
  (`ccView::SetFrame`, 0x00104990), so the inversion covers a sixteenth of a
  pixel less.
- **Vol. 1's field** draws what is beyond 3,000 in blocks of 2 pixels and
  beyond 6,000 in blocks of 4, at alpha 0x30 (0x001957f8, 0x00195840); America's
  goes soft, through copies a quarter and an eighth the size.
- **Vol. 1's `Func_str9001`** gives the feedback's fade its own colour,
  0x808080, for a length (0x00181c5c), so it vanishes where America's fades
  over 60 frames. Outbreak's `str1492` has the same slip on every disc.
- **No drain movie** is letterboxed or named on either, and Vol. 1's
  (`str9104`) has no fog.
- **Vol. 2's opening** had no smoke or debris in the port: the generator read
  the address of `eventObjTbl_0710` from a `lui` and an `addiu` into the same
  register, and Vol. 2's compiler used two. The table was empty, and said
  nothing.

## Older questions answered

- **Outbreak's and Quarantine's versions** of the tasks Mutation changed
  ([[289]]) do what Mutation's do, and Mutation's `str7100`, `str8800` and
  `str0300` what Infection's do: every pass of each is compared.
- **`SetFog(0, 0, 0, 0, 0)`** ([[284]]) divides 0 by 0 and leaves the largest
  float in `fogA`, and it does not matter: `fMin` and `fMax` are both 2.55 x
  100, and F is held between them. So every depth has 254.
- **A note on a scene's frame 0** (`str0581`'s cue 900, [[289]]) reaches the
  task in its second pass. `PlaySceneMain` (INF 0x001494c0) reads frames 0 and
  1 and gives way; it hands the notes out when it comes back (0x00149600),
  before it draws frame 1, and the task passes after it. The port does the same.

- **`ccStream::PrtDebugStatus`** ([[715]]) prints when a scene's flag has bit 1
  (INF 0x00149688), and no scene of any of the eight discs has it.
  `SetMatrix_PosRotXYZDebug` is not switched at all: it is what every scene's
  camera goes through (0x00149644).

## The fixtures that moved

The game's walk through a dungeon and a field on every disc
(`no_cheese_off_*.txt`, every frame hashed) differed from its first hundred
frames on. A copy of the tree with the fog's old arithmetic alone gave seven
discs' hashes back; with America's distance shades on Japan's Vol. 1 as well,
the eighth's. So those two are all that changed there, and the fixtures were
written again.

`Func_str0580`'s own fixture is the same with the hand-over in it. Stream 15's
subtitles moved by its two frames, so `subtitle_fixture.txt` was written again
from the game's code. How long the console reads between the two empty frames is
not modelled ([[289]] keeps the question).

**Still unknown:** nothing.
