---
number: 719
title: The Japanese discs against American Infection: the oldest engine and the nearest
date: 2026-12-23
area: volumes, decomp, tooling
files: plans/japanese.md
started: 2026-12-23T02:36:57-07:00
took: 4m
---

# 719. The Japanese discs against American Infection: the oldest engine and the nearest

The four Japanese discs were compared with American Infection to plan their
support ([the plan](../plans/japanese.md)). Two findings shape it.

**The engine's age is not the volume's number.** Each function of American
Infection was set beside the one of the same mangled name in each Japanese
program: all three of volumes 1-3 keep their symbols, DWARF and relocations.
Bytes say little, since the compilers differ (the Japanese build moves a
register with `paddub`, the American with `daddu`), so a function is "same"
when it makes the same calls (its relocations' symbols) and holds the same
numbers, its stack slots left out; "near" with the same calls and at most two
other numbers.

| overlay | program | same | near | differs | only US | only JP |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| gcmn | SLPS_251.21 | 930 | 192 | 1168 | 474 | 247 |
| gcmn | SLPS_251.43 | 1397 | 147 | 947 | 273 | 108 |
| gcmn | SLPS_251.58 | 2276 | 53 | 406 | 29 | 84 |
| main | SLPS_251.21 | 1763 | 130 | 295 | 53 | 58 |
| main | SLPS_251.58 | 2118 | 27 | 89 | 7 | 52 |

Japanese Vol. 3 is the nearest relative of American Vol. 1, and Japanese
Vol. 1 the oldest engine of the eight discs. A rule the port keys on "from
Mutation on" is therefore no rule of the Japanese Mutation or Outbreak by
itself. A moved struct member is enough to count as differing, so these are
upper bounds on changed rules.

**The tables can be found by name.** The generator's own sources hold 911
addresses in American Infection. 759 are named symbols, of which the Japanese
Vol. 1 has 629, Vol. 2 697 and Vol. 3 741; 151 are the compiler's unnamed
literals (`@123`, numbered anew in every build); one is no symbol. What
Vol. 1 has not is mostly not a renamed table but a missing one: no treasure
lists by server and element, no `boss04NormalActTbl` to `boss08...`, no
`streamTblE`.

Reading the generator's groups straight from the Japanese disc in place of
Infection's stopped at the first struct, `ccEffThunderData`, which that
program's DWARF does not have. So the types stay the American ones, and a
Japanese table has to be read into them by member name.

**Still unknown:**
- where Japanese Vol. 4 (`SLPS_252.02`, no symbols) stands in age among the American volumes
- how many of Vol. 1's 1,168 differing field functions hold another rule, and not only a moved member
