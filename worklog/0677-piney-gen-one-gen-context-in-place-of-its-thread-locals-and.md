---
number: 677
title: piney-gen: one Gen context in place of its thread-locals and DISCS; Vol is Volume
date: 2026-12-20
area: tooling, build
files: crates/piney-gen/src/context.rs, crates/piney-gen/src/volume.rs, crates/piney-gen/src/source.rs, crates/piney-build/src/lib.rs, crates/piney-build/src/build.rs, crates/piney-data/src/volume.rs
started: 2026-12-20T12:30:37-07:00
took: 24m
---

# 677. piney-gen: one Gen context in place of its thread-locals and DISCS; Vol is Volume

The generator's state is one value now, `piney_gen::context::Gen`, passed by
reference: the discs it reads (`Gen::use_disc`, a `PerVolume<Option<PathBuf>>`),
every cache, and the two accumulators the render step reads back (the
characters the text literals used, and the functions the emitter wrote).
Before, that was 20 thread-local statics in 14 `thread_local!` blocks across
carry, dtype, layout, locate, manifest, race, rtownpc, sinit, source, talk,
text, volume and xfer, plus a process-wide `Mutex<[Option<PathBuf>; 4]>`
(`DISCS`) set through `piney_build::use_disc`. Two of them (race's and
rtownpc's `FOUND`) were already dead: their address searches had moved onto
the context's memo while converting.

The caches are `context::Memo<K, V>`, a `RefCell<HashMap>` whose `get` holds
no borrow while making a value, so a value made from another of the same memo
(a carry made from an overlay's relocations) does not panic. A program's
`Ctx<'g>` carries `cx: &'g Gen`; the manifest's custom readers are `'static`
closures over `&Ctx`, so they take `c.cx` rather than capture one (`gen` is a
keyword in edition 2024, hence `Gen` and `cx`).

piney-gen's own `Vol` enum is gone for `piney_data::volume::Volume`, which
gained `tag()`/`from_tag()` ("INF", "MUT", "OUT", "QUA") in `VolumeInfo`. The
carry module's Rust module names (`mut_`) are a local `carry::module`.

piney-build makes one `Gen` per build (`build()`, on the worker thread; `Gen`
is not `Send` and need not be) and passes it to `infection_beside`,
`export_symbols`, `add_disc` and `port_files`; `image_data(cx, image)` names
the image's disc on the given one. piney-game names every disc it plays on
one `Gen` before making any image's data, as it did through the global, so a
later volume's data still finds Infection's disc whichever comes first;
`check_image` uses a fresh `Gen` per call (Infection then comes from `work/`,
as before when no disc was named). `content_agrees` in carry takes the
relocations instead of the context and overlay (clippy's eight arguments).

## Checked

Byte-compare against the committed output, all exit 0: `piney-gen gen
--check` (15.6 s, 553 MB), `carry --check` (14.5 s), `syms --check` (65 s).
piney-gen and piney-build tests pass, including
`a_later_volume_asks_for_infections_disc` (now on an explicit `Gen`), and
piney-game's `announcements_match_the_game` on all four volumes through
`check_image`. Workspace `cargo check --tests` and clippy on piney-gen,
piney-build, piney-data and piney-game are clean.

The rest of the plan item (a `record!` macro emitting `Load` and `Store` in
one field order, and dropping the Rust-literal serialiser once `registry` and
`stfroll` are in the build) is the next piece.

**Still unknown:** nothing
