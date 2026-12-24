---
number: 729
title: Every attack spell of Japanese Vol. 1, elements and summons
date: 2026-12-24
area: render, battle, volumes
files: crates/piney-effect/src/element, crates/piney-effect/src/spell/summoned/first.rs, tools/test_effect_spell_rs.py, docs/engine/japanese-vol1.md
took: 45m
---

# 729. Every attack spell of Japanese Vol. 1, elements and summons

Every attack spell of Vol. 1 of Japan now runs by that disc's own code. What was
missing were the elements of levels 3 and 4: the tornados, falls, convergences
and upheavals, and the creatures the summons bring. INFJ's `effect2.cpp` (gcmn
0x004a0a00 - 0x004b80c4) is an earlier version of the whole file, and hardly a
function of it matches Infection's. The rules are in
[the page of Vol. 1](../docs/engine/japanese-vol1.md#effects).

## What America changed

Three things run through all of it:

- **Where the hit goes.** INFJ's elements read the spell's target place as they
  go, and only the spell's system strikes for a summons. America gave each
  element a copy of the place (`m_tPos`), a check that the spell still exists,
  and a `ccSkillDamage2` of its own. The copies are why Infection's classes are
  longer.
- **Fewer particles.** INFJ's fires, fire balls and plasma balls leave trails,
  and its raised rocks, trees and hands trail dust. A summons throws 16 light
  balls or stars where Infection has 4 or 8, and 12 bolts for 6. In exchange
  America's rocks throw fragments as they go, INFJ's nothing.
- **When a creature comes.** INFJ's `ccSummonsSystemElement::Main` (gcmn
  0x004a5330) waits until the magic circle has grown, faded and gone. Infection
  starts the creature at frame 30, over the circle.

## What only the running code told

- The curves (bats, light balls, stars, needles) weigh their points in another
  order: `t * ((3 * (1 - t)) * t)` for `(3 * (1 - t)) * (t * t)`. The EE cuts
  every product short, so the last bits differ, and a bat's heading with them.
- The magic circle leaves the fog only where its palette is swapped. Water's is
  the piece's own, so water's circle is fogged and the other six are not.
- `ccGoblinSummonsElement::_EntryElement` searches past its table's end on INFJ
  as on INF: the element it last set up stays in the register it counts from.
  The check answers such a read with "busy" on both.
- INFJ asks for the convergence's charging sound against a flag it sets as it
  plays, Infection against the flag as the frame began. So Infection plays it up
  to three times when pieces start together.
- `ccThunderElement` fills a pattern for each of 18 points and never reads them;
  the draws from `ccRand` count all the same.

## How it is laid out

Where a rule or a number differs the port asks `Cx::first()` where it stands.
The summons' dark and none creatures and the system element differ in shape, so
they are in a file of their own, `spell/summoned/first.rs`. The generators an
element holds are now found in one place, `Element::parts` and
`Element::generators`, and moved with it by `lead`; each class did that for
itself before.

## Checks

`test_effect_spell_rs.py` on `infection-jp`: all 100 attack spells, three random
casts each, against INFJ's own code, every frame's effects, elements,
generators, draws, fog bits, sounds and hits. The same with 54 casts on each
of the four American discs, whose elements go through the changed `parts` and
`lead`.

**Still unknown:** nothing.
