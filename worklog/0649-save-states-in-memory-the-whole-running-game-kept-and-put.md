---
number: 649
title: Save states in memory: the whole running game kept and put back, frame for frame
date: 2026-12-10
area: engine, test, build
files: crates/piney-game/src/states.rs, crates/piney-game/src/states/tests.rs, crates/piney-game/src/session.rs, crates/piney-audio/src/lib.rs, crates/piney-game/src/lib.rs, crates/piney-game/src/catch_up.rs, crates/piney-game/src/settings/table.rs, crates/piney-controls/src/keyboard/keycaps.rs, crates/piney-world/src/area/map.rs, crates/piney-world/src/world/cast.rs, crates/piney-demo/src/seam.rs, docs/port/save-states.md
started: 2026-12-10T08:20:47-07:00
took: 2h 34m
---

# 649. Save states in memory: the whole running game kept and put back, frame for frame

Save states, layer one: the whole running game is kept between two frames
and put back, and play goes on frame for frame as it would have. They are
in memory, ten slots for the run, on F5/F8/F6/F7 and the pad's L3 held
with R1/L1/Left/Right. The second layer, states on disk, is not done:
what stands in its way is below.

## Clone, the whole graph

Every type the session reaches derives `Clone` (about 2,000 across
piney-world, -battle, -fieldui, -effect, -desktop, -demo, -toppage,
-event, -stream, -mpeg, -draw, -data, -input, -audio and -game). Disc data
is not copied: scene files, bodies, banks, rooms, tables and the archive
are already `Rc`s and `Arc`s, so a state shares them with the game that
made it. Four kinds of thing were not `Clone` and were changed:

