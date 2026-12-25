---
number: 750
title: Japan's Vol. 2: its tables and rules, held against its own code
date: 2026-12-24
area: volumes, battle, world, tooling
files: crates/piney-gen/src/japan/mutation-jp.tsv, crates/piney-data/src/volume.rs, crates/piney-battle/src/rules/restock.rs, crates/piney-desktop/src/draw/shadow/vu1.rs, crates/piney-data/src/save.rs, tools/fold.py, tools/volume.py
started: 2026-12-24T10:32:08-07:00
took: 5h 10m
---

# 750. Japan's Vol. 2: its tables and rules, held against its own code

Japan's Vol. 2 (MUTJ `SLPS_251.43`) has its tables in the port and its rules
beside them, each held against the disc's own code. It is not playable yet: its
story has not been run.

## Where it stands

Three programs were folded to plain statements and compared function by function
(`tools/fold.py`, below): INFJ, MUTJ and INF. MUTJ was built between the other two. The party's AI, the
foes' thinking, the menus' insides and the event codes are INF's; the lettering,
the menus' look, the staff roll and the title are INFJ's; Innis, Magus and Cubia
are America's Mutation's with parts missing. So a rule that [[720]] to [[747]]
had put under `first()` had to be read again: it is `first()` (INFJ alone),
`early()` (both), or neither. [How it differs](../docs/engine/japanese-vol2.md)
says which, part by part.

The tables come from the disc by 1,026 places (`japan/mutation-jp.tsv`), found by
name, since MUTJ has its symbols. `piney-gen` checks them as it does INFJ's.

## What was wrong elsewhere

Reading a second Japanese disc showed faults in what was already pushed:

- **A town's door on Vol. 1.** `ccSetupGameCtrl` refills the party's kits and
  puts back the trades as the scene changes, and each disc has its own cases
  (`rules/restock.rs`). The port ran America's on Vol. 1. There a town refills
  both at any change, a field does when entered from a town, a dungeon never
  does; all 16 trades go back in order, without a draw.
- **Towns and story maps held statics "borrowed" from Infection.** They were the
  disc's own all along but for the arena's reflection, which on INFJ is one of
  the objects. The field is gone.
- **An open edge in a shadow.** `mc_DrawShadow1` stores three flags below the
  directions before the first is ready: what the last program left in the MAC
  flag and in `vf18`. No American model reads them. Two knives of MUTJ do
  (`cw1hsw10`, `cwdhkn08`), so `Vu1Carry` now follows both registers.
- **The option bytes.** `mapMode` is at +0x842c on MUTJ, which is `voice` in
  America: the hidden map of a town would have asked for English voices.
  `save::offset::option` says where each disc has each, and a Japanese disc
  speaks Japanese whatever the save holds.

## What looked wrong and was not

Most failures were the harness's. The ones worth keeping:

- Kite in Parody Mode came out with 1467 HP for the port's 945. `NewGame` keeps
  his own level in `levelBackup` and `InitSpcParam` counts up from it. The
  harness runs the two in different machines and lost the global, so the game
  counted from 0. His own level is 30, the number America's code names.
- Area 47's stairs seemed to lead to field 10. `Enter` asks `volumeNum`, which
  the harness had set to 1. With the disc's 2 they lead to field 9.
- `SetEventData` has no upper bound on Vol. 1. None of its 82 dungeons has a warp
  row that would need one.

## The disc's own faults, kept

- A message whose sender has left the party's bus keeps its slot. There are 16
  in an area.
- A chest in a deep dungeon of high level can read past the end of its list of
  items.

## A tool for the next two

`tools/fold.py` is what the scratch scripts of this and the earlier Japanese
entries became. It follows each register through a function's blocks and writes a
line only where something happens, and it takes the names of members, bit fields
and globals from the disc's debug types: `if this.manualSW`,
`saveData.talkNum[1]`, `this.chatRequest = 1`. A class whose members moved is
then no difference, which had been most of the noise. `sort` puts every function
of a disc beside those of others:

| MUTJ | as INFJ and INF | as INFJ | as INF | its own |
| --- | ---: | ---: | ---: | ---: |
| main | 1,625 | 414 | 101 | 146 |
| gcmn | 1,068 | 454 | 428 | 647 |
| desktop, toppage, demo | 251 | 120 | 6 | 28 |

The same for Japan's Vol. 3 (`SLPS_251.58`), not begun, against INF and MUTJ:
3,390 as both, 1,377 as INF, 190 as MUTJ, 544 its own, and 112 or more of those
are America's Mutation's. It should be about a third of the work.

It does not know what a value in a register of another type is, reads a union by
its last member that fits, and shows vector code as it stands.

## What was run

91 harnesses compare something on MUTJ: 654 tests, all passing in one run on the
final code. Three more skip it (`test_battle` and `test_font` hold America's rules
in Python, `test_cinema_rs` the bars this disc has not), and `test_piros_rs` and
`test_stream_rs` print records for the Rust tests. The 60 harnesses this work
touched were run again on the five other discs, 300 runs with no failure. In the
first try at that the guard refused 242 of them for want of memory, and the
script had written the last run's "OK" beside the refusal; it now waits, and
clears the old log first. The whole `piney-game` suite (438) and the tests of every
crate touched pass.

**Still unknown:**
- whether the disc's story plays to its end: its events, its bosses in their
  places and its staff roll have not been run
- whether its save goes out and back as the disc writes it, and what a cleared
  Vol. 1 save brings into it
