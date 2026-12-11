---
number: 656
title: Issue 5 was the drain's missing clear after all: the reporter's build predates d894a29, and a felled foe never showed it
date: 2026-12-11
area: battle, render, volumes, test
files: crates/piney-game/src/session/tests/cond_fx.rs, crates/piney-world/src/combat/mod.rs, BUGS.md
supersedes: 312
resolves: 477.2
started: 2026-12-11T14:02:44-07:00
took: 19m
---

# 656. Issue 5 was the drain's missing clear after all: the reporter's build predates d894a29, and a felled foe never showed it

The paralysed foe's sparks that outlived a Data Drain in the report were the
condition effect that `clearConditionEnemy` ends, and the port has ended it
since d894a29 ([[279]]). [[312]] and [[477]] did not find it because they
took the reporter's build to be newer than that commit. It was older.

## The reporter's build

Issues 1 to 5 were filed together on 2026-09-30, between 02:29 and 02:38
PDT, from one build. On issue 2, asked about it later, the reporter wrote
"Older version. It's clearly fixed in the newer ones." Issue 2 (a member
spoken to while running) was fixed by 6edf655, on 2026-09-28 at 11:13. So
the build is older than 6edf655, and so older than d894a29 (12:01 that day).
[[312]]'s "the screenshots are from a build after the fixes named (10d3d88,
6edf655, d894a29)" was a guess, and this answer shows it was wrong.

## What the report says, read again

"This does not occur when an enemy that is normally paralyzed is defeated."
[[312]] and [[477]] read it as the spell against a condition from elsewhere.
It is the drain against a fall:
- A felled foe stays on the lists through its dying count. Its frames go on
  running `DispConditionEffect` (INF gcmn 0x0056f950), which kills the
  effect once `dead` is 2.
- A drained foe leaves the lists in the frame of the drain (`deleteCmnd`),
  and nothing of it runs again. Only `clearConditionEnemy`'s
  `ClearConditionEffect`, just before it goes, can end the effect.

| | `clearConditionEnemy` | its `jal ClearConditionEffect` | `ClearConditionEffect` |
| --- | --- | --- | --- |
| INF gcmn | 0x004335d0 | 0x004335f0 | 0x00570180 |
| MUT gcmn | 0x00448f60 | 0x00448f80 | 0x00595960 |
| OUT gcmn | 0x00443fd0 | 0x00443ff0 | 0x00591c70 |
| QUA gcmn | 0x003368e0 | 0x00336900 | 0x004845b0 |

All four volumes do it the same way: `ClearCondition`, then
`ClearConditionEffect`. The port's handling is one code path with no
volume branch (`Combat::disp_conditions_shown` and `enemy_cleared`). The
tests run on Infection (event 3's goblin, the field's Mimic).

## The reconstruction

Paralysis is `ccConditionEffect` 1. It is two generators of row 198
(textures 158 and 143, at half the foe's height, `killFlag` 1) plus
`effAbilityDown`'s -22. The screenshot shows a white glow and a white arc
where the drained goblin stood.

The bug was rebuilt two ways:
- **On 13de5ce2**, the newest commit before the report, with the
  enemies' `ClearConditionEffect` arm dropped. The Hanged Man on the goblin
  and a drain left `SPARKS on drained {52}: [52, 52]`: both row-198
  generators, on for good.
- **On main**, with that arm dropped and `enemy_cleared` made a no-op.
  Three tests fail:
  - `a_foe_paralysed_by_the_hanged_man_and_drained_leaves_nothing`:
    "sparks on drained foes {52}: [52, 52]"
  - `a_scroll_paralysed_foe_drained_leaves_nothing_after_the_fight`:
    "generators on characters [52, 52, 0, 0, 0, 0]"
  - `a_drained_foe_keeps_no_condition_effect`: "foe 52's effect outlived
    its drain", `Some(7)`

The new `a_paralysed_foe_felled_ends_its_sparks` covers the report's other
case. It paralyses a Mimic until its sparks show, then fells it with poison
at 1 HP. It passes both on the reconstruction and on main: the sparks go
with the fall either way, just as the reporter saw.

With the fix, all six #5 and `cond_fx` tests pass.

No new fix was needed. The main code is as d894a29 left it, plus the
`enemy_cleared` path from [[317]].

**Still unknown:** whether the port's drawing of the two row-198 generators
looks like the screenshot's glow and arc, pixel for pixel. Headless renders
on lavapipe failed in both trees: `request_device` returned "Parent device
is lost". The 5090 is not ours to use.
