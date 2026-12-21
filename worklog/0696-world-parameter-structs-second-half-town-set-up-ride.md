---
number: 696
title: World parameter structs, second half: town set-up, ride, entries, map steps
date: 2026-12-21
area: world, build
files: crates/piney-world/src/systems/mod.rs, crates/piney-world/src/systems/npcs.rs, crates/piney-world/src/grunty/mod.rs, crates/piney-world/src/combat/mod.rs, crates/piney-world/src/combat/ride.rs, crates/piney-world/src/world.rs
started: 2026-12-21T13:34:29-07:00
took: 1h 13m
---

# 696. World parameter structs, second half: town set-up, ride, entries, map steps

The second half of piney-world's parameter clean-up, after [[695]]. The
crate has no `#[allow(clippy::too_many_arguments)]` left, and the workspace
went from 82 to 65. Behaviour is unchanged.

| struct | where | replaces |
| --- | --- | --- |
| `systems::StepCx` (already there) | `Systems::run` | the six things a step reads and writes |
| `systems::npcs::NpcCast { archive, hits, town, player }` | `enter_event`, `set_merchants`, `pc::enter` | what making a town's NPCs takes |
| `grunty::Pen { archive, tables, bodies, town_file, save, town }` | `set_dog`, `Grunty::new` | what a town's Grunties are made from |
| `combat::EventEntries` and the existing `AreaEntries` | `start_entries` | the event manager's entries and the area's |
| `combat::ride::RideReads { pad, seek }`, `Pending`, `KiteBody` | `ride::frame`, `RideObj::new` | the pad and search view; the pending task itself |
| `foe::DrawState` | `char_draw_parts` | what `ccChar::Draw` reads besides the affect |
| `world::TownParts` | `World::town_core` | what a Root Town's set-up has made |
| `foe::NodeTree`, `navi::OnLine`, `stage::ItemUse` (private) | the node matrices, `CheckMainLineLink`, a member's item use | |

`Systems::run` and `run_rand` were the same walk, one with `ccRand` and one
without. `StepCx` already carries `ccRand` as an option, so there is one
`run(steps, &mut StepCx)`. It hands the caller's context to each step
instead of building a new one per step. `ride::frame` took the area beside
a `Stage` that holds the same value, and now reads the stage's.

The `combat::FieldCx` of [[695]] is now `combat::OutsideCx`: `systems` had a
`FieldCx` of its own. `kite_hit_check`, `with_world` and `with_ev_party`
have seven arguments, clippy's limit, and only lost their allows.

## Checks

`cargo clippy --workspace --all-targets` is clean, and piney-world's and
piney-battle's tests pass. These harnesses pass on all four volumes: world,
foe, evchar, evarea, field_rt, dungeon_rt, party, gate_out, lights, grunty,
race, ride, merchcam and evcam. So do piney-game's 34 session tests for the
ride, the party, the Grunties and the side events.

**Still unknown:** nothing. The effect, gs, fieldui and desktop groups are
separate items on plans/rust-cleanup.md.
