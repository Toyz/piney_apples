---
title: How Japanese Vol. 1 differs
status: partial
volumes: INFJ
covers: INFJ SLPS_251.21, DATA/DEMO.PRG, DATA/DESKTOP.PRG, DATA/TOPPAGE.PRG; 0x0015cce0 ccKanji::Disp, 0x0015bc40 ccGetExtendedCode, 0x001aada0 ccEvent::CheckOperate, 0x00171a90 ccSaveData::Init, 0x001723a0 ccSaveData::NewGame, 0x00179a30 ccSndStreamCtrl, 0x002fd1e0 streamTbl, 0x002fefd0 streamTblp, 0x002f8320 seData, 0x001a1850 ccEvent::Execute, 0x001aa310 ccEvent::DispInfo, 0x00193ff0 ccLoadDispInit, 0x00194cc0 ccLoadDisp::allDisp, 0x00195110 ccLoadDisp::serverDisp, 0x0015ec70 cameraMain, 0x0015f780 cameraPosCalc, 0x0015fe80 cameraSetEyeLevel, 0x001ac9d0 ccThCameraExecute; gcmn 0x0053cbe0 ccPlayer::ControlMove, 0x0053d4a0 ccPlayer::AnimCtrl, 0x0053fa10 ccPlayer::CameraPosSet, 0x00542970 ccSpcChar::HitCheck, 0x005427c0 ccSpcChar::ConditionAdjustment, 0x004cdef0 ccCheckTargetRange, 0x004cd9d0 ccSelectTarget, 0x004bbaa0 ccMerchan::main, 0x00519a50 ccChar::Draw, 0x003fbe40 ccFellow::Main, 0x004bc490 ccRtownPC::ccRtownPC, 0x004bd000 ccRtownPC::move, 0x004bd460 ccRtownPC::main, 0x004bd5e0 ccRtownPC::normalMode, 0x004bdf10 ccRtownPC::eventMode, 0x004c88a0 ccNavi::RouteSearchByMap, 0x0058aaa0 rtpcChatTbl2, 0x0058ab00 rtpc1ChatTbl
worklog: 722, 724, 725
---

# How Japanese Vol. 1 differs

The rules of Kansen Kakudai (`SLPS_251.21`) from power-on to the first town
that are not American Infection's. Everything not named here was compared and
is the same, for the desktop, the event scripts, Kite's movement and camera,
and the players who walk about a town; the rest of the field's rules are not read yet
([the plan](../../plans/japanese.md)). Addresses are INFJ's. The disc, its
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

## A new save

`ccSaveData::Init` (0x00171a90) takes no argument and has no `voice`
(+0x842c), `mapMode`, `strWinMode` (+0x8430) or `cameraMode`: these bytes stay
0. `NewGame` (0x001723a0) writes them neither. `LoadGame` (0x00172f50) sets
only pointers and names, where America's also resets the speeds and the
default words. The rest of the record is laid out as Infection's
([the save](../formats/save.md)).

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

`streamTblp` (0x002fefd0) is a second table of 106, for Parody Mode, in the
place America's has the English one. Its scenes are in `STRCMN.BIN` and
`STR1P.BIN`; `STR1P.BIN` is on no American disc. The town in crisis has no
gate scene.

`ccSndStreamCtrl` (0x00179a30) changes the music for fewer scenes than
Infection's: it hands over to the area's second arrangement for 8 and 56, and
has no case for `str1280` and none that switches to battle music
([sound](sound.md#streams)).

`DataDrainMenu` (gcmn 0x004e3b50) knows three targets by number, 0 to 2
(scenes 18, 37 and 44), and plays the large one for any other.

## Sound effects

`seData` (0x002f8320) has 223 rows, the later ones 237. It lacks the rows
America numbers 70, 99 to 103, 196, 197, 213, 214, 232 to 234 and 236; the
rest are in the same order. The port uses the later numbers everywhere and
turns them to the disc's own at the table.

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
`test_evcam_rs.py` (the event cameras) and
`test_loaddisp_rs.py` (the loading card). They run with
`PINEY_UNFINISHED=1 PINEY_VOLUME=infection-jp`.

A new game played off screen reaches Mac Anu: the opening, the names, the
mails, LOG IN and Orca's first talk.

## Unknown

- The field's rules: the party's AI, menus, battle, items, dungeons, effects.
- What the Parody Mode scenes show.
