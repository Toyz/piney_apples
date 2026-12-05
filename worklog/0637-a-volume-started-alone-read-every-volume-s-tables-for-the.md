---
number: 637
title: A volume started alone read every volume's tables for the pad log's card and panicked
date: 2026-12-05
area: save, build, test
files: crates/piney-game/src/lib.rs, crates/piney-desktop/src/card.rs, crates/piney-data/src/store.rs, docs/port/launcher.md
started: 2026-12-05T00:14:03-07:00
took: 1m
---

# 637. A volume started alone read every volume's tables for the pad log's card and panicked

Every Play on a single row of the Library panicked before the first frame, in 0.1.5 and 0.1.6, on Windows and Linux alike; only **Play .hack//** (no volume, the game's own four-part selector) started. The #83 reporter's four crash logs say it exactly: Infection asked for `work/data/mutation/TABLES/title.bin`, the other three for Infection's, at the path the release build was compiled in (`D:\a\piney_apples\...`), which a player never has.

## Cause

[[629]] made `padlog::Record::new` keep only the card's save files, listed by `piney_desktop::card::save_files`: each volume's `mcDirName` directories, read through `dir_name(v, n)` for all four volumes, which is `title::of(v)` for every `v`. A run with `--volume N` (what a row's Play passes, `job.rs`) registered only disc N with the store (`store::use_disc`), so the first other volume's title group fell back to the tools' copy under `work/` and panicked. The launcher mode registers all four discs, so it never showed; nor did any run on this machine, where `work/data` is there.

A second case hid behind it: a build of one disc. Even with a build's every disc registered, `save_files` still asked for the three volumes that are not there.

## Fix

- `piney-game`: a build's run takes all its discs as sources (`built`, every `volumes_in` disc), whether a volume is named or not; `--iso` still takes the one image.
- `piney-data`: `store::has_tables(v)`, a disc registered or the tools' copy there.
- `piney-desktop`: `save_files` and the import's `dothack_dirs` list the directories named by the volumes whose tables can be had. One disc's `mcDirName` cannot stand for all: INF's names the later three `BASLUS-00001DOTHACK` to `-00003` (placeholders, `docs/formats/save.md`), MUT on name all four for real. A disc names its own directory as every later disc does, so the discs had name every save their volumes read; `later_discs_name_each_save_directory_alike` holds that.

## Checked

With `work/` hidden (`bwrap --bind <empty dir> work`), a copy of the test build's card and `--volume N --shot`: the 0.1.6-era build panics for all four volumes with the reporter's messages; the fix reaches the title on all four, and on one-disc builds of Infection alone and Mutation alone (symlinked copies of the build with the other discs left out). `cargo test` for `card::`, `padlog`, `store` pass, including `only_the_saves_are_kept`.

The clock for this entry was started after the cause was found and the first fix tested, so `took:` undercounts.

**Still unknown:** nothing
