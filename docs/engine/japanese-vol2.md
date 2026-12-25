---
title: How Japanese Vol. 2 differs
status: partial
volumes: MUTJ
covers: MUTJ SLPS_251.43, DATA/GCMN.PRG, DATA/DEMO.PRG, DATA/DESKTOP.PRG, DATA/TOPPAGE.PRG; 0x0017c1f0 ccSndStreamCtrl, 0x0017d6d0 wavPlay; gcmn 0x0042f530 ccEnemyInfluence, 0x00430b00 ccEnemy::moveEnemy, 0x004315a0 ccEnemy::defaultThink, 0x00433ef0 ccEnemy::actEscape, 0x00437370 ccEnemyGenerateDust, 0x00443640 ccEnemyG::moveGold, 0x0046eca0 ccBoss02::Main, 0x00479620 ccBoss03::OnFireEnd, 0x0047b0e0 ccBoss03::OnThinkDie, 0x00496410 ccBoss08::Main, 0x004ecf60 ccThGameCtrl, 0x005177f0 ccMenuCtrl::AreaItem, 0x00516c60 GetItemMenu, 0x0053e640 ccRestoreSpcCondition, 0x0054c160 ccUseItemRequest, 0x005650a0 ccAI::SelectAttackSkill, 0x0056eff0 ccSpcChar::CheckAction
worklog: 750, 751, 759
---

# How Japanese Vol. 2 differs

