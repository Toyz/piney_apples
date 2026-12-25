---
title: How Japanese Vol. 3 differs
status: partial
volumes: OUTJ
covers: OUTJ SLPS_251.58, DATA/GCMN.PRG, DATA/DEMO.PRG, DATA/DESKTOP.PRG, DATA/TOPPAGE.PRG; 0x00160730 cameraMain, 0x00172f80 ccSaveData::Init, 0x00173970 ccSaveData::NewGame, 0x0017c070 ccSndStreamCtrl, 0x0017f130 ccPgBgmInit, 0x001d68d0 ccThEvent, 0x001d7170 ccEntryEventMng, 0x001d7ee0 ccRegisterDifficultyEnemy; gcmn 0x004271f0 EVENTAREAB0::NextStage, 0x00428e50 EVENTAREAB8::MoveDisc, 0x0044b4e0 ROOTTOWN05 constructor, 0x0044d860 ROOTTOWN05::Draw, 0x00480bc0 ccGetCinemaSkillName2, 0x004e0da8 ExMegidCou, 0x004ff490 kyviaCore::KyviaExModeOn, 0x00525400 ccSetMerchant, 0x0054acc0 SystemMenu, 0x0058c560 PgRaceMenu, 0x0058e340 PgRaceMenuDisp, 0x0058e970 PgRaceRankMenuDisp, 0x0059f710 ccUseItemRequest, 0x005a87a0 ccAI::RequestChatCmd
worklog: 754, 755, 756
---

# How Japanese Vol. 3 differs

Shinshoku Osen (`SLPS_251.58`) was built after American Infection and before
American Mutation. Most of what Mutation brought is already here: the Flag Race,
the Grunty's search, the cinema of the skills, a party that weighs what it does.
What Mutation then corrected is not. The menus are still laid out as on
[Japanese Vol. 2](japanese-vol2.md). The disc plays the third game: its bosses,
areas and story are American Outbreak's, and are compared with that one.

Every function of its program was compared with those of American Infection,
Japanese Vol. 2 and American Mutation. Some 420 are like none of the three. In
the port a rule it shares with everything after it is `volume.after_inf()`, one
the later programs have and it has not `volume.later()`, one of Japan's discs
`volume.japan()`, one of its own `Volume::OutJp`. Addresses are OUTJ's.

## What it shares with which

| part | as Japanese Vol. 2 | as American Infection | as American Mutation |
| --- | --- | --- | --- |
| lettering, buttons, the menus' places and lines | all of it | - | - |
| the title, the desktop | the name entry | the rest, with Japanese labels | - |
| the camera | - | all of it | the skills' cinema |
| Kite | - | how he arrives and leaves | the ride |
| the party's AI | - | a little, listed below | nearly all of it |
| foes | - | how they think and are chosen | - |
| effects | - | where a spell is aimed | how each spell runs |
| Root Towns | - | whom a walker blocks, no Event NPC | the maps, the SEARCH characters |
| fields and dungeons | where a map's name stands | drawing, doors, weather | story areas 47 and 71 |
| sound | - | the sound module, byte for byte | the races' music |

There is no pause when the controller is unplugged, as on Vols. 1 and 2.

## The party

`ccAI` is Mutation's: the 20 frames in which an item counts as on its way, the
member who holds a place, the gift weighed, the lines for a foe immune to blows.
What Mutation added after it, and this disc has not:

- **A command to stand by or as you like** (0 and 13 of `RequestChatCmd`,
  0x005a87a0) clears a standing 0, 2, 3 or 6 and keeps the rest. Mutation keeps
  1 and 4 alone. Command 14 looks at the standing strategy and at nothing else.
- **A skill on everyone** is planned again although one like it was just used.
- A member asked for a buff does not look whether anyone still needs one, and
  one asked to heal, cure or revive does it needed or not.
- **A revive** is looked for among the skills and among the items by itself, not
  as one thing.
- Of two skills that do nothing, the later one is kept, not the cheaper.
- A charmed or confused member is halted if it was following Kite, moving or not.
- Holding its place with no target, a member walks on. In a dungeon it looks
  around for one, which every later disc leaves to the field.
- Nobody stands back while Kite or a member walks through a gate.
- Nobody remarks on a Data Drain, and the one who greets is kept as the target.

## A fight

- The voices of the skills are silent while Kite rides (`ccUseItemRequest`,
  0x0059f710), as from here on.
- An item that heals HP and SP still waits 10 frames between the two.
- Exdefense goes by all the defences of a foe at once, as on Infection.
- The choice of foes by rank reads past the end of its list, as on Infection.
- A skill reaches the dead as well, as on Mutation.
- Nothing is chosen by difficulty in dungeons of types 8 and 9
  (`ccRegisterDifficultyEnemy`, 0x001d7ee0).

## Bosses

Fidchell, Gorre and Cubia's second form are fought here, by American Outbreak's
code. Fidchell and Gorre differ by the number of the menu they ask for alone.

**Cubia:**

- His core stays out 5400 frames, as on Vol. 2, where America's has 3000
  (`KyviaExModeOn`, 0x004ff490).
- The meteors of the last stage wait for the menu (`ExMegidCou`, 0x004e0da8), as
  the third form's do on American Quarantine. American Outbreak dropped the wait.
- The party is locked before his stop is counted, as on Vol. 2.

The classes of Magus, Innis, Macha, Tarvos and Corbenik are in the program, at
various ages, and nothing starts them. `BossSkillTbl` has 72 rows for America's
79.

## Riding and the Flag Race

