---
number: 707
title: The sound as a core crate and Classic as a backend, nothing heard differently
date: 2026-12-22
area: audio, build
files: crates/piney-sound/src/backend.rs, crates/piney-sound/src/engine.rs, crates/piney-sound/src/regs.rs, crates/piney-sound-classic/src/spu.rs, crates/piney-game/src/sound.rs, plans/modern.md
started: 2026-12-22T11:39:33-07:00
took: 36m
---

# 707. The sound as a core crate and Classic as a backend, nothing heard differently

The same step for the sound as [[706]] was for the picture: what the game
plays, up to the SPU2's registers, is one crate, and what makes sound of
those registers another. Nothing is heard differently.

| crate | what it is |
| --- | --- |
| `piney-sound` | the EE's driver, the sequencer, the synthesizer, the streams and voices, the engine, the mixer and the output, and the `AudioBackend` trait |
| `piney-sound-classic` | `Spu`: the SPU2's 48 voices and its reverb |

Both were piney-audio. Its 1,152-line `lib.rs` is now `engine.rs` (SNDBASE's
tick and SEWORDS's channel), `mixer.rs` (the pace, the port's own screens)
and `audio.rs` (what the game calls). The registers' names, the `Regs` trait
and the `Recorder` that checks the synthesizer against MODHSYN.IRX are
`regs.rs`. The game names the backend in one file,
`crates/piney-game/src/sound.rs`.

## What decided the shape

- **The cut is the register write.** The synthesizer already wrote only
  through `Regs`. Beyond that the engine asked six things of the SPU2, and
  they are the trait: lay a bank in sound RAM, the two volumes, the effects
  on or off, whether a voice sounds, and the next sample.
- **A type parameter, not a trait object** as the renderer is. A save state
  holds the backend and clones it, and the rewind takes one state after
  another; `Audio<B>` keeps serde's derive and the call per sample direct.
  `piney-sound-classic` gives the names the game uses (`Audio`,
  `AudioState`, `Hold`). Choosing at run time will need an enum over the
  backends in that one file.
- **The tests went where their subject is.** Those that compare messages,
  register writes or stream samples with the game stay in the core. Those
  that listen (`render`, `hold`, `pace` and three of `voice`) are Classic's.
- No `--sound` setting yet. It would have one value.

## Checked

One program (kept out of the tree) built against `565e4a7c` and against this,
run on the four discs: every sound effect plain, placed, at another note and
looped; every jukebox row; the bank of every town, field type, dungeon type
and of story areas 0-59, each into its battle and back with the volumes and
the output mode changed; 205 voice lines, the two `BGM.BIN` tracks, the
ride, a hold with the prompt's sounds, and fast-forward heard and unheard.
2,940 stretches of samples, 194 of them quiet (mostly story areas with no
bank), all the same by hash. 67 save states taken on the way are the same
byte for byte, and each written by the old build and read by this one goes
on to the same samples. A movie's and a cutscene's queued samples were not
in it; piney-game's save-state tests cover those.

The tests: piney-audio had 68 and the two crates have 68 (46 and 22), all
passing, with piney-stream 46, piney-world 140, piney-data 131, piney-gen 4
and piney-game 430; piney-world has one more marked `ignore` and piney-game
161, which were not run. `test_sound3d_rs` passes on all four discs, and
`test_stream_rs.py music` writes the stream fixture again without a change.
The full sweep of [[705]] was not run again.

**Still unknown:** nothing.
