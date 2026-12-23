---
number: 721
title: Japanese Vol. 1's tables, from its own disc alone
date: 2026-12-23
area: disc, volumes, tooling
files: crates/piney-gen/src/japan/mod.rs, crates/piney-gen/src/japan/find.rs, crates/piney-gen/src/japan/infection-jp.tsv, crates/piney-gen/src/manifest.rs, crates/piney-eemu/src/cpu.rs, docs/disc/japanese.md, plans/japanese.md
started: 2026-12-23T05:05:40-07:00
took: 2h 20m
---

# 721. Japanese Vol. 1's tables, from its own disc alone

Every table the port reads now comes out of the Japanese Vol. 1 disc, from
that disc alone. A Japanese disc is still refused by the launcher and the
builder: the rules that read the tables are the next steps
(plans/japanese.md, step 3 on).

## A list of places instead of a carry

The three later American volumes find their tables by carrying Infection's
names to a stripped program at build time, which needs Infection's disc beside
them. A Japanese player has no American disc and [[720]] refuses a mix. The
plan was to commit American Infection's table names and look them up in the
Japanese symbols during a build. That fails for the compiler's own literals
(`@1810`), which are numbered anew in each program and are found only by
reading both.

The programs never change, so the search runs once: `piney-gen places --volume
INFJ` writes `crates/piney-gen/src/japan/infection-jp.tsv`, 1,007 addresses,
and a build reads that.

| found | rows |
| --- | ---: |
| by the table's name | 708 |
| a literal, by the function that uses it or the table that points at it | 93 |
| by hand, with the reason | 10 |
| not in Vol. 1 | 189, and 7 by hand |

A name alone was wrong three ways, each seen as nonsense in the output:

- Statics of several files share a name (`STR_YES`, `markPosTbl`): the first
  was taken for all. Both programs link the files in one order, so the k-th is
  the k-th while there are as many.
- `spcMsgPartyOut10` is a table in American Infection and a single record in
  Vol. 1. The rows' type in both programs' DWARF has to agree now.
- A literal matched on its use alone gave an empty buffer for the names
  `CheckName` refuses, whose code differs. That is one of the rows by hand.

## The compiler copies with another instruction

Field's hills came out as 8, 8, 8 where American Infection has 3, 5, 8, which
looked like another rule. It was not. Vol. 1's compiler moves a register with
`paddub rd, rs, $zero` where the American one uses `daddu`, and the reader that
follows registers through `SetMESH2` knew only `daddu`. The hills are the same.
Vol. 1 has 36,917 such copies in main and `GCMN.PRG` and 4,345 `daddu` ones,
Vol. 2 38,769 and 4,332; the other six discs have two or none. `program::moved` takes both, and the
interpreter (`piney-eemu` and `tools/eemu.py`) runs `paddub` as the parallel
saturating add it is.

## What the tables say

Sizes come from the volume's own symbols. Every entry was printed beside
American Infection's and the 709 that differ were read. Two more faults came
out of that: a menu's words are 18 bytes, nine full-width characters, and were
cut every 16; and `chatMenuWarn` has one row, not the six the American
`ChatMenu1` runs on into.

The counts and the rules that show are in
[the Japanese discs](../docs/disc/japanese.md). In short: fewer items, 28
bosses of 49, 118 event areas of 126, 346 spoken messages of 919, four towns
with landmarks, one language, one set of large dungeon rooms, no lists for the
chests by element. The bosses after Magus have no action tables.

## What holds it

- `japan::tests::a_japanese_disc_needs_no_other` makes every table from the
  image with no other disc named, checks that no other program or DWARF was
  opened, and gets the bytes that American Infection's types give.
- `japan::tests::the_list_is_what_the_finder_finds` runs the search again.
- The four American volumes' files are byte for byte what they were, so no
  build has to be made again.
- `tools/test_eemu_rs.py` fuzzes `paddub` in both interpreters against each
  other. It passes on the four American volumes with `test_anim`,
  `test_dungeon`, `test_dungeon_rs`, `test_dungeon_rt`, `test_field_rs` and
  `test_world_rs`, 28 runs.

**Still unknown:**
- which of Vol. 1's differing tables follow from another rule in the code that
  reads them; each is read when the port gets that rule (plans/japanese.md,
  step 4)
- whether the 93 literals found by their use are all the right ones: they were
  read beside American Infection's and look right, but only the running program
  settles it
