---
number: 727
title: Particles of the biggest spells that never stop
date: 2026-12-23
area: battle, render
files: crates/piney-effect/examples/spell_probe.rs, crates/piney-effect/src/element/drawelm.rs, crates/piney-effect/src/element/mod.rs, crates/piney-effect/src/spell/mod.rs, crates/piney-effect/src/spell/summoned.rs, crates/piney-effect/src/spell/upheaval.rs, tools/test_effect_spell_rs.py
started: 2026-12-23T19:08:14-07:00
took: 50m
---

# 727. Particles of the biggest spells that never stop

Seven of the biggest spells left particles running after they were over,
on all four discs. The game's elements stop the particle generators they
hold in their destructors (`ccParticleGenerator::pauseFlag` cleared, then
`ParticleKill`, INF SLUS_202.67:0x001bf070); the port dropped a finished
element and left its generators on the list. Nine of the thirteen rows of
`effElementGeneratorTbl` (INF gcmn.prg:0x005ecf70) have `gLife` -1, so
nothing else ever ends them: leaves went on falling where the spell had
been until the area was left.

What was left 300 frames after a cast, by the new unit test with the fix
turned off:

| id | spell | generators |
| --- | --- | --- |
| 252 | PhaJuk Zot (wind upheaval, level 4) | 1, the leaves |
| 255, 256 | Krake Rf, Krake Pha (wind summons) | 1, the leaves |
| 287 | Wryneck Rf (dark summons) | 2, the dark ball's |
| 288 | Wryneck Pha | 6, with four light balls' |
| 293 | Goblin King | 8 star tails, paused |
| 294 | King of Goblin | 8 star tails and 8 trails |

`Element::destroy` now does what the destructors do, for the elements the
manager deletes and the parts they hold.

It was found by reading, for Japan's Vol. 1, the destructors of the same
classes. `tools/test_effect_spell_rs.py` had compared every generator as
it started and never again, so it could not see this. It now also compares
which of all the generators so far are killed and which are paused, every
frame, against the original's `ParticleKill` calls and pause bits. The
original's star asks `ccCheckParticleGenerator` first, which the check has
to answer from its own list, since it keeps the generators off the game's.

That comparison found a second fault at once: as a star of King of Goblin
sets off, `ccGoblinSummonsElement::_EntryElement` (INF gcmn.prg:0x004f8070,
the write at 0x004f83c8) sets the pause bit of the star's own tail; the port cleared
it, so each star drew two trails, its slot's and its own. With both fixed
all 102 attack spells agree with the game, kills and pauses included.

The unit test is `no_generator_outlives_its_spell` in
`crates/piney-effect/src/spell/mod.rs`. The reference is
`docs/engine/effects.md`, "Their particle generators".

**Still unknown:** nothing.
