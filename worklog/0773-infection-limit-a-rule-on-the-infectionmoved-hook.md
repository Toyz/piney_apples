---
number: 773
title: Infection limit: a rule on the InfectionMoved hook
date: 2026-12-26
area: battle, world, test
files: crates/piney-rules/src/bundled/infection_limit.rs, crates/piney-rules/src/hook.rs, crates/piney-world/src/world.rs, crates/piney-game/src/session/tests/infection.rs
started: 2026-12-26T02:11:33-07:00
took: 20m
---

# 773. Infection limit: a rule on the InfectionMoved hook

Not the game's. Issue #93 asks for a lock that keeps Data Drain from ending
the game late in Quarantine. It is a bundled rule, off by default
(`piney_rules::bundled::infection_limit`), on a new general hook,
`InfectionMoved`; the engine knows nothing of a limit.

## What ends the game

A drain's side effect is rolled from `dataDrainErosionTbl`: a row by
`saveData.erosion / 25`, one of its 16 entries by `rand()`. Effect 30, SYSTEM
ERROR, is what sets `compulsionGameOver`. The table was read in each disc's
`GCMN.PRG` (0x140 bytes; INF 0x651430, MUT 0x681e10, OUT 0x6809b0, QUA 0x577d30,
and Japan's INF 0x5e0150, MUT 0x613ea0, OUT 0x6754c0, QUA 0x69a910). It is one
table on all eight, there once in each, and 30 is in it once: the last entry of
the last row, 0, 14, ... 22, 27, 27, 28, 28, 29, 30. 99 / 25 is 3, so that row is
100's alone. Only a drain that leaves the infection at exactly 100 can end the
game, one time in sixteen, and holding it at 99 is enough.

## The hook

`InfectionMoved` is told when Kite's infection has moved, from and to in per
cent and by what: a Data Drain, with its skill, or the foes felled on a frame,
which lower it. A drain is told after its drops are picked, with the game's own
number, and before its side effect is rolled, so the action (`Infection(n)`, the
infection is `n` instead) decides the row and takes nothing from the generators.
A drain that finds the infection full moves it from 100 to 100 and is told too:
a rule switched on in such a save can still answer.

## The rule

A drain never leaves the infection over the limit, 99 % unless the player sets
another. A lower limit is a use of its own: the milder side effects go by the
same rows, so 74 keeps out what begins at 75. Foes felled lower the infection
as ever, and it is not touched when the rule is switched on, only by the next
drain.

## Checked

`session::tests::infection`: a goblin drained at 99 % fills the infection with
the rule off, and leaves it at 99 with it on, with the same drops; foes felled
lower it by 2 to 4 each, told as one move a frame. The rule's own tests hold a
drain at 100 to 100, a lower limit and a fall. `test_battle_drain_rs` and
`test_battle_rs`, which hold the drain's rules to the game's code, pass on all
eight discs, 16 runs.

**Still unknown:** nothing
