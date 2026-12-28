---
title: How Japanese Vol. 1 differs
status: partial
volumes: INFJ
covers: INFJ SLPS_251.21, DATA/DEMO.PRG, DATA/DESKTOP.PRG, DATA/TOPPAGE.PRG; 0x0015cce0 ccKanji::Disp, 0x0015bc40 ccGetExtendedCode, 0x001aada0 ccEvent::CheckOperate, 0x00171a90 ccSaveData::Init, 0x001723a0 ccSaveData::NewGame, 0x00179a30 ccSndStreamCtrl, 0x002fd1e0 streamTbl, 0x002fefd0 streamTblp, 0x002f8320 seData, 0x001a1850 ccEvent::Execute, 0x001aa310 ccEvent::DispInfo, 0x00193ff0 ccLoadDispInit, 0x00194cc0 ccLoadDisp::allDisp, 0x00195110 ccLoadDisp::serverDisp, 0x0015ec70 cameraMain, 0x0015f780 cameraPosCalc, 0x0015fe80 cameraSetEyeLevel, 0x001ac9d0 ccThCameraExecute; gcmn 0x0053cbe0 ccPlayer::ControlMove, 0x0053d4a0 ccPlayer::AnimCtrl, 0x0053fa10 ccPlayer::CameraPosSet, 0x00542970 ccSpcChar::HitCheck, 0x005427c0 ccSpcChar::ConditionAdjustment, 0x004cdef0 ccCheckTargetRange, 0x004cd9d0 ccSelectTarget, 0x004bbaa0 ccMerchan::main, 0x00519a50 ccChar::Draw, 0x003fbe40 ccFellow::Main, 0x004bc490 ccRtownPC::ccRtownPC, 0x004bd000 ccRtownPC::move, 0x004bd460 ccRtownPC::main, 0x004bd5e0 ccRtownPC::normalMode, 0x004bdf10 ccRtownPC::eventMode, 0x004c88a0 ccNavi::RouteSearchByMap, 0x0058aaa0 rtpcChatTbl2, 0x0058ab00 rtpc1ChatTbl, 0x0052fa50 ccAI::ChatCommandHealPlz, 0x0053add0 ccAI::SelectAttackSkill, 0x005393f0 ccAI::Reconnoiter, 0x005357e0 ccAI::ReadSysMsg, 0x0052b590 ccAI::ActInTown, 0x0052d000 ccAI::FollowPlayer, 0x005316d0 ccAI::ChatMessageModify, 0x003fe7c0 ccFellow::Attack, 0x005404b0 ccPlayer::Attack, 0x004c9b20 ccNavi::PathFindingInDungeon, 0x0052e510 ccAI::MoveP2P, 0x0052c9c0 ccAI::ManualControl, 0x0053b390 ccSkillDamageValue; main 0x001bb100 ccEffectCtrl::Main, 0x001ca3a0 effSkillTornadeSmoke, 0x001c9870 effSkillTornadeRings, 0x001cb630 effSkillTornadeThunder, 0x001cb8f0 effSkillChargeObject, 0x001c7710 effSummonsRing, 0x001c7990 effSummonsElement, 0x001c7b50 effSummonsShockWave, 0x001c7ed0 effSmmonsFragment, 0x00159830 ccSprite::MakePacketStr; gcmn 0x004cf3d0 ccEntryFlyFont, 0x004cf4b0 ccEntryFlyFontNum, 0x0042d690 ccMagicCircle::main, 0x00520ff0 ccSkill::Main, 0x00524e90 ccSkill::FallSystem, 0x00524950 TornadoSystem, 0x00525440 ConvergenceSystem, 0x00525b60 UpheavalSystem, 0x005263d0 SummonsSystem, 0x00433cf0 ccBoss::Main, 0x004340a0 ccBoss::Affect, 0x004359b0 ccBoss::SelectTarget, 0x0044bb70 ccBoss01::OnDataDrainAtk, 0x004373e0 ccBossCam::CamMain, 0x0043e230 ccBossEffDead::Draw, 0x004d2090 ccMenuCtrl::Disp, 0x003f36c0 BOOK::PadControl08, 0x004c42c0 setDog, 0x004c32b0 ccPGuso::evoActAdult, 0x004c5a40 ccThPucciguso, 0x004c5d60 ccPuccigusoExit, 0x004c6b60 ccPucciguso::ControlMove, 0x00543cb0 ccSPC::Wakeup
worklog: 722, 724, 725, 726, 728, 729, 730, 731, 732, 734, 735, 736, 739, 740, 741, 742, 743, 744, 745, 746, 747, 748, 750, 759, 760
---

# How Japanese Vol. 1 differs

The rules of Kansen Kakudai (`SLPS_251.21`) from power-on to the first town
that are not American Infection's. Everything not named here was compared and
is the same, for the desktop, the event scripts, Kite's movement and camera,
the players who walk about a town, the party's AI, a fight, its boss, the
effects, the menus, the fields, the dungeons and the maps. What is left is in
[the plan](../../plans/japanese.md). Addresses are INFJ's. The disc, its
program's age and its tables are in [the Japanese discs](../disc/japanese.md).

A rule holds for one of three groups, and the port asks for it that way:

| holds for | in the port |
| --- | --- |
| every Japanese disc | `volume.region()` |
| Vols. 1 and 2, the programs older than American Infection's | `volume.revision() < Revision::Inf` |
| Vol. 1 alone | `Revision::InfJp` |

Vols. 2 to 4 were read only where a group had to be told from another.

## Lettering

`ccKanji` draws one of two sheets of square cells, 14 texels a character in
the small one and 20 in the large. `ccKanji.kt` is only the size, 0 small and
1 large: there is no proportional run and no second font. Half-width bytes are
turned to full width first (`ccGetExtendedCode`, 0x0015bc40), so a digit or a
Latin letter takes a whole cell. `ccKanjiStrlen` counts cells and
gives a half-width byte 0.

- **The menus' slots** hold 9 characters, in rows that begin at 126, where the
  American ones hold 16 letters from 128.
- **Characters past the sheet.** JIS rows 0x2b to 0x2f read earlier rows
  again. Two characters of the disc's text are there: `∑` (0x8794, in three
  mails that write "∑タウン") is drawn as `ｎ`, and `㎏` (0x8773) as `Ｎ`.
  From 0x839f to 0x8645 (Greek, Cyrillic, box drawing) all but five letters
  are read from memory before the sheet; no text has any.
- **Off the screen.** `MakePacketStr` sends every glyph. The American one
  leaves out those outside the screen, as the port does on every disc.
- **`ccKanjiStrcat`** (0x0015d4e0) never ends on an escape other than `#0` or
  `#1`. No text reaches it with one.

America's discs carry the same two sheets, byte for byte, and draw them for
Parody Mode ([text rendering](font.md)).

## Buttons

Circle decides and acts (0x20) and cross cancels (0x40), as `ccSaveData::Init`
sets them. The memory-card prompts before any game follow the same rule.

## Locks of the scripts

`ccEvent::CheckOperate(n)` (0x001aada0) says whether a script lets the player
do a thing, and notes that it was tried in `operateSet`. **Vols. 1 and 2 keep
the last operation tried. Every later program keeps the first**, until a
script clears it. A message such as "先に新しいメールを選んでみよう" is chosen
by it.

The desktop's icons (operations 0 on), the top page's commands (6 to 8) and
START (11) ask one lock each. The later programs ask a second one 19 higher,
and 28 for START.

## The title

- The logos play every time the title begins. No Japanese disc has the flag
  (`ResetOpFlg`) by which America's skips them after a reset.
- The menu shows PARODY once a card in either slot holds a finished save
  (`ccSaveSys::ClearFlagCheck`, 0x0016ecf0).
- The moves of the cursor have a sound of their own. The opening plays its
  sound for the fade menu too.
- OPTION has no page for voices or subtitles, and its words are placed in
  other rows.
- The controller's removal does not pause Vol. 1.
- A soft reset to the title puts every option back but the sound levels, and
  the picture in the middle (`ccThMother`, 0x00165de4). America's keeps them.

## A new save

