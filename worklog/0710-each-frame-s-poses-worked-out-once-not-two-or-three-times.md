---
number: 710
title: Each frame's poses worked out once, not two or three times
date: 2026-12-22
area: engine, render, test
files: crates/piney-world/src/chara/pose.rs, crates/piney-world/src/chara/body.rs, crates/piney-world/src/chara/foe.rs, crates/piney-data/src/anim.rs
resolves: 709
started: 2026-12-22T15:20:43-07:00
took: 1h 43m
---

# 710. Each frame's poses worked out once, not two or three times

A frame posed each body two or three times: once for its nodes, again for
what it draws, and again for its hands, its feet or its shadow's root, each
time every track of the animation. `Play::under` now gives one `Posed`: the
animation's objects under one root, each world matrix worked out when it is
first asked for and kept. A hand alone costs its own ancestors; a whole body
costs each of its tracks once.

## What it saves

The game's step, two builds taking turns, five runs, each frame's best:

| scene | before | after | |
| --- | --- | --- | --- |
| Mac Anu | 1.98 ms | 1.81 ms | -9% |
| Dun Loireag | 2.52 ms | 2.20 ms | -13% |
| a field | 1.52 ms | 1.40 ms | -8% |
| a dungeon | 1.31 ms | 1.17 ms | -11% |
| Corbenik | 1.43 ms | 1.17 ms | -18% |

The same build under another name, run in the same turns, stayed within 2%
of itself on the step and moved by up to 6% on the draw's encode. That is
what [[709]] left open: its encode read 1 to 9% slower with the same code,
and most of that range is what a copy of one build does against itself.

## One rule instead of two

Foes had a rule of their own (`NodeTree`) for a node no track names, beside
the bodies'. They differ only for a node that is a copy (an ExtObj), whose
parent the shared rule takes from the animation's own chunk. No body holds
one: `Body::of_clump` resolves each clump node to the object it stands for.
`no_node_is_a_copy` holds that over all four discs, 66,636 nodes, 1,284 of
them listed as copies on each disc and resolved. So `NodeTree` is gone and
`foe::Model::worlds` is the body's.

The first form of that claim was wrong. Read from the clumps' raw lists,
copies do turn up (`drain`, `particle`, `cdogbod*`, `xeffect`, `xgsymbol`);
it is true of the bodies, after resolving.

## What says it is the same

- 3,580,000 poses over 4,198 files of the four discs, every bit equal to each
  chain multiplied out from the root down, each node asked for alone and with
  the others (`a_pose_is_its_chains_multiplied_out_everywhere`, eight
  minutes; the suite runs every 250th Infection file).
- The suites of the five crates it touches or feeds: 764 passed, none failed,
  166 ignored.
- 1,928 pictures from the two builds in 52 runs over the four discs (towns,
  field, dungeon, arena, story, desktop, card), none different and none
  missing.
- 19 harnesses against the game's own code in 38 runs, all passing;
  `test_race_rs` on the three discs that have the race.

Not the full sweep, whose last run is [[705]]: that comes before a release.

**Still unknown:** nothing.
