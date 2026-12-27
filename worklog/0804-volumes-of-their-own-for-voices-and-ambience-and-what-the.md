---
number: 804
title: Volumes of their own for voices and ambience, and what the ambience is
date: 2026-12-26
area: audio
files: crates/piney-sound/src/share.rs, crates/piney-sound/src/engine.rs, crates/piney-data/src/sound/mod.rs, crates/piney-sound/src/scene.rs, crates/piney-sound-classic/tests/shares.rs, crates/piney-game/src/settings/table.rs
started: 2026-12-26T21:03:48-07:00
took: 32m
---

# 804. Volumes of their own for voices and ambience, and what the ambience is

The game's Sound page has three volumes: everything, the sound effects, the music. A
voice line has none, the game sends each at 0x6fff, and the wind goes up and down with
the music. The Sound section has two more now, `voice_volume` and `ambience_volume`,
from 0 to 256, both at 256, which changes nothing.

A `Share` is so many 256ths of a volume the game has worked out already. Of all of it
nothing is lost in the sum, so the setting left alone is the game's own number and not
one like it (`all_of_a_volume_is_the_games_own_number`, and a town rendered to the same
samples in `shares.rs`). The voices' share is taken of the sound-data input, the
ambience's of a music port, both at once and for a mod's recording in the sound's place
too. Neither is in a save state.

## What the ambience is

The plan said "ambience" and nobody had said where it is. My first answer, that there is
none beside two looped effects, was wrong: it is the third sequence of a bank. 35 banks
have one, 176 to 15,712 bytes, and each is one to four notes held for good with their
volume and pitch moved about. Rendered alone, Infection's are the rain and the storm of
a field, its clear night (tones at 3 kHz that come and go), the wind of Dun Loireag, Fort
Ouph and heavy snow, one swelling tone at 1,773 Hz in the towns of the crisis and in the
corrupted dungeons, and a drone at 78 Hz in three more. The table is on the page. My
second guess, that the short ones are snow, was wrong too: the row of the bank is
`GetBG`, and 2 is a clear night, 4 and 5 rain, 6 and 7 a storm.

Two scenes' banks, `sqDataStream` 4 and 13, have one of the same sequences second. So the
engine asks for the bytes and not for the place: `SndData::is_ambience` is true of what is
some bank's third. `what_is_ambience` finds those two and no other on Infection's disc.
Mac Anu's canals are a sound effect that loops, and take the ambience's share in
`waterTest`. The hum of a map's object stays an effect: it is heard at a place, as a
footstep is.

**Still unknown:** whether players want the hum of a map's object with the ambience
