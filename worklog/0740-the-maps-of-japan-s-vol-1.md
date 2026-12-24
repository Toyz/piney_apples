---
number: 740
title: The maps of Japan's Vol. 1
date: 2026-12-24
area: world, ui, volumes, test
files: crates/piney-world/src/map/dungeon.rs, crates/piney-world/src/map/field.rs, crates/piney-world/src/map/town.rs, tools/test_map_rs.py
took: 5m
---

# 740. The maps of Japan's Vol. 1

The maps at the top right follow American Infection's rules on Japan's Vol. 1,
but for their place and their fade. A table of both is in
[Japan's Vol. 1](../docs/engine/japanese-vol1.md#the-maps).

- Every map's view starts at y 48. America moved the towns' to 36 and the
  fields' and dungeons' to 28, and the labels with them.
- `alpharate` (0.7) does not exist: the field's heights and objects and the
  dungeon's backdrop are brighter.
- The dungeon's stairs lie under the portals and gimmicks.
- `MakeMiniMap` clears a square whose ray meets no ground, a neighbour's as
  well.

## A cell off the screen

`ccSprite::MakePacketStr` leaves out a cell that is off the screen on the
American discs (INF main 0x0015b910). Japan's Vol. 1 has no such test and
writes them all. The screen's edge cuts them, so the picture is the same and the
port keeps leaving them out. `tools/test_map_rs.py` drops them from the game's
packets by America's rule before it compares.

## Checked

`tools/test_map_rs.py` reads the view's place out of each constructor's code now,
where it had America's number written in, and finds each map's pulse the same
way. On `infection-jp`: 160 frames of the two towns, 24 dungeons with 206 rooms
and 288 frames, area 14 and random fields, the modes and `ShowMap`.

The helper `FieldArea::new` built American Infection's fields whatever the disc
was. It takes the disc now.

The time this took is mostly on [[738]]'s clock, which ran over both.

**Still unknown:** nothing.
