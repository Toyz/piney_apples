---
number: 695
title: World parameter structs, first half: combat, draws, camera fade, ChangeScene
date: 2026-12-21
area: world, build
files: crates/piney-world/src/combat/mod.rs, crates/piney-world/src/combat/boss.rs, crates/piney-world/src/chara/foe.rs, crates/piney-data/src/cc.rs, crates/piney-data/src/world.rs, crates/piney-toppage/src/scene.rs
started: 2026-12-21T12:12:46-07:00
took: 1h 22m
---

# 695. World parameter structs, first half: combat, draws, camera fade, ChangeScene

The first half of piney-world's parameter clean-up. Combat's entry points,
the character draws, camera transparency and `ChangeScene` now take structs
for the arguments that belong together. Workspace allows went from 101 after
[[694]] to 82; piney-world from 34 to 17. Behaviour is unchanged.

## The structs

| struct | where | replaces |
| --- | --- | --- |
| `combat::FieldCx { g, hits, camera }` | `entry_affect_with`, `affect_now`, `with_ai`, `boss_frame` | the random numbers, collision and camera that a call from outside the frame carries |
| `combat::MemberSpawn { id, list_num, pos, rot, boot, party_flag, party_strategy, area }` | `add_kite`, `add_member`, `build_member` | a party character's entry |
| `combat::KiteBody { body, swaps }` | `add_kite` | Kite's model and his bracelet's palette swaps |
| `combat::EvPlaces { positions, town_marker, npc_pos }` | `with_ev_party` | where an event's party instructions find places |
| `combat::boss::BossArena { center, disc, third }` | `start_boss` | where a fight starts |
| `piney_data::cc::FadeBox { width, height, far, fade }` | `cc::camera_transparency`, `chara::char::camera_transparency` | what `ccGetCameraTransparency` asks of a point besides where it is |
| `piney_data::world::SceneTarget { area, town, field, dungeon, floor, block }` | `area::Scene::change_scene`, toppage's `Scene::change_scene` | `ccGame::ChangeScene`'s six; `SceneTarget::town(t)` and `::field(t, f)` for the usual `-1` tails |
| `draw::Target` (from [[690]]) | `foe::Model::draw` / `draw_with` | layers, layer and world-to-screen |

The battle crate's `affect::Affect` from [[694]] now also crosses into
combat's affect calls, so `entry_affect_with` is `(fx, on, Affect, bounds)`.
`SceneTarget` lives in piney-data because the top page keeps its own
`ChangeScene` and does not depend on piney-world. piney-world re-exports it
from `area`. `radiator` takes `[x, y, z]` and `[roty, rotz]`. The magic
circle's draw takes `[pos, dirc]`.

Two functions turned out to have no callers. They were deleted rather than
converted: `Combat::entry_affect`, a wrapper with `p` at zero (the world
goes through its own `World::entry_affect`), and `KiteModel::draw`. Kite is
drawn through `Body::draw` like every character. `Camera::transparency` and
`with_ev_party` now have seven arguments, which is clippy's limit and not
over it, so their allows went.

## Checks

`cargo clippy --workspace --all-targets` is clean. piney-data, piney-toppage,
piney-world and piney-battle tests pass. These harnesses pass on all four
volumes: bosscam, evcam, field_rt, dungeon_rt, merchcam, evarea, gate_out,
lights, party, world, evchar, foe, gamectrl, grunty, race, ride, toppage,
battle_boss, battle_kite and battle_fellow. So do 45 of piney-game's
session tests, the ones that go through `change_scene`, the ride, revival and
the party.

**Still unknown:** nothing. piney-world's other 17 (the town set-up's
`set_dog`, `Grunty::new`, `enter_event`, `set_merchants`, `pc::enter`, the
ride, `start_entries`, `run_rand`, `town_core`, `with_world`, `navi::check`,
`char_draw_parts`, a node-matrix helper in `foe.rs`, and two of stage's)
are the next commit's.
