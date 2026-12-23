# The Japanese discs

Status: measured, step 1 next. Written 2026-12-23.

The port plays the four North American discs. This adds the four Japanese
ones, with the game each of them is, not the American game with Japanese
text. PAL discs come later and should fit the same shape.

| volume | disc | program | symbols, DWARF, relocations |
| --- | --- | --- | --- |
| 1, Kansen Kakudai (Infection) | SLPS-25121 | `SLPS_251.21` | yes |
| 2, Akusei Hen'i (Mutation) | SLPS-25143 | `SLPS_251.43` | yes |
| 3, Shinshoku Osen (Outbreak) | SLPS-25158 | `SLPS_251.58` | yes |
| 4, Zettai Houi (Quarantine) | SLPS-25202 | `SLPS_252.02` | none |

## What the owner asked for

- The region is read off each disc.
- Every disc of one build is of one region. A mix is refused, in plain words.
- Each region is its own build. No build holds two.

## What was measured

American Infection against each Japanese program, function by function under
its own name, by the calls it makes and the numbers in it (the two were built
by different compilers, so the bytes say little; worklog 719):

| field overlay (`gcmn`) | same | near | differs | only US | only JP |
| --- | ---: | ---: | ---: | ---: | ---: |
| Japanese Vol. 1 | 930 | 192 | 1168 | 474 | 247 |
| Japanese Vol. 2 | 1397 | 147 | 947 | 273 | 108 |
| Japanese Vol. 3 | 2276 | 53 | 406 | 29 | 84 |

So the engine's age is not the volume's number. American Infection was made
after Japanese Vol. 3, and that is its nearest relative. Japanese Vol. 1 is
the oldest engine of all: it has no treasure lists by server and element
(`ItemBoxList`, `DangerItemBoxList`, `SukaItemBoxList`, `idolSubItemList`),
no action tables for the fourth to eighth bosses, and Kyvia's parts are other
classes.

Of the 759 named tables and functions the generator asks American Infection
for, Vol. 1 has 629 by the same name, Vol. 2 has 697, Vol. 3 has 741.

## Which disc: `Volume`

`Volume` is already passed to everything that must know the disc (291
signatures). It becomes one of eight discs: a game (first to fourth) and a
region. What asks it today, about 280 places outside the tests, asks one of
two things, and each gets its own question:

- **the game**: whose story, whose save, which towns open: `volume.game()`;
- **the code**: which rule this program runs: `volume.revision()`, ordered by
  the engine's age (Japanese 1, 2, 3, American 1, then the rest). `later()`,
  109 of the places, is `revision() >= Revision::Us2`.

`Volume` stops being ordered and its `match`es stay exhaustive, so the
compiler lists every place to look at. Where Japanese Vol. 4 stands among the
American ones is read off its code before its rules are written.

## The tables

The generator names a table by its address in American Infection and carries
that to the other American volumes. A Japanese player has no American disc,
and a mix is refused, so a Japanese build is made from Japanese discs alone:

- The addresses' names (section, symbol, offset) become a committed fact file
  written by `piney-gen` from American Infection. The 151 that have no name
  (the compiler's own `@123` literals) are named by the function that uses
  them and which of its relocations it is.
- A struct is read by member name through the Japanese program's own DWARF; a
  member it has not is the type's zero, and the generator says so.
- A table a volume has not is `absent`, as Quarantine's staff roll is now.
- Vol. 4 has no names: they are carried from Vol. 3 as Mutation's are from
  Infection, so its build needs Vol. 3 beside it.

## Steps

1. **Which disc.** `Volume` as above; the discs detected; the builder and the
   launcher tell the region and refuse a mix. A Japanese disc is recognised
   and said to be not playable yet.
2. **Vol. 1's tables** by name, every group read or declared absent, checked
   against the program run in the emulator.
3. **Boot**: the title, a new game, the name entry (kana and kanji: code the
   American build emptied), the desktop, the first town, in Japanese text.
4. **Vol. 1's rules**, file by file from the list below, each with a harness
   that runs the Japanese program beside the port.
5. **Its story end to end**, saves and Parody Mode's voices and streams.
6. Volumes 2, 3 and 4 the same way; the carry-over between them.

Nothing of it ships before step 5: until then a Japanese disc is refused as
it is now.

## Vol. 1's list

The files with the most code that differs (functions that differ, near, only
American, only Japanese; bytes of the first):

| file | differs | near | only US | only JP | bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| menu.cpp | 139 | 7 | 11 | 3 | 302,412 |
| strdemo.cpp | 24 | 0 | 1 | 0 | 78,076 |
| personal.cpp | 71 | 7 | 59 | 11 | 72,556 |
| effect2.cpp | 83 | 8 | 14 | 1 | 69,860 |
| effect.cpp | 43 | 13 | 21 | 10 | 65,740 |
| evmng.cpp | 25 | 2 | 2 | 2 | 61,388 |
| dungeon.cpp | 18 | 8 | 1 | 0 | 60,196 |
| book.cpp | 23 | 1 | 0 | 2 | 53,908 |
| bosseff.cpp | 92 | 20 | 73 | 12 | 52,012 |
| boss02.cpp | 47 | 4 | 1 | 0 | 36,872 |
| boss03.cpp | 57 | 3 | 1 | 0 | 34,396 |
| nameentry.cpp | 44 | 1 | 1 | 1 | 28,600 |
| world_man.cpp | 14 | 6 | 0 | 0 | 23,540 |
| skill.cpp | 17 | 1 | 15 | 6 | 20,056 |
| player.cpp | 14 | 0 | 0 | 0 | 18,840 |
| world.cpp | 8 | 3 | 3 | 3 | 18,296 |
| enesub.cpp | 31 | 3 | 5 | 2 | 17,448 |
| enemy.cpp | 23 | 2 | 7 | 3 | 16,452 |

A function counts as differing when a call or a number in it does, so a moved
struct member is enough. How many are another rule is known only file by file.
