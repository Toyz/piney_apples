---
title: Rewind, recent play run back
status: partial
volumes: all
covers: piney_game::rewind (Config, Ring, Back, Holding, speed, mark, EVERY), piney_data::keyed's Pool (write_pooled, read_pooled, Wire::Pool), piney_game::session::SessionView, piney_game::states::View, the rewind* settings rows, the console's rewind_to, states::Headless (stepped, live), the window's keep_rewind_state, rewind_frame, rewind_release and rewind_line
worklog: 652, 654
---

# Rewind, recent play run back

Not the game's: `crates/piney-game/src/extra/rewind.rs`. While play goes on,
the window keeps a state of the whole game every fourth frame in a ring.
Hold the rewind and the game runs backward through them; let go and it
plays on from the state shown. Letting go is a load of that state, so
play from there is the play a load of it would give, frame for frame,
sound included. Keeping the states changes nothing of play.
[save-states.md](save-states.md) has the states themselves.

## Using it

| | keyboard | gamepad (by default) |
| --- | --- | --- |
| rewind (held) | R | L3 held, L2 |

`<< 2x` shows in the window's top right while it is held, in
fast-forward's box (`fast::band`). It goes back at twice the game's
speed, four times after three seconds held, eight after six. It stops at
the oldest state kept and shows that one until let go. While it is held
the game is not run: it sees no pad and the pad log gets no frames. The
sound stands still and is silent (below). It waits while the console
(F1) or the quit prompt is open, and while a `--replay` is still playing
its pads.

The five rows are on the launcher's **Settings**, **Controls**, after the
save states' (all live, so the console changes them for the run):

| row | console | values | default |
| --- | --- | --- | --- |
| Rewind | `rewind` | on, off (off keeps nothing) | on |
| Rewind reaches back | `rewind_seconds` | 15 s to 10 min, or any number | 60 |
| Rewind memory | `rewind_memory` | 64 MB to 2 GB, or any number | 256 |
| Rewind key | `rewind_key` | a key, or none | `r` |
| Rewind button | `rewind_button` | any of the pad's buttons, or none (held with the state hold button; alone without one) | `l2` |

