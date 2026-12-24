---
number: 731
title: How the foes and objects of Japanese Vol. 1 are made
date: 2026-12-24
area: battle, volumes, test
files: crates/piney-battle/src/enemy/entry.rs, crates/piney-battle/src/enemy/races/first.rs, crates/piney-battle/src/enemy/weapon.rs, crates/piney-battle/src/gimmick/mod.rs, tools/test_battle_spawn_rs.py, tools/test_enemy_weapon_rs.py
took: 50m
---

# 731. How the foes and objects of Japanese Vol. 1 are made

Vol. 1 of Japan's enemies and objects are now made by its own code, and a foe's
weapon trails, flashes, breath and dust follow its own rules. That closes the
enemies there; the bosses are next. The rules are in
[the page of Vol. 1](../docs/engine/japanese-vol1.md#how-enemies-and-objects-are-made).

## Who placed it

`ccEntryParam.entRoot` looked like a changed rule and is a renumbering. INFJ
gives an event's object 2, a corpse's box 0 and a portal's foe 1, where INF gives
0, 1 and 2. The first reading of the portal (`ccMagicCircle::main`, INFJ gcmn
0x0042d690: count it unless `entRoot` is 2) said that Japan leaves out the
portals of portals; it leaves out an event's, as America does. The port keeps
America's numbers, and `volume.own_root` turns them for the harnesses. Two
programs that disagree on a constant may still agree on the rule, so look at who
writes it first.

## What a player would see

- A portal's foes are all of one kind, and a lone foe of a row that stands for
  three or four stays alone.
- A spot with food has one, not up to three.
- A sprung trap gets no word from the party.
- Trails and rays lie on the effects' layer (3), America's on 6.
- Earth, water and fire have other hues (`attrHsvTable`, INFJ gcmn 0x005779a0:
  0x21, 0xaa and 0 for 0x1c, 0x98 and 8).
- A skill's flash follows the weapon while its trail shows and then hangs where
  it was; America's follows it to the end.

## A slip in the original

`ccEnemyWeapon::makePacketCell` (INFJ gcmn 0x0041b490) writes the colours of a
trail's lines, a tenth as strong as the strip's, and stores the second edge's
over the first's (`+0x20` twice, where the second belongs at `+0x30`). So a line
starts in the faded colour of its second edge and ends in the full one. America
has it right. The port does as each disc does.

## A harness that tested less than it said

`tools/test_enemy_weapon_rs.py` reads the races' trail tables out of the port's
source. Its pattern wanted addresses, and the port has named its tables by symbol
since before the first public commit, so it matched nothing on any disc and only
the three made-up rows ran. It looks the names up now and fails under 50 tables.

## Checks

On `infection-jp`, against the game's own code, no mismatch:
`tools/test_battle_spawn_rs.py` with 250 cases of each of its checks (120 for
whole frames of enemies), `tools/test_enemy_weapon_rs.py` with every table,
`tools/test_enemy_breath_rs.py`, `tools/test_dust_ctrl_rs.py`,
`tools/test_effect_particle_rs.py` and `tools/test_effect_misc_rs.py`. The same
on the four American discs.

**Still unknown:** nothing.
