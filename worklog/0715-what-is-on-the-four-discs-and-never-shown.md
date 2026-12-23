---
number: 715
title: What is on the four discs and never shown
date: 2026-12-23
area: content, disc
files: docs/content/unused.md, crates/piney-codex/examples/unreached.rs
started: 2026-12-22T21:41:43-07:00
took: 1h 15m
---

# 715. What is on the four discs and never shown

How little unused content the four discs hold, and what there is. The results
are on `docs/content/unused.md`; this is how they were
found, and where a first answer was wrong.

## Files

Every `DATA.BIN` member is opened by name through one lookup, `searchFname`.
So a member is unused when its name is nowhere in the programs. Each index
name was searched in every spelling, outside the index, and each hit followed
to what points at it (words, `lui`/`addiu` pairs; an overlay's addresses from
its `MWo3` header). Two places build a name from parts, the gate-hacked
cameras and the field backgrounds, and both were run over all their inputs.
Nothing was spelled and pointed at by nothing, on any disc.

## Inside the files

Animations and models are asked for by name too, so the same search works on
them: every `ANM_` name of the boss and town files against every string of the
programs. A name found is only a name found. For the boss attacks' name
pictures the calls were read as well, which is how rows 20 and 61 of
`_g_cinemaSkillName` turned out to have a picture in the file, no texture in
the table and no caller.

The developers' notes sit in `BossSkillTbl`'s help text field, which players'
skills use and boss attacks do not.

## Items and enemies

`piney-codex` already lists where each item comes from, so
`examples/unreached.rs` asks it for the items without a source on any volume.
Two corrections were needed before the answer was right:

- It has no source for three things: the Flag Race's prizes, the Grunty foods
  (`GetFood()`, by the field's and dungeon's type) and the breeder's Grunty
  Flute. The example adds them; the launcher's Database still lacks them.
- The first list had 31 weapons. Twenty are what a member starts out wearing
  (Mia's 8 Phase Sword, Orca's Ends of Earth), which `Codex::members` holds.
  Eleven are left.

The enemies were counted from `ccEnemyListInfo`'s 35 lists, the event scripts'
entries and the forms a drain leaves, over all of a disc's lists (90 of 303 on
Infection). `Codex` counts only the servers a volume opens, so its number is
higher (141).

## The Japanese discs

They hold the same debug menu with nothing in it and the same empty print
functions, so the American release was not stripped of tools. Volumes 1 and 2
have an earlier list of boss attacks with working names, and Infection an
older Carmina Gade with street floors that no later disc has.

**Still unknown:**
- which voice lines no message plays
- what switches on `ccStream::PrtDebugStatus` and `ccCam::SetMatrix_PosRotXYZDebug`
- whether Fidchell's Ice Storm using Skeith's row 2 and not its own row 15 is a slip or a choice
