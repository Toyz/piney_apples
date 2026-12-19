---
number: 666
title: One marker reader for ccEntryEventMng's branches and the event camera; the party's entries placed in the one walk of entry[]
date: 2026-12-19
area: world, script, decomp, volumes
files: crates/piney-battle/src/marker.rs, crates/piney-battle/src/entry.rs, crates/piney-battle/src/evparty.rs, crates/piney-world/src/combat/mod.rs, crates/piney-world/src/town/cast.rs, crates/piney-world/src/world.rs, crates/piney-game/src/area.rs, docs/engine/field-game.md, plans/rust-cleanup.md
started: 2026-12-19T10:51:11-07:00
took: 1h 17m
---

# 666. One marker reader for ccEntryEventMng's branches and the event camera; the party's entries placed in the one walk of entry[]

The clean-up's placement item. Where an event's marker puts a character was decided in six places: `event_npc_at` (the combat's NPCs), `entry::event_pos` (enemies, portals, and the party in `EvParty::place_entry`), `event_marker_in` and `World::event_marker` (the town's NPCs), and `EvScene::marker_pos` (the event camera). They disagreed on the edge cases. The game's own rules come from reading `ccEntryEventMng` (INF SLUS_202.67:0x001b62e0) on all four volumes (MUT 0x001cb990, OUT 0x001c2060, QUA 0x001c96e0). Each branch runs its own inlined search:

| branch | a field's or dungeon's marker no `evPos` has | a town's | another area |
| --- | --- | --- | --- |
| party (0-2, 0x001b6388) | the place left at sp+80 kept (the copy is inside the match), the 16th's 9999 test and heading | the dummy; from Mutation on a marker of 99 or more the character's own place and heading (MUT 0x001cba88, 0x001cbaec) | the stack left |
| NPC (3, 4, 0x001b67f0) | the 16th's place (the copy is after the loop), test and heading | the dummy, no 99 test | the stack left |
| object (5, 6, 0x001b6590), portal (0x001b6a00) | (0, 0, 0, 1): the match is tested again after the loop | the same | the same |
| `cam_look_marker` (0x001aaec0) | nothing, no 9999 test | the dummy's place | nothing |

The party and NPC branches write the same stack pair (sp+80 place, sp+96 heading) and read it whole. So a party entry whose marker no `evPos` has stands where the entry before it was put. The port had the origin there, and its NPCs read the 16th as the game does.

`piney_battle::marker::Markers` is the one reader: `party`, `npc`, `object` and `look`, with `Slot` for the stack pair and `At::Stands` for a town marker with no dummy (the game reads through a null chunk there; the port leaves the character where it stands, as before). Every caller goes through it. `event_npc_at`, `event_pos`, `event_marker_in` and `World::event_marker` are gone. `event_enemy` and `event_magic_circle` take the `Markers`.

The party's entries were placed in `World::reboot`, on the last frame of the hold, apart from the rest. The game places them in the same walk of `entry[]` as the NPCs, objects and boss, at `ccThEntryCtrl`'s first slice. `Combat::start_entries` now does that walk with the party's arm (an `EvParty` over the stage) and one `Slot` handed from entry to entry. The area's set-up hands it the party's entries in order with the rest, and `World::spc_entries` is gone. The party is therefore put on `Phase::Play(0)`, a frame later than before, which nothing draws or reads in between.

A Root Town's event NPCs stay with its cast. `TownCast::place_event_npc` needs the whole World, which the combat holds while it walks. That changes nothing: a town's branches always overwrite the slot (the dummy) or leave it to `Stands`, and party placement draws no `ccRand`, so the NPCs' order relative to the party cannot show. The merchants' `dummy_of` is `setMerchant`'s own jump table of `DMY_merchantN` names, not a marker, and stays with the merchants.

Checks: `marker::tests` (the four branches, the 16th, the town's 99 rule); `tests/world.rs` and `tests/later_towns.rs` (party entries placed at their dummies, now through the event's entry list); `tools/test_battle_spawn_rs.py` and `tools/test_world_rs.py` on all four volumes (6 and 25 each, all pass); piney-battle, piney-world and piney-event's suites; piney-game's event, town, party, entry, camera, boss, NPC, marker and arrival tests (133 pass), with `event_2_plays_to_the_scene_change`'s `entry 2 2 3 5` still at frame 15. field-game.md has the table.

**Still unknown:** what ccEntryEventMng's stack holds at sp+80 before its first entry (the stack's history), read only by a field party entry whose marker no evPos has; the port starts from the origin
