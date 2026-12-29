---
number: 852
title: Healing goes by a mod's rules too, and a mod hears of it
date: 2026-12-28
area: battle, script
files: crates/piney-battle/src/heal.rs, crates/piney-battle/src/rules/affect.rs, crates/piney-world/src/world/healing.rs, crates/piney-rules/src/healing.rs, crates/piney-mods/src/healing.rs, docs/port/healing.md, mods/weary-healing/weary.lua
---

# 852. Healing goes by a mod's rules too, and a mod hears of it

Half of issue #114: a mod can have healing give more or less, by whose it is and where it
comes from, and is told of every healing and of every skill used. What was asked for, each
healing spell of the party's leaving the next one weaker, is `mods/weary-healing`, some
thirty lines of Lua on hooks that know nothing of it.

## All healing but one goes through one door

Whatever gives back HP or SP ends in `EntryAffect` ([[crates/piney-battle/src/rules/affect.rs#entry_affect]]):
kind 7 for HP by a skill, an item or an element that is taken in (`ccEntryRecoveryReq`), 8
for SP by an item, 9 and 10 for what comes with time and for what a draining blow takes. The
harm of a blow is worked out before ([[845]]), so a percentage has a place of its own here.

What the door does not say is where a healing is from. A Health Drink heals by the skill 150,
which is Repth's, so the skill's number is no help; the run of a skill knows, by its `stype`,
0 for a skill and 1 or 2 for an item. Its second and third parameter are 0 for the four kinds,
and nothing reads them. So a run marks them with the skill and the origin where a rule asks,
and the affect takes the marks out again
([[crates/piney-battle/src/heal.rs#mark]], [[crates/piney-battle/src/heal.rs#given]]). With no
rule on nothing is marked, and the harnesses see the game's own calls.

Three things about it that a script's author has to know, and the page says
([healing.md](../docs/port/healing.md)):

- A healing takes effect 75 frames after the skill begins, and its SP is paid then; an item's
  at once. So `skill_used` comes first and `healed` 2.5 seconds later.
- A boss casts through the item's way. A foe's healing counts as its own spell whatever its
  `stype` says.
- A Healing Elixir is that many HP, not a flag: at 50 per cent it gives half of the most.

The one that does not come through it is the SP everybody gets back by itself each second,
from a twentieth to a hundredth of the most by whether one fights and stands still, and a
fiftieth always for an enemy: `ConditionTimeCount` adds it to the number. That was found by a
test, which had an item's SP doubled and all else at nothing, and saw the caster gain 32 SP over
what it should. A rule that makes magic dear has to reach it, so it has an origin of its own,
`"Time"`, which a percentage counts for and nobody is told of: it would be told each second of
everybody ([[crates/piney-battle/src/heal.rs#rested]], for Kite, for those with him and for
enemies). A share of it is 1 at the least unless it is 0. The bosses' way never pays SP and is
left alone.

On Japan's Vol. 1 the two SP affects of an enemy are swapped, kind 4 and kind 10: what a curse
takes it gains. What is told, and what a percentage counts for, is what it gains.

## What is told, and when

`skill_used` and `healed` are told at the end of a frame, first the skills, then the blows,
then the healings. What the menus do between two frames, an item used from the bag, is on the
same lists and is told with the next. What a mod gives with `heal` is told to nobody and no
percentage changes it, or a mod that answers a healing with one would never end:
`mods/weary-healing` has such a one too, in Rhai, which gives the others what a healing had
over ([[mods/weary-healing/spilt.rhai]]).

## What it holds for

`healing_is_shared_and_told` plays Infection, Quarantine and Japan's Vols. 1 and 3: half of a
healing spell's HP, twice an item's SP and none of what comes back by itself, each told with what it found, and
the game's own numbers with the rule off, when not a list is kept. `skills_are_told_with_their_page`
has an art told and a plain blow not. `healing_spells_tire` plays the example, 150, 120 and 90 HP
by three Repths at 20 per cent a step. In the crates `a_healing_is_marked_for_a_rule_alone`,
`healing_is_shared_by_whose_it_is_and_where_it_is_from`, `healing_grows_weary` and
`nothing_of_a_healing_is_spilt` have the rest. The harnesses that play the battle rules beside
the game's code see no difference.

**Still unknown:** whether a rule wants to decide over a single healing before it lands, as it
does over all of a kind.
