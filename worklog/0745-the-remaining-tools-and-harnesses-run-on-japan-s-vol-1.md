---
number: 745
title: The remaining tools and harnesses run on Japan's Vol. 1
date: 2026-12-24
area: tooling, test, volumes
files: tools/dwarf1.py, tools/test_dwarf1.py, tools/vu.py, tools/evscript.py, tools/volume.py, tools/test_vu_rt.py, tools/test_mips_rt.py, tools/test_tables_rt.py, tools/test_evscript.py, tools/test_anim.py, tools/test_eemu_rs.py, tools/test_ccs.py, tools/test_fobj_rs.py, tools/test_battle.py, tools/test_battle_spawn_rs.py, tools/test_font.py, tools/test_foe_rs.py, tools/test_grunty_rs.py, tools/test_ride_rs.py
started: 2026-12-24T06:06:49-07:00
took: 40m
---

# 745. The remaining tools and harnesses run on Japan's Vol. 1

The tools and the harnesses that no earlier piece needed run on Japan's Vol. 1
now. No game code changed: every failure was an American assumption in a tool
or a test. What was learned about the disc:

## Its debug information names files where America's points at them

An `MW_overlay` record of American Infection lists its compile units by
reference (attribute 0x0142). Japan's Vol. 1 (`INFJ SLPS_251.21`) lists source
files by name instead (attribute 0x0038), 181 of them, none in two overlays.
`tools/dwarf1.py` read no reference and put all 4,398 units into the main
program, so `tools/tables.py` found no `enemyTbl` in `gcmn.prg` and no
`charTbl` in `demo.prg`.

A name is enough for 3,059 units. Two more carry an overlay's file name and lie
in the main program: inline functions of `eventarea.h` and `roottown.h`, among
the code of `world_man.cpp` (0x00199e30, 0x00199e40). The address decides
there. `test_dwarf1.py` checks that every piece of code at or above the
overlays' base (0x003e1780) is in an overlay, and none below it. That base was
the American 0x00400800 in two places of `dwarf1.py`; it is read from the
records now.

## Its relocations are there, its microcode labels are not undefined

The labels of the VU1 programs are undefined symbols in America's table
(section 0). Japan's keep the number of the section they came from. `vu.py`
asked for section 0 and found none of the 22 references; a label's value, 0 on
both, is what tells.

## The event scripts by their own numbers

`tools/evscript.py` named Japan's instructions by America's numbers, so
everything past 45 was wrong. It knows the older table now: 157 entries,
America's codes to 163 without 46, 47, 82, 99, 109, 129 and 152 ([[724]]), two
with another meaning (134 clears the party's conditions and 151 restores them)
and `entry_mc` with an operand less. All 156 cases, 38 conditions, 12 tags and
176 scripts agree with the game's own code stepping
over them. The disc's scripts hold 10,892 instructions and 1,762 messages,
against 13,515 and 1,993 in America.

## Files the disc lacks

`xp_flag.cmp`, the flag in the towns' squares, is not on it; the animation
tests take Aura there, the other loop that morphs. `elgx.cmp` is not either.
`DATA.BIN` has 951 scenes, America's 1,023.

Two tests stand aside on it: `test_font.py` models America's proportional
letters, and `test_desktop_rs.py`'s `test_kanji_japan` already holds the
Japanese ones against the game; `test_battle.py`'s check of the later American
discs has its own runs.

The harnesses never tried on the disc pass as they are: the lights, the
shadows, the listener, the merchants' camera, the morphs and the field's host.
`test_battle_spawn_rs.py` asked for a gimmick check that Vol. 1's code has not.
`test_race_rs.py` and `test_stfroll_rs.py` are later discs' own. What still
fails there is the staff roll of the desktop (`test_staffroll_rs.py`), whose
lines are laid out another way, and the sound.

**Still unknown:**
- the staff roll's layout on Vol. 1: 53 letters a line where America has 45