Akusei Hen'i (`SLPS_251.43`) was built between Kansen Kakudai and American
Infection, so its program is older than every American one. Its rules are
[Japanese Vol. 1's](japanese-vol1.md) in some places and
[American Infection's](battle.md) in others, and in a few its own. This page
says which. The disc plays the second game: its bosses, areas and story are
American Mutation's, and are compared with that one.

What is not named here was compared and is American Infection's. Addresses are
MUTJ's. A rule Vols. 1 and 2 share is `volume.early()` in the port, one of
Vol. 2 alone `Revision::MutJp`.

## What it shares with which

| part | as Japanese Vol. 1 | as American Infection |
| --- | --- | --- |
| [lettering](japanese-vol1.md#lettering), buttons | all of it, with three more characters | - |
| the title, a new save, the card | the prompts' words | a new save takes the options' switch; words for a card with no save to carry over |
| the desktop | news scroll before they are drawn, no check of the menu's type in the mailer | the reply window |
| event scripts | commands go to the whole party at once; no pause flag; the calls lock only while playing | every code, by America's numbers, but the last three (165 to 167) |
| Kite, the camera, targets | reach of 250, the eye view on his head bone | how he moves and turns, the field's camera |
| the party's AI | refusals, repeated commands, the combo cut by sleep | everything else but the list below |
| foes | the late affect, dust, plain rates | how they think and choose |
| a fight | the flute | everything else but the list below |
| fields, dungeons, maps | the game over, the Spring | everything else |
| the field's menus | the look, STATUS, EQUIP, TRADE, Elf's Haven, the books | CHAT, chests, breeding, party talk about boxes and gifts |
| effects | the words of a level up | everything else but the meteors |
| sound | the music volume leaves streams' voices alone; a town's music | the sound module, byte for byte |
| the staff roll and Parody Mode | full-width roll, its own scenes | - |

There is no pause when the controller is unplugged, as on Vol. 1.

The second sheet of characters has three rows more than Vol. 1's 115: `昴`,
`慟` and `眞` (`ccGetExtendedCode`, 0x0015d710). Vol. 1 draws a black square for
each, and Subaru, whose name the first is, has no lines there.

## The party's AI

`ccAI` is American Infection's: the four candidates, the twelve healing
functions, the schedule, the 16 slots of the bus. What is not:

**Not yet there**, as on Vol. 1:

- A member asks once whether it is able to act (`CheckAction`, 0x0056eff0, has
  no kinds 6 and 7), looks at nothing that is already due, and the skill of the
  field's own element does not end its first turn.
- A refusal allows nothing whatever the strategy, and a command given twice
  does not begin again. The ocarina command does not look at an event's lock.
- A route to Kite in a dungeon is walked to its end.
- A combo needs its target there, not up. One cut by sleep or paralysis stays at
  the first or second blow until something else moves the member.
- A target is dropped at once, whatever the member is doing, and the member is
  not halted.
- Any foe without an entry is a target, of either kind.
- Following, it stops with Kite's heading, and Kite is not looked for on the
  lists.
- A ghost fades from and to nothing, as the living do.
- It says 80 bytes of a line, two at a time.

**Vol. 2 alone:**

- **Healing** looks after `m_num` members of the party and asks nobody's
  `partyFlag`. It asks for no `skillMask` either (0x00566180): any member with
  any healing skill is good enough to be asked to heal another (0x00566460),
  however little it heals.
- **Choosing a skill** (0x005650a0) goes the same way whether there is a boss
  or not and on the first turn as on any other. A best skill that does nothing
  is compared like the rest, and is taken when there is no other.
- The level is looked at first in a frame, before anything else.
- **A lost message.** When the sender of a message has left the bus, the message
  loses its name but its slot stays taken (`state` is not cleared). Each one is
  one of 16 slots gone until the next area.
- An event that calls back a member already under manual control and away
  (`act` 14) does not show it yet.

## The foes

They think as American Infection's do ([a frame](battle.md)), with these
exceptions:

- **An affect** only leaves a mark and the foe takes the last one at the start
  of its next frame, as on Vol. 1. The two affects of SP are the right way
  round.
- An attack of the row's own (`atkId`) goes by the row, not by a skill of its
  own.
- A foe left without a target keeps its conditions.
- **Dying of poison** is asked about after `die` ran, so what a foe does on the
  first frame of its death is not done.
- `hitCnt`, the frames it was blocked, is forgotten as it gives up a chase, even
  if the attack is then refused.
- A held foe keeps the clip it was in.

**Walls** (`moveEnemy`, 0x00430b00). Vol. 1 does not look at them and America's
foes swerve along them. Here a foe steps up to six times against the other
bodies, as in both. Then a line is drawn to where it would stand: into a wall,
it goes half of the way that is left up to it, or back when it is within its own
width of it, and turns by half towards where that took it.

**Backing off** (`actEscape`, 0x00433ef0): the sideways share by size is 0.8, 0.5
and 0.3, America's 1.0, 0.8 and 0.4. A foe with a close range below 100 does not
count as pressed.

**Steering** is America's plan with one rate a race in place of one a type:

| race | here |
| --- | --- |
| A, D, U, G | back off by `actEscape` alone |
| E, G, K, P, U, V, H | the types wander at the same rates |
| 1, 2, G | do not turn after their walk past an eighth of a turn |
| 3, 4 | `moveFlag` is 1 walking and never 2; race 4 turns after its walk by half |
| L | the third type moves as the first, America's `moveELG` |
| the scorpion | slides off without its sound, at 1.5 for 1.8 |
| the empty chest (239) | leans towards its target before it bites |

**Gold goblins** (`moveGold`, 0x00443640) have hoards and kinds, but the run goes
by `goldParam[3]` alone, every hoard of 2 and up flies alike, and `goldParam[2]`
is the power of the curve of their speed, 0 for none. The third kind draws no
colours. The largest hoards do not widen their ranges.

**Dust** has no controller: `ccEnemyGenerateDust` (0x00437370), as Vol. 1's, with
rows for the types Vol. 1 lacks.

**A skill's flash** moves only while the trail makes a new cell.

## A fight

- Exdefense, the elemental criticals, the conditions' times and the shield are
  American Infection's.
- The dying strike spares a boss but not a foe without an entry.
- A Data Drain that costs exp takes 1000 from a character of level 1 too, and a
  level for 1000 whatever is left.
- **The Grunty Flute** chooses the Grunty and says itself that none is grown.
  Kite can die and the foes keep their conditions while it comes.
- A symbol whose place comes back is as it was left.

## Bosses

Innis, Magus and Cubia are fought here, by American Mutation's code
([boss](boss.md)) with these differences. For all three there is **no cinema**
(no bars, no name over the magic), the menu's cursor stays, and the camera looks
one unit ahead of itself, not 1000.

**Innis** (0x0046eca0). The party is locked before he moves, and the menus are
not forbidden a second time. The sound of his beam is 235, America's 257.

**Magus.**

- His leaves' burst hurts when the last of the seven is gone (`OnFireEnd`,
  0x00479620), 300/7 for each leaf that burst. America's Mutation hurts as they
  burst, and looks at one leaf twelve times: all or nothing.
- Dead, he fades out over 30 frames after the last effect and only then goes
  (`OnThinkDie`, 0x0047b0e0).
- A leaf does not ask whether the party is still up.

**Cubia** (0x00496410), America's first of four forms:

- The camera stands at 250 and 700, not at 450 and 1050, 0.13 down and not
  held within 0.6. That is how America's fourth form is filmed.
- His core stays out 5400 frames and each round adds 1200. America's has 3000
  and 1800.
- The disc's ride has no camera of its own, and its stop does not widen the
  blur. The disc is where its path has it this frame, from his body.
- Rows 21 to 24, 30 and 37 of `bossSkillTbl` are his six skills, America's 32 to
  35, 39 and 54.

## The field and the dungeon

As American Infection's but:

- **The game over** holds nobody, closes no menu, and leaves the foes'
  conditions. A held or fallen Kite goes on attacking (`plAttack`).
- **The eye view** opens no menu, and Kite cannot be aimed from it. L1 and R1
  turn it (`cameraSetEyeLevel`, 0x00161b70), as on America's discs, and it looks
  280 ahead. There is no reversed up and down. The cancel button leaves it,
  whatever button that is set to (`cameraMain`, 0x00160810).
- **Riding.** The cancel button gets Kite off, whatever button that is set to,
  after the first 30 frames and only from the field's camera. The Grunty would
  stand while he looks about from its back, but
  [L2 does nothing there](japanese-vol1.md). Its body blocks until it is gone, and
  the AI alone is told of its waking (0x00570c20).
- **The Spring** leaves the party in sight and takes no condition off a foe.
- **In and out of a town** (`ccSetupGameCtrl`, 0x001686b0). Each new scene in a
  town, and each field or dungeon entered from one, restocks the members' kit
  and the trade lists. America does the kit only in a town reached from outside.
  A member with more than 20 things also sells Mage's Soul to Recovery Drink and
  the Sprite Ocarina (`SetSpcItemTown`, 0x001757a0). The people in a town offer
  15 trades of the list and one drawn near Kite's level
  (`SetTradeItemTown`, 0x00175c80), as on America's discs.
- `ccRestoreSpcCondition` (0x0053e640) gives nothing back in field 13. Someone
  with no HP does not arrive as a ghost.
- Coming back up to a first dungeon keeps the random seed.
- **The eye view** looks from the head as the last frame left it: `ccPlayer::Main`
  (0x00568d70) places his model after the camera, Vol. 1's before it.
- The dungeon's name is at (378, 12) and the field's at (4, 4).
- In the fields 9 to 11 the disc steps once a frame, and its clouds stand
  still.
- A Grunty that grows up in Fort Ouph (town 3) walks where Vol. 1's does.

## The field's menus

Drawn and worded as [Vol. 1's](japanese-vol1.md#the-fields-menus): a slot of 9
characters, the list at x 200, two lines of help, cursor sounds, STATUS and
EQUIP, TRADE's one press an item, gifts weighed by price, Elf's Haven, the Ryu
Books, the banner of the HUD, the gauge of the Data Drain, the hacking of a gate.

`menuList` has 87 rows: Area Information is there, Voiceover (19) and Movie Text
(20) are not. So a menu from 21 up has a number two lower than America's.

As America's: CHAT, the members' skills, the pages of chests, statues and
symbols, breeding, what the party says about a box or a gift, the panels that
shake and flash, the icon of an element, a talk that ends when the other has
gone.

Its own:

- **A member's orders** are Skills, Equipment, Target (in a fight), Assemble and
  Standby. America's First Aid is missing.
- **A chest** throws the item of its own away in field 31 and draws from the
  lists instead.
- **Past the end of a list** (`AreaItem`, 0x005177f0). The entry is
  `base + floor + 1 + roll`, and nothing holds it at 129 as America's does. A row
  of the six lists is 130 codes and two empty ones, so a chest deep in an area
  of a high level gives nothing (130 and 131) or an item of the next row.
- The line for an item got waits 11 frames twice.
- With an empty list the row of Area Information is drawn at (53, 160).
- The word for an immunity goes as it is lowered. America strikes it out.
- **Ryu Book VIII** takes America's keys. Its first page is 16 characters wide
  and the page of foods 19 (`PadControl08`, 0x004101a0), and both close to 12.
- A target's marks are at 0.9 of its height, held between 94 and 436 on the
  screen.

## Scenes

No drain movie is letterboxed or has a skill's name over it, as on Vol. 1.
The rest of the scenes' effect tasks are America's Mutation's
([the later volumes'](stream.md#the-later-volumes-effect-tasks)).

## Effects

Some 390 functions were compared. They are American Infection's but:

- **The words of a level up** stand at their own place at a scale of 2.5 and are
  drawn with the other effects, as on Vol. 1. America pulls them towards the
  camera and turns the depth test off.
- **A meteor** falls from as high as it is thrown. America holds it under 890.
- **The mark of a hit in a stream** grows by exactly 1.6 a frame (0x3fcccccd in
  `MainStr`), as on Vol. 1. America works it out a unit lower.
- **The numbers over a party member** stay over them in the eye view
  (`ccDamUprStr::CtrlAll`, 0x004f0b00). America's stand over their panel.

The colours of the generated elements have America's thirteenth row.

## The desktop

- **The name entry** has Japan's grids. One button acts in a frame, and none
  while a page turns. Vol. 1 acts on every button at once.
- **The save page** moves or decides in a frame, as America's. Vol. 1 decides
  and then moves.
- **The mailer** has America's reply window, not Vol. 1's.

## Sound

`SEWORDS.IRX` is American Infection's, byte for byte. In a town the music starts
as on Vol. 1, in a fight it is held as in America's. Streams 121 to 124 hand
the music over as 8 and 58 do (`ccSndStreamCtrl`, 0x0017c1f0). The volume of the
music does not reach a stream's voice (`wavPlay`, 0x0017d6d0).

The voices of an event are found by its number: 50 to 99 in Vol. 1's side events
(100 rows), 100 to 149 and Parody Mode's in Vol. 2's own two tables (311 each),
150 to 199 in a third (191). `charTbl` has 18 speakers. There are 134 streams,
numbered as American Infection's, and Parody Mode has a table of its own.

## Tables

Where each table of the port is on this disc is in
`crates/piney-gen/src/japan/mutation-jp.tsv` (1,026 places). They were found with
Vol. 1's and America's names, since this disc has its own symbols too. The
classes are laid out as American Infection's, but:

| class | here |
| --- | --- |
| `ccGame` | 0x84 bytes; +0x78 the level of the area kept, +0x7c the drains |
| `ccMenuCtrl` | 0x228 bytes |
| `ccEnemy` | no `drainFlag`: 0x340 bytes to a race's own |
| `ccSaveData` | no switches for voices, words or the camera; the map's is at +0x842c |
| `WORLD_MAN` | no `dungeonback` |
| `ccBoss` | 0x29340 bytes, no `targetPosP` |
| `ccBossCam` | no `BasisRot`, no `LimitRot` |

A new save (`ccSaveData::Init`, 0x00173950) is Vol. 1's, but every member can be
called from the start (`partyMemberCall` 0x3fffe, as America's), and the three
bytes from +0x842c are cleared. `NewGame` (0x00174290) gives important item 5, as
America's Mutation does. In Parody Mode it keeps Kite's own level of `charTbl`, 30,
in `levelBackup`, and `InitSpcParam` (0x00175290) counts his levels up from there
to 50; America's Mutation names the 30 in the code. The card's code is Vol. 1's.

The town's people are American Infection's: no SEARCH characters and no Event NPC,
with 48 models for its 49. Two weapons not on Vol. 1 (`cw1hsw10`, `cwdhkn08`)
have shadows with [open edges](shadow.md) at their first faces.

## Checks

Every harness that runs the disc's own code beside the port takes
`PINEY_VOLUME=mutation-jp`. The autopilot plays the 16 events of the story from
the first mail to the staff roll (`japans_vol_2_whole_story`), and each alone from
its own start (`japans_vol_2_story_survey`). A save that cleared Vol. 1 comes over
by CONVERT (`convert_carries_infection_s_clear_data_into_mutation`).

## Unknown

Nothing.
