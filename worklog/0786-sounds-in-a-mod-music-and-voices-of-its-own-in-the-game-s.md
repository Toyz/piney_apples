---
number: 786
title: Sounds in a mod: music and voices of its own in the game's place
date: 2026-12-26
area: audio, tooling
files: crates/piney-sound/src/own.rs, crates/piney-sound/src/recording.rs, crates/piney-sound/src/alone.rs, crates/piney-sound/src/flac.rs, crates/piney-game/src/extra/sounds.rs, crates/piney-sound-classic/tests/own.rs, docs/port/sounds.md
started: 2026-12-26T11:22:26-07:00
took: 59m
---

# 786. Sounds in a mod: music and voices of its own in the game's place

A mod's folder can hold `sounds/`: recordings (FLAC, Ogg Vorbis, MP3, WAV)
played in place of the game's music, voice lines and `BGM.BIN` tracks.
`--export-music` and `--export-voices` write the game's own out as FLAC, under
the names a mod's would have. The page is
[docs/port/sounds.md](../docs/port/sounds.md).

## What a sound is called by

The CRC-32 of the sound as it is on the disc: a sequence's `.sq`, a line's
bytes, a track's samples. Counted on the eight discs, there are 120 different
sequences, the same on every disc that has them (114 on Japan's Vol. 1, 119 on
its Vol. 2), so one recording serves every volume. 3 of them end; the rest go
round, some to a place after their start (`386221d5`: 96.0 s, back to 19.2 s).

The first form summed the first 64 KiB of a line, 0.7 s, so a long one would
cost nothing. It does not tell them apart: lines on four of the discs begin
alike and go on differently, side stories' first lines on Quarantine, a line and
its Parody Mode twin on Japan's Vols. 1 and 2. The sum runs at 3 GB/s, and the
whole of a line is well under a millisecond, so the whole is summed.

A name says where a sound is from besides, and only the sum counts.

## In the game's place, not instead of it

The sequence, its voices and the line go on as they were, unheard: the port at
volume 0, the input's samples dropped. The synthesizer reads its voices'
envelopes back to choose the next, and the game asks whether a line still plays
before it lets a message go, so anything less changes the game. `own.rs`
compares all 48 voices with a game that has no recording; without a mod ten
renders of 40 s are main's to the byte.

The recording is played at its port's volume, after the reverb. The music's
volume is linear in it: at a music volume of 192, 128 and 40 of 256 a piece
taken out and put back is within 0.03 dB of the game's.

## Where it goes round

A piece is exported once through and 4 s of the next time, its loop 4 s late
(`Audio::alone`). Cut at the turn itself, the reverb and the last notes would
stop there. In the `LOOPSTART` and `LOOPLENGTH` tags it says so, and since many
editors drop tags, a file as long as the exported one turns there without them.
Taken out and put back, row 46 is the game's at a correlation of 1.0000 at every
place looked at, both turns (80 s and 84 s) among them, within 0.3 dB.

## The exports

Infection's music is 122 pieces, 854 MB in 27 s; its English lines 4,090,
370 MB in 3 s. The FLAC writer is `piney-sound`'s own, 200 lines (fixed
predictors, Rice codes, mid and side), read back by symphonia in its test and by
the reference `flac -t` over every file of both exports.

An event's lines are those of its messages. A few tables run on into other data
([voice.md](../docs/formats/voice.md)), and Outbreak's event 266 gave lines a
gigabyte into a file. The words of the message go into the file as its title.
The tables of America's discs and of Japan's Vol. 2 name files those discs do not
have; they are passed over.

## In the running game

The game ran in a nested desktop on the CPU's Vulkan with a PipeWire of its own,
its sink recorded, and a mod with a 1 kHz tone for every piece. Mac Anu played
the tone (all of the power at 1 kHz in the seconds without another sound), a voice line of the game's over it, and its own music with
`--no-mod-sounds`.

**Still unknown:** nothing
