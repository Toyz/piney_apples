---
number: 652
title: Rewind: a ring of keyed states every fourth frame, older ones as differences; held, the game runs back; let go, a load
date: 2026-12-10
area: engine, save, test, ui
files: crates/piney-game/src/rewind.rs, crates/piney-game/src/rewind/tests.rs, crates/piney-data/src/keyed.rs, crates/piney-data/src/keyed/tests.rs, crates/piney-game/src/lib.rs, crates/piney-game/src/states.rs, crates/piney-game/src/states/tests.rs, crates/piney-game/src/session.rs, crates/piney-game/src/settings/table.rs, crates/piney-game/src/console.rs, crates/piney-launcher/src/app/settings_page.rs, docs/port/rewind.md, docs/port/save-states.md, docs/port/controls.md, docs/port/launcher.md, README.md
resolves: 651.2
started: 2026-12-10T17:24:11-07:00
took: 2h 54m
---

# 652. Rewind: a ring of keyed states every fourth frame, older ones as differences; held, the game runs back; let go, a load

Not the game's: rewind. Hold R (or L3 and L2 on the pad) and the game
runs back through the last minute of play, `<< 2x` in the corner; let go
and it plays on from the picture shown, as a load of that state would.
It is built on [[649]]'s `states::Snapshot` and [[650]]'s keyed bodies.
`docs/port/rewind.md` is the reference; this entry has the measurements
and the choices they made.

## Measured first

`rewind::tests::a_ring_costs` (ignored, one moment a process) took
states in seven moments (Mac Anu, area 14's field, event 3's lessons,
event 4's dungeon, the desktop, OPENING and event 11's stream) every 1,
2, 4 and 8 frames and measured the in-memory state, its keyed body, zstd
of the body alone and of each body against its neighbour, and the time
of each step. On a Ryzen 9 9950X3D:

- A state in memory is 1.3 MiB (desktop) to 9.3 MiB (event 3 with sound);
  the keyed body is about the same, 2 MiB of it the SPU's RAM wherever
  there is sound.
- Taking, writing and squeezing one costs 0.5 to 8.3 ms of the game's
  thread.
- A body against the next, four frames on, is 23 to 97 KiB with zstd
  level 1 (a movie's 349 KiB: the picture changes). That is about a
  hundredth of the body.
- zstd level 1's own table (2^13) finds almost no matches against a
  prefix of several MiB; a table of 2^20 finds them at the same speed.
  Long-distance matching gained nothing. XOR against the neighbour does
  not work: postcard bodies are variable-length, so one length change
  shifts the rest.

So:

- **Every fourth frame.** A fourth of the per-state cost (under 2.1 ms
  a frame on average in the dungeon), and going back at twice the speed
  still shows a new picture every other frame. Every frame would cost up
  to half a frame and make the ring four times longer for the same
  seconds.
- **Reverse differences.** The newest state is held whole, each older one
  as its zstd difference from the next (`squeeze`, the newer body as the
  prefix). Taking a state touches only the newest two; going back undoes
  one difference a state.
- **A budget and a reach.** The oldest go while the ring holds more than
  `rewind_memory` (256 MB) or reaches further back than `rewind_seconds`
  (60). Measured a minute: the desktop 0.6 MiB, the field 13.6, the
  stream 14.6, Mac Anu 15.7, event 3 24.0, its battle 24.4, the dungeon
  29.1, OPENING 248. The default keeps the default minute everywhere.
- **Stored pictures, not re-runs.** Each state is written picture first;
  holding the rewind shows each kept state's own picture (`Ring::picture`
  reads only that). Every picture shown is a real state, so letting go
  lands exactly where shown, and the landing is a restore, so it is the
  load's play by construction. Re-running from an older state to fill
  frames between was left: the window's sound cannot run unheard
  part-way, and the pictures do not need it.
- **A pool for the disc data.** Landing from a plain keyed body rebuilt
  every disc value the state names: 21 to 392 ms. `keyed::write_pooled`
  writes them as slots of a `Pool` that keeps the values themselves
  (`Wire::Pool`, never in a file); `read_pooled` gives back the same
  `Rc`s. Landing now takes 3.5 to 11.5 ms (75 to 106 ms in a movie or a
  stream cutscene, whose sound and movie place are their own keys,
  rebuilt). `Pool::keep_from` lets a value go once no kept state names it.
- **Sound: silent.** While held, `Audio::hold` stands the engine still
  and plays nothing. A state holds the engine, not the samples heard;
  reversed sound would need a second ring of the output and would not be
  the game's. Letting go puts the engine back as the state had it, so
  the next frame sounds as a load does, and then lets the hold go.

## The controls and the settings

