---
number: 739
title: The dungeons of Japan's Vol. 1
date: 2026-12-24
area: world, volumes, test
files: crates/piney-data/src/dungeon/random.rs, crates/piney-world/src/dungeon/mod.rs, crates/piney-world/src/systems/pieces.rs, tools/test_dungeon.py, tools/test_dungeon_rt.py
---

# 739. The dungeons of Japan's Vol. 1

The dungeons of Kansen Kakudai are American Infection's with the later
additions taken out. Every function of `DUNGEON` was read on both discs with
the compiler's registers folded away; most differ only in that. What really
differs is in [Japan's Vol. 1](../docs/engine/japanese-vol1.md#dungeons).

## How they are made

- There is no `ChooseRoomSize`. `MakeFloor` draws the size itself, by the rule
  America keeps for servers 0 and 1 of Vol. 1: small below 20, large below 50,
  else medium. That rule was the first one, and the later servers got theirs in
  America.
- 27 room tables against 31: the second set of large rooms came later as well.
- No save flag chooses the type, and story area 120 is not there.
- 82 story dungeons against 88.

`Gen::early` holds the first rule for both.

## On the way through them

- `GO(2)` back up to a lake does not put `fieldrand`'s seed back.
- `GotoNextRoom` does not ban the last door of area 66.
- Area 47 leads out to field 9.
- `DUNGEON` has no `tree` and no `leaf`: area 101's room is bare.

## The moving pieces keep their colours

`SetAnmObject` puts one animated set of pieces in a room of type 0 to 3:
`ANM_sd1ag0_a`, `sd2ag0_a`, `sd3ag0_a`, `sd5ag0_a`. America's calls
`ChangeClut` on it under clutType 3 and 4. Japan's does not.

It could have made no difference: `ccModel::ChangeClut` writes into the
materials, and a material a room's model shares would be changed by the room.
None is shared. In all four files the pieces have materials of their own, 9 in
all; one of type 5's is also on `OBJ_o_move_l1_`, which nothing places. So on Theta and
beyond the pieces keep their first colours while the walls change. Type 1's list
of palettes does not even have the pieces' four.

The clock ran once for this and [[738]]; the time stands there.

## Checked

On `infection-jp`: `tools/test_dungeon.py`, `test_dungeon_rs.py` (360 random
dungeons and all 82 story maps) and `test_dungeon_rt.py` (all 13 tests: 1,232
rooms set, 4,306 doors, 247 stairs, 62 warps, 17,472 frames drawn).

**Still unknown:** nothing.
