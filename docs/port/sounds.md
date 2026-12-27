---
title: Music and voices of your own
status: solid
volumes: all
covers: piney_sound::own (Recordings), piney_sound::recording (Recording, Turn), piney_sound::alone (Audio::alone), piney_sound::flac, piney_data::sound::sum, piney_game::extra::sounds (--export-music, --export-voices), the mod_sounds settings row, piney_mods::Mod::sounds
worklog: 786
---

# Music and voices of your own

Not the game's. A [mod](mods.md) can bring recordings that are played in place
of the game's own music, voice lines and streamed tracks: the soundtrack played
by a band, another dub, or something else altogether. The game's files are not
touched, and one mod serves every volume, in either
[sound quality](../engine/sound.md#modern-sound).

## A first one

1. Get the game's sounds as FLAC files, to begin from:

   ```
   piney-apples --start 1 -- --export-music my-music
   piney-apples --start 1 -- --export-voices my-voices
   ```

   write those of every part you have built and end;
   `piney-game --iso infection.iso --export-music my-music` does one disc's. A
   part's music takes half a minute and 850 MB, its voices a few seconds and
   370 MB. Files that are there already are left as they are, so one you have
   worked on is safe. `--voice jp` exports the Japanese voices, `--sound modern`
   the music as that plays it.
2. Make a folder in the mods folder (the launcher's **Rules** page, **Open mods
   folder**), `my-town`, with a `mod.toml`:

   ```toml
   api = 1
   name = "My town"
   version = "1.0"
   author = "you"
   ```

3. Make a folder `sounds` in it, and put your recording there under the name of
   the one it stands for: `town-0a.deb1279c.ogg` is Mac Anu's music.
4. Start the game again.

**Settings**, **Sounds of mods** switches all of them off and on, at once while
a game runs from its console (`mod_sounds off`).

A recording that stands for nothing of the game's can lie in the same folder under any
other name, for a script of the mod to play ([music.md](music.md)). And what the game has no
voice for at all, the townspeople's talk above all, can be given one: [voices.md](voices.md).

Give away your own work, not the game's: an exported file is Bandai's music, and
a new recording of a tune still has the tune's author.

## What a recording is called

The eight digits before the ending are what counts: `deb1279c.ogg` does as well
as `town-0a.deb1279c.ogg`. They are the CRC-32 of the game's sound as it is on
the disc, so a name is right in every part that has the sound. The files may lie
in folders of their own inside `sounds`. Where two mods have one for the same
sound, the later in the order of their folders' names wins.

The rest of an exported name says where the sound is from:

| name | what it is |
| --- | --- |
| `town-0a`, `field5-2b`, `dungeon-3a` | the first piece (`a`, `b` or `c`) of that row of the game's table for towns, a kind of field, dungeons; `event`, `stream`, `title`, `toppage` (the board) and `desktop` alike |
| `track-0` | a track of `BGM.BIN` |
| `EVVOL1_E/1-7` | in the voice file `EVVOL1_E`, event 1's message 7 |
| `INU_E/40-3` | a line of the field's: its group and its message |
| `SPC00_E/12` | a character's skill word, by its row |

A piece of music that is in the desktop's jukebox has its name there as its
title, and an event's line has its words, in the file's tags. A place may play two
of its pieces at once, or change from one to the other as a battle begins.

To learn what you are hearing, start the game with `PINEY_LOG=info,piney_sound=debug`
and any sounds in a mod: the log names each piece, line and track as it comes.

## What a recording may be

- **FLAC, Ogg Vorbis, MP3 or WAV**, of any rate, mono or stereo. FLAC and Ogg
  start and go round without a gap; an MP3 may have a little silence at its
  ends.
- **As loud as the exported file** to be as loud as the game's. It is played at
  the volume the game gives the music or the voice, fades and the settings'
  volumes included.
- **Any length.** A voice line that is longer than the game's plays to its end,
  unless you go on to the next message; the game itself waits only as long as
  its own line lasts.

**Where it goes round.** Nearly all of the music goes on for good, some of it
from a place after its start. An exported file is the piece once through and four
seconds of the next time, so what rings on as it turns is in it. Its tags say
where it turns: `LOOPSTART` and `LOOPLENGTH`, in samples of the file.

- A recording with those tags (or `LOOPSTART` and `LOOPEND`) turns there.
- One without them that is as long as the exported file, or as the piece alone,
  within half a second, turns where the game's does.
- Any other plays from its end on from its start.

Music that ends in the game, a jingle, plays once.

What stays the game's: the sound effects, the movies' sound and that of the cut
scenes that are streamed.

## How it works

The game's sequencer and its voices go on as they were, only unheard: a port
whose sequence has a recording is played at volume 0, and a line's samples are
dropped (`piney_sound::own`). So all the game asks of its sound, whether a line
still plays above all, has the same answer, and a save state is the same with a
mod or without. A recording is taken up where the game's sound is: when a save
state is loaded, when the setting is switched on, and when one piece takes over
from another in the middle, as in a battle.

A file is read by a thread of its own while it plays (`piney_sound::recording`),
the four last ones kept. One that cannot be read is named in the log, and the
game's own sound is heard.

`crates/piney-sound-classic/tests/own.rs` holds it: recordings that count their
samples come out sample for sample, the 48 voices stay those of a game without
them, and a piece taken out and put back is the game's to four decimals, past
both the places where it turns.
