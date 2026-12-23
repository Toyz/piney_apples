---
title: How Japanese Vol. 1 differs
status: partial
volumes: INFJ
covers: INFJ SLPS_251.21, DATA/DEMO.PRG, DATA/DESKTOP.PRG, DATA/TOPPAGE.PRG; 0x0015cce0 ccKanji::Disp, 0x0015bc40 ccGetExtendedCode, 0x001aada0 ccEvent::CheckOperate, 0x00171a90 ccSaveData::Init, 0x001723a0 ccSaveData::NewGame, 0x00179a30 ccSndStreamCtrl, 0x002fd1e0 streamTbl, 0x002fefd0 streamTblp, 0x002f8320 seData, 0x001a1850 ccEvent::Execute, 0x001aa310 ccEvent::DispInfo, 0x00193ff0 ccLoadDispInit, 0x00194cc0 ccLoadDisp::allDisp, 0x00195110 ccLoadDisp::serverDisp
worklog: 722, 724
---

# How Japanese Vol. 1 differs

The rules of Kansen Kakudai (`SLPS_251.21`) from power-on to the first town
that are not American Infection's. Everything not named here was compared and
is the same, up to the desktop and the event scripts; the rest of the field's
rules are not read yet ([the plan](../../plans/japanese.md)). Addresses are INFJ's. The disc, its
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
`test_evchar_rs.py`, `test_piros_rs.py` (the event scripts) and
`test_loaddisp_rs.py` (the loading card). They run with
`PINEY_UNFINISHED=1 PINEY_VOLUME=infection-jp`. `test_evchar_rs.py` leaves out
Kite's own walk, camera and fade there (`PENDING`), which are not ported yet.

A new game played off screen reaches Mac Anu: the opening, the names, the
mails, LOG IN and Orca's first talk.

## Unknown

- The field's rules: Kite's own walk and the camera, menus, battle, items,
  dungeons, effects.
- What the Parody Mode scenes show.
