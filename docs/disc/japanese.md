---
title: The Japanese discs
status: partial
volumes: all
covers: SLPS_251.21, SLPS_251.43, SLPS_251.58, SLPS_252.02, their DATA/GCMN.PRG and DATA/DATA.BIN; the eight programs' order
worklog: 719, 720, 721, 722, 745, 749, 751, 754
---

# The Japanese discs

The four games as they came out in Japan, and how their programs stand to the
American ones. The port plays all four ([the plan](../../plans/japanese.md)). What
differs in the rules is on a page for each:
[Vol. 1](../engine/japanese-vol1.md), [Vol. 2](../engine/japanese-vol2.md),
[Vol. 3](../engine/japanese-vol3.md), [Vol. 4](../engine/japanese-vol4.md).

| | Vol. 1 | Vol. 2 | Vol. 3 | Vol. 4 |
| --- | --- | --- | --- | --- |
| title | Kansen Kakudai | Akusei Hen'i | Shinshoku Osen | Zettai Houi |
| the American game | Infection | Mutation | Outbreak | Quarantine |
| tag | `INFJ` | `MUTJ` | `OUTJ` | `QUAJ` |
| boot ELF (`SYSTEM.CNF`) | `SLPS_251.21` | `SLPS_251.43` | `SLPS_251.58` | `SLPS_252.02` |
| `VER` | 1.02 | 1.00 | 1.01 | 1.01 |
| image bytes | 1,988,231,168 | 2,470,608,896 | 3,152,773,120 | 3,904,634,880 |
| boot ELF bytes | 18,260,252 | 18,640,652 | 19,788,684 | 2,790,480 |
| symbols and DWARF | yes | yes | yes | none |
| `DATA/GCMN.PRG` bytes | 2,678,144 | 2,857,344 | 3,213,184 | 3,315,584 |
| its FNV-1a 64 | `bc2a7bb4a31003f2` | `55ab09a3163c4d73` | `2307c9a477fb1714` | `90f53d67f3344f48` |
| `DATA/DATA.BIN` bytes | 123,584,512 | 133,941,248 | 135,727,104 | 137,771,008 |
| `volumeNum` | 1 | 2 | 3 | not read |
| `charTbl` rows | 18 | 18 | 18 | 21 |

All are `VMODE = NTSC`. No two of the eight discs have a `GCMN.PRG` of one
size, so the size names the disc and the hash confirms it
(`Volume::identify`). `charTbl` is 1,656 bytes of 92 on Vols. 1 to 3 by its
symbol. Vol. 4's count is read off its loops: its overlay compares against 21
in 110 places and against 18 in 9, where Vol. 3's has 26 and 18.

## The order the programs were made in

Which of two programs is newer is not the volume's number. Each program's
field overlay was cut into runs of 12 instructions, with registers, call
targets and address halves dropped, and each row's runs looked up in every
other. In percent:

| runs of | JP1 | JP2 | US1 | JP3 | JP4 | US2 | US3 | US4 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| JP1 | 100 | 65.5 | 41.8 | 49.1 | 46.5 | 37.4 | 21.9 | 21.5 |
| JP2 | 60.4 | 100 | 57.1 | 66.0 | 63.4 | 51.0 | 30.1 | 29.7 |
| US1 | 34.5 | 50.9 | 100 | 66.0 | 62.6 | 76.0 | 43.7 | 43.7 |
| JP3 | 39.1 | 57.1 | 63.9 | 100 | 81.4 | 66.7 | 35.6 | 34.9 |
| JP4 | 36.0 | 53.2 | 58.8 | 78.9 | 100 | 70.8 | 37.1 | 37.4 |
| US2 | 28.4 | 41.9 | 69.9 | 63.4 | 69.3 | 100 | 49.4 | 48.7 |
| US3 | 17.3 | 25.7 | 41.8 | 35.2 | 37.8 | 51.4 | 100 | 87.4 |
| US4 | 16.8 | 25.1 | 41.3 | 34.1 | 37.7 | 50.2 | 86.4 | 100 |

The Japanese programs follow one another. American Infection is a branch off
them, and American Mutation comes after Japanese Vol. 4 as well as after
American Infection:

- Of the runs American Mutation has and American Infection has not, 44.0% are
  in Japanese Vol. 4, 26.4% in Vol. 3, 5.2% in Vol. 2 and 3.3% in Vol. 1.
- Of those American Infection has and American Mutation has not, 7.1% are
  in Vol. 4 and 24.0% in Vol. 3.

So where American Infection and Mutation follow two rules, Vols. 1 and 2 have
Infection's, Vol. 4 mostly has Mutation's, and Vol. 3 may have either: it has
to be read, rule by rule. The port keeps this order in
`piney_data::volume::Revision`: JP1, JP2, US1, JP3, JP4, US2, US3, US4.

A share of runs is a measure of likeness. It says nothing of any one rule.

## Vol. 1's classes

Both programs carry their DWARF, so what the game keeps can be compared
member by member. Of the 986 classes American Infection declares, Japanese
Vol. 1 declares 787 with the same members at the same offsets, 151 with others,
and has no 48. `ccChar` and `ccPlayer` are among the 787. The ones that say a rule is
another one (a member Vol. 1 has not, or has instead):

