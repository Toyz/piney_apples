---
number: 629
title: The pad log keeps only the saves of the save folder, not everything in it
date: 2026-12-02
area: save, tooling
files: crates/piney-game/src/padlog.rs, crates/piney-desktop/src/card.rs, README.md
started: 2026-12-02T08:40:09-07:00
took: 2m
---

# 629. The pad log keeps only the saves of the save folder, not everything in it

A player reported the game chugging the CPU at start, and found the trigger
themselves: they had set the launcher's save folder to the folder that also
held their four disc images. With the saves back in the default folder it
went away. It was a port bug, not their setup: `padlog::Record::new`, which
every windowed run calls at power-on so that the console's `pad_log` can
later write the card as it was beside the log (added in 281eb1f), walked the whole card folder
recursively and read every file into memory. A save folder holding four ISOs
meant reading several gigabytes, and keeping them in RAM for the whole run,
before the first frame. (This may also be what the Windows report of a
7.2 GB resident game was; that player has not said where their saves are.)

The games only ever touch two kinds of file on the card (`card.rs`'s
`ccMcard` seam): a save directory named by `mcDirName[vol - 1]` of the disc
(`INF SLUS_202.67:0x00306be0`, volumes 1-4), its index file of the same
name inside it, and its slots `dhdata01` to `dhdata12`. The new
`piney_desktop::card::save_files(card)` lists exactly those that exist,
over every disc's names for all four volumes (deduplicated), by path under
the card; `Record::new` reads only them. The replay side (`--replay FILE`
copying `FILE.card`) is unchanged: that folder now holds only the saves.

Held by `padlog::tests::only_the_saves_are_kept`: a Mutation save directory
with its index, slot 12 and a stray `notes.txt`, plus a 1 MiB `disc.iso` and
a nested `games/more/disc.iso` beside it; the record keeps the index and the
slot only. `a_kept_run_reads_back` now uses a real save directory and slot
name. The README's pad log paragraph says the `.card` folder holds only the
saves.

**Still unknown:** nothing. Measured on no real folder of discs: the test holds the rule with a 1 MiB stand-in and a nested folder.
