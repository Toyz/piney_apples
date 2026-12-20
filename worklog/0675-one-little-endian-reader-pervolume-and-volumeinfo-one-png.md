---
number: 675
title: One little-endian reader, PerVolume and VolumeInfo, one PNG writer
date: 2026-12-20
area: engine, build, tooling, test, volumes
files: crates/piney-data/src/le.rs, crates/piney-data/src/volume.rs, crates/piney-data/src/png.rs, crates/piney-data/src/store.rs, crates/piney-gen/src/render.rs
started: 2026-12-19T19:50:28-07:00
took: 4h 26m
---

# 675. One little-endian reader, PerVolume and VolumeInfo, one PNG writer

Every little-endian read in the workspace now goes through one trait, `piney_data::le::Le` ([[crates/piney-data/src/le.rs]]). Volume-indexed data goes through `PerVolume<T>`, and each volume's fixed facts sit in one `VolumeInfo` table. The four PNG writers are one, `piney_data::png::encode`. Across 184 files the diff is 1152 lines added and 1179 removed.

## The reader

`Le` is implemented for `[u8]`. Each read comes in the spelling its call site needs:

- `read_le::<T>(at)` panics past the end, the same way indexing does. That is what the copies did.
- `get_le` returns `None` past the end.
- `try_le` returns this crate's format error.
- `try_slice` and `try_array` read raw bytes and fail the same way.
- `le_iter` reads every whole value from the start, in order.

A sealed `Value` trait covers u8 to u128 and f32. Each value is read with `first_chunk`, so no `try_into().unwrap()` is left in any read path. `le::Reader` walks a buffer front to back; pack.rs's own `.disc` manifest reader is gone in favour of it.

The trait's methods could not be called `le`, because `PartialOrd::le` is in the prelude and arrays and slices implement it, so `b.le::<u16>(0)` resolves to the comparison. Hence `read_le`.

## What it replaced

Before this change there were 167 `from_le_bytes` calls in 73 files. 13 are left. Each of those builds a number out of an array it already holds (a colour, a register, a test literal) and does not read at an offset. The one in `piney-controls`' HID descriptor is in a crate that does not depend on piney-data.

`try_into().unwrap()` went from 99 sites to 14. Those 14 are slice-to-array conversions of whole files and test vectors, not reads.

These named copies are gone:

- piney-data's crate-private `Bytes` trait (the `u8_at` to `f32_at` and `slice_at` methods, 267 calls);
- `ps2card::u32_at`;
- desktop `frames::u32_at`;
- event elf's `u16_at` / `u32_at`;
- battle `param::le16` / `le32`, used by param and breath;
- piney-gen's `elf`, `dwarf` and `placement/sound` `u16_at` / `u32_at` / `i32_at`, and `placement/area`'s `words4`.

Closures that only renamed a read (hd.rs's three `u16_at` sets, eff.rs, dust, weapon, breath, stream file, cloud, dungeon, ee_run and others) are inlined. Closures that do their own index maths, such as program.rs's `w(k)` for word k and foe's `word(k)` from `q`, keep their names, because inlining them gave `4 * 2` and `q + 0`.

piney-gen's renderer now writes the bit-field reads in the generated `types.rs` as `b.read_le::<T>(at)`, with the `Le` import in its header.

`piney-gen gen --check` reports every generated file current, `classes.rs` and all of `tables/` included. `carry --check` and `syms --check` are current on MUT, OUT and QUA. So piney-gen's own converted readers (DWARF, ELF, layout, placement, xfer, carry, syms) read exactly what they read before.

## PerVolume, VolumeInfo, later

`PerVolume<T>` is `[T; 4]` indexed by `Volume`, with `new`, `from_fn`, `iter`, `values` and serde `transparent`, so a saved one keeps the array's format. It replaces these 4-element arrays indexed with `v as usize`:

- store's disc paths and its group slots. Each group's row was `[Slot; 5]` with a magic `SHARED = 4`; it is now a `Slots { each: PerVolume<Slot>, shared }`;
- event's parsed scripts (`[OnceLock; 4]`);
- desktop's `WEBNEWS_ANM`;
- the game's launcher discs;
- the launcher library's discs and built flags;
- the build job's per-disc progress.

The game's launcher cursor and its chosen row are now a `Volume` rather than a row number. The memo file keeps the row number, through `Volume::index`.

Battle entry's two-element `CCS_NAME_BUFFER`, indexed by `volume as usize`, is now its two match arms (INF 0x006a7b78, MUT 0x006dd8c0, from `@1781` at INF main 0x003781b0 and MUT 0x0038b150).

`VolumeInfo` holds each volume's title, name, executable, `work/` folder, `GCMN.PRG` length and hash, and `charTbl` row count, in one `PerVolume` table. `Volume::detect`, `title`, `name`, `executable`, `characters` and the new `dir` all read it, in place of four separate matches and the old `GCMN` array. All ten copies of `["infection", "mutation", "outbreak", "quarantine"]` in tests and the build now read `Volume::dir`.

Some `v as usize` stays, on purpose:

- `classes.rs` is generated, and its lookups are `const fn`, which cannot use `Index`;
- piney-build's index into piney-gen's own `VOLUMES` waits for the piney-gen item, which makes `Vol` into `Volume`;
- event's and the launcher's `FRIENDSHIP_CAP` is the game's own table, keyed by `volumeNum`.

`VolumeRules` did not become a struct. The 123 volume checks are each a one-off behaviour difference (a range, a frame count, a message), and a struct naming each one would be a grab bag. What they share is the engine generation. So:

- `Volume::later()` (from Mutation on) replaces every `!= Volume::Inf`, 95 sites. 27 of those are party/ai's `later` checks.
- `matches!(v, Out | Qua)` became `v >= Volume::Out`, and `Inf | Mut` became `v < Volume::Out`. `Volume` was already `Ord` in release order.
- `== Volume::Inf` reads plainly and stays.

## Checks

`cargo check` and `cargo clippy --workspace --all-targets` are clean, and `cargo fmt` was run. The new `le` unit tests cover reads, the ends, the iterator and the reader. Unit tests pass for 19 crates: data, battle, effect, world, stream, audio, desktop, eemu, demo, event, gen, build, launcher, fieldui, codex, mpeg, gs, rules and viewer. The targeted piney-game tests (mode::launcher, extra::webp, extra::states and extra::console) pass too, 24 of them.

The harnesses ran on all four volumes, 280 runs, and every one passed. That is every `tools/test_*_rs.py` except the eleven boss harnesses, boss_effect, bosscam, merchcam, evcam, camera_shake, staffroll and stfroll, none of whose code this change touches. Inside them, 540 Python tests ran per volume. 55 were skipped, as each harness skips what its disc does not have. The set took 3 h 48 min on 4 cores.

**Still unknown:** nothing
