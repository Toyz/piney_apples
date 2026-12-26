---
title: Save states, the whole running game kept and put back
status: partial
volumes: all
covers: piney_game::states (Snapshot, Picture, Live, Controls, Config, Slots, Headless, notice), piney_game::states::file (the state file, Here, Refusal, identity), piney_data::keyed (Keyed, KeyedSync, Shared, Static, OfVolume, OwnKey, Wired, Unwritten, write and read), piney_data::pcm (Pcm, Piece, Blocks), piney_game::movie (Playing, At), piney_mpeg::Movie::seek and Decoder::skip_to, piney_stream::subtitle::Table, piney_render::Colours, Session::view and restore (SessionState, SessionView), piney_sound::Audio::snapshot and restore (AudioState), piney_game::catch_up::CatchUp (the last picture), the state_* settings rows and console lines, --states
worklog: 649, 650, 651, 654
---

# Save states, the whole running game kept and put back

Not the game's: `crates/piney-game/src/extra/states.rs`. A save state is the
whole running game between two frames. Loading one makes the next frame
the one that followed it, so play goes on frame for frame as it would
have. Taking one changes nothing the game can see; play with no state
taken is the same game, frame for frame. The rewind keeps a ring of
them as play goes on and runs back through it:
[rewind.md](rewind.md).

## Using them

| | keyboard | gamepad (by default) |
| --- | --- | --- |
| save a state into the slot chosen | F5 | L3 held, R1 |
| load the slot chosen | F8 | L3 held, L1 |
| the slot before / after (0 to 9) | F6 / F7 | L3 held, Left / Right |

Every key and button can be changed, and the hold button can be none, the
four buttons then acting alone ([controls.md](controls.md#save-state-controls)).

A line in the window's top left says what happened (`State 3 saved`,
`State 3 loaded`, `State 3 is empty`, `State slot 4 (empty)`,
`State 3 not loaded: it is Mutation's`) for two seconds. While the
hold button is held the game sees no pad at all (its sticks centred, no
button), and the hold button itself never reaches the
game, as fast-forward's never does (the game never reads L3 or R3). The
nine rows are on the launcher's **Settings**, **Controls**, after
fast-forward's: `save_state_key`, `load_state_key`,
`state_slot_previous_key`, `state_slot_next_key` (Kind::Key rows, so a
key put on one swaps with whatever had it), `state_button` (the hold
button, L3) and `save_state_button`, `load_state_button`,
`state_slot_previous_button`, `state_slot_next_button` (R1, L1, Left,
Right): Kind::Button rows, any of the pad's buttons or none, a button put
on one swapping with whichever of the port's pad rows had it. With no
hold button the four act alone, each taken from the game's pad; one
still on its default is none then, so clearing the hold button alone
takes nothing from the game. They are live: the console's
`state_button none` makes the buttons act alone, `save_state_button r3`
sets one. F2 to F10 and F12 can now be bound to any key row; F1 (the
console) and F11 (fullscreen) stay the window's.

The console has `state_save [N]`, `state_load [N]` and `state_slot [N]`
(the slot chosen without N). The keys and the button go through the same
lines, so a pad log keeps every save and load as a `console state_save 3`
line between the frames it fell between, and `--replay` does them again
at the same frame: a replayed run with states in it is the same run. A
headless `--replay` does them too (`states::Headless`, no sound or
motors), which is how a real run is checked (below).

**Each volume has ten slots, and each is a file.** A save writes
`states/<volume>/slot<N>.state` under the port's folder (`home::Places`,
`infection/` to `quarantine/`) and keeps the state in memory for the run
as well, so loading it again this run reads nothing. A slot this run has
not saved is read from its file, so the states of the last time you
played are there. Booting another disc from the launcher takes that
volume's slots. Slots per memory-card save were weighed and left: a
state holds the whole game, the card included, so it does not belong to
one card slot, and the same ten keys reach every state of a volume.

A state is kept for the run only, the line saying
`State 3 saved until the game closes: why`, when there is no port folder
(no home, or a headless run without `--states`) or its file cannot be
written. The slot's file then keeps what it held before. A state taken
while a movie or a cutscene plays, its sound included, is written like
any other (below).

**A load refuses** a file that is not a state, a state of another format,
one written by another version of the port (`piney 0.1.11+abc1234 made
it; a state loads only in the version that made it`), another volume's,
one made with another build of the discs' data, and a damaged one (cut
short, or a byte changed anywhere: the header carries a BLAKE3 hash of
itself and the body). The reason is the line; nothing of the running
game changes. `piney-game --states DIR` puts a headless run's slots in
DIR, so a `--replay` with state lines can save in one run and load in
another.

## What a state holds