- **The race** is run as on Mutation. Its page shows the worth of a Grunty as one
  mark of four (`×`, `△`, `○`, `◎`) where America draws up to three stars, in
  columns of its own (0x0058e340), and the rankings write a time with its units
  (0x0058e970).
- The flags begin as taken, so they are seen to fade as a town comes into view.
  America's begin hidden.
- **The search** begins with Triangle, as on American Outbreak. Mutation has the
  code and no button for it.
- The flute calls nobody in story fields 13, 66, 67 and 91.
- L2 does nothing in the saddle: the flute's menu is open until the ride is over
  and `cameraMain` (0x00160730) wants none. Mutation lets it through.

## Towns

- **Net Slum** has no lights on its lamps. The file holds the 19 points and the
  glow, and neither the constructor (0x0044b4e0) nor `Draw` (0x0044d860) names
  them. It is the first disc on which the town is visited.
- Fewer walkers come on the second, third and fourth server. The fifth has no
  case of its own, so it is as full as the first.
- The five Event NPCs of the later discs (175 to 179) are missing from
  `ccSetMerchant` (0x00525400), and so are their menu and their list of items.
- An event's marker of 99 is a marker like the others (`ccEntryEventMng`,
  0x001d7170). From Mutation on it leaves the character where it stands.

## Fields and dungeons

- A story area may take its row from one of two other tables: area 71 once event
  217 has set its flag, area 47 from this volume on.
- **Area B0** has one clump fewer than on Mutation (`CMP_se4_8f01`), and does not
  set up its next stage as it loads (`NextStage`, 0x004271f0). **Area B8** moves
  its disc by itself (`MoveDisc`, 0x00428e50), does not fade `MAT_se1_6clo1`, and
  starts the disc from its first frame. In area 03 the talk has no voice.
- Doors, rooms and `ccGame::ChangeScene` are Infection's.

## The field's menus

`menuList` has 89 rows, 0 to 88: Vol. 2's without Voiceover (19) and Movie Text
(20), then the race's page (86) and its rankings (87). The two menus of the
Event NPC, 90 and 91 in America, do not exist. A menu from 21 up has a number
two lower than America's.

They are drawn and worded as [Vol. 2's](japanese-vol2.md#the-fields-menus). The
logic below is Mutation's: the breeder's rows for the race once the mail about it
is read, the thanks before the gift, the news of a member's own item.

## The story

`ccThEvent` (0x001d68d0) walks the four side stories and events 200 to 249. The
scripts have 169 codes: Infection's, and 168, `grunty_mail`, which sends the mail
about the Flag Race. Event 201 ends with it, after posts on the board that
present the changes of "Ver. 2.90": the view from Kite's eyes, the race and the
search. American Outbreak has two of the four posts and sends no mail there,
since Mutation had already sent it.

`desktop_item` gives its announcement two lines, the wallpaper's name and what
follows it (`Execute` 0x001c9b10), where American discs join them into one. The
lines of the townspeople of `npcTbl` rows 54 and 63 (gcmn 0x006f3920, 0x006f8060)
hold a 0x0B byte in the middle of a word, which the game draws, with the byte after
it, as one character outside its font.

There are 140 streams, numbered as Mutation's: the gate hack is 113 and the first
cover of the Ryu Books 118. No event plays 87, 134 or 135 with a rule for the
music (`ccSndStreamCtrl`, 0x0017c070). The event voices of volume 3 are found in
a table of its own for the story and one for Parody Mode, the side stories' as on
Vols. 1 and 2.

Parody Mode's streams are in an archive of their own: `ccCdInit` (0x00159620)
opens `STR3P.BIN` beside the story's of all three volumes, and no earlier volume's.

## The save

The size is Infection's, 0x8530, and it carries the records of the race:

| offset | what |
| --- | --- |
| +0x842c | the map's switch |
| +0x842f | `cameraMode`, 3 in a new save |
| +0x8430 | `pgRaceResultTown[4][3]`, a time and a Grunty each |
| +0x8460 | `pgRacePrize[4][3]` |
| +0x846c | unused, to the end |

It has no switches for voices or for the words of a movie. `NewGame` (0x00173970)
gives important items 5 and 70. Kite starts at level 50 with American Outbreak's
attributes and 3000 GP for its 10000, but in better gear (items 31, 33, 14, 32
and 33, where America's are 29, four times, and 31). With it on he has:

| | physical attack, defence, hit, evasion | magical attack, defence, hit, evasion |
| --- | --- | --- |
| here | 450, 370, 700, 830 | 260, 410, 420, 730 |
| American Outbreak | 440, 320, 670, 760 | 280, 390, 420, 700 |

## Tables

Where each table of the port is on this disc is in
`crates/piney-gen/src/japan/outbreak-jp.tsv`. The disc has its own symbols. The
classes have Infection's sizes, but for `ccMenuCtrl`, which grew, and `ccPgRace`
and `ccPgflag`, which are new. `ccKanji` is 232 bytes for Vols. 1 and 2's 224.
The airship in Carmina Gadelica sounds number 241 (235 before, 257 after).

## Checks

Every harness that runs the disc's own code beside the port takes
`PINEY_VOLUME=outbreak-jp`. The autopilot plays the story from the first mail to
the staff roll (`japans_vol_3_whole_story`), and each event alone from its own start
(`japans_vol_3_story_survey`). A save that cleared Vol. 2 comes over by CONVERT
(`outbreak_and_quarantine_convert_the_part_before`, and `ConvGameLaterVolumes` in
`test_save_init_rs.py` against the disc's own code).

## Unknown

Nothing.
