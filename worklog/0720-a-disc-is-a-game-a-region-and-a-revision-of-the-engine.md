---
number: 720
title: A disc is a game, a region and a revision of the engine
date: 2026-12-23
area: volumes, build, disc
files: crates/piney-data/src/volume.rs, crates/piney-build/src/disc.rs, crates/piney-build/src/build.rs, docs/disc/japanese.md, docs/disc/volumes.md
supersedes: 719
took: 55m
---

# 720. A disc is a game, a region and a revision of the engine

`Volume` was one of four discs, ordered, and the order did two jobs: whose
story it is, and which rules the program runs. With the Japanese discs those
part, since a later game can have an older program. `Volume` is now one of
eight discs and answers `game()`, `region()` and `revision()`; the code asks
the one it means. A Japanese disc is told by its own data and refused by
name. The American discs play as before.

## The order was wrong in 719

[[719]] put American Infection after Japanese Vol. 3, since that is its
nearest relative. Cutting all eight field overlays into runs of 12
instructions (registers, call targets and address halves dropped) and looking
each program's runs up in the others shows a branch, not a line. Of the runs
American Mutation has and American Infection has not (122,471):

| in | share |
| --- | ---: |
| Japanese Vol. 1 | 3.3% |
| Japanese Vol. 2 | 5.2% |
| Japanese Vol. 3 | 26.4% |
| Japanese Vol. 4 | 44.0% |

and of those American Infection has and American Mutation dropped (89,711),
24.0% are in Vol. 3 and 7.1% in Vol. 4. So American Mutation was made from
the Japanese line at Vol. 4, American Infection from the same line before
Vol. 3 was finished, and a quarter of what `later()` stands for was already in
Vol. 3. `Revision` is ordered JP1, JP2, US1, JP3, JP4, US2, US3, US4, which
makes every rule with American Infection on one side and American Mutation on
the other a threshold in it, at JP3, JP4 or US2. `later()` begins at JP4.

A second sign of the same: Vol. 4's overlay compares against 21, the later
discs' count of characters, in 110 places, and against 18 in 9; Vol. 3's in
26 and 18. Vols. 1 to 3 have 18 characters by `charTbl`'s symbol (1,656 bytes
of 92). The whole table is on `docs/disc/japanese.md`.

## Two kinds of question

About 280 places asked the volume. Those that compared the order became
`later()` or `revision() >= Revision::Out`. Those that read `volumeNum` in the
game's own code (the story stages, the friendship cap, area 47's gate, the
Parody level, the default keywords, the save messages) became `game()` or
`number()`. A `match` with a `_` arm compiled all the same and would have
given a Japanese Vol. 1 the later rule, so those were found by searching, not
by the compiler, and rewritten.

Tests of a bare number were a third kind: `words.volume > 1` in the gate's
menus and 14 more. The compiler does not see them. Tables and structs that
held a number (`AreaTables`, the dungeon and field tables, `Words`, the
book's `Env`) hold a `Volume` now. On file it is still the number: 1 to 4 for
the American discs, 5 to 8 for the Japanese (`Volume::id`), so builds, stamps
and the launcher's list of discs read as they did.

## Telling a disc, and refusing a mix

Every program's `GCMN.PRG` has a size of its own, and the hash confirms it.
`Volume::identify` knows the eight; `Volume::detect`, which everything that
plays goes through, passes only `Volume::PLAYED`. The builder and the launcher
say "This is Kansen Kakudai, the Japanese Infection (SLPS_251.21), which is
not supported yet." `piney_build::build::one_region` refuses a build of mixed
regions by naming the first two discs that differ, a disc kept from an earlier
build included. No mix can get that far while one region is played; its test
is `a_build_is_of_one_region`.


## Checked

The American discs play as before: 59 harnesses that compare the port with the
original program, on all four volumes, 236 runs, none failed. The suites of
every crate that asks the volume pass, `piney-gen gen --check` finds the
generated tables unchanged, and the built programs, given a real Japanese
image, name it and stop.

**Still unknown:**
- which of the rules behind `later()` Japanese Vol. 3 already has; about a quarter of the code that American Mutation added is in it, and each rule is to be read again when Vols. 3 and 4 are ported
