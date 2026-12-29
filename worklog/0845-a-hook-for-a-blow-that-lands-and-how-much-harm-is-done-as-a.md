---
number: 845
title: A hook for a blow that lands, and how much harm is done as a rule has it
date: 2026-12-28
area: battle, script
files: crates/piney-battle/src/harm.rs, crates/piney-battle/src/rules/affect.rs, crates/piney-rules/src/harm.rs, crates/piney-rules/src/hook.rs, crates/piney-world/src/world/harm.rs, crates/piney-mods/src/harm.rs, crates/piney-game/src/session/tests/blows.rs, mods/sharp-edges
started: 2026-12-28T04:01:55-07:00
took: 37m
---

# 845. A hook for a blow that lands, and how much harm is done as a rule has it

A script could be told that somebody is down, and could make a foe stronger as it comes. What
lies between the two, the blows, it could neither hear of nor change. Now it is told of each
(`blow_landed`), can answer it (`harm`), and can have the harm of a fight be so much of what the
game says (`scale_harm`): [blows.md](../docs/port/blows.md).

## One place

Everything that takes HP goes through `EntryAffect`, kind 1 for a blow and kind 3 for a poison:
weapons, skills, spells, a chest's trap, a boss's own attacks. Healing is 7 and 9, SP has kinds of
its own, and a Data Drain on the party is 13. So the port's `entry_affect` asks
[[crates/piney-battle/src/harm.rs#shared]] how much it is to be before the affect is stored, and
leaves what has landed with [[crates/piney-battle/src/harm.rs#landed]], after the checks that throw
an affect away. The game has a poison be the poisoned one's own doing (`by` is who has it). It is
told as nobody's, and a rule can speak of it as `Poison`.

## Data, not a call

The first design called the rule from inside `entry_affect` and took its answer as the new number.
In the middle of a combat frame the scene, the tables and the save are all lent out, and a script
that asks for a position there would get one from half a frame. So what a rule wants of the harm
stands beside the scene as plain data, set before the frame, and the blows are told after it, in the
order they fell. They come before the frame's events, so that a fall follows its blow. The price is
that a script cannot decide over one blow alone. It can answer it with another.

An answer is neither changed nor told (`Harm::own`). Otherwise two mods with thorns would go on for
ever, and a percentage would work on the same harm twice. The same holds for `harm_foes`, and so for
the cheats.

The number a rule is told is the one the player sees. What is lost can be less: a foe under a virus
takes a tenth, in the game's own code further on.

Whom a blow is by and whom it meets is told as the action button's target is. The part of
`rules::target` that says who stands at a place of the scene is a function of its own for that
([[crates/piney-world/src/rules.rs#of_scene]]).

## Played

`a_blow_is_shared_and_told_and_answered` puts a Goblin before Kite on Infection, Quarantine and
Japan's Vols. 1 and 3 with a rule that halves the party's blows, doubles a foe's on Kite, takes the
harm out of a poison and hurts a foe that hits him. Forty from Kite costs the Goblin 20, a miss is
told as one, 5 from the Goblin costs Kite 10 and the Goblin 7, and a poison's 9 costs nothing. Four
blows are told, the rule's own is not, and with the rule off the numbers are the game's.
`a_trap_is_told_with_its_chest` opens a trapped chest on Infection.
`a_boss_is_struck_and_strikes_as_told` fights Tarvos to its end, drain and all: 1,850 blows of the
party's and 451 of Tarvos's in 41,859 frames, and none of anybody else.

The shares themselves, who counts as whom, the bounds and the little that stays 1, are held by
`harm_is_shared_by_whose_it_is_and_whom_it_meets`.

[mods/sharp-edges](../mods/sharp-edges) is the example, a rule in each language. Its tests are
`sharp_edges_shares_the_harm_of_both_sides` and `thorns_hurt_the_foe_that_hits`.

**Still unknown:** whether a player wants to decide over a single blow before it lands, as for a
critical hit of a mod's own, which this cannot do.
