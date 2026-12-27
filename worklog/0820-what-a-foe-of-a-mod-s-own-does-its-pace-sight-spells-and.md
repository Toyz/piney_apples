---
number: 820
title: What a foe of a mod's own does: its pace, sight, spells and blows
date: 2026-12-27
area: battle, world, script
files: crates/piney-battle/src/enemy/own.rs, crates/piney-battle/src/enemy/ai.rs, crates/piney-battle/src/enemy/motion.rs, crates/piney-rules/src/put.rs, crates/piney-mods/src/foes.rs, crates/piney-world/src/world/encounters.rs, crates/piney-game/src/session/tests/foe_habits.rs
started: 2026-12-27T08:37:57-07:00
took: 45m
---

# 820. What a foe of a mod's own does: its pace, sight, spells and blows

A foe a mod puts somewhere ([[815]]) can now go about things its own way: how fast it is, how
far it sees and follows, from how far it attacks and how often, whom of the party it goes for,
which two spells it casts, and how strong, how sure and of which element its blows are. The
fields are in docs/port/foes.md.

## Where the game has them

All of it is in the foe's row of `enemyTbl`: `ccEnemyThinkParam` (area, territory, sight, three
attack ranges, delay, speed, target), `mag0` and `mag1`, and the four skills of its own, `atc0`
to `ski1`. The code reads the row anew each time it needs a value, so the row is shared by every
foe made from it and must not be changed for one. An `Enemy` that a rule has changed therefore
has `Ways`, a copy of all that with the changes in; `think`, `init_skill_list` and
`SkillRef::get` read that where it is there. Without one nothing is different, and the harnesses
of the foes' thinking and moving say so.

Three things a row holds together had to be kept together:

- `speed` goes into `anmSpd` too, the pace of the steps, or the feet slide. Rows whose `anmSpd`
  is 1.0 have a clip of one pace, and keep it.
- The attack ranges are three: nearer than the first a foe backs off, beyond the third it comes
  closer. One number from the mod makes all three, in a Grand Mage's proportions (1100, 1600 and
  2000).
- Gold goblins of the large hoards have 50,000 for their ranges by `checkGold`, not by their row;
  the copy is made from what `think` gives, with that in.

## A spell without a gesture

64 of the 258 rows with clips have none in the two slots of the spells, and `initSkillList` leaves
out what has no clip. Their files have no such clip either. Those cast with the clip of `atc0`:
a spell starts at note 0x8003, which a blow's clip does not always have, so for them it starts
at 0x8005, where the blow would land, and no blow lands.

## What the test found out

Japan's Vol. 1 needed two of the rows seen to: its Goblin has no gesture for a spell where
America's has one, and Goblin Tag's goblins (131 to 135) are run by `thinkEGGold`, which turns
every attack into a halt but for one type, so that they cast nothing. A foe that backs away and
is wedged between others stays so for as long as they stand there; `CLOSE` has no limit of time
on that disc.

## Checks

`session/tests/foe_habits.rs`:

- `a_foe_goes_about_things_as_a_rule_has_it`, on two American and two Japanese discs: one that
  sees nobody and is hit, one three times as fast against one that is not, one that casts Gan
  Don, one that heals a third, and a blow of 80 and fire.
- `every_foe_can_cast`: each of the rows without a gesture, on both discs of Infection.

The harnesses of the foes' thinking, moving, skills, drains and spawning against the code of
three discs pass as before.

**Still unknown:** whether a foe that backs off and is wedged between others should give up after a time on Japan's Vol. 1 too, as on the other discs (241 frames, or 91 of which 91 were blocked)
