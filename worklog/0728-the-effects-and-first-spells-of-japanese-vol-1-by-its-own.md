---
number: 728
title: The effects and first spells of Japanese Vol. 1, by its own rules
date: 2026-12-24
area: render, battle, volumes
files: crates/piney-effect/src, tools/test_effect_spell_rs.py, tools/test_effect_misc_rs.py, tools/volume.py, docs/engine/japanese-vol1.md
took: 1h 40m
---

# 728. The effects and first spells of Japanese Vol. 1, by its own rules

The effects of Vol. 1 of Japan, by its own rules: the marks, words and numbers
of a hit, Data Drain's orbs, the portal, a skill's effects, the streams', the
particles, and the attack spells of levels 1 and 2. Vol. 1 is the oldest of the
eight programs and nearly every effect has a number of its own in it. The rules
are in [the page of Vol. 1](../docs/engine/japanese-vol1.md#effects); this is
how they were found and what was easy to get wrong.

## How

`ccEffectCtrl::Main` was folded on both discs and compared, then every
`eff...` that starts one, and each difference ported behind `Cx::first()`. Then
the effect harnesses ran against INFJ's own code in `eemu` until each frame's
effects, elements, generators, draws and events agreed. The spells took the
most: 48 of them, three random casts each, 23,900 frames.

What only the running code told:

- `skillThunderEff` and `skillThunderEff2` hold their scales as whole numbers on
  INFJ (2) and as floats in America (2.0). Read through America's type they were
  denormals, and the bolts had no width.
- `effSmmonsFragment` is passed the spell's level there and multiplies by 8
  itself; America's caller passes `2 level + 6`. The two agree at level 1.
- `ccSprite::MakePacketStr` never leaves out a glyph that is off the screen.
  Nothing shows it but the packet count.
- `ccSkill::Main`'s jump table (`0x0065d250`) sends 289 and 290 to its default
  case. The battle rules and the effects each had a copy of the table; there is
  one now, `SpellSystem::of(volume, id)`.

## Texture numbers

`particleCcsAnmTbl` lacks America's rows 59 to 66, so everything after is 8
lower. The port's code says America's numbers and `Assets::texture` turns them
to the disc's; a generator's and a particle's own row holds the disc's number
and is left alone. `tools/volume.py` has the same two directions for the
harnesses (`own_texture`, `engine_texture`).

## Checks

On `infection-jp`: `test_effect_rs`, `test_effect_draw_rs`, `test_effect_hit_rs`,
`test_effect_str_rs`, `test_effect_skill_rs`, `test_effect_particle_rs`,
`test_effect_misc_rs`, `test_effect_spell_rs` (levels 1 and 2, 289 to 292), and
the trails of `test_boss_effect_rs`. The same on the four American discs. The
unit test `every_attack_spell_has_its_system` holds the dispatch of both.

**Still unknown:**
- the elements of the spells of levels 3 and 4 on Vol. 1 (gcmn effect2.cpp);
- Skeith's magic and Gorre's flash there, which wait for the bosses;
- whether the menus' sprites and letters are left out off the screen on Vol. 1:
  the port still does it for every disc.
