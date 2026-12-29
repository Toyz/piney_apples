---
number: 882
title: A character's class changed in play, by a mod
date: 2026-12-29
area: script, save, world
files: crates/piney-fieldui/src/class.rs, crates/piney-data/src/save/fields.rs, crates/piney-rules/src/book.rs, crates/piney-world/src/chara/body.rs, crates/piney-world/src/chara/arms.rs, crates/piney-game/src/mode/area/deeds.rs, mods/other-schools
started: 2026-12-29T10:44:28-07:00
took: 2h
---

# 882. A character's class changed in play, by a mod

Since [[880]] Kite can move as a Heavy Axeman, with a Twin Blade's knives in his hands. Now
`set_class(0, "heavy_axeman", nil)` in a script makes him one while the game runs, with an axe and
all that goes with it ([classes.md](../docs/port/classes.md)). In `mods/other-schools` it is a row in
PERSONAL, **Class**, that makes him any of the six and himself again.

## What a class is

One number in a character's record, `job` at +0xd8, which the game writes as it makes the record and
never again. Everything that differs asks for it where it is needed: the weapon's table, the weight of
armour, the hand a weapon hangs on, its trail, what the AI expects of a character. So nothing else had
to be told that he changed, and a save holds it already.

Less goes by it than one would think. What a level brings is each character's own, and the movement of
an art is told by the skill's type. How he moves and how he looks stay with the rules that are for
that ([[880]]).

## Never without a weapon

An empty slot is -1, and for it the game reads the row before the weapon's table. It never comes to
that in play, as the Equipment page only ever puts one piece in the place of another. The change does
the same: what he may not wear as the new class goes into his bag for the best he carries that he may,
or for the plainest there is. That one he is given, or a Wavemaster would have to be refused for want
of a robe.

It is done on a copy of the save, taken over when all of it has found its place. With a full bag he
stays what he was, and the log says so. Rejected: to put what does not fit away unasked, or to sell
it, as nobody asked for that.

## What the game had no need of

- The weapon's hands. The game hangs a weapon where the class has it and leaves the other hand alone.
  An axe came into his left hand and the right knife stayed.
- The trails. Their columns go by the class and were made once for a character.

## Looked at

On all eight discs he is each of the six in a fight with a Goblin: the weapon is in the hand it
belongs in and nothing in the other, a swing reaches the foe and so does an art of the weapon's, each
with its trail, and Status and Equipment say what he is. A Wavemaster has a swing alone, for all that
his weapons bring are spells. Mia is made a Long Arm beside him, and in the next place both are what
they were made. The example is played by its row on four discs, there and back again.

That one failed on Quarantine at first: a Heavy Blade should have had the plain one in his hands and
had row 81. The rule was right and the test was not. He carries that blade in the save the test
starts from, and it is the best he has.

**Still unknown:** nothing.
