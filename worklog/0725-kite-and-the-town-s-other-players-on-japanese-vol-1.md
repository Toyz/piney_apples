---
number: 725
title: Kite and the town's other players on Japanese Vol. 1
date: 2026-12-23
area: world, battle, volumes, test
files: crates/piney-battle/src/camera.rs, crates/piney-battle/src/party/collide.rs, crates/piney-battle/src/party/fellow.rs, crates/piney-battle/src/party/kite.rs, crates/piney-battle/src/party/mod.rs, crates/piney-battle/src/party/ride.rs, crates/piney-battle/src/rules/affect.rs, crates/piney-data/src/tables/world.rs, crates/piney-game/src/mode/area.rs, crates/piney-gen/src/manifest.rs, crates/piney-world/src/camera/evcam.rs, crates/piney-world/src/camera/mod.rs, crates/piney-world/src/chara/ai.rs, crates/piney-world/src/chara/char.rs, crates/piney-world/src/chara/foe.rs, crates/piney-world/src/chara/kite.rs, crates/piney-world/src/chara/navi.rs, crates/piney-world/src/chara/party.rs, crates/piney-world/src/combat/boss.rs, crates/piney-world/src/combat/cast.rs, crates/piney-world/src/combat/mod.rs, crates/piney-world/src/combat/ride.rs, crates/piney-world/src/combat/spc.rs, crates/piney-world/src/combat/stage.rs, crates/piney-world/src/combat/town.rs, crates/piney-world/src/event/gate.rs, crates/piney-world/src/event/talk.rs, crates/piney-world/src/hit.rs, crates/piney-world/src/town/merchant.rs, crates/piney-world/src/town/pc.rs, crates/piney-world/src/world.rs, crates/piney-world/src/world/ride.rs, docs/engine/battle.md, docs/engine/field-game.md, docs/engine/japanese-vol1.md, tools/test_evcam_rs.py, tools/test_evchar_rs.py, tools/test_world_rs.py, tools/volume.py
started: 2026-12-23T14:48:29-07:00
took: 2h 15m
---

# 725. Kite and the town's other players on Japanese Vol. 1

Kite walks, collides and is filmed by Vol. 1's own rules on `infection-jp`, the
other players walk about Mac Anu by theirs, and every compared frame agrees
with the running program. Reading the older
code beside ours also showed five faults of the port on every disc; they are
fixed here.

## What Vol. 1 does

`player.cpp`, `camera.cpp`, `rtownnpc.cpp` and what they lean on were read function by
function against American Infection's and against Japan's Vol. 2, to know
which of the three groups a difference belongs to. The rules are in
[How Japanese Vol. 1 differs](../docs/engine/japanese-vol1.md). The ones a
player would notice:

- The eye view sits on the bone of Kite's head and turns by either stick. He
  stands still in it, no menu opens, and cross leaves it (INFJ
  SLPS_251.21:0x0015fe80, 0x0015ec70). Vols. 1 and 2.
- A character is in reach of a talk within 250, not 300 (INFJ
  GCMN.PRG:0x004cdef0).
- Of the merchants only the Administrators and the Grunt Shops move or stop
  him (0x004bbaa0).
- At a wall he goes half of what is left of the way, where America's stands
  still (0x00542970).
- The camera is set behind him on every floor, and a town's walls do not push
  it out.

And two oddities of the town's players, both kept:

- Leaving a shop one says a line of `rtpcChatTbl2` (0x0058aaa0), which has 24.
  The draw is `ccRand() & 0x13`, so sixteen of them are never said
  (0x004bd5e0).
- One held up five times in a row disappears, and the count of those shown is
  not lowered (0x004bd000). Ten are shown at most, so each costs the town a
  place until Kite leaves.

Vol. 2 is between Vol. 1 and America's in several of the camera's and the
party's rules, and is America's for the town's players. What was seen of it is in the
plan, for its turn.

## Faults on every disc

- **A wiped-out party's camera** still turned and zoomed by the stick.
  `cameraPosCalc` (INF SLUS_202.67:0x00161870) reads neither then.
- **A character carried between floors while he falls or gets up** (`dead` 2,
  3, 5) kept that state. `ConditionAdjustment` makes the first two a ghost and
  the third alive.
- **`TransferOut`** did not call `ConditionAdjustment` at all.
- **A ghost Kite's body** went on the list of what can be hit at set-up.
- **The view's map wrap** (`ccTransPosFW2LW` in `cameraSet`) was measured from
  the point the camera looks from, not from Kite's position. It is one unit in
  the last place of the matrix; Vol. 1's eye on a moving bone is what showed
  it.

`HitCheck` was written three times, for Kite, for a member and for the town.
It is one now, `[[crates/piney-battle/src/party/collide.rs#Mover]]`, and
Vol. 1's rules are in it once.

## Checks

On `infection-jp`: `test_world_rs` (25 tests), `test_evcam_rs` (6) and
`test_evchar_rs` (6; 12,330 frames, 311 instructions, 39 scenarios).
`test_evchar_rs` no longer leaves out Kite's walk, camera and fade there. The
town's players are held for 4,020 frames in six scenes, one of them blocked
until it gives up.

On the four American discs, sixteen harnesses each, all matching:
`test_battle_rs`, `test_battle_kite_rs`, `test_battle_fellow_rs`,
`test_battle_navi_rs`, `test_battle_boss_rs`, `test_battle_event_rs`,
`test_ride_rs`, `test_grunty_rs`, `test_gate_out_rs`, `test_party_rs`,
`test_foe_rs`, `test_field_rt`, `test_lights_rs`, `test_world_rs`,
`test_evcam_rs` and `test_evchar_rs`. The first run caught the shared
`HitCheck` asking which part of the area a member stands in before it asked for
the ground under them; the members ask the other way round
(`test_battle_fellow_rs`, 72 mismatches on each disc). It was split into its
two halves and the harness run again. The game's own suite passes, 433 tests.

**Still unknown:** how the party's AI behaves on Vol. 1. Its code is another cut
of `ccAI` (some 80 functions act differently), so the battle harnesses of Kite and
the members cannot run on it yet.
