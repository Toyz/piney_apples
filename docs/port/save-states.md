---
title: Save states, the whole running game kept and put back
status: partial
volumes: all
covers: piney_game::states (Snapshot, Live, Controls, Config, Slots, Headless, notice), Session::snapshot and restore (SessionState), piney_audio::Audio::snapshot and restore (AudioState), piney_game::catch_up::CatchUp (the last picture), the state_* settings rows and console lines
worklog: 649
---

# Save states, the whole running game kept and put back

Not the game's: `crates/piney-game/src/states.rs`. A save state is the
whole running game between two frames. Loading one makes the next frame
the one that followed it, so play goes on frame for frame as it would
have. Taking one changes nothing the game can see; play with no state
taken is the same game, frame for frame.

## Using them

| | keyboard | gamepad |
| --- | --- | --- |
| save a state into the slot chosen | F5 | L3 held, R1 |
| load the slot chosen | F8 | L3 held, L1 |
| the slot before / after (0 to 9) | F6 / F7 | L3 held, Left / Right |

A line in the window's top left says what happened (`State 3 saved`,
`State 3 loaded`, `State 3 is empty`, `State slot 4 (empty)`) for two
seconds. While the state button is held the game sees no pad at all
(its sticks centred, no button), and the button itself never reaches the
game, as fast-forward's never does (the game never reads L3 or R3). The
five rows are on the launcher's **Settings**, **Controls**, after
fast-forward's: `save_state_key`, `load_state_key`,
`state_slot_previous_key`, `state_slot_next_key` (Kind::Key rows, so a
key put on one swaps with whatever had it) and `state_button` (None, L3
or R3). They are live: the console's `state_button 0` turns the pad's
off. F2 to F10 and F12 can now be bound to any key row; F1 (the console)
and F11 (fullscreen) stay the window's.

The console has `state_save [N]`, `state_load [N]` and `state_slot [N]`
(the slot chosen without N). The keys and the button go through the same
lines, so a pad log keeps every save and load as a `console state_save 3`
line between the frames it fell between, and `--replay` does them again
at the same frame: a replayed run with states in it is the same run. A
headless `--replay` does them too (`states::Headless`, no sound or
motors), which is how a real run is checked (below).

**States last as long as the game runs.** They are kept in memory, ten
slots, and booting another disc from the launcher empties them. They are
not written to disk yet (see "Not done").

## What a state holds

`states::Snapshot`:

- **The session** (`SessionState`, from `Session::snapshot`): the stage
  (the title's demo, the desktop, the top page, the World's mode with
  its scene, event task, field UI and battle), the carry (the save, the
  executable's statics, gcmn's, the party's stored conditions), the
  loading screen, the pause menu and its fade, the frame counter
  `ccSys.count`, and the last frame shown (the desktop's loading picture).
  `Session::snapshot` and `restore` name every field of `Session`, so a
  field added later does not compile until it is put on one side.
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
the listeners (the journal), the HUD size, `settings.toml`'s place, the
pause menu's font; the sound's output side (its hold, the launcher's
screen sounds, the pace). The port has no `_ccMalloc` heap: the game's
heap history is not modelled anywhere (worklog 648), so there is nothing
of it to keep. No game state lives in a static or thread-local: the ones
left are diagnostics (`take_unported`, the trace logs), the frame's
event buffer for listeners (empty between frames), the run's `--voice`
choice and interned names.

A state of another volume is refused with nothing changed (the session's
and the sound's volume are checked before anything is put back).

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
A rewind ring of one every five seconds for ten minutes would be about
120 states, 0.7 to 1.1 GiB at these sizes: workable, and halved or
better if the ring shared what did not change between two states (the
SPU's RAM above all), which nothing does yet.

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
down they part. `the_controls_are_the_ports` checks the button and keys.

A real run: `piney --mode story:3 --replay LOG --shot S.png --every 10
--fast 4` with a pad log that saves at frame 300, loads at frame 600
and walks the same pads again after the load; the pictures from frame
600 on are the pictures from frame 300 on, byte for byte
(`/mnt/data/claude/scratch/states/realrun`, worklog 649).

## Not done

- **States on disk.** No file format yet: slots per volume and per card
  under the port's home, a header (format, volume, data build, frame,
  time, picture), refusal of another build's state. Disc data must not be
  written into one, so every shared `Rc` (about 25 kinds: scene files,
  bodies, bank, rooms, field data, battle data, ride and race tables,
  boss looks, shadow meshes, vertex edits, the event library, the
  announcements) needs a key it can be loaded again from, and a body
  copied and changed for a character (texture swaps) needs what changed
  it. The streams' and movies' file bytes the decoders hold are the same
  question.
- **Rewind** (a ring of states).
