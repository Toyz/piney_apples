---
number: 722
title: Japanese Vol. 1 boots into its first town
date: 2026-12-23
area: volumes, ui, script, save
files: crates/piney-data/src/streams.rs, crates/piney-desktop/src/app/audio.rs, crates/piney-desktop/src/app/refusal.rs, crates/piney-desktop/src/draw/kanji/japan.rs, crates/piney-desktop/src/event/name_entry.rs, crates/piney-desktop/src/event/name_entry/frame.rs, crates/piney-desktop/src/event/name_entry/kanji_list.rs, crates/piney-desktop/src/event/name_entry/region.rs, crates/piney-event/src/vm/exec.rs, crates/piney-game/src/session/tests/no_cheese.rs, crates/piney-gen/src/japan/find.rs, crates/piney-gen/src/japan/infection-jp.tsv, crates/piney-gen/src/japan/mod.rs, docs/disc/japanese.md, docs/engine/japanese-vol1.md, plans/japanese.md, tools/test_desktop_apps_rs.py
started: 2026-12-23T06:25:53-07:00
took: 5h 59m
---

# 722. Japanese Vol. 1 boots into its first town

Japanese Vol. 1 (`INFJ`) runs from power-on to the first town in the port, in
its own text: the logos, the title, NEW GAME, the opening with its verses,
the ALTIMIT boot, the name entry, the mails, the board, LOG IN and Orca's
first talk in Mac Anu. It needs a debug build and `PINEY_UNFINISHED=1`; a
release still refuses the disc. What differs from American Infection is stated
on [How Japanese Vol. 1 differs](../docs/engine/japanese-vol1.md). This entry
is how it was found, and what misled.

Each file was compared function by function under its own name: the Japanese
code folded to expressions beside the American one, the differences read, the
rule put in the port, then the Japanese program run in `tools/eemu.py` beside
the port on the same presses. Eleven harnesses run on `infection-jp` now, and
the same files still run on the American discs.

## Three kinds of difference

A difference is the region's, the engine's age or this disc's alone, and
[[720]]'s `region()` and `revision()` name all three. Vol. 2's program was read
wherever the last two had to be told apart. Where a rule came out as "older
than American Infection", the harness found it before the reading did:

- **`ccEvent::CheckOperate` keeps the last operation tried** on Vols. 1 and 2
  (INFJ main 0x001aada0) and the first on every later program. Only
  `operateSet` differed, at the end of one long run of the top page. The port
  had that function three times; it is `piney_data::operate::check` now.
- The second lock of icons and commands, the mark for something new, held
  buttons in lists: all absent on both.

Vol. 1's reply window is an older state machine with a bug a player can meet:
leave a reply's page while the confirmation opens, and the next reply shows
its own title over the last one's body (`ResWindow_Control`, INFJ desktop.prg
0x003eb4f0). The port does it too.

## Numbers that are the disc's

What a disc numbers, the code names by number, and Vol. 1's numbers are its
own: 156 instructions for 163, 223 sound rows for 237, 106 scenes for 134. The
port keeps America's numbers for instructions and sounds and maps them at the
table. For scenes it asks by name (`piney_data::streams`), because each disc
orders them anew: `str7000`, the Chaos Gate's, is 92 here, 107 on American
Infection and 113 later. The music's switch and the Data Drain menu name them
by number as well.

The opening would not play at first, with "stream 0: not found": the count of
scenes was taken from the English table, which a Japanese disc has not.

## What misled

- **The font check found hundreds of wrong glyphs that were right.** Japan's
  `MakePacketStr` sends glyphs that are off the screen, America's does not;
  and the characters from 0x839f on are read from memory before the sheet, so
  what they draw is whatever lies there. No text on the disc has one. Two
  characters that texts do have, `∑` and `㎏`, are past the sheet too and
  come out as `ｎ` and `Ｎ`: three mails call a town "ｎタウン".
- **The light ball's generator.** `effElementGeneratorTbl` has 12 rows for
  13, and the first guess was that Vol. 1 has no such ball. It takes row 6
  (`ccLightBallElement::Init`, INFJ gcmn 0x004b02c0), which reads the same as
  America's row 12.
- **Where a member is.** The lock bits were read at Infection's offset in
  `ccEvent` (0x770, Vol. 1's 0x750), so the locks in a harness did nothing and
  the runs agreed. `tools/volume.py`'s `member` asks by the American offset
  and answers with the disc's own.

## Faults of the American port, found on the way

- START's menu drew its numbers with the letters of `ccKanji`. The game has
  a font of fixed cells for them (`menuFont`, a `ccFont` over `xasc00`).
- The mailer's four reply texts shared one alpha. The game keeps the first's
  apart from the other three's.
- **Outbreak and Quarantine refuse the movies of volumes 1 and 2 while the
  voices are Japanese**, in three windows, and grey their rows. The port
  played them. The harness of the whole Audio screen, new here, failed on
  those two discs in its first trial: they colour the rows where the earlier
  two write `#G`. Reading `StartStream` (OUT desktop.prg 0x00415e70) for the
  reason turned up a task nobody had named (0x00416040) and seven lines of
  `STR_STR_LOCK` the generator did not read.
- The port blanked the whole pad for the desktop in the two frames a menu
  takes to close. The game asks for that at 25 places only: the mailer's
  tests, and OK in three lists. The harness now closes a menu on 8 frames in
  100 and holds both sides to the same answer.

## Checks

On `infection-jp`: `test_demo_rs` (19), `test_save_init_rs`, `test_desktop_rs`
(21, with 1,144 strings of the disc's own in both sizes), `test_desktop_menu_rs`
(5), `test_desktop_apps_rs` (5, one skipped), `test_desktop_data_rs` (6),
`test_desktop_savemenu_rs`, `test_desktop_name_rs`, `test_toppage_rs` (6).

On the four American discs: 34 harnesses, 136 runs. `test_desktop_apps_rs`
failed on Outbreak and Quarantine (the movies above) and passes on all five
discs now; the desktop's others were run again after that. `piney-game`'s
suite passes whole, and with it `mode_off_plays_as_main_did`: a dungeon walk
on each American disc, frames, save, generators and sound, is what it was
before any of this.

That test and `no_rule_on_plays_as_main` had failed on main since
`56137a17`, unseen, because the suite was not run whole. The game had not
changed: they hash each frame's `Debug` text, and Modern's `finer` was a new
field in it, as [[693]]'s first try had been. The text is hashed without it
now.

**Still unknown:**
- the 27 instructions of Vol. 1's `Execute` that act differently, and with
  them the order of a notice's lines ("オルカのメンバーアドレス" comes out
  below "を入手した！" today): step 4 of
  [the plan](../plans/japanese.md)
- whether any script of Vol. 1 asks a question with a cursor (`emode` 3), whose
  place in the window was read only from the code
- what Vol. 1's Parody Mode scenes (`STREAM/STR1P.BIN`) show
