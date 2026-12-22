---
number: 700
title: A damaged table file is an error at the start, not a panic in play
date: 2026-12-21
area: build, format, engine
files: crates/piney-data/src/store.rs, crates/piney-derive/src/lib.rs, crates/piney-game/src/lib.rs, crates/piney-codex/src/lib.rs, docs/port/launcher.md
started: 2026-12-21T18:10:31-07:00
took: 19m
---

# 700. A damaged table file is an error at the start, not a panic in play

A table file that is damaged, cut short or missing is now an error said
before the game starts. It was a panic from whichever `Table::of` asked for it
first, which could be hours into play.

`Load::load` and `Reader` return `Result`, the derive with them.
`Table::try_of(v)` reads a group or says why it cannot; `of(v)` is that with a
panic, for use after `store::preload(v)`, which reads all 31 groups of a volume
in about 5 ms. The game preloads every disc it plays with, and those
`--import-card` names; the codex preloads the one it opens, in place of a
`catch_unwind` round the whole build of it.

`use_disc` refuses a different disc once any of a volume's tables have been
read: the run would mix two discs' values. The launcher, which registers a
build's discs again after each build, keeps the tables it has read then, and
`Codex::open` says so when a page asks.

The field's and dungeon's files name shared arrays by index; those are
checked before they are used. A failed read leaves its slot empty, so it can be
tried again once a disc is registered.

## Checks

The real program, on Infection's image with a throwaway `PINEY_HOME`: whole,
it goes on past the tables; with `battle.bin` cut to 20000 bytes it says so and
exits 1; with `registry.bin` missing the same. No window is opened in either.
`a_damaged_file_is_an_error` cuts a value at every length;
`preload_reads_every_group` reads the four volumes and is refused another disc;
`every_group_round_trips` still gives the same bytes for all 124 files, and
`piney-gen gen --check` finds nothing changed.

Clippy is clean over the workspace. The tests of piney-data, gen, codex and
launcher pass, piney-game's extras, settings and conversion tests (72; 5
ignored ones not run), and six harnesses on four volumes (24 runs):
tables_rt, fieldui_shop, field, dungeon, battle_flow and sound.

**Still unknown:** nothing. The probes and examples still call `of` without a
preload, and panic as before on a bad file.
