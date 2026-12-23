---
number: 724
title: Japanese Vol. 1's event scripts by its own rules
date: 2026-12-23
area: script, volumes, test
files: crates/piney-event/src/vm/exec.rs, crates/piney-battle/src/evparty.rs, crates/piney-battle/src/party/ai_move.rs, crates/piney-game/src/host/story.rs, crates/piney-game/src/host/loaddisp.rs, crates/piney-gen/src/placement/area.rs, tools/test_loaddisp_rs.py, tools/test_evchar_rs.py, tools/volume.py
started: 2026-12-23T12:53:26-07:00
took: 2h 9m
---

# 724. Japanese Vol. 1's event scripts by its own rules

Japanese Vol. 1's event scripts now act in the port as they do on its disc.
Of its 156 instructions, 27 differ from American Infection's in more than
their number. Each was folded to expressions beside the American one, read,
ported, and then run in `tools/eemu.py` beside the port. The rules are stated
on [How Japanese Vol. 1 differs](../docs/engine/japanese-vol1.md#event-scripts).
Japan's Vol. 2 was read for each rule, to tell the region's from the age's
from this disc's ([[720]]).

## What an older engine lacks

Most of the differences are things not yet written in Vol. 1. No character
walks: told to go somewhere it always runs, turning until the target is within
the AI's own `noTurnRange` and stopping within 25. Showing or placing a
character leaves the list of what can be hit alone. `pc_act` lists the
character for act 1 only. No skill is compelled: `pc_use_skill` and the bosses
call `ccItemSkillRequest`, where America has `ccItemSkillCompel`. An enemy
entry of type 4 is type 3's. There is no setting for movie captions, so they
always show; the port would never have shown them, since it asked the save for
a setting Vol. 1 does not write.

## The notices had two composers

`gate_add_msg` and `member_add_msg` put their lines together twice in the
port, once for the desktop and once in piney-fieldui for the field, and the
two would have needed the Japanese order each. There is one now,
`Announcements::lines` in `crates/piney-game/src/host/story.rs`. Japan names
the member first and spaces the three words with 0x8140, on all four discs.

## The area words were bytes, not text

The keyword tables (`word_a1` to `word_c4`, `eventAreaInfo`) kept a Rust `char`
for each byte. That is right for American words, which are ASCII, and garbage
for Japanese ones as soon as anything shows them. piney-gen decodes them as it
does every other text, and what draws them asks `sjis::encode` for the bytes.
America's `area.bin` came out byte for byte the same on the four discs.

The loading card found it. `ccLoadDisp` had no harness;
`tools/test_loaddisp_rs.py` runs its set-ups for every town and server and for
24 areas. It also found that `Town::card()` and `Server::symbol()` answered
from whichever volume's tables were read first. They take the volume now.

## What misled

- **Raw instruction numbers.** Three harnesses sent America's number to Vol. 1,
  which has another instruction there, and reported a difference where there is
  none: 0xa3, 0x99, and 137. From the last I had concluded that Piros's
  flashes do not exist in Vol. 1. They do; only statuses 12 and 13 have no
  case. `volume.own_op` gives the disc's number.
- **A class three times the size.** `ccAISystem` is 0x994 bytes in Vol. 1 and
  0x334 in America. The harness gave it 0x340, and the rest of it lay over
  Orca: his manual mode was cleared by a notice, which looked like a rule.
- **A count from America.** `test_desktop_announce_rs.py` read 126 rows of
  `eventAreaInfo`. Vol. 1 has 118, and the rows after are other data, one of
  them "area 3388616". It reads `eventAreaInfoNum` now.

- **A lookup that never said no.** [[722]] made `volume.py`'s `va` refuse an
  address the disc's overlay has no row for, where it had taken another
  overlay's. `test_battle_spawn_rs.py` had been given a wrong end for
  enemyG.cpp on Outbreak and Quarantine that way, and has not run on them
  since; `test_foe_rs.py` imports it. The game was not touched. The end is
  `ccDestEnemyH`'s place now, which all four discs name. Every harness that
  follows `PINEY_VOLUME` was imported on the four discs: no other refuses.

## Also found

Japanese Infection holds an earlier Macha. Its `OnThinkNeutral` (INFJ gcmn
0x00466cc0) rolls dice by distance where the finished fight reads tables, and
picks the Eye Laser, the Back Dash and the Transfer that no table of the
finished one does. No event of that disc starts it
([unused content](../docs/content/unused.md)).

## Checks

On `infection-jp`: `test_battle_event_rs.py`, `test_event_vm.py`,
`test_desktop_announce_rs.py`, `test_piros_rs.py`, `test_loaddisp_rs.py`, the
port's own New Game against the disc's (`openings_match_the_game`), and
`test_evchar_rs.py` over 37 scenes and 11,670 frames. The last leaves out
Kite's own hit switch, run speed, camera and near fade (`PENDING` in the
file): they are player.cpp's, not the scripts'. The same files run on the four
American discs.

**Still unknown:**
- How Kite's own walk, collision and camera differ on Vol. 1 (player.cpp), the next piece.
- Whether an item's skill with an amount of its own (`ccItemSkillRequestParam`, the Recovery Drink) exists there under another name; the function does not.