R is free: the game's keyboard table does not use it, and Backspace (a
common rewind key elsewhere) is Select here. A key put on the row swaps
with whatever had it, as the other key rows do. The pad needs two
buttons by default because the game uses every one but L3 and R3, and
those two are fast-forward's and the save states'. L2 with the hold
button held is free: the hold button lets the whole pad go, and its own
actions are R1, L1, Left and Right. The game never sees L2 then. The
button can be any of the pad's (a button put on the row swaps with
whichever of the port's pad rows had it). With no hold button it acts
alone and is taken from the game's pad while the rewind is on; left at
its default it is then none, so the game keeps L2
([controls.md](controls.md#save-state-controls)).

A state load, `story N` and a boot from the launcher clear the ring:
the rewind does not go back across them.

## What it keeps

After every frame whose number (the pad log's count) is a multiple of
4 (`rewind::EVERY`), `Ring::take` writes the state as
[the save state body](save-states.md#what-a-state-holds) is written, by
keys. It writes the running game through a borrowed view
(`states::Live::view`, `Session::view`), so no copy of the game is made;
only the sound's engine is copied, under its lock. There are two
differences from a file's body:

- **Disc data by its place in a pool** (`keyed::write_pooled`,
  `Wire::Pool`). The disc's values a state names (models, textures,
  tables, the movie's sound) are kept once in the ring's `Pool`, alive,
  and the state says which slot. Reading one back takes the value from
  the pool, not the disc. A value met again under a key the pool already
  holds (its kind and its key's bytes) takes that key's slot, so a floor
  loaded five times is kept once and the older states read the newest
  copy, built from the same key. Two values with one key in one state
  stay two, as a file's read keeps them. A slot is freed once no kept
  state names it (`Pool::keep_from`). A state file never has a pool
  slot, and reading a pooled body as a file fails.
- **The picture first** (`Writing`), so the rewind can show a state's
  picture without reading the rest of it (`Shown`).

The newest state is held whole. When the next comes, the older one is
kept only as its difference from the newer (`squeeze`, zstd with the
newer body as its prefix, level 1). To go back, each difference is
undone from the state after it (`unsqueeze`). The body is written into
a buffer the ring keeps (the head before last), and each difference is
made in a kept room and copied out at its length. The oldest go first
while the ring holds more than its budget or reaches further back than
its seconds.

### The measurements

Measured on a Ryzen 9 9950X3D, `rewind::tests::a_ring_costs` (ignored)
and the moment tests below with `--nocapture`:

| | |
| --- | --- |
| a state in memory (`Snapshot`) | 1.3 MiB (desktop) to 9.3 MiB (event 3 with sound) |
| its keyed body | about as large: the SPU's RAM is 2 MiB of any with sound |
| a state's difference from the next, 4 frames on | 23 to 97 KiB; a movie's 349 KiB |
| take, write and squeeze, on the game's thread | 0.5 to 8.3 ms a state |
| letting go (the state read, pooled) | 3.5 to 11.5 ms; 21 to 392 ms when the disc values are built again |
| letting go mid-movie or mid-cutscene | 75 to 106 ms (the movie seeked, the stream's samples built) |

A minute of play, kept (the differences over the time they span):

| moment | MiB a minute |
| --- | --- |
| the desktop | 0.6 |
| area 14's field | 13.6 |
| event 11's stream in Mac Anu | 14.6 |
| Mac Anu | 15.7 |
| event 3 in the field | 24.0 |
| event 3's battle | 24.4 |
| event 4's dungeon | 29.1 |
| OPENING playing | 248 |

So the default 256 MB keeps the default minute everywhere but in a
movie, where it keeps about a minute anyway.

**Why every fourth frame.** A state costs 0.5 to 8.3 ms of the game's
thread; every frame would take half a frame's 16.7 ms in a dungeon. A
fourth of that is under 2.1 ms a frame on average. Going back at twice
the speed shows a new picture every other frame, which looks smooth.
Every frame would also make the ring four times longer for the same
seconds, the differences barely smaller.

**Why differences, and how.** Whole bodies would fill 256 MB in about
40 states (10 s of play). The difference from the next state is about
100 times smaller. zstd at level 1 with its own table finds almost no
matches against a prefix of several MiB; a table of 2^20 (`HASH_LOG`)
finds them, at the same speed. Long-distance matching found nothing
more. A plain XOR of two bodies does not work: the keyed bodies are
variable-length (postcard), so one value's length change shifts
everything after it. Differences go backward (older against newer), so
the newest is whole and taking a state touches only the newest two.

**Why a pool.** Without one, a rewind's landing rebuilt every disc value
the state names from the disc: 21 to 392 ms, a visible stall. With the
pool, the same values come back (`Rc::ptr_eq`) in 3.5 to 11.5 ms. Movies
and stream cutscenes are not pooled: their sound (`Pcm`) and the
movie's place are rebuilt from their own key, as a file's are.

## What the memory setting covers, and what the process pays

**The budget** (`rewind_memory`) is the ring's own bytes: the newest
state whole and every difference. It is what `memory` (the console)
reports and what the oldest states are let go to keep under.

**The process pays more.** On top of the ring's bytes come:

- two buffers of a state's size kept for reuse (the spare body and the
  room a difference is made in; a body is 1.3 to 9.3 MiB), and zstd's
  context made for each difference;
- the disc values the game has let go while a kept state still names
  them (the pool: 79 to 118 values in the dungeon);
- what glibc keeps. When the ring shrinks, the memory it held is not
  given back.

Measured (`ring_memory`, ignored, and `session::tests::battle_ring_memory`;
ten minutes with the sound and the defaults, one process on and one off,
resident memory from `/proc/self/statm`):

| ten minutes | off | on | on - off | ring's bytes (most) |
| --- | --- | --- | --- | --- |
| event 4's dungeon | 38 MiB | 108 MiB | 70 MiB | 22.6 MiB |
| Mac Anu | 17 | 66 | 49 | 23.9 |
| from event 3's first battle on | 0 | 48 | 48 | 27.5 |

So with the rewind on, the process grows by at most the ring's most
(never more than the budget), plus 25 to 50 MiB. Mac Anu's ring fell to
1.7 MiB after its first minute; the process kept the 23.9. With glibc's
mmap threshold fixed (`GLIBC_TUNABLES=glibc.malloc.mmap_threshold=131072`)
on - off is 54 MiB in the dungeon and 33 in Mac Anu, but the dungeon's
ten minutes take 20% longer. No allocator change was made for that 16
MiB.

How it got there (worklog 652): the first build grew 1032 MiB in the
dungeon. Each difference kept the room of a whole state; the pool kept
every floor load's copy of the disc data (1107 values after 6000
frames, five copies of the floor); and each take copied the whole game.
Those three were cut.

## Going back and letting go

**What is shown** is each kept state's own picture, read from the ring
(`Ring::picture`). Every picture shown is a real state, so letting go
lands exactly where shown. Running the game forward from an older state
to fill in frames was weighed and left: the window's sound cannot run
again unheard part-way through a stretch, and a re-run costs frames the
picture does not need.

**Letting go** (`rewind_release`) does the console's `rewind_to F`, F
the frame of the state shown. `rewind_line` reads that state
(`Ring::land`, the body already undone by the walk back), cuts the ring
back to it (the states after it are let go; it becomes the newest), and
puts it back with `states::Live::restore`, as a load does. The next
frame is F + 1. Then the sound's hold is let go.

**The sound** is silent while the rewind is held (`Audio::hold`: the
engine stands still and nothing is played). A state holds the engine,
not the samples heard, so playing sound backward would need a second
ring of the output, and it would not be the game's sound. Letting go
puts the engine back as the state had it, so the next frame sounds as
a load of that state does.

**Replays.** The `rewind_to F` line goes into the pad log like
`state_save` and `state_load` do. `--replay` does it again at the same
frame. A headless `--replay` with any `rewind_to` line keeps the ring
too (same frames, the run's budget and seconds), so it lands on the
same state. A line whose frame the ring no longer keeps is refused and
the run goes on.

**Not done**: while held, the pictures are drawn with the current
mode's overlay archive, so across a mode change (a stream started or
ended) an older picture can miss textures until let go. The process's
cost over the budget (above) is not counted in it.

## Tests

With Infection's disc and tables (else they return early). Each moment
plays from the mode's first frame with the sound, every frame's events
through `handle()`, the rewind on: about N frames to a frame F a state
is kept after, the state there kept aside, M frames on, then the rewind
held back to F (each picture read, the sound silent every frame) and let
go, and the same M frames again. Those must be the frames, events, save
and samples that followed F the first time, and those of the state kept
aside loaded. The state at F with one field changed must part from
them:

| test | moment | changed |
| --- | --- | --- |
| `rewind::tests::a_town_rewinds` | Mac Anu | `rand()` a draw on |
| `a_field_rewinds` | area 14's field | Kite a step east |
| `a_dungeon_rewinds` | event 4's dungeon | Kite a step east |
| `an_event_rewinds` | event 3's lessons | Kite a step east |
| `a_desktop_rewinds` | the desktop, event 10's mail | `ccSys.count` a frame on |
| `a_cutscene_rewinds` | event 11's stream | its sound a stereo sample on (parts the sound) |
| `a_movie_rewinds` | OPENING | the movie a frame nearer its next picture |
| `session::tests::a_battle_rewinds` | event 3's goblins, in the fight | `rand()` a draw on |

The battle is reached by a story player stepping the session; its pads
are kept and played again in a run with sound from power-on, so the
fight is the same and every frame's events reach the sound.

`keeping_states_changes_nothing` plays 900 frames of event 3 and of Mac
Anu with sound with the rewind on (225 states kept) and off: the same
frames, events, save and samples. `the_ring_keeps_to_its_budget` walks
event 4's dungeon for 10800 frames with 16 MiB and 30 s: the bytes held
never pass 16 MiB, the span never passes 30 s, and the oldest kept state,
undone through every difference, plays on as the run did.
`the_controls_are_the_ports` checks the key, L3 and L2 together (neither
alone), another button with another hold button, the button alone and
taken from the pad with no hold button, none while off (the game then
keeps it), and the speeds. `the_mark_is_drawn` builds the
mark at 960x720 and 1920x1440 with the disc's font: a band whose box is
at its right. `keyed::tests::a_key_met_again_is_kept_once` writes one
key's value built five times (five floor loads) as five states: the pool
keeps one, the older copies are dropped, and all five read the newest.
`ring_memory` and `battle_ring_memory` (ignored) measure the process's
resident memory with the rewind on and off (above).

Real run (worklog 652): `piney-game --mode story:3 --replay LOG --shot
S.png --frames 900 --every 10 --fast 4` on lavapipe, with a pad log that
walks 600 frames, has `console rewind_to 300`, and walks frames 301 to
600's pads again. Its 30 pictures after the rewind are frames 310 to
600's, byte for byte, and its 60 before it are a run's without the line
(all 60 different from each other). With `rewind_to 296` instead, all 30
differ. In that run the ring is kept only because the log has a
`rewind_to` line; it holds nothing otherwise.

In a window (the game on lavapipe in a nested `kwin_wayland --virtual
--xwayland`, R held by xdotool): the pictures go back while R is held,
the mark shows (`import -window` on the nested Xwayland, which leaves
the focus alone), and letting go logs `Rewound to frame F`. There a key
xdotool holds once is let go after about a second: Xwayland 24.1 sends
XTEST's keys through libei to KWin. Pressed again every tenth of a
second, it stays held.
