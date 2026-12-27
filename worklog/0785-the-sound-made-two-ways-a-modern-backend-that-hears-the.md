---
number: 785
title: The sound made two ways: a modern backend that hears the SPU2's voices clearer
date: 2026-12-26
area: audio, engine
files: crates/piney-sound-modern/src/lib.rs, crates/piney-sound-modern/src/fine.rs, crates/piney-sound-modern/src/limit.rs, crates/piney-sound/src/sinc.rs, crates/piney-sound/src/output.rs
started: 2026-12-26T11:01:31-07:00
took: 20m
---

# 785. The sound made two ways: a modern backend that hears the SPU2's voices clearer

The sound can be made two ways now, as the picture can. `sound = 1`
(**Settings**, **Sound quality**, `--sound modern`, `sound modern` in the
console, at once) keeps the treble the SPU2 takes off and does not cut loud
music off. Classic is the default and unchanged: ten renders of 30 s (three
rows of music, a sound effect, a `BGM.BIN` track, on Infection and the
Japanese Quarantine) are the same bytes as from the build before.

## What the SPU2 does to its samples

Measured over the jukebox's rows, 40 s each, on Infection:

- Voices play at up to four times their own rate. The SPU2 reads between
  samples with a 4-point table, which dulls a voice played below its rate and
  folds what does not fit back into the sound of one played above it.
- 15 rows go past 16 bits, where the SPU2's sums are cut off: 8,982 samples in
  row 46.
- At most 30 of the 48 voices sound at once.

## What Modern does

[[crates/piney-sound-modern/src/fine.rs]] reads each voice with a windowed sinc
of 32 samples ([[crates/piney-sound/src/sinc.rs]]; a tone in the band is right
to 55 dB, one past it 55 dB down), slides volumes there in 2 ms, and turns
the mix down ahead of a peak instead of cutting it
([[crates/piney-sound-modern/src/limit.rs]]).

| row | 1-2 kHz | 2-4 kHz | 4-6 kHz | louder | samples cut off in 30 s |
| --- | --- | --- | --- | --- | --- |
| 3 | +0.5 dB | +2.8 dB | +7.2 dB | +0.4 dB | 166 to 0 |
| 26 | +0.5 dB | +2.8 dB | +7.2 dB | +0.3 dB | 833 to 0 |
| 46 | -0.6 dB | +1.1 dB | +5.4 dB | -1.3 dB | 23,474 to 0 |

(With a sound effect every half second, which is why row 46 is cut off more
often here than above.)

## The voices stay the SPU2's

The synthesizer reads each voice's envelope and end flag back to choose which
to take next. A backend with envelopes of its own would play other notes. So
the modern one runs piney-sound-classic's SPU2 and only listens to its voices
its own way. That goes against plans/modern.md, where backends do not depend
on each other; the page says why now. It also makes a save state the same
bytes either way, and the switch works in the middle of a note.
`the_voices_are_the_spu2s` compares all 48 voices each frame for 20 s, on all
eight discs.

## Decoding once was not worth it

The plan would decode each bank's samples when it loads. A minute of music
renders in 0.45 s, under 1 % of a core, all of the SPU2 included, so there is
nothing to win. Modern takes 1.2 to 1.4 s for the same minute. A `BGM.BIN`
track is no different: it is plain PCM, read off the disc whole as it starts,
11 to 31 ms, and only the Grunty race, the staff roll and some places on the
later volumes play one. The plan's worker for it is dropped too.

Devices with a rate other than 48 kHz had linear interpolation from the
mixer's rate. They get the same kernel now, for either sound.

**Still unknown:** whether players like it better: it was measured, and nobody has listened to it yet
