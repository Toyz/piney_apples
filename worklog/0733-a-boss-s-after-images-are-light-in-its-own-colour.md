---
number: 733
title: A boss's after-images are light in its own colour
date: 2026-12-24
area: battle, render, volumes
files: crates/piney-battle/src/boss/mod.rs, crates/piney-world/src/combat/boss.rs, crates/piney-world/src/chara/body.rs, tools/test_battle_boss_rs.py, docs/engine/boss.md
supersedes: 440
resolves: 617
took: 40m
---

# 733. A boss's after-images are light in its own colour

A boss's after-images are its pose in its own colour, added to the
picture as light. The port drew the body's as white copies on every disc.

## What the game passes

`EntryAfterImage(&t)` takes an `ENTRYAFTERIMAGE_T`: a fog colour and its
strength, a count, a transparency and its step, a scale. The harnesses now
note every word of it, on every boss, with the blend the manager has at
the time (`hook_after_images` in `tools/test_battle_boss_rs.py`). Before,
six of them noted only that an image was entered, and the port drew each
with one constant (`BOSS_EAI`: white at 100, 1 by -0.05).

- Skeith's, Magus's and Fidchell's have no colour at all; Innis's is a
  dark green at half strength.
- A null `t` gives the manager's own, 0x00505000 at 100, 1 by -1/80:
  Macha's chase and dash, Tarvos's, Corbenik's second form's, and
  Magus's walk to the centre (act 8), which does not use his `m_eai`.
- Gorre's brothers, spinning, pass their own `m_eai` (+0x29480): no
  colour, 0.5 by -1/60. [[437]] and [[440]] took it for null and the trail
  for a flat teal. Only the dash's is.
- Corbenik's killer eye passes a transparency of 0 for its press, so that
  image never shows.

The table is in docs/engine/boss.md, "After-images".

## The type does have a constructor

[[617]] found six fields written and nothing clearing the rest. The
constructor is inline: it writes colour -1 and 0 everywhere else, `ss` and
`es` (0, 0, 0, 1). Filling each boss's memory with a pattern before its
constructor ran left none of it in any of the blocks. So
`scaleTime` is 0 and no body image is scaled. Tarvos has no `m_eai`
because he passes null.

## The blend

`InitAfterImage` calls `SetBlendTypeAfterImage(1)` for every boss, and
`ccBossAfterImageEx::Init` hands it to the image's own `ccAnm`:
`alphaBlendTbl[1]`, `Cs * As + Cd`, its Z unwritten. docs/engine/
boss-macha.md said nothing reads that byte. Macha is the one who sets it to
0, for the white images of her ball and her charm, and back to 1 around
her chase's. Every other image, the parts' too, is added light.

## In the port

`Out::AfterImage` carries the params and the blend, and the field's
`AfterImage` hands the blend to the body it draws (`BodyLook::blend`).
`session::tests::skeith::skeiths_after_images_are_added_light` runs his
dash and looks at the models drawn: added, without colour, their depth
unwritten.

The harnesses agree on each boss's own disc and on Japan's Vol. 1: Skeith,
Innis, Magus, Kyvia, Fidchell, Gorre, Macha, Tarvos and Corbenik's three.
So do 40 random fights each of Innis, Magus, Fidchell, Gorre, Macha and
Tarvos.

**Still unknown:** nothing.
