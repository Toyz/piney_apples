---
number: 738
title: The doors that lead elsewhere in story areas 52 and 88
date: 2026-12-24
area: world, engine, test
files: crates/piney-world/src/dungeon/mod.rs, crates/piney-world/src/combat/mod.rs, crates/piney-world/src/world.rs, crates/piney-game/src/session/tests/warp_doors.rs, tools/test_dungeon_rt.py
started: 2026-12-24T03:31:13-07:00
took: 1h 2m
---

# 738. The doors that lead elsewhere in story areas 52 and 88

Two story dungeons have doors that lead to a far room, and the port opened them
like any other door. It was found while Japan's Vol. 1 was read beside the
American discs: `DUNGEON::GotoNextRoom` (INF gcmn 0x005cbda4) has a branch
nobody had followed.

## The doors

A room's `ROOMDATA` has a flag for each side. When the door's side has one,
`GotoNextRoom` takes the party to `WORLD_MAN.warpPoint[flag - 1]` (+0x170) and
into that point's room, and sets `WORLD_MAN.warpFlag` (+0x168). Any other door
clears it. The north and south sides read their own flag, the east and west ones
each other's.

Only two areas use it, the same on all five discs checked (the four American
ones and Japan's Vol. 1):

| area | words | floor | rooms with such a door |
| --- | --- | ---: | --- |
| 52 | Pulsating Worst Core (Lambda) | 1 | 1, 4, 5, 10, 13 |
| 88 | Soaring Sky Madness Compass (Sigma) | 1 | 2, 5, 6, 7 |
| 88 | | 2 | 2, 5, 8 |

So both were mazes in the game and plain dungeons in the port.

The points come from `SetEventData`, event data of type 3 and kind 7 to 26. It
never writes their w. In the running game (`ee_run` on Outbreak, area 88) the
word is 0x00e1d9f0, a pointer left on the stack: a denormal, which the EE takes
as 0, so the party faces 0.

## What the flag does

- `ccPlayer::ccPlayer` and `ccFellow::Initialize` start everyone in act 13, the
  transfer, at once. From a town they wait `(rand() % 4) * 5` frames.
- The constructor then turns the camera behind Kite (`cameraSoftResetParam`).
  Japan's Vol. 1 does not.
- `ccPlayer::AnimCtrl` and `ccFellow::Action` fade in sooner.
- It stays set over stairs and into the next town, until an ordinary door,
  `WORLD_MAN::Init` or, from Mutation on, the Sprite Ocarina.

Reading that showed a second gap: coming from a town into a lake area's first
dungeon, the members' random wait was never drawn, so `rand()` was one draw
short for each of them. How the party arrives is one type now, `Arrival` (by
the gate, by a warp, standing).

## Checked

`tools/test_dungeon_rt.py` walks every door of both areas after the game's own
`SetEventData`: on Infection 62 warps, 4,334 ordinary doors and 247 stairs, with
the room, the place, the flag and the hits the same.
`a_door_of_area_52_warps_the_party` plays it with the party: an ordinary door
into room 1, then its door to room 3, which comes out in room 4.

**Still unknown:** nothing.
