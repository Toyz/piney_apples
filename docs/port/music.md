---
title: Music and sounds a mod plays
status: solid
volumes: all
covers: piney_rules::sound (Tune, Sound, Source, Origin, Cry), the actions PlayMusic, PlaySound and StopSound, Book::tune, Book::lasting, piney_mods::sounds, piney_sound::brought (Brought, Order), AreaMode::rules_sounds, World::whereabouts, mods/white-devil
worklog: 818, 821
---

# Music and sounds a mod plays

Not the game's. A [mod](mods.md) can have music of its own in a place and in its battles,
and play a recording whenever it wants to: a bell as someone gains a level, a waterfall one hears
from afar, a voice.

```lua
function arrived(e)
    if e.at.what == "Floor" then
        play_music({ place = "cave", battle = "drums" })
    end
end

function level_gained(e)
    play_sound("bell")
end
```

The recordings lie in the mod's `sounds` folder, `cave.ogg`, `drums.flac` and `bell.wav`,
and go by those names without the ending; capitals do not matter, nor in which folder inside
`sounds` they are. Two mods' of one name are one, the later mod's, so call yours something
only you would. What a recording may be is in
[sounds.md](sounds.md#what-a-recording-may-be), which is also about the other use of that
folder: recordings in the place of the game's own.

[mods/white-devil](../../mods/white-devil) is a whole one: what waits in its snow is heard
before it is seen.

## Music

| call | what plays |
| --- | --- |
| `play_music({ place = "cave", battle = "drums" })` | the one in the place, the other in its battles |
| `play_music({ battle = "drums" })` | the game's own, until there is a fight |
| `play_music("cave")` | this one, battles or not, all through |
| `play_music({})` | the game's own again |

It can be called at any hook, and holds until the place is left, the rule is switched off or
a rule calls it again. A dungeon's floor is one place with all its rooms, and the next floor
is another; a piece asked for on both goes on over the stairs. At `music_chosen`, before the place's music is loaded, it is
there from the first note; at `arrived` a moment of the game's may be heard first.

The music goes round for good: from its end to its start, or where `LOOPSTART` and
`LOOPLENGTH` in its tags [say](sounds.md#what-a-recording-may-be). It comes and goes as the
game's does, which it takes the volume of: out as a battle begins, back after it from where
it was, silent on a Grunty, out as the place is left. The battle's begins at its start each
time. A place that has only its wind has the mod's music too. The wind, the rain and the
like, for which the player has a volume of its own, go on.

To have a boss's own, call `play_music({ battle = "boss" })` as it is met. To play another
place's music of the game's there is `music` ([mods.md](mods.md)).

## Sounds

`play_sound("bell")` plays it once, as loud as it is, over whatever else is heard. With a
table there is more to say:

```lua
play_sound({ sound = "waterfall", at = { x = 1200, y = -300 }, reach = 4000, loops = true })
play_sound({ sound = "growl", at = "devil", volume = 60 })
play_sound(12)
```

| field | what |
| --- | --- |
| `sound` | the name of a recording, or the number of one of the game's sound effects |
| `volume` | in a hundred of what it is, 100 without it, 200 at the most. The game's effects have their own |
| `at` | where it comes from: `{ x, y }`, with a `z` if one likes, or the `who` of a [person, a spot](people.md) or a [foe](foes.md) of the rule's, whom it goes along with. It is louder the nearer the one under the pad is, and on the side of the screen it is on. Without it, it is everywhere |
| `reach` | how far from there it can be heard, 3,000 without it. Kite is 160 high and some 1,000 from the camera |
| `voice` | it is spoken: as loud as the player has the voices, not the effects. Without an `at` it is the voice of who speaks in the window, one at a time, and ends as the window goes on ([voices.md](voices.md#from-a-script)). Not for one that goes on and on, nor for the game's effects |
| `loops` | again and again: until `stop_sound`, the place is left or the rule is switched off; one with an `at`, until the room is left. Called for one that plays, it changes what is said of it and does not begin again |

`stop_sound("waterfall")` ends every one of that name, within a moment.

Of those that play once, 24 are heard at a time, and the oldest makes way. The ones that go
on and the ones asked for in a frame are 32 at most, all mods' together. They are as loud as
the player has the sound effects, and nothing is heard of them where **Settings**, **Sounds
of mods** is off. A name no mod has is told of in the log, once. On the desktop, and in the
top page of the board, there is no place for a sound to come from: what has an `at` is not heard
there, and what goes on begins on the next arrival in The World.

A save state has the music and the sounds that go on, each where it was.

## In the port

The rules' [book](rules.md) holds the tune and the sounds that go on, as it holds the
[air](air.md); `AreaMode::rules_sounds` tells the sound what is not as it was
(`Event::Brought`, against `Carry::sounds_told`), with how loud each is on both sides:
`calcPan`'s direction from the active camera, the distance from the player. Behind a door of
the same floor both stay in the book (`Book::next_room`), else they go with the place
(`Book::nowhere`). Loading a place's music ends all that was told. `piney_sound::brought` plays them. Each tick
of SNDBASE it looks at the driver: which of the first two sequencers plays, at what port
volume, whether the second is the battles' (`Pick::battle_bank`), whether the place has
music at all (its play type). A part of the mod's music that stands for a sequencer is as
loud as its port and that port is played at 0; for a place without, it comes and goes by
itself within half a second. The game's own sequences go on unheard, as they do under a
[recording that replaces them](sounds.md#how-it-works).

`crates/piney-sound-classic/tests/brought.rs` holds the sound of it, sample by sample, and
`session/tests/own_sounds.rs` the rules' side on four discs.
