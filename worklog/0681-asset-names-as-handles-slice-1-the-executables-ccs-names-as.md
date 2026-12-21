---
number: 681
title: Asset names as handles, slice 1: the executables' CCS names as constants, the per-frame lookups resolved once
date: 2026-12-20
area: build, tooling, render
files: crates/piney-gen/src/names.rs, crates/piney-data/src/names.rs, crates/piney-data/src/ccs.rs, crates/piney-world/src/systems/tobj.rs, crates/piney-world/src/systems/leaves.rs, crates/piney-world/src/systems/room_lights.rs, crates/piney-world/src/chara/body.rs
started: 2026-12-20T16:04:22-07:00
took: 2h 13m
---

# 681. Asset names as handles, slice 1: the executables' CCS names as constants, the per-frame lookups resolved once

The port named CCS objects, clumps and textures by string literals typed into the code (`"CMP_trall"`, `"DMY_marker01"`, `"OBJ_t0_l_foot"`), and several systems looked those strings up every frame. This slice makes two changes: the names become generated constants, and the per-frame lookups become typed ids resolved once, at load.

## The names, from the executables

`piney-gen` now writes `crates/piney-data/src/names.rs` (`piney_gen::names`). It scans every volume's main segment and every overlay in `xfer::SECTIONS` for NUL-terminated strings that start with one of the 14 CCS kind prefixes and hold only letters, digits, `_` and spaces. It writes one `pub const` per distinct name. Each constant's doc gives where the name was first found, as `/// INF GCMN.PRG:0x006ad308`. A constant's name is the string in upper case with spaces as `_`. Two strings that map to the same constant are an error, not a silent pick. The file holds 5402 constants, and `piney-gen gen --check` keeps it current.

The port used 1018 distinct CCS name literals. 881 of them are in the executables' string tables, and about 1224 uses across 132 files now go through `names::X`. The other 137 stay literal for now. Those are names the code builds at run time (`CMP_x101%c`, `CLT_x000c%d`), wildcard patterns (`OBJ_ex31leaf*`; the executables hold 32 such format or pattern strings themselves), substrings, and names that come from disc data rather than code. Documenting where each comes from is slice 2.

## Typed ids

`piney_data::ccs::ObjId` is a `NonZeroU32` object index. `Ccs` keeps a private name index, built at parse time (the first object of a name wins, as the linear search did), so `find_object` is O(1), and `Ccs::obj(name) -> Option<ObjId>` resolves a name once. The per-frame string lookups found by grep now hold ids:

- `systems/tobj.rs`: a `Made` struct replaces the tuple, carrying the runners' and cloths' ids.
- `systems/leaves.rs`: the leaf model's id is resolved in `new`.
- `systems/room_lights.rs`: each `RoomLight` holds its two objects' ids, resolved at push.
- `chara/body.rs`: `feet: Option<[ObjId; 2]>` and `feet_in`, used by `kite.rs` and `town/pc.rs`.

`chara/char.rs`'s `feet()` was left alone because it goes through `body.node(name)`, which matches differently.

## Checks

Behaviour is unchanged: every constant has the same value as the literal it replaced, and the id paths resolve the same object the string search did. Checks that passed:

- clippy on the whole workspace, all targets;
- `piney-gen gen --check`;
- unit tests for all 27 crates, one crate at a time;
- the harnesses `test_field_ambient_rs` (tobj), `test_dungeon_rt` (leaves, room lights) and `test_world_rs` (feet) on INF, and `test_world_rs` on MUT.

**Still unknown:**
- where each of the 137 port-only names comes from: built at run time, a pattern, a substring, or disc data
- whether the four remaining per-frame string lookups (piney-stream `draw_parts`, fieldui `hack.rs`'s crystals, `world.rs` `draw_boss`'s `Picture::Obj`, desktop mail `draw_photo`) can hold ids, with Scene and SceneFile carrying `ObjId` in place of `u32`