| class | only American | only Vol. 1 |
| --- | --- | --- |
| `ccEnemyParamData`, `ccBossParamData` | `Exdefense` (+0x64) | `itemRate`, at the same place |
| `ccSaveData` | `voice`, `mapMode`, `strWinMode`, `cameraMode` | |
| `ccGame` | `areaLevel`, `pauseFlag` | |
| `ccMenuCtrl` | `panelBure`, `panelFlash`, `settingKanjiSend`, `talkTradeFlag`, `talkLoopCnt`, `equipSpcNum`, `chatEquipStatus`, `chatEquip`, `dummyTarget` | |
| `ccSkill` | `successFlag`, `acFlag` | |
| `ccEnemy` | `drainFlag`, `virusFlag`, `enePart`, `drainCnt`, `damageCnt`, `crisisRate`, `lifeRate` | `part`, `pauseSW`, `cnt` |
| `ccEnemySkill` | `percentage` | |
| `ccEnemyG` | `goldPreHold` to `goldEscCnt`, twelve members | |
| `ccRtownPC` | `shopNum` | |
| `ccSpcChar` | `walkRunCnt` | |
| `Desktop_control` | `NewIcon`, `TmpCou`, `fl`, `IconPos`, `IconY`, `tmpIrot` | |
| `Acces_control` | `PhantomFlg`, `PhantomCharFlg`, `PhantomAnm`, `HideCharStr`, `ViewCharStr` | |
| `Web_control` | `WebFlg`, `NewWebNum` | |

`ccBoss` is 0x1020 bytes smaller, and every boss class after it moves by
that. Bosses 4 to 8 and Kyvia keep other state altogether (`m_actPattern`,
`m_patCount`, `m_bHighDrive` where the American ones have `m_patMode` and
`m_skillID`). Vol. 1's story ends at Skeith, the first of them, so these look
like earlier drafts the disc carries.

The two programs write their debug information differently. An overlay's
record (`MW_overlay`) lists its compile units by reference in America
(attribute 0x0142) and its source files by name on Vol. 1 (0x0038), so
`tools/dwarf1.py` puts a unit in an overlay by its file and its address. The
overlays load at 0x003e1780 there (America 0x00400800). The labels of the VU1
programs, undefined in America's symbol table, keep their section's number.

## Vol. 1 and 2's compiler

Vols. 1 and 2 were built by another CodeWarrior than the other six discs. It
copies a register with `paddub rd, rs, $zero`, a byte-wise parallel add, where
the others use `daddu rd, rs, $zero`:

| main and `GCMN.PRG` | `paddub` copies | `daddu` copies |
| --- | ---: | ---: |
| Vol. 1 | 36,917 | 4,345 |
| Vol. 2 | 38,769 | 4,332 |
| Vol. 3 | 2 | 47,622 |
| Vol. 4 | 2 | 50,127 |
| the American four | 2, 2, 0, 0 | 44,642 to 48,912 |

A reader of the code that follows a register has to take both for a copy.

## Vol. 1's tables

The port's generator names a table by its address in American Infection. For
Vol. 1 a list says where each of the 1,007 addresses it asks for is
(`crates/piney-gen/src/japan/infection-jp.tsv`, made by `piney-gen places
--volume INFJ` from the two programs): 708 by the table's own name, 93
unnamed ones by the function that uses them, 10 by hand, and 196 that Vol. 1
has not. A build reads the list, so it needs no American disc.

How many of a thing each program has:

| | American Infection | Vol. 1 |
| --- | ---: | ---: |
| items used on oneself or others, `itemR`, `itemU` | 24, 34 | 23, 30 |
| key and event items, `itemE` | 291 | 287 |
| weapons, by class from Twin Blade to Wavemaster | 82, 77, 97, 75, 74, 76 | 76, 69, 90, 68, 67, 68 |
| armour: head, body, hands, feet | 69, 68, 67, 68 | 68, 67, 66, 67 |
| bosses | 49 | 28 |
| boss skills | 61 | 17 |
| people | 175 | 158 |
| messages people say | 919 | 346 |
| mails | 326 | 320 |
| board threads | 63 | 58 |
| event areas, `eventAreaInfo` | 126 | 118 |
| tables of what party members say | 80 | 49 |
| tables of the bosses' weapon and dust objects, `WpInfo`, `DustInfo` | 110, 49 | 73, 39 |

Rules the tables alone show:

- Party members have 18 personalities where American Infection has 19, and in
  ten of the tables one line where that has three to choose from.
- A menu's words are 18 bytes each, nine full-width characters, where the
  American ones are 16 letters.
- The chat menu has one refusal (`chatMenuWarn`), no skill to use; American
  Infection has three.
- Four towns have landmarks and merchants; there is no crisis of a town and
  no fifth one.
- A dungeon has one set of large rooms, not two, and no save flag changes its
  type.
- `areaItemList` is 35 lists of items, seven to a server: one for each of the
  six field elements, and the seventh for story areas
  (`ccMenuCtrl::ItemBoxMenu`, INFJ gcmn 0x004f5c08). American Infection has 30,
  and lists of the chests' own (`ItemBoxList`, `DangerItemBoxList`,
  `SukaItemBoxList`), which Vol. 1 has not.
- The pause for a missing controller has no text.
- No action tables for the bosses after Magus, and other clips for Kyvia.
- One language: no second table of voices, streams or files. Parody Mode has
  its own streams instead (`streamTblp`, `str7000Tblp`).

## Parody Mode's scenes

Each volume has streams of its own for Parody Mode (`STREAM/STR1P.BIN` to
`STR4P.BIN`) and event voices (`VOICE/EVVOL1P.BIN` to `EVVOL4P.BIN`). The streams
are the story's scenes spoken anew, each as long as the story's; the first and the
last of a volume are plain copies on Vols. 2 to 4
(`parody_modes_scenes_are_the_storys_spoken_anew`).

## Unknown

- What the voice lines were for that no message plays: at 0x11d0000 of
  `EVVOL3.BIN`, 0x13ed800 of `EVVOL3P.BIN` and 0x3f83800 of `EVVOL3S.BIN` on
  Vol. 3, at 0x1371000 of `EVVOL4S.BIN` on Vol. 4.