- Trait objects with a closed set became enums with `Deref` to the
  trait: `area::map::Area` (town, field, dungeon, story map),
  `world::cast::Lineup` (the town's, the battle's, the lent cast) and
  `piney_demo::seam::Menu` (the title's menu, the stub). Nothing calls
  through them differently.
- Open sets clone through a boxed copy: `FieldFx` (piney-game's area
  effects) and `MemoryCard` (the folder card, the tests' cards), each
  with a `Clone*` supertrait.
- The field UI's `rand()` hooks for tests (`MenuRand::Fixed`,
  `MenuCc::Fixed`) were boxed `FnMut`s; they are a shared
  `ctrl::Numbers` closure now.
- Context structs holding borrows (`<'a>`), the disc handle, the sound
  output and the window are left without it: none is in a state.

`Session::snapshot` and `Session::restore` destructure every field of
`Session`, so a field added later does not compile until it is put on the
game's side (kept) or the port's (left out: the disc, the card folder,
`--dvd`, the codex, the listeners, the HUD size, `settings.toml`'s place,
the pause font). `Audio::snapshot` copies the engine (SPU with its RAM,
synth, sequencers, driver, the fed stream or voice, the tick clock) and
the boss's kept loop. `states::Snapshot` adds the pad as `ccPad` last
read it, the motors' queue, the frame count, the display offset and the
picture last drawn, which a load draws into the GS before the next frame
so a frame that samples the one before (`Frame::reads_previous`) reads
it. `CatchUp` keeps that picture now (the last frame drawn) and lives in
the App, so nothing is cloned per frame.

Statics and thread-locals were searched (`thread_local!`, `static` with
`Mutex`, `Atomic*`, `OnceLock`, `Cell`): none holds game state. Left are
diagnostics (`take_unported`, the trace logs), the listeners' per-frame
event buffer (empty between frames), the run's `--voice`, interned names
(`breath::keep`), the GS's shared headless device and the table store.
The `_ccMalloc` heap is not modelled by the port at all (worklog 648:
it stays outside the carry because nothing reads it), and the gate's
`inviteSpc` build is a function of the carry and the party, so both are
covered by what is kept.

## The controls

`states::Controls::see` runs right after `FastForward::see`, on the same
`Raw`: the state button (`state_button`, L3 by default) is always taken
out, and while it is held the whole pad is let go (centred, no button)
before the game and the pad log see it; R1 saves, L1 loads, Left and
Right step the slot, on the press. The four keys are Kind::Key rows, so
the launcher's Controls shows them with fast-forward's components and a
key put on one swaps with the row that had it. F2 to F10 and F12 became
bindable (`Named::F2` ..). A save or load is done as the console line
`state_save N` / `state_load N`: the pad log keeps it between the frames
it fell between, and `--replay` does it at the same frame, in the window
and headless (`states::Headless`). `fast::band` draws the notice
(`State 3 saved`) on the left as it draws the fast-forward mark.

## Proof

`states::tests` and `session::tests::a_battle_restores` (Infection):
Mac Anu (`--mode world`), a field (`field:14`), event 4's dungeon room,
event 3's script running in the field (`event 3 block 5`), a battle at
the east portal (`in_battle` on, Kite attacking), the desktop at
event 10 (`icon 4`) and the title (`stream 0 frame 7`). N frames, a
snapshot, 240-300 frames, a restore, the same frames again: each frame's
title, draw list (`Debug`), events and save record hash the same. Then
the state restored with one field changed must part: `rand()` a draw on
(town, battle), Kite 40 units east (field, event, dungeon),
`ccSys.count` +1 (desktop), a save byte (title). `rand()` was tried first
everywhere and does not move a field or event 3 in 300 frames, nor
`ccSys.count` the title, which is why each moment has its own.
`the_sound_restores` runs event 3's field from the session's first
frame with every frame's events through `handle()`, `Audio::frame` and
`render` (800 samples a frame), and compares each frame's sample hash:
300 frames heard, the same after a restore, parting when the SPU's
master volume is a step down.

A real run: the debug `piney-game` on lavapipe, `--mode story:3 --replay
walk.padlog --every 10 --fast 4 --shot`, the log saving at frame 300,
loading at 600 and repeating the 300-600 pads (scratch/states/realrun).
The 29 pictures 610..890 are byte for byte 310..590, and the 60 up to
frame 600 match a run of the same pads with no state lines: taking a
state changes nothing.

`a_state_costs`, one moment a process (dev profile, optimised): take
0.5-2.1 ms, load 0.4-3.7 ms, about 1.3 MiB (desktop) to 9.3 MiB (event 3
in the field with sound) resident each, 2 MiB of it the SPU's RAM.

Checks on the tip: the touched areas' harnesses on all four volumes
(test_field_rt, test_map_rs, test_world_rs, test_dungeon_rt,
test_town02_rs, test_town03_rs, test_evarea_rs, test_demo_rs,
test_fieldui_rs, test_fieldui_talk_rs, test_desktop_rs, test_battle_rs,
test_grunty_rs: 52 runs, all OK, the same skips as main's summary);
`cargo test --workspace --no-fail-fast` 1371 passed and one failed,
the console's Tab list missing the new lines, fixed in 39d16fa; the
states, console and settings tests with `work/` bound empty (bwrap) all
pass, the disc ones skipping; clippy clean. No dependency was added, so
`cargo deny` has nothing new to judge.

## On disk, not done

The plan was serde (with postcard; bincode is unmaintained and would
fail `cargo deny`'s unmaintained check) on the same graph, with disc data
re-attached on load. What that takes, found while doing the first layer:
about 25 kinds of shared disc data (`SceneFile` from 47 fields,
`Body`, `Bank`, `Rooms`, `Field`, `BattleData`, `Library`,
`Announcements`, `RideTables`, `RaceFiles`, `grunty::Tables`,
`BossLook`, `Clips`, `EnemyLook`, `GimLook`, `Circle`, `ShadowMesh`,
`VertexEdits`, `Heights`, `Model`, `Image`, `FileData`, `Manifest`),
built at about 90 `Rc::new`/`Arc::new` sites. Most are `SceneFile::read(
archive, stem)` and could carry their stem; but bodies are often a
`look.model.body.clone()` changed for one character (`town/pc.rs`'s
texture swaps, `world.rs:845/880/2106`), rooms are built from a seed and
tables, and field heights wrap a generated field, so each needs the
inputs it was made from as its key, and a loader that makes it again
exactly. The `&'static` table references load through the table store
already. That is a piece of work of its own; nothing of it is in these
commits, and no format was written.

**Still unknown:** States on disk: each of the ~25 shared disc-data kinds needs a key it can be built again from (a body changed for one character needs its changes, rooms their seed and tables); the streams' and movies' decoders may hold file bytes that would have to be keyed too, not checked. The sizes are resident-memory estimates, not counted bytes. The launcher's Controls rows were checked by its test, not by a screenshot.
