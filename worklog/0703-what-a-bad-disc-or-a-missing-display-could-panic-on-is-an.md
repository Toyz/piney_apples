---
number: 703
title: What a bad disc or a missing display could panic on is an error
date: 2026-12-21
area: engine, battle, world, script
files: crates/piney-game/src/lib.rs, crates/piney-world/src/town/pc.rs, crates/piney-event/src/vm/mod.rs, crates/piney-battle/src/party/follow.rs, crates/piney-audio/src/lib.rs
started: 2026-12-21T19:02:45-07:00
took: 55m
---

# 703. What a bad disc or a missing display could panic on is an error

The runtime's `expect`s and `unwrap`s, about 120 outside tests and probes,
were read one by one. Those that something outside the code could reach are
errors now, and those beside a check of the same value are one step with it.

Reachable from outside:

- `piney-game` with no display, no window or a `DATA.BIN` that is no archive
  panicked at the start. Each is a line in the log and an exit.
- a walking PC whose file has no animation (`RtownPc::place`) is an error
  naming the file, as the rest of the town's set-up gives.
- `Vm::run_walk` on an event whose script is not in the library ends the
  event. The walk is part of a saved state, the library is not.

Checked beside: `ManualMode` and `SetRemoteCmd`, the member's target and
leader, Fidchell's prediction, `_ccBossSkillDamage`'s target, the box a dead
enemy leaves, the held event task, the story map, the grunties' bodies, a
voice's parameters, `bgm_ctrl`'s plan (`Audio::run` returns what its closure
does) and the event pass. `Audio::add_lists` could not fail and no longer says
it can.

Left as they are: what holds by construction. A boss's def names its own
systems, a field's system is made with a field, an acting enemy has its state
(`foes`) and a member its AI. An `expect` that says so is right there: carrying
on without them would hide a mistake of ours. follow.rs asks for the member's
AI in one place now, not six.

## Checks

Clippy is clean over the workspace. The tests of battle, event, audio, desktop
and world pass, piney-game's party, grunty, ride, story, town and Fidchell
tests (73; 24 ignored ones not run), and 13 harnesses on four volumes (52
runs; Fidchell's runs nothing on three): event_vm, sound, battle's party_ai,
fidchell, boss, enemy_motion, spawn and event, party, grunty, town02, town03
and desktop. The program started with no display says so and exits 1.

**Still unknown:** nothing. `battle::Tables` still turns nine of the build's
slices into fixed arrays with `expect`: a table file of the wrong length would
pass `store::preload` and panic there.
