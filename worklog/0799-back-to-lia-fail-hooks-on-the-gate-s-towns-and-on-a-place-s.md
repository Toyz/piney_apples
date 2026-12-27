---
number: 799
title: Back to Lia Fail: hooks on the gate's towns and on a place's music
date: 2026-12-26
area: world, ui, audio
files: crates/piney-rules/src/bundled/lia_fail.rs, crates/piney-rules/src/hook.rs, crates/piney-fieldui/src/menus/gate.rs, crates/piney-game/src/mode/area/music.rs, crates/piney-world/src/town/lia_fail.rs, crates/piney-game/src/session/tests/town06.rs
started: 2026-12-26T17:52:24-07:00
took: 46m
---

# 799. Back to Lia Fail: hooks on the gate's towns and on a place's music

Issue #103 asks to go to "the original Lia Fail" after Quarantine is over: town 5
(`town06`), which the gate reaches only while event 301 has `eventStatus[51]` set.
The town is whole on the disc, with a Chaos Gate of its own that no input ever
reached. Two hooks and a rule open it.

- `TownsListed`, on the gate's Other Servers page (and where the gate asks whether
  it has any): the town it stands in, the towns it goes to, how many the disc has
  and whether the volume's story is over. `Towns(list)` puts others in their place.
- `MusicChosen`, as a place's music is about to load: whose it is and whether the
  disc has a bank for it. `Music(whose)` has another place's play there, started as
  in its own: `ccSndBgmCtrl` picks a town's sequence by the town, so it is handed
  the one the music is from.

The bundled rule **Back to Lia Fail** (off by default) adds town 5 to the list, after
the end or always, and gives it the music of the town its option names (Net Slum's
at first, or none). Scripts have `towns_listed`, `towns(list)`, `music_chosen` and
`music(whose)`.

## What a visit outside the story lacks

The game goes there with the flag set and leaves by the script, so it never needed
these. The port gives them only while the flag is clear, which no path of the
game's own has (`town::lia_fail::off_the_story`); event 301 is as it was.

- **A place to stand.** `SetCharPosition` has no case for town 5, and `StartPos` is
  what the scene before left: from Fort Ouph 6000 units off the map's middle. Kite
  stands where block 8 puts him (`pc_put 0 30 0`: (0, 300), his back to the gate).
- **A server.** From Mutation on `ChangeScene` makes the server the town's number, so
  5 here. The gate's lists are five of each. Server 5's Warp History (+0x50ac +
  5 * 80 = +0x523c) is `wordList`, the words the player holds, so one warp from there
  would write over them. A visit is on server 4, Net Slum's.
- **A town to log in to.** `lastTown` would be 5 after a log out there, and a PS2 with
  that save would be on server 5. The log out writes 4.

The page has rows and help lines for five towns. The sixth goes by its loading card:
"Lia Fail", with "Relic City" above it as its help. The disc's sixth card has the
fifth's words again ([[713]]), and a build keeps five, so the page reads the fifth's
and no rebuild is due. How many towns there are is the volume's to say
(`Volume::root_towns`), not the cards'.

## Checks

`lia_fail::tests` and the script functions' table;
`session::tests::town06::a_rule_goes_back_to_lia_fail` on Quarantine, America's and
Japan's: four towns with the story not over or the rule off, five with it on; the warp
through the page; Kite at (0, 300) on server 4 with Net Slum's bank; its own gate's
five towns; a field and back; the setting's bank; a log out that leaves 4 in the save.
`event_301_goes_through_town_5` is unchanged.
The harnesses `test_fieldui_rs.py`, `test_loaddisp_rs.py`, `test_world_rs.py`,
`test_sound_rs.py` and `test_town03_rs.py` pass on both.

**Still unknown:** nothing
