---
number: 682
title: Asset names as handles, slice 2: names after floats, the executables' patterns, the hack menu's crystals by id
date: 2026-12-20
area: build, tooling, ui
files: crates/piney-gen/src/names.rs, crates/piney-data/src/names.rs, crates/piney-fieldui/src/menus/hack.rs, crates/piney-world/src/systems/pieces.rs, crates/piney-world/src/systems/room_lights.rs
started: 2026-12-20T18:18:01-07:00
took: 33m
---

# 682. Asset names as handles, slice 2: names after floats, the executables' patterns, the hack menu's crystals by id

This entry finishes the plan's "Asset names as handles" item that [[681]] started. Three changes: the generator now finds names it was missing, the executables' wildcard patterns are generated as constants too, and the one port-side lookup left on a per-frame path now holds ids. The entry also records which name lookups stay as names, and why.

## Names the scanner missed

[[681]]'s scan took a name only where the byte before it was a NUL. Some strings follow a float or a pointer directly, with no NUL between them. INF SLUS_202.67's `OBJ_se1_6flo1` follows 20000.0f (`00 40 9c 46`, and 0x46 is `F`). Seventeen `ANM_?x1atc0` names in INF GCMN.PRG (for example `ANM_e2x1atc0` at 0x005db360) follow 1.0f, whose last byte `3f` is `?`. The scan now also tries each word boundary inside a run and takes the first place a valid name starts. That adds 20 names, including `EXT_t0` and MUT's `OBJ_xpart00`. Two port literals now use the new constants: piney-stream's `NO_Z_WRITE`, and a test.

## Patterns

The executables hold 33 strings with `*` or `%`. The 30 ending in `*` are the prefixes that `ccAnm::GetSubstAdrs` and `GetChunkAdrs` match (`OBJ_xdhon*`, `OBJ_0ps0*`, `OBJ_o_magma*`). They are now constants named with `_ANY` (`OBJ_XDHON_ANY`). The dungeon pieces and walls, the room lights, the magma sparks, the lakes' statues and the hack menu's crystals use them. The three `%` formats (`CLT_x000c%d`, `CMP_x101%c`, `DMY_omnpoint%.2d`) stay as Rust `format!` strings beside the code that builds them. The file holds 5452 constants.

## Ids on draw paths

The hack menu's `Draw` looked up `OBJ_xdhroll` and 48 crystal names every frame through `Anm::object_named`. That function rebuilds the animation's object list and compares strings, so it is not a hash lookup. The menu now finds them once in its constructor (`CrystalObjs`: the roll and each slot's off, on and on-f crystals, as `Option<ObjId>`). That is safe because the menu never changes its crystal animation.

The other name lookups that run each frame are ported game code asking by name, as the game itself does:
- `ccClump::GetObjAdrsF` through `Body::node`: hands, legs, breath, the boss's nodes;
- the boss's `Picture::Obj` names;
- the ending's rocks;
- `bgmBreed`'s `DMY_merchant6`.

Those stay as names so the port keeps the game's shape. Since [[681]], `Ccs::find_object` is a hash lookup. `ObjId` is the one id type: clumps, animations and models are all entries of the one object table, and the kind is already in the name's prefix, so separate `ClumpId` and `AnimId` types would only add conversions. The object maps inside `Scene` stay keyed by the raw `u32` index, because chunks store 0 for "none" and clump node slots must stay aligned.

Also fixed: [[681]] had put `Body::feet_in` between `Body::node`'s doc comment and `node` itself.

## What is left as literal

77 production literals are not in any executable:
- 31 are `format!` templates the port fills at run time (`MDL_{weapon}r`, as `ccMakeModelName` builds them; `DMY_marker{k:02}`; `OBJ_xdt_ico_{row}{k}_`).
- 6 are bare prefixes (`OBJ_`, `CMP_`, `OBJ_x`, `OBJ_xdt_cop_00_`).
- 12 are the executables' patterns written without the `*`, or members of one (`OBJ_0ps0`, `OBJ_se1_6roa`, `OBJ_xgsymb`).
- 5 are prefixes of names the executables hold (`ANM_ex4x` of `ANM_ex4xnut`, `MAT_sfp7bac` of `MAT_sfp7bac1`).
- 2, `MDL_cwdhsw02r` and `MDL_cwdhsw02l`, are `ccMakeModelName` of the weapon table's `cwdhsw02`.
- 1 is a doc comment's `DMY_markerNN`.
- That leaves 20, listed below.

105 more appear only in tests, which assert names the disc's files hold.

Checks:
- clippy on the whole workspace, and `cargo fmt`;
- `piney-gen gen --check`;
- unit tests for piney-gen, piney-data, piney-world, piney-fieldui and piney-stream;
- harnesses: test_fieldui_rs (INF), test_dungeon_rt (INF and MUT); piney-stream's fixture tests cover the stream change.

**Still unknown:**
- how the game reaches the 20 objects the port names but no executable holds, and no rule above explains. A guess is that each is reached through another chunk's reference rather than by name, which disassembling each caller would confirm or rule out. The 20:
  - `CLT_xasc00`, `CLT_xddcurs1`, `CLT_xgtcur00`, `CLT_xwindo00` (palettes beside `TEX_` names the code holds; perhaps the texture chunk's palette link);
  - `CLT_sd100o11c1`, `c2`, `CLT_sd200o19c1`, `c2` (the "c1"/"c2" twins of `DUNGEON::ChangeClut`, gp 0x003783a0);
  - `CMP_ex21mon1`-`3` (the code holds `ANM_ex21mon1`-`3`);
  - `CMP_trall3`, `CMP_trallex01`-`04`, `CMP_trallx` (the code holds only `CMP_trall`, `CMP_trall1`, `CMP_trall2`);
  - `MDL_wat00`, `MDL_sr2wat00`, `MDL_sr3wat00` (the code holds the `OBJ_` names; perhaps the Obj chunk's model word)
