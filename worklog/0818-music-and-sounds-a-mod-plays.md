---
number: 818
title: Music and sounds a mod plays
date: 2026-12-27
area: audio, script, world
files: crates/piney-sound/src/brought.rs, crates/piney-sound/src/own.rs, crates/piney-rules/src/sound.rs, crates/piney-mods/src/sounds.rs, crates/piney-game/src/mode/area/sounds.rs, crates/piney-world/src/world/encounters.rs, crates/piney-world/src/world/people.rs, crates/piney-sound-classic/tests/brought.rs, docs/port/music.md, mods/white-devil/devil.lua
started: 2026-12-27T07:10:56-07:00
took: 35m
---

# 818. Music and sounds a mod plays

A mod can have music of its own in a place and in its battles, and play recordings when it
wants to, once or until told to stop, everywhere or from a place on the map
([music.md](../docs/port/music.md)): `play_music`, `play_sound`, `stop_sound`. Until now a
recording of a mod's could only stand for one of the game's.

**The sounds folder has two uses.** A file whose name holds the sum of one of the game's
sequences or samples replaces it, as before. Every recording in it also has a name, the
file's without the ending and the sum, and that is what the calls take.

**The mod's music goes by the game's sequencers.** SNDBASE has the place's music on
sequencer 0, the battle's on 1 and the wind on 2. The first two are looked at each tick: a
part of the mod's music that stands for one is as loud as that one's port volume, and the
port itself is played at 0. So the fades into a battle and out of it, the silence on a Grunty
and the player's own volume are the game's, none of them rebuilt. A place of play type 2 or
3 has no music at all, only its wind or nothing; there the mod's comes and goes by itself,
over half a second.

**It is a state, not a hook's answer.** The book holds what should play, as it holds the
fog, and `AreaMode::rules_sounds` tells the sound only what has changed. A mod may say the
same at every arrival, and a piece asked for on two floors goes on over the stairs. In a save
state is where each one was; the recordings themselves are found again by name.

**Fields are round, and three entries had missed it.** The test puts a sound ahead of Kite
and walks to it. Kite stood at y 600, the sound at y -400, and Kite's next place was y 47,600:
a field is 48,000 across and goes round (`MapBounds`; a dungeon's floor and a town do not).
So a person of a mod's at the other side of that edge did not turn to the player, walked the
long way, and a spot there was never entered ([[813]], [[814]]); a foe put ahead near the edge
was put past it ([[810]]). Now `World::way_to` is the short way, by the same
`w2p_pos` Kite's own code measures foes with, and a place past the edge is wrapped before
anything is put there.

mods/white-devil has a howl, made for it from noise and a few tones: one hears it from 4,500
off, before the devil is in sight, until it is felled.

## Checks

- `piney-sound-classic/tests/brought.rs` holds the sound itself on a disc's own bank: the two
  parts by the two sequencers, a place without music, a sound on one side, and a state taken
  in the middle that goes on to the same samples.
- `session/tests/own_sounds.rs`, on four discs: what the sound is told as a rule asks for
  music, walks to a sound, leaves the place and is switched off. The well to the right is
  louder on the right.
- `own_areas.rs` hears the devil on both Infections and nothing once it is felled.
- The harnesses of the sound, the camera's pan, the field and the dungeon against the discs'
  code pass as before.

**Still unknown:** whether half a second is the right time for a mod's music to come and go in where the game has none, and whether its battle music should go on from where it was in place of beginning again: to be heard by players.