`states::Snapshot`:

- **The session** (`SessionState`, from `Session::view`): the stage
  (the title's demo, the desktop, the top page, the World's mode with
  its scene, event task, field UI and battle), the carry (the save, the
  executable's statics, gcmn's, the party's stored conditions), the
  loading screen, the pause menu and its fade, the frame counter
  `ccSys.count`, and the last frame shown (the desktop's loading picture).
  `Session::view` and `restore` name every field of `Session`, so a
  field added later does not compile until it is put on one side. The
  view (`SessionView`) borrows the session and is what both a state file
  and the rewind write; `SessionView::owned` is the copy a save takes.
- **The pad** as `ccPad` last read it (its pushes and repeats count
  against it), **the motors' queue** (`Actuator`), the window's frame
  count (the pad log's numbering) and `SetDisplayOffset`'s place.
- **The picture last drawn** (`CatchUp::latest`): drawn into the GS again
  on a load, so a first frame that samples the one before it
  (`Frame::reads_previous`: the streams' feedback, the blurs) reads the
  picture the state was taken on.
- **The sound engine** (`AudioState`, from `Audio::snapshot`): the SPU
  (its 2 MB of RAM, voices, reverb), the synth, the three sequencers, the
  driver, the stream or voice being fed, the tick clock, at the sample it
  had reached; and the boss's kept loop.

Everything is held by `Clone`: every type the session reaches derives it.
Disc data is never copied: scene files, bodies, banks, tables and the
archive are shared `Rc`s and `Arc`s, so a state shares them with the
running game. The trait objects a scene holds became enums where their
set is closed (`area::map::Area`, `world::cast::Lineup`,
`piney_demo::seam::Menu`) and clone through a boxed copy where it is
open (`FieldFx`, `MemoryCard`).

**Left out, on purpose**: the port's own parts, which stay the running
game's: the disc and archive, the card's folder, `--dvd`, the codex and
the listeners (the journal), the HUD size and the picture's shape
([widescreen.md](widescreen.md)), `settings.toml`'s place, the
pause menu's font; the sound's output side (its hold, the launcher's
screen sounds, the pace). The port has no `_ccMalloc` heap: the game's
heap history is not modelled anywhere (worklog 648), so there is nothing
of it to keep. No game state lives in a static or thread-local: the ones
left are diagnostics (`take_unported`, the trace logs), the frame's
event buffer for listeners (empty between frames), the run's `--voice`
choice and interned names.

A state of another volume is refused with nothing changed (the session's
and the sound's volume are checked before anything is put back).

## The file

`states::file`: `PINEYSTA`, the format (`FORMAT`, 1) as a u32
little-endian, the header's length as a u32, the header, then the body.
Both are postcard (serde); the header is `file::Header`:

| field | what |
| --- | --- |
| `port` | the port's version and commit, `piney 0.1.11+abc1234` |
| `volume` | the volume the state is of |
| `build` | the build identity (below), 32 bytes |
| `frame` | the window's frame count when it was taken |
| `written` | when, seconds since 1970 |
| `check` | BLAKE3 of the header (with `check` zeroed) and the body |

The build identity is a BLAKE3 hash of the disc data the port reads: the
disc's label and its manifest's entries (each file's path and hash) for
a built `PINEY/` volume; for a disc image, the label, the image's length
and every file of the port data made beside it (`image_data/`). It is
worked out once per run. A load checks, in order: the
magic, the format, the header, the port, the volume, the build, the
check, then reads the body; each fails with its `file::Refusal` and the
running game is not touched until the body has been read whole. There is
no thumbnail: the slot line says only the slot, and the picture the
state holds is the game's draw list, not pixels, so one would cost a
draw at save.

**Disc data is never written.** The body is the `Snapshot` through
`piney_data::keyed`, where every piece of disc data the state reaches
is written as the key it is built again from, against the running
game's archive and the state's volume:

- `Keyed<T>` (`KeyedSync` for an `Arc`): a value with a `Disc` key (a
  file of the archive by its name and place, a scene's file, a body, a
  bank, a room, a palette by its file and CLUT, a desktop table by its
  volume). Two holders of one `Rc` share it again after a load.
- `Shared` (`SharedSync`): a value of the game's own that several parts
  hold (a character's body, a boss's images), written once, its parts
  keyed in turn; a body changed for one character (texture swaps) is
  written with the change, its scene file as a key.
- `Static` (`keyed::fixed`): a `&'static` table row, written as its place
  among its kind's rows (the generated tables' rows, the fog rows, the
  town, field, dungeon and boss defs).
- `OfVolume` (`keyed::of_volume`): a value built from the volume alone
  (the desktop's and the town's strings, the spell table), written as
  nothing.
- `OwnKey` (`keyed::by_key`): disc data one holder keeps by value that
  knows its key, decoded again on a load:
  - **the samples queued** for the sound-data input
    (`piney_data::pcm::Pcm`): written as the pieces they were decoded
    from, in order: a PSS movie's sound by its path
    (`Piece::Movie("PSS/OPENING.PSS")`), a stream file's Pcm blocks as
    runs (`Piece::Stream`: the file's key and each run's first byte,
    words a block and blocks; runs that follow on in one file are one).
    The place the sound has reached in them is the engine's own and is
    written as it is. A scene's blocks are runs from the time they are
    read (`Scene::pcm`, `Scene::preroll`), so play and a load decode
    the same bytes the same way.
  - **a movie playing** (`movie::Playing`, `movie::At`): its disc path,
    the pictures taken from its decoder and the frames the last has been
    up. A load opens the movie again and seeks to the picture
    (`piney_mpeg::Movie::seek`, below); the picture last drawn, when it
    is the movie's, is written as that (`states::Picture::Movie`), not
    as its pixels.
  - **a stream's subtitle table** (`piney_stream::subtitle::Table`):
    the stream's number and Parody Mode, read again from the volume's
    tables.
- `Unwritten`: a harness's stand-in that cannot be keyed (the field UI's
  fixed numbers, a closure the checks give it). No part of the game is
  one; a state holding one is kept for the run only.

**The movie's seek.** `Decoder::skip_to(k)` leaves the decoder as
returning `k` pictures would: it counts the pictures to the place
without decoding them (the counters, the sequence headers and the
picture-level quantiser matrices only), then goes back to the I-picture
before the last one before the place and decodes from there the
reference pictures (I and P) alone, so both references are the ones
the whole decode made; the B-pictures there are shown before the place
and only counted. `Movie::seek(n)` puts a movie just opened where its
next picture is picture `n` and leaves it as `n + 1` pictures would.
OPENING's 2771 pictures take 5.9 s to decode; a load anywhere in it
takes 44-63 ms (the open, 40 ms of it, reads and demuxes the whole
file), against 0.45 s at picture 200 and 5.8 s at its last when the
pictures were decoded on (dev profile, the Ryzen 9 9950X3D).
`a_seek_is_the_decode_to_the_place` (piney-mpeg) seeks every 19th
picture and the last six of the four PSS files on Infection's disc and
compares the next picture and the whole movie (the decoder with its
reference pictures and counters, the pictures ahead) with a decode
from the start: 200 seeks, all the same, 7-18 ms each; with the first
I-picture's showing not counted, or the decode begun at the last
I-picture, it fails.

What the game itself keeps by value stays by value, as the original
keeps it in its own memory: the save (which starts as copies of
charTbl's rows), the message window's lines, the particle rows the
effects copy.

## Cost

Measured by `states::tests::a_state_costs` (the dev profile, which is
optimised; one moment a process, `PINEY_STATE_MOMENT=N`; the size is the
resident memory ten more states take, so it is approximate):

| moment | take | load | size |
| --- | --- | --- | --- |
| Mac Anu, no sound | 2.0 ms | 2.5 ms | 5.5 MiB |
| event 3 in the field, with the sound | 2.1 ms | 3.7 ms | 9.3 MiB |
| event 4's dungeon room, with the sound | 1.4 ms | 1.8 ms | 6.7 MiB |
| the desktop, with the sound | 0.5 ms | 0.4 ms | 1.3 MiB |

The SPU's RAM is 2 MiB of it wherever there is sound; the rest is the
scene's own state (characters, the field's objects, the battle, the
picture's draw list).

Taking one copies the state; loading one copies the slot's (the slot is
kept for another load) and puts it in. Both fit inside a frame's 16 ms.
The rewind keeps one every fourth frame instead, written by keys and
each held as its difference from the next: 23 to 97 KiB a state, 1 to 30
MiB a minute of play ([rewind.md](rewind.md), worklog 652).

On disk (`states::tests`, the round trips with `--nocapture`, the same
profile and machine, a Ryzen 9 9950X3D):

| moment | file | write | read and built again |
| --- | --- | --- | --- |
| Mac Anu | 788 KiB | 1.6 ms | 100 ms |
| field:14 | 1520 KiB | 3.2 ms | 176 ms |
| event 3 in the field, with the sound | 1792 KiB | 3.4 ms | 194 ms |
| event 4's dungeon room, with the sound | 1513 KiB | 2.1 ms | 376 ms |
| a battle at the east portal | 1510 KiB | 3.7 ms | 197 ms |
| the desktop, with the sound | 174 KiB | 0.5 ms | 10 ms |
| the title | 199 KiB | 0.4 ms | 3.2 ms |
| OPENING playing, with its sound | 165 KiB | 0.5 ms | 119 ms |
| event 11's stream in Mac Anu, with its sound | 2857 KiB | 6.3 ms | 237 ms |

A load from a file builds the state's disc data again from an archive
opened fresh (scene files inflated and parsed, a dungeon's rooms laid
out, the sound bank put back in the SPU's RAM), which is where its time
goes; the write is the postcard encoding and the file. A movie's load
opens the PSS again (its 73 MiB read and demuxed, its sound decoded for
the sound engine) and seeks; a stream's decodes the queued blocks from
its files. The files are
smaller than the states in memory: the SPU's 2 MiB of RAM is written as
the banks laid in it, and every scene file as its name. A load from the
run's own slot copies the kept state, as before.

## Tests

`states::tests` and `session::tests::a_battle_restores` (Infection; they
skip without the disc and its tables): a snapshot in a town (Mac Anu), a
field, a dungeon (event 4's first room), event 3's script playing in the
field, a battle on at the east portal, the desktop with event 10's mail
and the title. Each plays 240 to 300 frames on, restores, plays them
again with the same pads: the same frames (the draw list), the same
events, the same save. Each then restores the state with one part
changed (the game's `rand()` a draw on, Kite a step east, `ccSys.count`
a frame on, a save byte) and must see the frames part, so each test can
fail. `the_sound_restores` routes every frame's events through
`handle()` from the session's first frame, and compares each frame's
samples (hash) after a restore; with the SPU's master volume a step
down they part. `the_controls_are_the_ports` checks the defaults, the
hold button and the keys; `rebound_buttons_act` every pad part rebound
(Select held, Triangle, Square, Up, Down), the pad let go and the old
buttons the game's; `no_hold_button_acts_alone` the buttons the player
set acting alone and taken from the pad, the rest going through, and
the defaults then none; `old_settings_load_the_same` the files earlier
versions wrote (no lines, the old numbers, the old none);
`rebound_controls_replay` a run held and one alone, through the
controls as the window reads them, saving at frame 150 and loading at
400: the log has the two lines and none of the buttons, and replays as
the same frames.

`a_movie_restores` takes the title 400 frames into OPENING (the logos
played by a launcher, an empty card in) with its sound, and
`a_cutscene_sound_restores` event 11's start 300 frames in, its stream
playing in Mac Anu with its Pcm blocks queued; each runs 300 frames on
with every frame's events through `handle()`, and the frames, events and
samples after a restore and after a load from disk are the same. A
frame more or less on the movie's picture parts the frames; the sound
input a stereo sample on parts the samples. Each also checks what the
file holds: the movie's queued samples as `PSS/OPENING.PSS`, the
stream's as `Piece::Stream` runs (one, the runs following on), the
picture last drawn written as the movie's, and no 32-byte run of the
queued samples or the movie's picture in the body.

Every round trip above goes through a file: the state is written,
read back against the archive, and the restored game must match the
in-memory one frame for frame, sound included, and part from it with
the one field changed. `a_wrong_state_is_refused` writes a town state and
loads it as another volume, another build, another port version and
format 2, a file that is not a state, every cut of the header and every
997th of the body, and every byte flipped: each is refused with its
reason, none panics, and the running game is unchanged. With the check
made right again over 64 changed bodies, the 21 that still read are
states, not crashes. `a_state_holds_no_disc_bytes` writes states in the
town, a dungeon with sound, the desktop, the title, OPENING playing and
event 11's stream playing (both with sound) and looks for
every 32-byte window of each body in all 1165 of the disc's files
(1958 MiB, rolling hash): none is found outside the values kept by value
(above). It failed on the first keying (fog rows, palettes, the desktop
tables, the spell table), which is how those were found. Its stream
moment found the subtitle records of `evStrMsgTbl[num]` held by value
(17 runs of English lines, the executable's and the tables'
`stream.bin`), now `subtitle::Table`.

Real runs: `piney --mode story:3 --replay LOG --shot S.png --every 10
--fast 4` with a pad log that saves at frame 300, loads at frame 600
and walks the same pads again after the load; the pictures from frame
600 on are the pictures from frame 300 on, byte for byte
(`/mnt/data/claude/scratch/states/realrun`, worklog 649). Across two
processes (worklog 650): one run saves slot 3 at frame 300 with
`--states DIR` and quits; a second loads slot 3 before its first frame
and plays the same pads; its 59 pictures (`--every 10`) are byte for
byte the one-process run's from frame 310 on. The file was 1.8 MiB.

## Not done

- **A thumbnail** in the slot line.
