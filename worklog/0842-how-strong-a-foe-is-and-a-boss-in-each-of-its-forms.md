---
number: 842
title: How strong a foe is, and a boss in each of its forms
date: 2026-12-28
area: battle, script
files: crates/piney-battle/src/might.rs, crates/piney-battle/src/boss/strength.rs, crates/piney-battle/src/boss/mod.rs, crates/piney-world/src/world/encounters.rs, crates/piney-mods/src/foes.rs, mods/how-hard/hard.lua
started: 2026-12-28T01:57:37-07:00
took: 39m
---

# 842. How strong a foe is, and a boss in each of its forms

A script could make an enemy stronger (`make_foe`, [[815]]) and do nothing to a boss. The
reason was that a boss has no one set of numbers to change. `scale_foe` now works on both,
because it does not give numbers: it says how much of the game's a foe has, in per cent.

## Where a boss's numbers come from

An enemy is made from its row of `enemyTbl` and keeps a copy. A boss takes rows of `bossTbl`
again and again (`SetBaseParam`, `ccGetBossParam`), and some of its numbers are in its code:

| | |
| --- | --- |
| a row taken anew | Tarvos's guards (42, 43) and its own (6) after the drain, Gorre's brothers, Cubia's core at each level (32 to 39, 15) and its Gomoras, Corbenik's seeds, barrier and seekers |
| HP by its code, once drained | 4,500 for Skeith and Magus, 5,000 for Fidchell, 6,000 for Gorre and Macha, 7,000 for Tarvos, 9,999 for the reborn Cubia; a tenth of what it had for the rest |
| `GetMaxPP`, read off the table | the Protect at whose half a Phase turns to its harder patterns |

So the percentages are kept beside the fight (`Scene::bosses`) and each of those goes through
them: `Cx::boss_row`, `Cx::boss_max_pp` and `Cx::boss_hp` are the only ways left for a boss to
its numbers. With 100 per cent everywhere, which is every fight no mod has touched, they
return what they are given.

## Told after the constructor

`foe_met` comes at the end of the frame a boss was made in, by when its constructor has read
its rows and made its parts. `boss::strengthen` scales what is there, and that is enough for
all but one: Cubia's body has counted its core's HP, to break up at each fifth of it, and the
core has the same number again to go in after so much damage. The second was not found by
reading. `a_stronger_boss_is_one_of_stronger_rows` found it: it makes each of the twelve bosses
on the tables of all eight discs, once and strengthened, once from rows that were so from the
start, and compares every character of the two. `a_stronger_boss_is_that_once_drained_too`
drains them all.

Corbenik's second form is made on the first's character, and the game tells of it as of a foe
newly met. The percentages end there and the script is asked again, or its answer would have
been laid on twice.

## What it cannot do

HP are a halfword. Seven Phases begin with 30,000 of at most 32,767, so `hp` over 100 does
nothing to them before the drain; what makes them last is `protect`, which goes to 25,000.
The most `hp` makes of anything is 22,000, as with [[815]]: a heal of 9,999 on top still
fits. The page has the table.

## Fought through

`corbenik_is_weaker_in_each_form` plays event 313 to its end with every foe at half its HP
and looks at every boss character in every frame: 5,000, 12,500 and 13,500 HP for the three
forms, each halved once. `a_phase_is_weaker_through_its_drain` does the same with Tarvos
(15,000, then 3,500), its guards among the rows seen, and `cubia_is_weaker_with_all_its_parts`
with Cubia's fourth body for 20,000 frames, which the test's pilot does not beat.
`every_foe_of_a_field_is_weaker` has an ordinary foe on four discs.

[mods/how-hard](../mods/how-hard) is the example: a setting for HP and Protect, one for the
attack, and a switch for the bosses.

Two pages said that `taken()` works at `chord` only. It has shut the game's menu at `operate`
too since [[813]]; both say so now.

**Still unknown:** whether players want more HP than a halfword holds, which would have to be
less damage taken instead.
