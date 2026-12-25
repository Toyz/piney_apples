---
number: 754
title: Japan's Vol. 3: its tables, and its program's own rules
date: 2026-12-25
area: volumes, content, engine
files: crates/piney-gen/src/japan/outbreak-jp.tsv, crates/piney-data/src/volume.rs, docs/engine/japanese-vol3.md, tools/fold.py
started: 2026-12-24T18:55:09-07:00
took: 5h 5m
---

# 754. Japan's Vol. 3: its tables, and its program's own rules

Japan's Vol. 3 (OUTJ `SLPS_251.58`) has its tables in the port and its rules
beside them, each held against the disc's own code. It is not in the launcher
yet: its saves are left.

## Where it stands

Every function of its program was folded to plain statements (`tools/fold.py`)
and compared with American Infection's, Japan's Vol. 2's and American
Mutation's. It was built after the first two and before the third. The camera,
the foes' thinking, the title and the desktop are INF's. The look of the menus is
MUTJ's. The party's AI, the ride, the Flag Race, the search, the skills' cinema
and the maps of the towns are MUT's, without what MUT corrected later. Fidchell,
Gorre and Cubia's second form are American Outbreak's. 335 functions of `gcmn`
and 88 of the main program are like none of the three, and were read one by one.
[How it differs](../docs/engine/japanese-vol3.md) has the result.

So `later()`, which had meant "from America's Mutation on", was two rules in
one. About 95 of its uses hold for this disc as well and are now `after_inf()`;
the others stay. `japan()` is a rule the three Japanese discs share. Which of the
two a use is was decided by the function's text on each disc and never by its
neighbours: several that had looked settled went the other way.

The tables come from 1,026 places (`japan/outbreak-jp.tsv`), found by name.

## What was wrong elsewhere

A third Japanese disc again showed faults in what was already pushed:

- **The flute** calls nobody in story field 66 from this disc on. The port knew
  13 and 67.
- **Area 88's doors** lead astray only until event 260 is done. The port had them
  do so for good, on every disc that has the area.
- **The body of a member** is a 1.66th of its height tall from America's Mutation
  on, and half before. The bodies of townspeople, dogs and Grunties are of kind 16
  from there on, which the port had for some of them.
- **L2 with a menu open.** `cameraMain` wants no menu before it changes the
  camera. The port changed it. The flute's menu stays open through a ride, so on
  all discs up to OUTJ L2 does nothing in the saddle; MUT lets it through while
  `pgRideFlag` is set.
- **The airship** in Carmina Gadelica has sound 235 on MUTJ, for which the port
  played Infection's.

## What was run

All 96 harnesses that compare something on this disc pass in one sweep. They also
recorded which of the disc's functions ran: 247 of the 335 and 56 of the 88. The
rest are bosses of other volumes that nothing starts here, the ends of streams,
tutorials, and a few reachable ones, compared by reading (the set-up of a scene,
`GO`, Net Slum's constructor and `Draw`, area B8's disc, the run of a race). None
does something the port lacks.

The story ran from its first mail to the staff roll under the autopilot at the
first try, all 19 events, 201 to 219, in 339,000 frames
(`japans_vol_3_whole_story`, an ignored test).

What the comparison found missing on America's discs as well, the crisis and the
world after the ending, is [[755]].

**Still unknown:**
- whether its save goes out and back as the disc writes it, and what a cleared
  Vol. 2 save brings into it
