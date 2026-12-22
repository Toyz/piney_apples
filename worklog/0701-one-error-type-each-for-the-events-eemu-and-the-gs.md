---
number: 701
title: One error type each for the events, eemu and the GS
date: 2026-12-21
area: script, tooling, render
files: crates/piney-event/src/error.rs, crates/piney-event/src/text.rs, crates/piney-event/src/official/mod.rs, crates/piney-eemu/src/cpu.rs, crates/piney-eemu/src/sys.rs, crates/piney-gs/src/lib.rs
started: 2026-12-21T18:29:20-07:00
took: 15m
---

# 701. One error type each for the events, eemu and the GS

piney-event, piney-eemu and piney-gs each have one error type.

`piney_event::Error` stands for `official::Error`, `DecodeError`, `ParseError`
and the parser's `String`s: `Data`, `Format`, `Line` (the text form, counted
from 1) and `Short` (the game's form, at a short of the array). The messages
are the same; `errors_name_the_line` now checks a whole one.

eemu's `sys` returned `String`s made from `Fault`s; it returns the `Fault`,
with seven more kinds for what the system itself finds (a thread that is not
there, a handler that would wait, no vertical blank). A fault in a thread keeps
the thread's number round it. Two messages lost words: a fault while a watched
or an overlay's address is stepped over no longer says so.

`piney_gs::GsError` tells no adapter from an adapter with no device.

## Checks

Clippy is clean over the workspace. The tests of event, eemu, gs (on
lavapipe), build and codex pass, and five harnesses on four volumes (20 runs):
eemu, event_vm, evscript, battle_flow and field. battle_flow and field took as
long as they did before it (1.6 to 1.8 s and 17 s), so the larger `Fault` does
not slow the interpreter.

**Still unknown:** nothing. The library crates that still return `String` are
listed in plans/rust-cleanup.md, section 4.