R is free in the keyboard table (Backspace, the usual rewind key, is
Select). The pad has no free button but L3 and R3, already fast-forward's
and the save states'; L2 held with the save state button is free, since
that button lets the whole pad go and its own actions are R1, L1, Left
and Right. Five live rows follow the state rows on Controls: `rewind`
(on), `rewind_seconds` (15 s to 10 min), `rewind_memory` (64 MB to 2 GB),
`rewind_key` (R) and `rewind_button` (None, L2, R2). The rewind is read
in `tick` before the state button lets the pad go; held, the frame runs
`rewind_frame` instead of the game, so the game and the pad log see no
pad. It waits under the console, the quit prompt and a replay still
playing. A state load, `story N` and a boot clear the ring. The mark is
fast-forward's box (`fast::band`) with `<< 2x`, then `4x` after three
seconds held and `8x` after six. `memory` (the console) says what the
ring keeps. The save state key's help no longer says states last until
the game closes ([[650]] made them files).

## Replays

Letting go is the console's `rewind_to F`, so the pad log keeps it
between the frames it fell between, like `state_load`. The ring is keyed
by frame number (states after frames divisible by 4), so a `--replay`
keeps the same states at the same frames and lands on the same one. A
headless `--replay` keeps a ring only when the log has a `rewind_to`
line (`states::Headless` now counts its frames, `stepped`, and lends a
`Live`).

Real run, lavapipe: `piney-game --mode story:3 --replay LOG --shot S.png
--frames 900 --every 10 --fast 4`, the log walking 600 frames, then
`console rewind_to 300`, then frames 301 to 600's pads again. Its 30
pictures after the rewind are frames 310 to 600's byte for byte, and its
60 before are a plain 600-frame replay's (60 different pictures). With
`rewind_to 296`, all 30 differ. The run needs `PINEY_HOME` set to an
empty folder (or the home build's older tables are read, which panics in
the battle table) and EGL's vendors hidden
(`__EGL_VENDOR_LIBRARY_FILENAMES`), or wgpu takes the GL adapter as the
high-performance one and fails on it.

## Tests

`rewind::tests`, each from the mode's first frame with the sound, every
frame's events through `handle()`, the rewind on as the window has it:
N frames to a frame F a state is kept after, the state there kept aside,
M frames on, the rewind held back to F (each picture read, the samples
silent every frame held), let go, and the M frames again. They must be
the frames, events, save and samples that followed F the first time and
those of the kept state loaded, and the state at F with one field
changed must part from them:

| test | moment | changed | back | held | let go |
| --- | --- | --- | --- | --- | --- |
| `a_town_rewinds` | Mac Anu | `rand()` | 500 to 200 | 120 frames | 6.8 ms |
| `a_field_rewinds` | area 14's field | Kite a step | 600 to 300 | 120 | 8.7 ms |
| `a_dungeon_rewinds` | event 4's dungeon | Kite a step | 600 to 300 | 120 | 10.8 ms |
| `an_event_rewinds` | event 3's lessons | Kite a step | 600 to 300 | 120 | 11.6 ms |
| `a_desktop_rewinds` | event 10's mail | `ccSys.count` | 1200 to 900 | 150 | 3.6 ms |
| `a_cutscene_rewinds` | event 11's stream | its sound a sample on | 600 to 300 | 120 | 75.7 ms |
| `a_movie_rewinds` | OPENING | a picture on | 700 to 400 | 150 | 105.9 ms |
| `session::tests::a_battle_rewinds` | event 3's goblins, fighting | `rand()` | 6160 to 5920 | 105 | 12.3 ms |

The battle is reached by the story player stepping a `Session` (its
helpers drop the events); every frame's pad is kept, and the pads are
played again from power-on in a run with the sound, so every frame's
events reach `handle()`. For that, `east_portal_pad` (the walk's pad for
a frame) and `first_log_in` came out of the walk and the story helpers.

`keeping_states_changes_nothing`: 900 frames of event 3 and of Mac Anu
with the sound, the rewind on (225 states) and off, the same frames,
events, save and samples. `the_ring_keeps_to_its_budget`: 10800 frames
in event 4's dungeon at 16 MiB and 30 s; the bytes held never pass 16
MiB (16.0 at most), the span never passes 30 s (896 frames at rate 2),
and the oldest kept state, undone through all 224 differences, plays the
next 600 frames as the run did. `the_controls_are_the_ports`: the key,
L3 and L2 together, neither alone, nothing while off, and the speeds.
The launcher's `fast_forward_by_the_pad` and the console's
`tab_completes_the_commands` know the new rows and `rewind_to`.
`the_mark_is_drawn` builds the mark at 960x720 and 1920x1440 with the
disc's font: a band with its box at the right.
`keyed::tests::a_key_met_again_is_kept_once` builds one key's value five
times, as five floor loads do, and writes each into the pool as its own
state. The pool holds one value, the four older copies are dropped, and
every one of the five states reads back the newest.

