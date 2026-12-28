---
number: 838
title: Tables of another version are told by a digest, not by a number
date: 2026-12-27
area: build, tooling, test
files: crates/piney-data/src/store.rs, crates/piney-data/src/pack.rs, crates/piney-data/src/tables/made.rs, crates/piney-build/src/stamp.rs, crates/piney-gen/src/main.rs, crates/piney-gen/src/render.rs
took: 33m
---

# 838. Tables of another version are told by a digest, not by a number

Issue 113 reported that Infection's `stream` and `field` tables no longer
decode since 143ab314 and 546fe7e9: `71097 bytes, at 53755 wanting 3019905370
more` and `30759 bytes, at 28200 wanting 1291845632 more`. The decoder is
right. The files were made by a generator from before those commits and read by
the types after them. The generator of 6d54cebd, the commit before, makes
`stream.bin` of 71097 bytes and `field.bin` of 30759 for Infection, and
`store::tests::every_group_round_trips` on main fails on them with the issue's
first message, number for number. Today's are 71623 and 30803 bytes.

Three faults of ours made that possible.

**The version was a number raised by hand.** `pack::DATA_VERSION` went to 37
on 2026-12-23 (4076ea28). On 12-25 143ab314 gave `field::TablesFile` its
`rows3` and 546fe7e9 changed `stream`, and neither raised it. Releases were
not hurt: 0.1.16 has 36, 0.1.17 has 37 with both changes in it. A build made
from the source between those days counted as current ever after. The tools'
copy in `work/data` had no version at all.

A volume's tables now have a digest (`store::digest`, FNV-1a 64 of each
group's file in `NAMES`' order), which `piney-gen gen` writes into
`tables/made.rs` as `MADE`. `PINEY/VERSION`, the build's stamp and
`work/data/<volume>/VERSION` hold it, and data with another is made again, or
said to be another version's. No one has to remember anything: other tables
are another digest. It is a volume's own, so a change to a Japanese disc's
tables does not make an American build again. A hash of the types' shape was
the other way; it would not see new values in the same shape.

A build up to 0.1.18 says only `37`. Its tables are then asked for their
digest, which takes 22 ms for four discs, so a player's build that is right is
not made again. Held against two builds here: one of 0.1.18's days with all
four American discs is current on all four, one of 2026-12-23 with Japan's
Vol. 1 is not.

**`gen` wanted all eight discs.** Since the Japanese volumes joined
`volume::READ`, a missing one ended the run before a file was written, so
whoever has the American discs only could not make the tools' copy again. It
now makes the tables of the discs that are there. The types are of all eight
together and stay as they are without one.

**`gen` would have broken the build.** `sjis::has` was written by hand into
the generated `tables/sjis.rs` in cb7342cd, and the next run took it out. The
generator writes it now, and `gen --check` finds every file current.

`gen --group G` refuses among tables of another version, since the digest
beside them would then vouch for groups it did not make. Tests:
`pack::tests::data_is_told_by_its_tables`,
`store::tests::tables_of_another_version_are_named` and
`a_digest_is_of_every_table`, and `stamp::tests::other_formats_are_stale` and
`an_older_stamp_names_its_discs`.

CI failed once meanwhile on `a_call_that_fails_does_nothing` in piney-mods,
which compares whole books of rules: a mod of another test beside it, on by
default, had come into the book between the two. That mod waits for the story's
end now, which no other test has happen.

**Still unknown:** nothing
