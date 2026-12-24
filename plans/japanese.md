# The Japanese discs

Status: steps 1 to 5 done, Vol. 1 ships. Written 2026-12-23.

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

So the engine's age is not the volume's number. Japanese Vol. 3 is American
Infection's nearest relative, but not its parent: a quarter of what American
Mutation changed is in Vol. 3 already and not in American Infection, a branch
taken earlier ([the eight programs' order](../docs/disc/japanese.md)).
Japanese Vol. 1 is the oldest engine of all: it has no treasure lists by server and element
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
- **the code**: which rule this program runs: `volume.revision()`, ordered
  Japanese 1, 2, American 1, Japanese 3, 4, American 2, 3, 4. `later()`,
  109 of the places, is from Japanese 4 on.

`Volume` is not ordered itself and its `match`es stay exhaustive, so the
compiler lists every place to look at. A rule American Infection lacks and
American Mutation has may begin at Japanese 3, Japanese 4 or American
Mutation, so each `later()` is read again when Vols. 3 and 4 are ported. For
Vols. 1 and 2 it already gives the right side.

The port's own files and command lines name a disc by `Volume::id`: 1 to 4
the American ones, as before, 5 to 8 the Japanese.

## The tables

The generator names a table by its address in American Infection and carries
that to the other American volumes. A Japanese player has no American disc,
and a mix is refused, so a Japanese build is made from Japanese discs alone:

- A Japanese disc never changes, so where each table is was found once, with
  American Infection beside it, and is committed as a list
  (`crates/piney-gen/src/japan/infection-jp.tsv`, `piney-gen places --volume
  INFJ`). `--check` makes it again and compares; so does a test.
- A named table is found by its name, the k-th of one name by link order, and
  its rows must have the same type in both programs' DWARF. An unnamed one (the
  compiler's own `@123` literals) is found through the function that uses it,
  its references lined up with American Infection's. What neither settles is
  written by hand in `japan/find.rs`, with the reason.
- A struct is laid out from the Japanese disc's own DWARF when it is alone. The
  tables come out byte for byte as with American Infection's.
- A table has the volume's own number of rows. One it has not is empty.
- Vol. 4 has no names: they are carried from Vol. 3 as Mutation's are from
  Infection, once, when its list is made.

## Steps

1. **Which disc.** Done. `Volume` as above; the eight discs detected; the
   builder and the launcher name a Japanese disc, and a build refuses a mix of
   regions. `Volume::PLAYED` is the American four and Japan's Vol. 1; the
   other three are named and refused as not supported yet. The launcher keeps
   a build for each region ([its pages](../docs/port/launcher.md)).
2. **Vol. 1's tables.** Done: every group read, or empty where Vol. 1 has no
   such thing, from its own disc alone ([what they
   hold](../docs/disc/japanese.md)). They are held against the running program
   with the rules that read them, in step 4.
3. **Boot.** Done: the title, a new game, the name entry, the desktop with
   its mail, news and saves, the top page and board, and the first town, all
   in Japanese text ([what differs](../docs/engine/japanese-vol1.md)).
4. **Vol. 1's rules.** Done, file by file from the list below, each with a
   harness that runs the Japanese program beside the port.
5. **Its story end to end**, and saves. Done: the autopilot plays the 31
   events from the first mail to the staff roll; Parody Mode has its voices
   and scenes; the four settings (`voice`, `message_window`, `field_camera`,
   `map_mode`) have no byte in its save. In Vol. 2 `mapMode` is at +0x842c and
   the rest are missing; Vol. 3 has `cameraMode` too, at +0x842f, and the Flag
   Race's records (`pgRaceResultTown`) at +0x8430.
6. Volumes 2, 3 and 4 the same way; the carry-over between them.

A volume ships when its step 5 is done. Until then its disc is refused.

## Working on it

- A build of a disc the port does not play yet needs `PINEY_UNFINISHED=1`, for
  `piney-build` and for the game, and a debug build. A release never looks.
- A test that states a fact of the American discs loops over
  `Volume::AMERICAN`; one that holds for any disc over `Volume::PLAYED`.
- A harness runs on it with `PINEY_VOLUME=infection-jp`. Members that moved
  are asked for by `volume.member(class, offset in Infection)`.
- Tables America's four discs share (`X::shared()`) are not shared with
  Japan's: text is read with `X::of(volume)`.
- A thing numbered by the disc is asked for by name: a scene with
  `piney_data::streams::numbered`, a sound by the later discs' number, which
  the table turns into its own. A town or story map names the games that have
  it, not the discs.

## What step 4 did

- **`ccMenuWindow`** goes by region in the field's menus (`piney-fieldui`,
  `window.rs`). The name entry still draws its few pieces of it itself.
- **evmng.cpp** is done: the 27 of 156 instructions that act differently, the
  notices, the movie captions and the loading card
  ([Event scripts](../docs/engine/japanese-vol1.md#event-scripts)).
- **player.cpp and the camera** are done
  ([Kite's movement](../docs/engine/japanese-vol1.md#kites-movement)).
- **rtownnpc.cpp and the towns' routes** are done
  ([the town's player characters](../docs/engine/japanese-vol1.md#the-towns-player-characters)).
- **The party's AI** is done
  ([the party's AI](../docs/engine/japanese-vol1.md#the-partys-ai)).
- **A fight** is done: skills, damage, conditions, a member's and Kite's frame
  ([a fight](../docs/engine/japanese-vol1.md#a-fight)).
- **The enemies** are done: their AI and movement
  ([the enemies' AI](../docs/engine/japanese-vol1.md#the-enemies-ai)), and how
  they and the area's objects are made
  ([enemies and objects](../docs/engine/japanese-vol1.md#how-enemies-and-objects-are-made)).
- **Skeith**, the only boss of Vol. 1, is done with his camera and his effects
  ([Skeith](../docs/engine/japanese-vol1.md#skeith)).
- **The menus** are done
  ([the field's menus](../docs/engine/japanese-vol1.md#the-fields-menus)), and
  so are [the dungeons](../docs/engine/japanese-vol1.md#dungeons) and
  [the maps](../docs/engine/japanese-vol1.md#the-maps).
- **The fields** are done, with Skeith's arena
  ([fields](../docs/engine/japanese-vol1.md#fields)), and so are
  [the Grunties and riding](../docs/engine/japanese-vol1.md#grunties).
- **Clearing conditions** (field 13 of a character) goes by revision.
- **Effects** and the attack spells are done
  ([effects](../docs/engine/japanese-vol1.md#effects)).
- **The sound** is done: the driver, the voices, the streamed music and the
  gate hack's stream, which has no scene of the crisis
  ([music](../docs/engine/japanese-vol1.md#music)).

For step 6: Vol. 2's mailer has a reply window between Vol. 1's and the later
one, and each volume its own numbers for its scenes.

Vol. 2's camera and party are between the two as well. Seen while Vol. 1's
were read, not ported:

- `cameraSetEyeLevel` tests the buttons, not only their pressure: L1 and R1
  give -384 - 1.5 (v - 10) and 384 + 1.5 (v - 10), and 500 either way at
  pressure 0. It has no reversed up and down.
- The button that leaves the eye view is the save's cancel (+0x8410).
- `ccRestoreSpcCondition` looks at field 13 as America's does, but in any area.
- `HitCheck` asks `CheckEventArea` in every area, not only in a field.
- Kite's matrix is set after his acts, so the eye uses the head's place of the
  frame before.
- `ccCheckTargetRange` is Vol. 1's, with America's test for the gate.
- `ManualModeAI` has a test of its own.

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