In a window too: the game on lavapipe in a nested `kwin_wayland
--virtual --xwayland`, R held by xdotool. The pictures go back while it
is held and letting go logs `Rewound to frame F`. The mark was captured
with ImageMagick's `import -window` on the nested Xwayland (an
XGetImage of the game's window: nothing opens, the focus stays). In that
session a key held once by xdotool is let go after about a second, with
or without a capture: the game logged the landing a second after the
press, the key still down. That is the harness's path, not the game's.
Xwayland 24.1 sends XTEST's keys through libei to KWin (its log:
`[xwayland ei]`), and KWin hands them back as a Wayland keyboard's; a
real keyboard does not go that way. Pressed again every tenth of a
second the key stays held, and the frames taken 0.6 to 2 s in show the
mark:

![The rewind held in a window: `<< 2x` at the top right](0652-rewind-a-ring-of-keyed-states-every-fourth-frame-older-ones/rewind-mark.png)

## What the process pays

`ring_memory` (ignored) plays ten minutes (36000 frames) with the sound
and the defaults (256 MB, a minute), one process with the rewind on and
one with it off, and reads the resident memory (`/proc/self/statm`)
every 6000 frames. The first build grew 1032 MiB in event 4's dungeon
against 39 off, the ring holding 23. Three things were found and cut:

- **Each difference kept the room of a whole state** (`compress_bound`).
  Cut to its length: 347 to 371 MiB.
- **The pool kept every load's copy of the disc data.** It kept values
  by address, and each floor load builds new ones. The walker re-enters
  the floor five times a minute, so after 6000 frames the pool held 1107
  values: 867 effect scene files, 145 hit-poly sets and five copies of
  the floor's Field, Scene and Rooms. A state from before a reload named
  that load's copy, so it stayed. Now a value met under a key the pool
  holds (its kind and its key's bytes) takes that key's slot, and the
  older states read the newest copy, built from the same key. Two values
  with one key in one state still stay two. The pool holds 79 to 118
  values; the dungeon's growth fell to 110 MiB.
- **Each take copied the whole game** (`Session::snapshot`, the picture
  and the sound) and wrote a fresh body, then a fresh zstd output the
  size of a body. The ring now writes the running game through a
  borrowed view (`SessionView`, `states::View`), with only the sound's
  engine copied under its lock. It writes into a body buffer it keeps
  (the head before last) and makes each difference in a kept room,
  copied out at its length. It takes no snapshot.

After all three:

| ten minutes | off | on | on - off | ring's bytes (most) |
| --- | --- | --- | --- | --- |
| event 4's dungeon | 38 MiB | 108 MiB | 70 MiB | 22.6 MiB |
| Mac Anu | 17 | 66 | 49 | 23.9 (1.7 after a minute) |
| from event 3's first battle on | 0 | 48 | 48 | 27.5 |

The battle row starts at the first frame of the fight
(`session::tests::battle_ring_memory`, the walker's pads after it).

What is over the ring's bytes, 25 to 50 MiB:

- Two buffers of a body's size kept for reuse, the spare body and the
  difference's room (a body is 1.3 to 9.3 MiB), and zstd's context made
  for each difference (a 2^20 table).
- The pool's values that the game has let go while a kept state still
  names them.
- The allocator's keep. The ring's most is not given back when it
  shrinks: Mac Anu's minute fell from 23.9 MiB to 1.7, and the process
  did not. With glibc's mmap threshold fixed at 128 KiB
  (`GLIBC_TUNABLES=glibc.malloc.mmap_threshold=131072`, no code), on -
  off is 54 MiB in the dungeon (61 against 7) and 33 in Mac Anu (42
  against 9). The dungeon's ten minutes then take 320 s, not 266. That
  16 MiB is not worth an allocator crate or a `malloc_trim` (which
  piney-game, forbidding unsafe code, cannot call), so none was added.

So with the rewind on, the process grows by the ring's budget at most,
plus 25 to 50 MiB. The budget is the ring's bytes: the newest state
whole and every difference. The setting's help and `rewind.md` say so.

## Checks

Clippy at zero (workspace, all targets, and the desktop's, demo's and
field UI's trace features), fmt, `cargo deny check` clean (zstd was in
the graph already, through piney-data). The workspace suite: 1392
passed, 0 failed, 166 ignored with `work/`; 1392 passed, 0 failed with
it hidden (the disc tests return early). The targeted harness on all
four volumes (lavapipe, `eemu_rs.so` built in the worktree):
test_demo_rs, test_fobj_rs, test_sound_rs, test_sound3d_rs and
test_sound_rt, 20 runs, all OK.

The launcher's Controls page in a nested `kwin_wayland --virtual
--xwayland` under `dbus-run-session` (env -i, its own runtime folder and
home; xdotool to its Xwayland only, which closes [[651]]'s carried
item): fast-forward's key and button, the five save state rows and the
five rewind rows, then Keyboard. They use the page's own switch, stepper,
key box with Clear and segmented choice, with the same spacing and type
as every other section.

![The launcher's Controls page: the save state and rewind rows](0652-rewind-a-ring-of-keyed-states-every-fourth-frame-older-ones/controls-rewind.png)

**Still unknown:**

- pictures shown while held across a mode change (a stream started or ended) are drawn with the current mode's overlay archive and may miss textures until let go; not tested
