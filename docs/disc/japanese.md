---
title: The Japanese discs
status: partial
volumes: all
covers: SLPS_251.21, SLPS_251.43, SLPS_251.58, SLPS_252.02, their DATA/GCMN.PRG and DATA/DATA.BIN; the eight programs' order
worklog: 719, 720
---

# The Japanese discs

The four games as they came out in Japan, and how their programs stand to the
American ones. The port knows these discs by name and does not play them yet
([the plan](../../plans/japanese.md)).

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

## Unknown

- Which of the rules between American Infection and Mutation Vol. 3 has.
- What Parody Mode's own streams and voices (`STREAM/STR1P.BIN` to
  `STR4P.BIN`, `VOICE/EVVOL1P.BIN` to `EVVOL4P.BIN`) hold. No American disc
  has them.
