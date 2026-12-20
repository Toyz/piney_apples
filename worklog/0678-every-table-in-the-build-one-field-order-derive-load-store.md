---
number: 678
title: Every table in the build, one field order: #[derive(Load, Store)]
date: 2026-12-20
area: tooling, build, test
files: crates/piney-derive/src/lib.rs, crates/piney-data/src/store.rs, crates/piney-gen/src/placement/mod.rs, crates/piney-data/src/dungeon/mod.rs, crates/piney-data/src/field/mod.rs, crates/piney-gen/src/render.rs
started: 2026-12-20T12:55:03-07:00
took: 30m
---

# 678. Every table in the build, one field order: #[derive(Load, Store)]

Every table the port reads now comes from the build, and the field order of
each build file is written once: on the type, through `#[derive(Load,
Store)]` from a new proc-macro crate, `piney-derive`.

## Registry and stfroll into the build; one serialiser

`registry` (the Event NPC's Item List, MUT on) and `stfroll` (Quarantine's
field staff roll) were the last two generator groups still rendered as Rust
literals in `crates/piney-data/src/tables/`. They joined the others in
`PINEY/TABLES/` (commit 0a38f9cb), which retired the generator's second
serialiser: `Layout::emit`, the `Emitter` that hoisted repeated parts into
consts, `float_literal`, the literal half of `render` (about 175 lines) and
the `IN_BUILD` list. Registry's three accessors became its fields
(`piney-fieldui`'s Item List). The data version went to 36 because the build
gains two files. `stfroll.rs` lost 633 lines of literals.

## One field order: the derive

Before this, two things had to agree by hand. The generated types carried a
spelled-out `impl Load` beside each struct (2,445 lines across the 27
generated modules). The six placement groups (area, dungeon, field, sound,
statics, setbl) were worse: piney-data's hand-written `Load` impls read
fields in one order, and piney-gen's placement writers pushed raw words
through an `Out` byte buffer in an order that matched only by care, with
comments like "id, pri, then the nine attrs".

`piney_data::store` now has a `Store` trait beside `Load`, implemented for
the primitives, text, slices, `Vec`, arrays, `Option`, references and 2- and
3-tuples. `piney-derive` derives both for a struct (fields in declaration
order) and an enum: `#[store(u8)]` or `#[store(u32)]` writes a tag, which is
the variant's `= n`, its `#[store(tag = n)]`, or one past the variant before.
`#[store(name)]` writes the variant's name (the generated function enums
such as `EntryFunc`). A field with `#[store(as = u32)]` is cast (the area
word's `slot: usize`). The derive refers to `::piney_data::store`, so
piney-data names itself with `extern crate self as piney_data`. I used syn 2
with its default features. syn 2 was already in the lock; serde_derive is on
syn 3.

The plan said a `record!` macro. A derive does the same job, and it leaves
the hand-written types as ordinary Rust that rustfmt and the IDE still see.

The placement writers now build the piney-data values and call
`store::to_bytes`. Their `&'static` text and rows come from
`placement::keep`/`keep_rows` (`String::leak`/`Vec::leak`). That is about
1.6 MB across the four volumes, once per build, which matches how the store
keeps what it reads. `Out` is gone.

Dungeon and field share arrays by index: room tables, story dungeons' rows
and fog tables in one, object rows in the other. Each now has a derived
`TablesFile` that is the file as laid out, with `EditAt`, `FogBlockAt` and
`ObjectTableAt` holding the indexes. `Tables`' `Load` is
`TablesFile::load(r).resolve()`. setbl's file type moved from piney-audio to
`piney_data::sound::Setbl`, together with `SeNt`, which piney-audio
re-exports. statics' `Statics` became public, and `GIM_PATTERNS` and
`ROTATIONS` name `Gim` and `Rotation` instead of numbers.
`placement::GROUPS` is now a `Placement { name, ty, make }` list. `ty` is the
piney-data file type, which the generated `tables::reload` dispatch uses.

A few readers that used to fall back now panic through `Reader::bad`: an
unknown `DrawPass`, `Position` or `SaveFlag` tag. Previously such a tag read
as `Other`, `None` or `RandomPath`. No file has such a tag, since the
writers only ever wrote the canonical ones.

## Checked

- **Byte-compare.** `piney-gen gen --check` is current after each group was
  converted (area, sound, setbl, statics, dungeon, field) and after the
  generated modules moved to the derives. All 124 `work/data/*/TABLES/*.bin`
  files are unchanged, so the typed writers produce the bytes the `Out`
  writers did. `carry --check` is current.
- **Round trip.** The new test `store::tests::every_group_round_trips` reads
  each of the 124 files through its type with the generated
  `tables::reload` and stores it again. Every one gives the same bytes with
  nothing left over. `each_group_has_its_own_id` now lists `registry`,
  `stfroll` and `Setbl`; it would have failed after the first commit.
- **Tests.** piney-data, piney-audio, piney-gen, piney-build and
  piney-derive all pass.
- **Harnesses.** `test_area_rs`, `test_dungeon_rs`, `test_field_rs` and
  `test_sound_rs` pass on OUT. `test_stfroll_rs` passes on QUA, and
  `test_fieldui_talk_rs` EventNpcPages passes on MUT.

**Still unknown:** nothing
