---
number: 689
title: Party movement borrows its world once
date: 2026-12-20
area: battle
files: crates/piney-battle/examples/battle_probe/fellow.rs, crates/piney-battle/examples/battle_probe/kite.rs, crates/piney-battle/examples/battle_probe/navi.rs, crates/piney-battle/src/party/ai.rs, crates/piney-battle/src/party/ai_move.rs, crates/piney-battle/src/party/fellow.rs, crates/piney-battle/src/party/follow.rs, crates/piney-battle/src/party/kite.rs, crates/piney-battle/src/party/motion.rs, crates/piney-battle/src/world.rs, crates/piney-world/src/combat/mod.rs, plans/rust-cleanup.md
started: 2026-12-20T22:19:08-07:00
took: 52m
---

# 689. Party movement borrows its world once

The party's movement no longer shares its world through `RefCell<&mut W>`. The cell existed because the movement held the one world twice at once:
- as the World the following and the movers query (`Share`);
- as the `inner` Runtime that takes every call the movement does not perform (`Own`).

Kite's `Host` and the fellow frame then needed it too, since each built a `Movement` over the cell. In the game both are the same `ccAI`'s reach, one object. The port now borrows the world once and hands that one borrow to whatever needs both roles.

## The shape

- `party::motion::Movement<'a, W>` holds `world: &'a mut W` and is the context. Its `Runtime` performs the following, `PathFinding`, the movers, `PlayerAttack` and `HitEnable`, and passes the rest to `W`'s own runtime. It is also `World`, `NaviWorld` and `FellowWorld`, passing each query straight to `W`. `Share`, `Own` and the `inner` field are gone.
- `party::ai::WorldRuntime: World + Runtime` (blanket impl). `follow::Follow` takes one `world: &mut dyn WorldRuntime` instead of `world` plus `inner`. In `follow_call` that is a `PathRuntime` over the world: `PathFinding` on the member's navigation, the rest to `W`.
- `fellow::FellowRuntime: FellowWorld + Runtime`. `fellow::Frame` takes one `world: &mut dyn FellowRuntime` instead of `world` plus `rt`; the movement is passed as it. Its `Ctx` gets the same borrow through trait upcasting.
- The movers (`ai_move`) ran with `ctx.rt` = `Nested` (which needs the world for the following and `HitEnable`) and `Nav.world` (the same world) side by side. `Nav` now holds only the maps. The movers' four world queries (`navi_point` twice, `route_search_by_map`, the path finding) reach the world through a new `Runtime::navi()`, `None` by default, which `Nested` and `Movement` answer. `ai_move::world` expects it with a message, because the movers run only under the movement. `town_navigator_pos` and `set_goal_pos` lost their now-unused `nav` parameter.
- `kite::Host<'a, W>` holds `world: &'a mut W`. Its runtime is a `Movement` over the same borrow for each call (`Host::movement`).
- `world_via!` (piney-battle's `world.rs`, exported) writes the whole `World` forwarding for a handle that holds `&mut` its world. It is used by `Movement`, `PathRuntime`, `Host` and the fellow probe's `Following`.

## Behaviour

Every call reaches the same function as before, in the same order. The old handles forwarded only the World methods without defaults. So `hit_sync`, `eff_pat_num`, `hand_r` and `control_mode` through `Share` or `Host` answered the trait defaults, not the stage's; the macro now forwards them. No party code calls any of the four (they are the gimmicks' and the entry control's), so nothing observable changes. `Movement` still does not override `char_name` or `foe_condition_skills`, as before: the chat that reads `foe_condition_skills` runs as `Call::Chat` through `call_ctx` to the stage, with the stage as its runtime.

## The probes

- navi: `Script` is its own runtime (it records through `Rt`) and answers `navi()`.
- kite: hands its script to `Host` directly.
- fellow: its `ScriptWorld` holds its `Script` (`rt`) and is the runtime as well, so `Following`, `Movement` and `Case::follow` take the one world.

## Checks

- Clippy clean on battle, world and game (all targets).
- Unit tests pass: battle 163, world 140.
- piney-game 429 pass.
- Harnesses pass: test_battle_fellow_rs, test_battle_kite_rs, test_battle_navi_rs, test_battle_party_ai_rs and test_dungeon_rt on INF and MUT; test_party_rs, test_battle_frame_rs and test_world_rs on INF.

Two other `RefCell<&mut ..>` remain outside this item, both of a different shape:
- `enemy::races::WorldFrame` adapts a `&mut dyn World` to the enemy AI's `&self` `Frame` trait for `initEnemy`'s `posP`;
- `combat::boss::FieldView` shares the boss frame's `Hits` between its collide and land closures.

The plan lists them.

**Still unknown:** nothing.
