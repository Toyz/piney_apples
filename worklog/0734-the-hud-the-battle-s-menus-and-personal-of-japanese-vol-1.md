---
number: 734
title: The HUD, the battle's menus and PERSONAL of Japanese Vol. 1
date: 2026-12-24
area: ui, battle, volumes
files: crates/piney-fieldui/src/disp.rs, crates/piney-fieldui/src/menus/getitem.rs, crates/piney-fieldui/src/menus/status.rs, crates/piney-battle/src/rules/item.rs, crates/piney-world/src/world.rs, crates/piney-gen/src/japan/find.rs, tools/test_fieldui_rs.py, tools/volume.py
took: 1h
---

# 734. The HUD, the battle's menus and PERSONAL of Japanese Vol. 1

The battle screen, its menus, PERSONAL, the Spring and Data Drain now run on
Japan's Vol. 1 by that disc's own code. The rules are in
[the page of Vol. 1](../docs/engine/japanese-vol1.md#the-fields-menus).

## What a player would see

- In the eye view the screen is clear: no map, panels, target or life bars.
- A battle opens with two lines, capitals going left and Japanese going right.
- A full bag asks nothing. OK on an item swaps it, cancel leaves the new one.
- Barrels hold something half as often, and a statue gives one thing, not three.
- The Grunty Flute works in every field, and while the Grunty comes Kite can die.
- Data Drain's movie can be skipped with cancel, and its side effects on Kite's
  stats last twice as long.

## Menu numbers

`menuList` lacks Voiceover, Movie Text and Area Information, so every later
menu is two lower. The port goes by America's numbers, as it does for sounds
and textures: the table is turned once, and `volume.own_menu` and
`engine_menu` turn them for the harnesses.

Most of `ccMenuCtrl`'s members have moved too. `volume.menu_at` asks the disc's
debug types, and fails for the three members this disc does not have.

## One item list

`areaItemList` (seven lists a server) serves every chest, barrel and full bag.
America split it by what was opened. The index is not bounded here. A list has
132 entries, the last two empty, and a high enough level runs on into the next
list. The port reads on the same way.

## A table the generator had left empty

`f_limitTbl`, how many items a Spring takes, is the main program's in America
and the overlay's own in Japan (0x005e0440). `piney-gen places` looked only
where America has it, wrote "not in the volume" and the port's table was
empty. It now looks in the overlays as well before it says so.

## The host's side

The HUD's points come from the field: the cursor's height, a life bar at the
feet, the two marks of a protected foe, and whether the camera is the eye's.
The Spring leaves the party in sight, and the drained enemy is in the movie from
its first frame.

## Checks

On `infection-jp`, against the running program: the HUD, battle, item, target,
Data Drain and Spring cases of `tools/test_fieldui_rs.py`, with two new ones
(`test_eye_view`, `test_boss_tolerance`), `test_fieldui_personal_rs.py`,
`test_battle_items_rs.py` and `test_battle_drain_rs.py`. The four American
discs still match.

## Letters off the screen

`ccSprite::MakePacketStr` (INFJ 0x00159830) has no test for a cell off the
screen and sends it; America's leaves it out. `ccKanji` draws through the same
routine. The picture is the same, so the port leaves them out on every disc.

**Still unknown:** nothing.
