---
number: 704
title: Sizes a damaged file states are held against what it holds
date: 2026-12-21
area: format, disc, save, build
files: crates/piney-data/src/pack.rs, crates/piney-data/src/iso.rs, crates/piney-data/src/ps2card.rs, crates/piney-data/src/texture.rs, crates/piney-data/src/model.rs, crates/piney-data/src/anim.rs, crates/piney-build/src/build.rs, crates/piney-battle/src/tables.rs
started: 2026-12-21T19:57:26-07:00
took: 21m
---

# 704. Sizes a damaged file states are held against what it holds

A size a file states is held against what the file could hold before room is
made for it. A damaged or crafted file could ask for up to terabytes, which
ends the program rather than failing the read.

| reader | what was taken on trust | now |
| --- | --- | --- |
| `pack::Manifest::decode` | the entry and chunk counts, each chunk's length | no more than the bytes left could be; a chunk over `pack::MAX_CHUNK` (256 KB, which the builder cuts by) is an error |
| `iso::Iso::read_at`, a directory | an entry's length, to 4 GB | an entry past the image's end is an error |
| `ps2card::Card` | a chain's length, the cluster size, how much FAT there is | a chain longer than the card and clusters larger than it are errors; the FAT is read as far as the card has clusters |
| `model::decode`, `anim::read_keys` | vertex and key counts | as the manifest's counts |
| `texture::read` | the log2 sizes, to 255 | over 10 (the GS's 1024) is an error |

The four discs hold 35649 textures in the 5502 CCSF files of `DATA.BIN` and
`STREAM/`; the largest has a side of 512, so the last refuses none of them.

`piney-build` writes its chunk and file lengths through one checked conversion;
they were cut to 32 bits.

`battle::Tables::try_of` says which of the nine fixed-size tables is not of the
size the rules index, and the game's start calls it after `store::preload`.
That was what [[703]] left open.

## Checks

`a_manifest_that_lies_is_an_error`, `a_card_that_lies_is_an_error`,
`an_entry_past_the_end_is_an_error` and `a_key_count_that_lies_is_an_error`
give each reader a size no file could back. Twelve `.disc` files of real builds
have no chunk over the limit.

Clippy is clean over the workspace. The tests of data, build, battle, stream,
desktop, launcher and codex pass, piney-game's save states and conversion tests
(20; 2 ignored ones not run), and five harnesses on four volumes (20 runs):
battle, battle_items, battle_flow, anim and morph. The program goes on past the
tables with Infection's and Quarantine's image.

**Still unknown:** nothing. Every box of plans/rust-cleanup.md is ticked; its
section 5, performance, is a list to measure from, not a checklist.
