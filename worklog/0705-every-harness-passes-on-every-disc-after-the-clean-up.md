---
number: 705
title: Every harness passes on every disc after the clean-up
date: 2026-12-22
area: test, volumes
files: tools/test_fobj_rs.py, tools/test_piros_rs.py, crates/piney-game/src/host/piros.rs
started: 2026-12-21T22:10:16-07:00
took: 5h 30m
---

# 705. Every harness passes on every disc after the clean-up

The clean-up (plans/rust-cleanup.md) checked each of its commits against the
harnesses of the parts it touched. This is the check of all of it at once:
every `tools/test_*.py` that takes `PINEY_VOLUME`, 104 of the 107, on
Infection, Mutation, Outbreak and Quarantine, at `b8bd7be8`. 416 runs, 2,826
tests, none failed.

| result | runs |
| --- | --- |
| passed | 376 |
| ran nothing | 40 |
| failed | 0 |

## The runs that ran nothing

- 28 are a boss's harness on a disc without that boss: Corbenik's three,
  Macha and Tarvos off Quarantine, Fidchell and Gorre off Outbreak, Innis and
  Magus off Mutation, Kyvia on Infection.
- 4 say `Ran` and a number but skip every test: `test_race_rs.py` on Infection
  (the Flag Race is Mutation's on) and `test_stfroll_rs.py` off Quarantine.
- 4 are `test_stream_rs.py`, which prints its usage when run bare. Its
  comparisons are in piney-stream's and piney-audio's Rust tests.
- 4 are `test_piros_rs.py`, which only writes the game's records. The
  comparison is the Rust test over `piros_fixture.txt` in
  `crates/piney-game/src/host/piros.rs`.

So a clean exit from those last two is not a pass on any disc; the crates'
own suites, run commit by commit through the clean-up, are what hold them.

25 of the passing runs skip some of their tests, each for something the disc
does not have (or for names only Infection's executable has). `test_fieldui_rs.py` skips five on every disc, which looks like
five tests that never run and is not: on Infection they are the later volumes'
members, NPCs, bosses and book, and on the others the five tutorials, whose
events only Infection has.

## What it costs

5.5 hours of run time at four cores, in one run at a time. The longest are
`test_dungeon_rt.py` (10 to 12 minutes a disc) and `test_fobj_rs.py`, which
grows with the disc's streams from 130 seconds to 635 (Quarantine: 41.5
million records). `test_fobj_rs.py` on Quarantine peaks at 3.0 GB, so a 10 GB
limit is enough.

The first attempt ended with the editor it was started from, four and a half
hours in. It was resumed from its results file, as a user service that does
not depend on the session. The one run it was cut off in passed when run again.

**Still unknown:** nothing.