`ccSaveData::Init` (0x00171a90) takes no argument and has no `voice`
(+0x842c), `mapMode`, `strWinMode` (+0x8430) or `cameraMode`: these bytes stay
0. `NewGame` (0x001723a0) writes them neither. `LoadGame` (0x00172f50) sets
only pointers and names, where America's also resets the speeds and the
default words. The rest of the record is laid out as Infection's
([the save](../formats/save.md)).

The port leaves those four options alone on Vol. 1: it takes none of them from
a save or the settings file and writes none.

## The memory card

- The slot screen decides, then moves the cursor, in one frame.
- The slots have no "MEMORY CARD" heading, and the save list names each save
  without its slot.
- `MakeDir` failing with 6 is not looked at in Vols. 1 and 2: files that were
  not written are still reported as made.
- The clear data's question has two lines, not three.

## The desktop

- The cursor bar's tail fades by at least 1 a frame in Vol. 1, by 4 later.
- Vols. 1 and 2 draw no mark on an icon with something new, and count no new
  threads for one.
- The lists of Vols. 1 and 2 move on each press and do not repeat while a
  button is held.
- No screen of Vols. 1 and 2 asks whether a menu is closing: the buttons work
  in those two frames, where later programs hold some of them
  ([the menu task](desktop.md#the-menu-task)).
- The mail head and the news headlines are black (`ccSpriteColorTable[15]`),
  America's white.
- Vol. 1 draws the news page before it scrolls it, so a scroll shows a frame
  later.

### Vol. 1's reply window

`SubReplyMail` (0x003eb2a0) and `ResWindow_Control` (0x003eb4f0) are an older
state machine. Leaving a reply's page and leaving the choice of replies are
the same press, so both sound. Leaving while the confirmation opens keeps the
page's text: **the next reply shows its own title over the last one's body**.
The port does the same. Vol. 2's is between this and the later one.

## The name entry

Three names are asked, on one page each: a family name (4 characters), a given
name (4) and the character's (8, `カイト` to begin with). The first two, with a
wide space between them, are the user's name (`plRealName`). An empty place is
`＿`, blinking to `■` at the cursor. The panel beside them shows Kite with his
HP and SP in digits.

L1 and R1 turn through five grids, with sound 2: hiragana, katakana, letters,
symbols and kanji. The kanji grid is of readings; one opens a list of its
kanji, six rows shown of 241 under 46 labels. The cursor passes over empty
cells and wraps. START goes to 決定.

22 character names are refused, wide spaces left out of the comparison:
ミア, オルカ, マーロー, 砂嵐三十郎, ニューク兎丸, バルムンク, 月長石, ぴろし,
ワイズマン, エルク, なつめ, レイチェル, ガルデニア, 寺島良子, ブラックローズ,
ミストラル, ヘルバ, サイバーコネクト, リョース, バンダイ＠内山田, リンダ and
タルタルガ.

`ExKanjiLock` is written and never decides anything. Two cells of the symbol
grid, 0x81b1 and 0x81b2, are codes no table has a character for.

## The top page and the board

- The board has 58 threads. Every other disc has 63.
- A post's date begins 14 pixels a character after its title, its text at x
  40. America's are 8 a letter and 48.
- In Vols. 1 and 2, OK and cancel work on the board under an open menu, a
  post's scroll sounds at its ends too, and "new" is any post of the whole
  table (128 threads of 48), where the later programs look at the threads
  there are.

## Event scripts

`ccEvent::Execute` (0x001a1850) has 156 instructions, America's Infection 163.
The numbers are Infection's without 46, 47, 82, 99, 109, 129 and 152, closed
up. Two of them are other instructions: 128 clears the party's conditions,
and 145 restores conditions, then tints. Conditions on the volume and the room
do not exist, and `entry_mc` has three operands, always opening one circle.

These act differently. Vol. 1 alone unless a group is named:

- **Notices** (every Japanese disc). `member_add_msg` puts the name first,
  "#Y" name "のメンバーアドレス", then "を入手した！". `gate_add_msg` joins
  the words with a wide space (0x8140). Vol. 1 has no `desktop_item`.
- **Walking.** A character who is told to go somewhere always runs; America's
  walks where the instruction says so. It turns until the target is within the
  AI's own `noTurnRange` (`spcAIParam`), and stops within 25.
- **`pc_put_marker` and `pc_act` 130** (Vols. 1 and 2). A negative marker is
  looked up like any other, and the character does not turn to Kite as the
  wait ends.
- **`pc_act`.** Act 1 takes Kite's manual mode off too, act 8 does nothing,
  and only act 1 lists the character and keeps it from dying. The lists of
  what can be hit are left alone when a character is shown or placed.
- **`menu_clear`** does not wait two frames, and lists act 14 too.
- **Enemies.** An entry of type 4 is type 3's, and calls one enemy.
- **`pc_use_skill`** starts an ordinary skill (`ccItemSkillRequest`). There is
  no compelled one, for the bosses either.
- **`piros_colour`** has no case for 12 and 13.
- **Movie captions** (every Japanese disc) always show: there is no setting.

The disc has 176 event scripts with 10,892 instructions and 1,762 messages,
America's 192 with 13,515 and 1,993.

`npcTbl` ends at row 157. The quiz man (158) and the cast of .hack//SIGN after
him are on later discs.

## Kite's movement

`player.cpp` in outline is [Infection's](battle.md#kite). Vol. 1 alone unless
a group is named.

- **Speed of the clips.** Walking and running play at the lean's own rate.
  America's play 1.1 and 1.375 times faster.
- **Order of a frame** (`ccPlayer::Main`). His fall and the lying down that
  follows it are counted right after his conditions, before a level up; his
  matrix is set before the camera and his acts, not after. His AI has no
  `levelCheck`, and its `targetFlag` is not cleared as he moves.
- **A skill** starts without asking whether its target is still listed.
- **What can hit him** (`bodyHit`). His body is on the list from the moment he
  is made, if he is alive, and arriving or leaving does not change it: the
  next move does. It is of kind 4 (America 7), a member's of kind 2.
- **Weapons' glow** (`ArmsEffect`) shows whether they are drawn or not (Vols.
  1 and 2). A fallen party member keeps his: there is no `ClearArmsEffect`.
- **Ghosts** (Vols. 1 and 2) fade in to their full colour when they arrive.
- **A wiped-out party** (Vols. 1 and 2) keeps Kite's walk and run flags as
  they were.

**Collision** (`ccSpcChar::HitCheck`, 0x00542970) differs from
[America's](battle.md) in three things. The body goes on or off the list at
every call, on when he is alive and here. There is no manual mode, so an AI's
character is stopped by the party's bodies too. At a wall he goes half of what
is left of the way (or back, when his body is already in it), where America's
stands still, and the end of a pushed move is not tried again.

**Between scenes** `ccRestoreSpcCondition` does not look at field 13, and a
character is made a ghost, or alive again, by `dead` alone, not for having no
HP. In Vols. 1 and 2 `ConditionAdjustment` (0x005427c0) gives a revived
character full SP with the HP, leaves one who is a ghost already alone, and is
not called when a character leaves; Vol. 1 calls it only after an event
(`menu_clear`) and at a spring.

## The camera

- **The eye view** (Vols. 1 and 2) is another function
  (`cameraSetEyeLevel`, 0x0015fe80). The eye is 5 above the bone of Kite's
  head, `OBJ_t0 head`, so it nods with him; America's is 140 above his feet.
  Whichever stick leans further turns it, at 1.5; the turn is kept apart from
  his heading and starts at 0 each time the view is entered. America's turns by
  the right stick, and he turns with it.
- In that view (Vols. 1 and 2) **Kite cannot walk**, no menu opens, and
  **cross leaves it**, as L2 does. The save does not remember the view.
- Going up or down a floor sets the camera behind him again. America's keeps
  its angle and distance on another visit to the same floor.
- In a town the camera is not pushed out of walls. It is pulled in front of
  what hides him on both.
- A shake moves the point looked at by twice the eye's offset at any distance;
  America's less when it is near.
- **An event camera** (Vols. 1 and 2) sets `camResetFlag` as it starts, so the
  following camera swings to the heading of its last reset once the scene ends.

## Targets and bodies

- **Talking and choosing** (`ccCheckTargetRange`, 0x004cdef0): a character is
  in reach within 250, America's 300. The eye view has no reach of its own. In
  a fight, objects of type bit 0x8000 are not passed over.
- A player character walking through the gate (acts 12 to 14) can be chosen
  (`ccSelectTarget`, 0x004cd9d0).
- **Merchants** (`ccMerchan::main`, 0x004bbaa0): only the Administrators and
  the Grunt Shops (10, 16, 22, 28, 29) move, and only they stop him. Every
  later program does it for all.
- **Fading** (`ccChar::Draw`, 0x00519a50): in the eye view a body is drawn
  whole however far it is. A condition's tint is hidden while any event runs;
  America's scripts have a switch for it.
- **The party's members** (`ccFellow::Main`, 0x003fbe40): falling, being
  called and leaving are looked at before anything else in the frame, and a
  gate hack does not hold their AI.

## The town's player characters

The players who walk about a town (`ccRtownPC`,
[Infection's](field-game.md#the-walking-pcs)). All of this is Vol. 1 alone.

- **Leaving a shop** they say one of 24 lines (`rtpcChatTbl2`), the same for
  every shop. The draw is masked with 0x13, so **only lines 0 to 3 and 16 to 19
  are ever said**. America's has 4 for each of six shops.
- **The group that stands talking** has one conversation of 13 lines
  (`rtpc1ChatTbl`), a line every 121 frames, over and over. America draws one of
  four, and pauses after the last line. They do not turn to each other, and
  when Kite talks to one the others talk on.
- **One who is held up** turns back after 60 frames, as America's does. The
  fifth time in a row it gives up: it disappears where it stands and comes back
  as it would from afar. `eventMng` +0x18, how many are shown (10 at most), is
  not lowered for it, so **each one who gives up takes a place for as long as
  Kite stays in the town**.
- **Turning back** it walks to the landmark nearest to it first; America's
  skips that one.
- **Two points at the same landmark** (`ccNavi::RouteSearchByMap`): the line
  between them is tested 75 above the ground, not 150, and when nothing is in
  the way it walks straight to the goal.
- **Its body** is pushed out of every polygon wherever Kite is. An event that
  hides one (`npc_act 6`) leaves the body where it is, to be walked into.
- The landmark of the Chaos Gate, 44, is one in every town.

## The party's AI

`ccAI` and `ccAISystem` are the first of the four: some 80 functions act
differently from [Infection's](battle.md#party-ai) and some 50 of America's do
not exist. All of this is Vol. 1 alone.

**What a member does not do.** It has one routine for healing
(`ChatCommandHealPlz`, 0x0052fa50) in place of America's twelve functions. It
keeps no schedule of what the others are about to do, so two may see to the
same need. It does not notice its own level going up, does not talk as it
walks, and does not say that it is on its way back. A route to Kite in a
dungeon is walked to its end, in sight of him or not.

**Healing.** One need a frame, the first of these that it can see to: the dead,
itself, the member with the least HP (of two alike the later slot), its own
ailment, the others' in slot order. A skill is used 30 frames later, an item
60. Out of battle, half the time, it asks a third member who has the skill or
the item instead; the message then names, for an ailment, **the member who
asked and not the one who is ill**. Healing items are banded by the upper end
alone: one for 300 is taken for any need up to it.

**Attacking.** `SelectAttackSkill` (0x0053add0) keeps one candidate, the most
damage for its cost, where America's keeps four and draws. The skill is chosen
on the first turn and every 180 frames of `cycle`. No item is thrown. Being
able to act is asked once. There is no foe too far away to go after, and a
charmed or confused member gets no special turn. A member's normal attack
starts within its `armsRange` (300), Kite's, when the AI plays him, within
`attackRange` (160): `ccPlayer::Attack` (0x005404b0) is a member's but for that
and for the first turn.

**A combo cut by sleep or paralysis** never ends by itself. `ccFellow::Action`
(0x003fccf0) leaves the combo alone while either lasts, and the swing's clip
runs out meanwhile. Awake again, the member is at the first or second blow
(`attack` 1 or 2) without its act (15), and nothing goes on from there: they
stand, still attacking by `skillID` 1, until a blow lands on them or they have
to walk. America's version (0x0041c670) has one more line there, below act 7
the combo goes to `attack` 3, which reads like the repair.

**Choosing a target** (`Reconnoiter`, 0x005393f0). The member goes for any
target within its `territory`. One farther off it watches (mode 2) only when it
has no type at all, which no foe is: it goes for that too.

**Commands of the CHAT menu** are taken in any condition, asleep or paralysed
too. A command given twice does not begin again. A refusal allows no skills
whatever the strategy. The ocarina command does not ask whether an event or a
menu is up, and there is no `ocarinaUseFlag`, so more than one member may play.

**Messages.** The bus holds 50 waiting and 50 delivered (America 16 and 16). A
place is free while its name is -1; `state` is never read. A need of a
character without an AI has the name -1 as well, finds a free place, and so
counts as seen to: nobody heals him. Of the broadcasts a member answers 1 and
4 alone.

**In a town** (`ActInTown`):

- Going to Kite (`actType` 3) it plans the route first and looks for him after.
  Arriving, it still takes its step.
- It does not wait at a place for another (`actType` 94 and 101): 96 throws one
  draw away and goes on to 99.
- It arrives at a landmark within 50, not within twice its stride.
- Keeping its distance (mode 5), at 170 it turns about and steps away no more;
  from there to 260 it looks for a target.
- The frames it stands count towards being stuck.
- A member called back into the party goes to Kite at once (`actType` 3, not
  95).

**In a dungeon** `PathFindingInDungeon` (0x004c9b20) answers 0 for a goal cell
nothing leads into, where America's answers -1; since any answer but 0 sends
the member straight after Kite, Vol. 1's stays where it is. Four of the towns
have landmarks (`naviMarkTable` 72, 75, 69, 122), not five.

**Following** (`FollowPlayer`, 0x0052d000): the point behind Kite is all it
arrives at, not the 120 around him; one already walking is not made to run; it
stops with Kite's heading. What is ahead is looked for over its own width and
stride, not 1.5 times its body's radius. A body that sets off from standing on
a route (`MoveP2P`, 0x0052e510) always runs.

**An event's commands.** `SetRemoteCmd` has none to walk, America's 2, and
those from 3 on are one lower. The port keeps America's numbers.

**What they say** (`ChatMessage*`):

- One line a character for a big, a middling and a small hit, for a target
  and for being hit, where America has three.
- A hit is always worth a line but for a small one on a boss; being hit, every
  third time.
- No lines for a level gained, a present to another, a fallen member's
  equipment, an elemental hit or guard, a target that changes conditions, or a
  dungeon entered from a town.
- `ChatMessageModify` (0x005316d0) copies two bytes at a time, so a long line is
  cut at 80 bytes and never through a character.

## The enemies' AI

`ccEnemy` and its 22 races (gcmn enemy.cpp and enemy1.cpp - enemyZ.cpp,
0x00411eb0 - 0x0042af00), against [Infection's](battle.md). All of this is
Vol. 1 alone; America's Vol. 1 rewrote most of it.

**A frame** (`ccEnemy::main`): the start, `think`, `interruptThink`, `action`,
the step, the animation, the draw, `exclusive`. A hold is taken off before the
race's `action`, America's after it. A gold goblin freezes like the others.

**An affect** only leaves a mark; the foe takes the last one at the start of its
own next frame. Without the resistant shield. A middle boss loses a tenth of a
blow and never falls below half. The two affects of SP are the wrong way round
for a foe: a curse (4) gives it SP and a regeneration (10) takes it. Kite's are
right.

**Deciding** (`defaultThink`, 0x00413770). There is no backing off, no crisis, no
count of flinches and no rate of its life:

| act | Vol. 1 |
| --- | --- |
| waits | beyond `atkRangeC` it chases, within `atkRangeA` it runs away, else attacks once `atkDellay` is 0 |
| runs away | until the target is beyond `atkRangeB`, then attacks |
| chases | until the target is within `atkRangeB`; from frame 301 one frame in eight it attacks anyway |
| goes home | until within `territory`; from frame 301 it gives up by a coin every 32 frames |
| attacks | until the clip ends or for 301 frames (240) |

Every `setAct` starts the count again, even of the act it is in. An attack with
no skill ready is a wait. A blow makes any foe that is not attacking flinch,
whatever its level, and so does a miss.

**Choosing** (`selectAttack`, 0x00414fb0). A heal or a revival first, else
`ccRand() % n` of the `n` skills that are ready. The remainder keeps the sign, so
half the draws are below 0 and choose nothing, but those that divide. The shares
America gives each skill are not there. A buff or a debuff goes to anyone in
range by the lowest draw, whether they have it or not; a heal to the foe with the
least left, under half. A target is given up only when the one listed member is
down. A guest that cannot die is not spared.

**Stepping** (`moveEnemy`, 0x00412ff0). Up to six tries against the other bodies.
Each hit pushes the foe off, turns it the way it was pushed, slows it by 0.001 of
its radius and shrinks its body by a tenth. The last push counts twice in the
player's frame. It does not test the walls at all; America's asks for a line
past them on every step.

**Running away** (`actEscape`, 0x00415970) is straight from the target at 1.0 to
1.4 of `maxSpd`, turning by -0.075 to 0.325 of the way a frame: now and then it
turns a little towards it. America's slides, circles or
runs by how pressed the foe is.

**Steering.** Every race follows one plan and has only rates of its own: how fast
it turns, how fast its speed changes, and how much a turn still to make slows it.
America gave most races their own code. The rates are the `Gait`s of
`crates/piney-battle/src/enemy/motion/first.rs`. What stands out:

- A wanderer keeps a scatter of a quarter turn (golems and dragons an eighth, a
  ghost a half) every 16 frames.
- The first row of eight races runs into its attack: at 40 from beyond 200 for 32
  frames (the bats at 30 for 48, the menhirs from 250 for 24, race P for 16 from
  any distance, the undead at 1.5 `maxSpd` from beyond `atkRangeA`).
- The first two ghosts rush in attack 0 at 1.2 `maxSpd`.
- A box of any type stops running away after 49 frames; America's only the mimic.
- A scorpion makes no sound as it slides off.

**Gold goblins** (`thinkEGGold`, 0x00423500; `moveEGGold`, 0x00423a60) are the
rows 131 to 138, 140 to 143, 147 to 150 and 154 to 157. They have no hoard and no
tricks. Only type 4 ever attacks; the others run as soon as the target is within
`atkRangeC`. They run twice a frame, once by 0.6 and once by 0.8, faster and
straighter the nearer the target is, and on odd frames look for another target by
a coin.

**Dust.** There is no controller. `ccEnemyGenerateDust` (0x00418940) raises a ring
for every row of the clip that is playing, each time its period comes round
between its first frame and its last.

**Dogs, wyrms and dragons.** A dog breathes from both heads at once, in attack 4;
America's takes turns. The dragons rise in attack 4. The breaths do not ask
whether the foe can be seen. A flame that crosses the edge of the field is not
brought round to the player's side of it (`ccEnemyBrPart::move`, 0x00419470).

**Weapon trails and flashes** (`ccEnemyWeapon`, 0x0041a3a0 - 0x0041c840):

| | Vol. 1 | America |
| --- | --- | --- |
| layer of the trails and of every ray (`ccPrimRadiate`) | `effLayer` (3) | `refLayer` (6) |
| colours of a trail's lines | alpha a tenth of the strip's; the second edge's lands on the first, so a pair shows (tenth of the second, the second as in the strip) | each its own, alpha 1.1 of it |
| alpha of a flash at its heart | 0.4 | 0.7 |
| hues of earth, water and fire | 0x21, 0xaa, 0 | 0x1c, 0x98, 8 |
| a skill's flash | follows the weapon while the trail shows, then stays | follows it to the end |
| an edge's share of the colour, no axis longer than both others | 1 | by its number |

The rays face `cameraGetRot` in the eye view too. Eleven of the 61 kinds of foe
with trails of their own have fewer than America's, one to three for two to
five; the first kind of each race but the fourteenth has none.

## How enemies and objects are made

`ccEntryCtrl` and the races' constructors (gcmn 0x0041c8c0 - 0x0042aa00).

**Who placed it.** `ccEntryParam.entRoot` (+0x40) has other numbers for the same
things: 0 a corpse's box, 1 a portal's, 2 an event's, America's 1, 2 and 0. The
port uses America's.

**The races.** Each constructor leaves out what came later: the dust controller,
the hoard of a gold goblin, the percentage a skill's row is cut by. Rows 203 to
217 are the wyrms, all of two types that breathe; America's Vol. 1 put its
special foes on 203 to 206. A foe is 0x370 bytes, a menhir 0x360.

**A portal's group** is all of the row the area drew; America may draw again for
each after the first. A lone foe is doubled as in America, but not when its row
stands for a group of three or four. What an event's portal gives counts as the
portal's, America's as the event's; neither leaves a box.

**Objects:**

- An event's object has a row of 6 bytes with no count: it places one.
- A box that is disarmed leaves a twin with no trap at all (`param[2]` -1),
  America's one with trap 3. Nobody in the party says a word when a trap goes
  off, and its effect starts at the box's foot, not half way up it.
- A symbol that was used is still used when its room is entered again.
- In a dungeon, `SetItemBox` leaves out the boxes of kind 7, kind 0 is empty,
  and a boss warning that is not placed uses up no number of the event's.
- In a field, `SetFood` puts one food at a spot, America's up to three.

## Fields

[The area generator](area-words.md) and [the fields'](field.md) terrain,
objects, weather and lens flare are America's. What differs:

**Which areas there are.** The keywords have America's IDs and attributes, but
the last six (IDs 299 to 304: Wavemaster, Betrayed, Virgin, Facing Mirrors,
Beginning, Knights) do not exist, nor do the story areas 118 to 125. The words
of areas 71 and 47 have no case of their own.

**The crisis** (`saveData.crisis`) corrupts the Root Towns alone. America's `GO`
sets `hackFlag` 3 for every field and dungeon while it lasts.

**What is seen and heard:**

| | INFJ | INF |
| --- | --- | --- |
| a fire's smoke, transparency | 200 | 208 |
| steam, transparency | 101 | 109 |
| the heat haze | as wide as its sheet, turned by the field's camera | 1.3 times as wide, turned by the active one |
| thunder | sound 41 | 236 |
| what crosses the sky | servers 0 to 2 | 0 to 4 |
| the length of its shadow | twice its height | three times |
| what is far off (`WORLD_MAN`'s two samplings, 0x001957f8) | in blocks of 2 pixels from 3,000 on and 4 from 6,000, at alpha 0x30 | [soft](field.md), from copies a quarter and an eighth the size, at 0x48 |

**Skeith's arena** (gcmn 0x003e8670): the clouds stand still, and the reflection
is one of the objects (type 2 in `EA_MODELTABLEB0`, America's 0) on their layer.

**Arriving by a gate hack** (`gateHackingOutID`, table at gcmn 0x00544960). There
are 13 cameras, America's Vol. 1 has 19. An area without one takes the first,
America's none. Only a field is looked at, not a dungeon entered straight from a town.

## The field's control

`ccThGameCtrl` ([the walk](field-walk.md)) chooses targets, opens the menus and
asks for the attack as America's does, but:

- **PERSONAL's second form** opens on fields 1 to 12 alone.
- `inBattleDist` has no special values, so a script cannot hold a fight on.
- `menu_clear` holds the task for no frames: there is no `menuClrWait`.
- `plAttack` stays set while Kite is held or down.
- The members' levels are not looked at, so none is announced.

**The game over** takes one frame less to start:

1. The menus are forbidden and their panels and the map go away. In the same
   frame everyone registered is put under manual control, the fallen too, and
   taken off the lists. The game is not paused, no menu or message is closed,
   and no foe loses a condition.
2. The next frame the chat closes, the music fades and `ccThGameOver` starts.
   After that nobody is looked at again.

**The map button's choice** (`WORLD_MAN` holds it) lasts until the game is left.
America writes it into the save.

**The party.** A member who left and is invited again keeps `recallFlag`.

## Grunties

`tools/test_grunty_rs.py` and `tools/test_ride_rs.py` compare them.

**In town.** The towns grow the first five kinds only.

- A grown Grunty is set down with no turn. America gives it the turn of its
  place in the town's file.
- The kinds from the sixth on have no lines and no cry.
- The steps of a grown one that runs off are silent.
- `ccEntryEventMng` (0x001adbf0) would set the dogs' routine going in town 2
  too, and no walking players in town 3. This volume has neither town.

**Riding.**

- **Getting off** works from the first frame, not from the 32nd. It takes Cross,
  whatever the save's cancel button is, and only while the camera follows Kite.
- **L2** does nothing in the saddle: the flute's menu waits open until the ride
  is over (`ccUseItemRequest`, 0x005289d0) and `cameraMain` wants none. So the
  next rule has no button that reaches it.
- **In the eye view** the Grunty stands and keeps its heading. The eye is 5 above
  the bone of Kite's head (`OBJ_t0 head`), as he was last drawn: he is not
  drawn in that view, under any camera. America's eye is 250 above the
  ground, and with the field's camera the heading follows it.
- `ControlMove` writes the heading every frame, so it is always a whole number
  of the 65536ths of a turn.
- `ccSpcSleep` leaves the characters' walking and standing flags alone.
- `ccPuccigusoExit` (0x004c5d60) leaves the Grunty's body in the collision until
  it is deleted, after the picture is back.
- `ccSPC::Wakeup` (0x00543cb0) ends the skill and starts the weapon's trails
  again. The act, the restraint, the flags and the conditions stay, and no
  member remarks on the ride.

## Dungeons

`DUNGEON` (gcmn 0x0055acc0 on, 0xd38c0 bytes) has no leaves, no tree and no
second group for its objects' textures; `WORLD_MAN` has no `dungeonback`.

**How a random one is made** ([the rules](dungeon.md)):

- There is no `ChooseRoomSize`. A room is small with `fieldrand(100)` below 20,
  large below 50, else medium, on every server. America's Vol. 1 does so on
  servers 0 and 1 alone.
- The dungeon's first room is never made medium by a draw of its own.
- `MakeFloor` has 27 room tables, America's 31: the second set of large rooms is
  not there.
- Story flag 3 alone makes the later types (`E`); no word of the save is read.

There are 82 story dungeons, America has 88, and the save has no crisis that
`GO` asks about.

**On the way through:**

- Going back up from a lake's second dungeon (`GO(2)`) leaves `fieldrand` as the
  room left it. America puts its seed back and starts its count again.
- The last door of area 66 stays open once passed. America bans it.
- Area 47's way out leads to field 9, as on Mutation; America's Vol. 1 to 10.
- A warp door does not turn the camera behind Kite.

**What is seen:**

- The hanging and moving pieces of types 0 to 3 (`ANM_sd1ag0_a`, `sd2ag0_a`,
  `sd3ag0_a`, `sd5ag0_a`) keep their first colours where the rest of the dungeon
  changes its palettes. `SetAnmObject` has no `ChangeClut`, and no other model
  has their materials. Type 1's list (58 names, America's 62) does not even have
  the four palettes of its pieces, `CLT_sd200o15` to `sd200o18`.
- Area 101's room has no tree and no falling leaves.

## The maps

[The map](map.md) is drawn by the same rules but for its place and its fade:

| | INFJ | INF |
| --- | --- | --- |
| a town's view | (340, 48) | (340, 36) |
| a field's, a dungeon's view | (340, 48) | (340, 28) |
| the dungeon's floor label | (378, 32) | (350, 34) |
| the field's label | (344, 52) of the screen, on the font layer, drawn last | (10, 6) of the view, drawn first |
| the field's heights and objects | alpha 112 and 64 | 0.7 of them |
| the dungeon's backdrop | alpha 64 | 0.7 of it |
| a portal on the whole field map | 2 x 2 | 4 x 4 |

- On the whole field map the dungeon's sign has the heights' alpha, 112; America
  sets it to 128.
- A dungeon's stairs are drawn before the portals and gimmicks, so under them.
- `MakeMiniMap` clears a square whose ray meets no ground. A room entered next
  to another can so rub out the edge of it.
- `ccSprite::MakePacketStr` writes a cell that is off the screen as well. The
  screen's edge hides it, so the picture is the same.

## A fight

`ccChar`'s and `ccSkill`'s rules, against [Infection's](battle.md). All of this
is Vol. 1 alone.

**A hit** (`CalcBattleDamage`, 0x0051c380):

- A character that is falling (`dead` 1) hits nobody.
- `h` from 0 up is the roll itself, and then no critical, protect or drain is
  drawn; 0 is a miss. America's 0 is a sure hit.
- There is no Exdefense, so no immunity and no shield shown for one:
  `ccEnemyParamData` has `itemRate` in its place.
- The dying strike works on a boss and on a foe without an entry.

**A skill's damage** (`ccSkillDamage`, 0x00521bb0). There are no elemental
criticals: nothing is drawn for one, shown or said. What a splash takes off a
bystander is halved after the formula and not in it, so one that misses (-1)
hits for 0. An estimate (`ccSkillDamageValue`, 0x0053b390) with no target is -1
for each hit, America's 0; a member announces it so. `ccSkillDamage2` (0x00522170) with a range of 0 hits nobody. The
target is not told which skill it was: the id in its affect is always 0.

**Conditions** (`_ccSkillModifyCondition`, 0x005234d0) last as long on the party
as on a foe, in frames:

| condition | Vol. 1 | America, a foe | America, the party |
| --- | ---: | ---: | ---: |
| paralysis, sleep | 600 | 900 | 450 |
| charm, confusion | 300 | 600 | 300 |
| slow, a debuff | 1800 | 1800 | 900 |

A Data Drain leaves paralysis or sleep for 600 and slowness for 9000 (America
450 and 900). Poison and curse go on while a menu is open. The effect of a
condition is drawn in the eye view too.

**Curing and paying.** The Antidote and the Restorative tell their target it was
cured even when nothing was wrong. The SP of a buff, heal or cure may take the
caster below 0. A skill changes no condition of a target that is down or off
the command lists.

**A skill starting** (`_ccSkillRequest`, 0x00520900) shows on the target of a
buff or debuff, where America shows it on the target of an attack.

**Being hit.** Kite's panel does not shake, and nobody hears over the bus that a
member went down or got up. Each kill takes 1 to 3 off Kite's infection
(`count % 3 + 1`), America's 2 to 4.

## Skeith

Vol. 1 fights one boss, in event 30. The code of the second to the eighth and
of Kyvia is on the disc and nothing reaches it. Skeith's acts, their clips and
his order of attacks are the American ones ([boss](boss.md)); his picture, his
effects and their lives too. What differs:

**No staging.** There is no cinema: no bars and no name over his magic, and the
cursor stays. The wave does not shake the camera, and the stage keeps its layer
through the magic, which America switches as it starts and back at the end.

**Holding the party** (`LockPlayer`) forbids the menus at once. America asks for
it and forbids them when none is open.

**His Data Drain** (0x0044bb70) comes at once. He holds the party, aims and
starts the scene in one frame, where America waits 45. When there is nobody to
aim at the party is held all the same, until a later attack lets it go.

**Being hit** (`ccBoss::Affect`, 0x004340a0):

- Kite's Data Drain takes him to a tenth of his HP, now his most as well, and
  ends his protect in the frame it lands. America does both after the scene
  (affect 21), and then gives him 4500 HP.
- A blow counts even with the whole party down.
- While he is held his protect still falls to a blow, and it does not come back
  by itself; America's is the other way round.
- He keeps the speed he had as he dies.

**Whom he aims at** (`SelectTarget`, 0x004359b0) has 11 rules, America's 15: the
four that weigh a member's magic are missing, and 8, 9 and 10 are America's 12,
13 and 14.

**The boss camera** (`ccBossCam`, 0x130 bytes, America's 0x140):

- It turns from where the camera points in each frame, not from its own last
  turn, and swings round to him from the first frame, where America starts out
  behind Kite in line with him.
- The turn is measured on the plane about Kite, so it takes the short way over
  the edge of the map.
- It looks one unit ahead of itself, America's 1000.
- With camera schemes 0 and 1 L1 brings it near and L2 takes it far; America has
  R2 and L2 there. Schemes 2 and 3 are the same.

**The death's effect** (`ccBossEffDead`, 0x0043e230) asks its last generator for
its end after that has been freed. It works because nothing has written there
yet. The port ends it with the generator, as America's does.

## The field's menus

`ccMenuCtrl` and the menus of `GCMN.PRG`, against [the American
ones](field-ui.md). All of this is Vol. 1 alone but the words' order and the
numbers' letters, which are Japanese on every disc.

**Numbers.** `menuList` has 86 rows, America's 89: Voiceover, Movie Text and
Area Information (19, 20 and 87) do not exist, so a menu from 21 to 86 is two
lower here, and 85 is "no menu". The port goes by America's numbers and turns
them at the table.

**The control's members** stand earlier:

| member of America's | here |
| --- | --- |
| +0x16, +0x26, +0x28 | +0x10, +0x20, +0x22 |
| +0xb8, +0xf6 | +0xa0, +0xde |
| +0xfa, +0xfc, +0x234 | none |
| +0x18c, +0x1ac | +0x154, +0x174 |
| +0x238, +0x23c | +0x1fc, +0x200 |

**Letters.** A name or a word is a slot of 14 x 16 characters, a number is
written in full width (`hankaku2zenkaku`, 0x003ec980) and the large font is
20 x 20. A sentence about a thing names the thing first, so "Use %s?" and its
like have their two pieces the other way round. The sprites send a cell that
is off the screen, which America's leave out; the picture is the same.

### The HUD

`Disp` (0x004d2090).

- **The eye view** shows no map, target, panels or life bars.
- **A battle's banner** is two lines: one in capitals going left, one in
  Japanese going right. America has the capitals alone.
- **The target's cursor** points at half the character's height, America's at
  0.45 of it, and may reach the screen's very edge (0 to 512).
- **A life bar** stands at the character's feet, where America's stands at 0.9
  of the height. Only its height is held, to 0 - 336. "ENEMY" at the screen's
  edge is at the feet too.
- **A foe that protects itself**: the broken protect's mark is 120 up and
  `SetProtect`'s 200 up.
- **Immunity** is named for bosses alone, by their rows: Cubia's cores hold
  against either kind in turn and Innis against magic. None is in Vol. 1.
- **The help** does not fade in again when the cursor moves.
- **The noise** of town 4 comes at any level, America's at level 3.

### Items, chests and statues

- **One list.** Whatever is opened draws from `areaItemList`, seven lists a
  server of which the last is the story areas', and a statue from its own six.
  There is no richer list for a trapped box and no poorer one for a barrel. A
  story area's item level names the entry itself. Elsewhere one of five in a
  row is picked, by the frame counter and not by `rand()`.
- **A barrel** holds something one time in six, America one in three.
- **A statue** gives one item, America up to three.
- **Area 69's dungeon has two**, in rooms 3 and 4 of its last floor (`D0491_room`). On
  every later disc room 4 is an ordinary one.
- **The party** says nothing about a chest.
- **A full bag** asks nothing: OK on an item swaps it for the new one, cancel
  leaves the new one.
- **Books**: there are 30, and a stat they raise or lower is not held to
  0 - 999.
- **The second SP drink** gives 500, America's 250.
- **The Recovery Drink** heals what its skill heals (`ccItemSkillRequest`,
  0x00527d50); America's asks for 800 with `ccItemSkillRequestParam`, which
  Vol. 1 has not.
- **The Sprite Ocarina** plays without the question.
- **A key item** used shuts the menu. The Grunty Flute works in every field; it
  picks the Grunty itself, and while it comes Kite can die and the enemies keep
  their conditions.
- ITEM shows no count of what is carried.
- **A Data Drain the events forbid** shuts SKILL without a word. America's tells
  of Kite's promise.

### PERSONAL's pages

STATUS and EQUIP write physical or magical before the four numbers and stand
lower on the screen. Every help is two lines. EQUIP leaves its list scrolled as
it was after a change. Gate Out is where America has Area Information.

### The Spring

The help is two lines with the item's name first. The party stays in sight, and
the enemies keep their conditions.

### Data Drain

- Cancel held as the screen goes black skips the movie.
- A boss is not told before the movie (America's `EntryAffect(21)`).
- The drained enemy is in the movie from its first frame, America's from
  frame 30.
- The side effects lower a stat for 1800 frames, America 900; paralysis and
  sleep last 600 and slowness 1800.
- The loss of 1000 experience takes a level whatever Kite has, and at level 1
  gives him the 1000.

### CHAT

- There are no orders about equipment. In a town the page is one window of two
  orders, without members or tabs.
- A member's own orders are four in a battle and one outside it: "use a skill".
- The nearest 16 of anything are looked at for a target, later the nearest 16
  enemies.
- An area skill ordered so does not mark its other targets.
- The lesson of the skills lists the Sprite Ocarina's order too, and casts
  skill 154, which later is 155.

### The Chaos Gate

The address is in large letters, and its words stay as solid as the windows as
the steps change. The enemies' level is looked up every frame. The list of the
places visited keeps no story area.

**The gate hack** wakes the scene before its last flash, so the picture breaks
up as it moves, and stops it again once the screen is black. Its buttons are
in the large font, with circle for "Execute" and cross for "Cancel".

### The Ryu Books

Numbers are in full width with their unit after them, in the text's own font.
Book VII says the springs in one line less.

`PadControl08` (0x003f36c0) reads Book VIII's pages differently. It asks its
menu without a wait, and then once more what is open by then. So cancel can
close the food page while that is still opening, which leaves its window one
cell wide of its place, and a press that closes a page can also move the menu
beneath it.

### OPTION

Controller lists its last two labels, cross and square, the other way round. A
stream of the menus always fades from black.

### Shops and storage

- The counts of what is carried and stored are not shown at a page's top.
- An icon stands level with its row, America's 2 higher.
- The question before buying or selling has a line of its own for the sum.
- Elf's Haven greys nothing. "99 of it there" is told in three lines.
- The Recorder's slots are a window of 9 cells, 11 later.

### Talking, gifts and Grunties

- **A walking player** has one table of lines, by the story, and wants
  something first: "<name> 2, if there is one, for <name>". Its trade is drawn
  once, at the greeting. Asked again it tells the same one until Kite leaves.
- **A gift** is worth its price: the members have no rates by kind of item. Only
  Mia's Aromatic Grass (item 14/10) is worth 50,000 to her, as in America
  (`PresentMenu`, 0x00503fdc). The thanks go up at 100, 5000, 10000 and
  200000 GP. The others say nothing about it. There is no set of cat's armour
  and no skill 289.
- **A breeder** has one table of "About" lines.
- **`npcTbl`** has 158 rows.

### Trade

`TradeMenu` puts one thing into the offer at a press. When it is done
(0x005002d8 to 0x00500780), without America's waits between:

1. The first book is read (step 10), and what it did is told (13, 12).
2. The dearest piece of equipment is tried on, then the next, until one does
   not suit the member (12, 14).
3. The rest goes into the bag (14).

The step after a book goes on with the equipment and not with the next book.
A second book is only met by the third step, which has it read without a word.
That is a slip in the original, and the port keeps it.

The balance is four stars. The help about an item is still written on the
frame its page is left with OK, where America's page returns before it.

### In and out of a town

`ccSetupGameCtrl` (0x001668e0) restocks the members' kit and the trade lists
together, in each new scene of a town and in a field entered from one. America
does the kit only in a town reached from outside, and the lists on the way into
a dungeon too.

- A member with more than 20 things also sells Mage's Soul to Recovery Drink and
  the Sprite Ocarina (`SetSpcItemTown`, 0x00173510).
- `SetTradeItemTown` (0x001739f0) puts back all 16 trades of a list. No town
  offers a pick of its own, and nothing is drawn for one.

### Balloons

A balloon is as wide as its letters times 14.

## Effects

`ccEffectCtrl` and the spells, against [Infection's](effects.md). All of this is
Vol. 1 alone.

**Tables.** `effectTbl` has 164 kinds of effect, America 173: the last nine
are not there, the word of an elemental critical, the guard's and the pieces of
the spells 289 and 290. There are 239 rows of
generators (244), 142 of force fields (148) and 231 of textures (245). The
textures America numbers 59 to 66 are not there, so from 67 on a number is 8
lower on the disc. The port uses America's numbers and turns them to the disc's
at the table; the numbers in the generators' and particles' own rows are the
disc's already.

**Drawing.** Every effect is on the one effect layer, the words too, so
something nearer can cover them. No piece asks for fog. A piece that is an
animation always turns in the order z, y, x. A row of glyphs keeps the ones off
the screen, where America leaves them out of the packet.

**Numbers.** Each rises alone, over where the character stood
(`ccEntryFlyFontNum`); none stack and none follow anybody:

| number | size | from |
| --- | --- | ---: |
| a blow, a heal, poison, MISS | 1.4 by 1.5 | -20 |
| experience, "EXP" after it | 1.2 by 1.4 | -20, +30 |
| experience lost to a Data Drain | the same | -30, +30 |
| LEVEL DOWN | 1.2 by 1.4 | -40 |

CRITICAL, NO DAMAGE and the dying blow's word stand 20 over the head (NO DAMAGE
100) for 80 frames, at their own size in the field: America pulls them close to
the eye and shows them for 50. LEVEL UP grows to 2.5, not 3. There are no words
for an elemental critical or a guard, no resistant shield, and no number beside
the icon of a condition.

**Blows.** A critical, a physical skill's wave and the convergence's burst shake
the camera from any distance. Pieces of rock and ice look for the ground under
them on every frame, America's on one of four.

**A Data Drain.** Every orb starts at its first picture.

**The portal** (`ccMagicCircle::main`, 0x0042d690): farther than 7000 it is
not drawn, even while it opens.

**The spells of levels 1 and 2:**

| spell | Vol. 1 | America |
| --- | --- | --- |
| tornado | the smoke, rings, pieces and thunder follow the target; it ends if the target has gone by count 20 or 30, and still hits one that is falling | stays where the target stood, and spares one that is falling |
| fall | a meteor hurts nobody once the target has gone; meteors spread over a big target as over a small one, without a ceiling | hurts where it lands |
| convergence | the pieces have 300 frames and are waited for | 200, then it bursts without them |
| upheaval | a generator of particles on each pillar (147 to 149) | none |
| summons | the ring at count 45, the damage at 85, the end at 95 | 30, 52, 62 |

A summons' ring lives 80 frames (40) and its creature 100 (65). The waves come 40
frames after the ring (12) and live 40 (20); the pieces come 10 after the waves,
8 for each level (6 and 2 for each level). The bolt of the thunder spells is the
bosses' own, `ccBossEffThunderbolt`. `ccSkill::Main` has no system for the
spells 289 and 290 and ends them at once.

**The spells of levels 3 and 4** (gcmn effect2.cpp, 0x004a0a00 - 0x004b80c4).
Every element reads where the target is from the spell as it goes, where
America's keep a copy:

| spell | Vol. 1 | America |
| --- | --- | --- |
| fall | hurts whoever stands where the target is now, nobody once it has gone; 16 pieces of debris at 45, at level 4 a ring for each piece | hurts the target; 4 at 20, no ring |
| thunder fall | a sound for every bolt, and lightning where each lands at level 4 | a sound for every second bolt, and lightning once at the end |
| convergence | each piece bursts alone; level 4 ends with a burst at 10 of them; one charging sound a cast | bursts of two kinds, and up to three sounds |
| upheaval | the raised rock, tree and hand trail dust from 200 above and throw nothing as they go | no dust; fragments, debris and a flash |

A fire and a fire ball leave two trails, a plasma ball one. The dark ball has
three generators of stars, America's one. A lightning bolt has a sprite on every
link. Rings, balls and the summons' sprites stay in the fog.

**The summons of levels 3 and 4** (`ccSummonsSystemElement`, 0x004a5330). The
creature starts once the magic circle has grown, faded and gone; America's
starts at frame 30, over the circle. No creature hurts anybody: the spell's own
system strikes.

| summons | Vol. 1 | America |
| --- | --- | --- |
| the rising sparks | 5 a frame at first, 100 for each level | 3, 80 |
| water, level 4 | each bubble throws 12 and 28 pieces | 10, and a ring |
| thunder | 12 bolts, each with a ring and lightning | 6, the last with a ring, lightning and an explosion |
| dark, level 3 | a bat that has landed flies again, for 120 frames | each of the 32 flies once, for 60 |
| dark, level 4 | 16 light balls, one to four every 16 frames for 120, each along one curve | 4, one every 16 frames for 150, each over four curves |
| none, level 3 | 16 stars with tails | 8 without |
| none, level 4 | every star bursts with a ring of any of eight colours and 16 pieces | every second star explodes |

The curves' weights are multiplied in another order, `t * ((3 * (1 - t)) * t)`
for America's `(3 * (1 - t)) * (t * t)`, and round differently.

## The loading card

`ccLoadDisp` (0x00193e80 - 0x001955d4) centres its lines by 20 pixels a
character. The field's three words run together with no space, and the server
is written out: "Δ（デルタ）" at x 300 in its colour, "サーバー" at 420 in
white. America has "Δ" at 364 and "Server" at 388, both in the colour. Every
Japanese disc does this. Vol. 1 alone shows the card for field 8 as well.

## Scenes

`streamTbl` (0x002fd1e0) has 106 scenes, Infection's 134. The numbers agree up
to 46; from 52 on Vol. 1 has its own:

| scene | what | INFJ | INF | later |
| --- | --- | ---: | ---: | ---: |
| `str1310` | | 56 | 58 | 58 |
| `str6100` | | 91 | 106 | 112 |
| `str7000` | the Chaos Gate | 92 | 107 | 113 |
| `str8100`, `str8200`, `str8300` | Data Drain, small to large | 94 - 96 | 109 - 111 | 115 - 117 |
| `str8801` - `str8808` | the covers of Ryu's books | 97 - 104 | 112 - 119 | 118 - 125 |

The town in crisis has no gate scene.

**Parody Mode's scenes.** `streamTblp` (0x002fefd0) is a second table of 106, in
the place America's has the English one, and `ccStreamInit` (0x00192310) takes it
while `parodyFlag` is set. No American disc has one. 84 of its headers are the
story's, and 42 and 46 are `strdummy`. `STR1P.BIN` has scenes 2 to 16 of its
own, and copies of the story's 0, 1, 17, 18 and 20. Most of its members' names
end in a `p` that the table leaves out (`str0110p.tmp` for `str0110`); the game
looks at neither.

They are the story's scenes with other words, frame for frame as long:

- Every actor, mouth, light and material moves as in the story.
- The voices are recorded anew, and the captions (`evStrMsgTblp`) come at their
  own frames. Scene 10 keeps the story's sound; its one caption is reworded.
- In `str0110` (4) the camera stands 2 units aside, the cut to Aura's face comes
  at frame 1033 for 1001, and the book is held another way for 290 frames.
- In `str0150` (7) the cuts are the same and the camera sways less than a degree
  otherwise, but looks 4.5 degrees higher at Kite's face (frames 752 to 762).
  No other scene's camera differs.

`ccSndStreamCtrl` (0x00179a30) changes the music for fewer scenes than
Infection's: it hands over to the area's second arrangement for 8 and 56, and
has no case for `str1280` and none that switches to battle music
([sound](sound.md#streams)).

`DataDrainMenu` (gcmn 0x004e3b50) knows three targets by number, 0 to 2
(scenes 18, 37 and 44), and plays the large one for any other.

**What a scene's effect task draws** is Infection's
([the effect tasks](stream.md#notes-subtitles-and-effects)), but:

- The feedback is half a pixel lower and to the right: its `MakePacket`
  (0x001069f0) puts the strip down without America's half pixel off
  (0x00106d70).
- `ccView::SetFrame` (0x00104990) keeps the clip box as it works it out,
  7167/16 at the right and 2271.9998 at the bottom, where America rounds
  it. The inversion covers a sixteenth of a pixel less.
- **A member drained** (`str9104`) is not letterboxed, has no fog and no
  skill's name over it.
- **The feedback of the drain movies' `str9101`** vanishes when it should
  fade: its cue 5 gives the fade a length of 0x808080 frames, its own
  colour (0x00181c5c), where America gives 60.

## The staff roll

`ccThStaffRollCtrl` is America's ([the staff roll](desktop.md#the-staff-roll))
but for its letters, which are two bytes wide:

- A line has 26 letters of 20 dots, America's 44 of 12, and begins at x -256,
  America's -262.
- The letters a line is scrambled with come from `ccGetRandomSJIS`
  (desktop.prg 0x003f2910), on `rand` where America draws on `ccRand`: a
  kanji, a katakana, a hiragana, or a wide small letter, capital or digit, each
  as often.
- A settled letter gives way to a random one where the credit has a space. The
  test for the space's first byte compares a signed byte with 0x81 and never
  holds, so every letter whose second byte is 0x40 gives way too.

It runs for 7,262 frames, America's for 7,231.

## Sound effects

`seData` (0x002f8320) has 223 rows, the later ones 237. It lacks the rows
America numbers 70, 99 to 103, 196, 197, 213, 214, 232 to 234 and 236; the
rest are in the same order. The port uses the later numbers everywhere and
turns them to the disc's own at the table.

With no camera set `calcPan` (0x00176fa0) answers 99, far right, where America
answers the middle; and it has no case for the eye view, so there a sound pans
as it does behind Kite.

## Music

`SNDDATA.BIN` has 74 banks and 142 sequences, America's 79 and 150. The driver
is America's but for these, which Vol. 2 of Japan shares unless Vol. 1 is
named:

- **The towns.** `ccSndBgmCtrl` (0x00177ac0) starts sequences 0 and 2 in
  Dun Loireag only; every other town starts sequence 0. No town adds a sequence
  for the crisis.
- **`sound 10`.** On Vol. 1 only the desktop's case takes the hold: in a field, a
  dungeon or an event area the music starts all the same, and the hold waits
  for the next desktop.
- **Piros.** On Vol. 1 `ccSndSQLoad` (0x0017ddf0) tests for him in a dungeon too,
  so his theme plays there as in a field.
- **OPTION.** `ccSndChangeOption` (0x00176340) sets ports 1 to 3 wherever Kite
  is; it does not spare the church's or the breeder's port.
- **The main volume.** `ccSetMainVol` (0x001761c0) compares the option it holds
  (0 to 256) with the hardware volume the new one makes, where America compares
  option with option. Setting the same option sends it again, and 1 after 63 is
  not taken.
- **The jukebox's row 47** (`Wave[47]`, titled as the 48th piece, the Ryu Books'
  168th reward) has a `bgNum` of -1 on Vol. 1, America's 8. `ccSndChangeData`
  reads the words before `sqDataEvent`: a bank and two sequences of no size, so
  the jukebox falls silent.
- **Dungeons.** `sqDataDungeon` has ten kinds, America's eleven.
- **Leaving an area.** `ChangeRequest` and `ccSndGameOver` (0x0017c130) always
  clear `gameStart`. America spares it in area 15 while the scene stays, so the
  church's music runs on through its door.
- **The church** (`bgmChurch` 0x00178c60). Going in, sequence 1 comes in over 10
  frames where America sets it at once, and the volume outside is compared
  before BGM's volume scales it.
- **After the Grunty Flute.** `ccPgBgmEnd` (0x0017bf10) leaves the battle's
  switch set on Vol. 1.
- **`BGM.BIN`.** The same file. `wavPlay` (0x0017aca0) sends 0x7fff whatever
  BGM's volume is. Vol. 1's SEWORDS.IRX is an older build with larger packets,
  so the staff roll's track ends 17,481 samples early, America's 329
  ([voice lines](../formats/voice.md#streamed-music-voicebgmbin)).

## Voices

One language: `ccEvVoiceRequest` (0x0017add0), `skillVoicePlay` (0x0017a9b0) and
the field's groups have one table each. `ccVoiceRequest` has no groups -9 to
-12 (four Grunties) and -40 (Fidchell).

- `VOICE/PGUSO.BIN` ends in 46 lines of the Aqua and Milk Grunties, which no
  code of the disc plays.
- `VOICE/EVVOL1P.BIN`, Parody Mode's, has two lines no row names: one where
  event 1's messages 1 and 2 are silent, and the story's own line 58 of event 3,
  past the end of the parody table.
- An event's stop also clears `ccSnd` +0x136.

## Checks

On `infection-jp`, against the running program: `tools/test_demo_rs.py` (the
title, the load screen), `test_save_init_rs.py`, `test_desktop_rs.py` (icons,
messages, lettering: 1,144 strings of the disc in both sizes),
`test_desktop_menu_rs.py` (START's menu), `test_desktop_apps_rs.py` (mail,
wallpapers, audio, news), `test_desktop_data_rs.py` and
`test_desktop_savemenu_rs.py` (saves), `test_desktop_name_rs.py` (the name
entry), `test_toppage_rs.py` (the top page and the board),
`test_event_vm.py`, `test_desktop_announce_rs.py`, `test_battle_event_rs.py`,
`test_evchar_rs.py`, `test_piros_rs.py` (the event scripts),
`test_world_rs.py` (Kite, the camera, targets, merchants, the town's players),
`test_evcam_rs.py` (the event cameras), `test_battle_party_ai_rs.py`,
`test_battle_chat_rs.py`, `test_battle_navi_rs.py` (the party's AI),
`test_battle_rs.py`, `test_battle_flow_rs.py`, `test_battle_fellow_rs.py`,
`test_battle_kite_rs.py` (a fight), `test_battle_enemy_ai_rs.py`,
`test_battle_enemy_motion_rs.py`, `test_battle_spawn_rs.py`,
`test_enemy_weapon_rs.py`, `test_enemy_breath_rs.py`, `test_dust_ctrl_rs.py`
(the enemies and the objects), `test_effect_rs.py`,
`test_effect_draw_rs.py`, `test_effect_hit_rs.py`, `test_effect_str_rs.py`,
`test_effect_skill_rs.py`, `test_effect_particle_rs.py`,
`test_effect_misc_rs.py`, `test_effect_spell_rs.py` (effects and the attack
spells), `test_battle_boss_rs.py`, `test_bosscam_rs.py`,
`test_boss_effect_rs.py` (Skeith, his camera and his effects),
`test_fieldui_rs.py`, `test_fieldui_personal_rs.py`,
`test_fieldui_option_rs.py`, `test_fieldui_shop_rs.py`,
`test_fieldui_talk_rs.py`, `test_fieldui_trade_rs.py`, `test_chat_msg_rs.py`,
`test_battle_items_rs.py`, `test_battle_drain_rs.py` (the menus),
`test_areas.py`, `test_area_rs.py`, `test_field.py`, `test_field_rs.py`,
`test_field_rt.py`, `test_field_ambient_rs.py`, `test_gate_out_rs.py` (the
fields), `test_gamectrl_rs.py`, `test_party_rs.py` (the field's control),
`test_grunty_rs.py`, `test_ride_rs.py` (the Grunties),
`test_dungeon.py`, `test_dungeon_rs.py`, `test_dungeon_rt.py` (the dungeons),
`test_map_rs.py` (the maps), `test_lights_rs.py`, `test_shadow_rs.py`,
`test_anim.py`, `test_morph_rs.py`, `test_fobj_rs.py` (scenes and models),
`test_listener_rs.py`, `test_merchcam_rs.py`, `test_foe_rs.py`,
`test_battle.py` and `test_loaddisp_rs.py` (the loading card). The disc and
the tools that read it: `test_tables_rt.py`, `test_evscript.py`, `test_ccs.py`,
`test_vu_rt.py`, `test_mips_rt.py`, `test_dwarf1.py`, `test_eemu_rs.py`,
`test_sound_rt.py`, `test_sound_rs.py`. The sound: `test_sound3d_rs.py`, and
piney-sound's own tests against `tools/sound_ee.py`, `tools/iopemu.py` and
`tools/test_stream_rs.py music` (the driver, the voices, the skill words, the
music around the streams). The streams' tables and the gate's scene, the
story's and Parody Mode's: `test_stream_rs.py`; the scenes' effect tasks:
`test_stream_tasks_rs.py`; the staff roll:
`test_staffroll_rs.py`. They run with `PINEY_VOLUME=infection-jp`.

The story plays off screen from the first mail to the staff roll:
`japans_vol_1_whole_story` (piney-game, one of the ignored tests) has the
autopilot end all 31 events, in 310,200 frames.
`japans_first_grunty_lets_go_by_cross_alone` (piney-game) blows the flute in a
field, rides, tries L2 and Circle, and gets off.
`parody_modes_scenes_are_the_storys_spoken_anew` (piney-stream) plays scenes 2
to 16 both ways.

## Unknown

Nothing.
