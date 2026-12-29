---
number: 822
title: Foes, skills and equipment a mod adds to the tables, each like one of the game's
date: 2026-12-27
area: battle, script, format
files: crates/piney-battle/src/enemy/ai.rs, crates/piney-battle/src/enemy/motion.rs, crates/piney-battle/src/enemy/motion/first.rs, crates/piney-battle/src/enemy/own.rs, crates/piney-battle/src/enemy/races.rs, crates/piney-battle/src/party/ai.rs, crates/piney-battle/src/party/chat.rs, crates/piney-battle/src/party/fellow.rs, crates/piney-battle/src/party/kite.rs, crates/piney-battle/src/rules/damage.rs, crates/piney-battle/src/rules/flow.rs, crates/piney-battle/src/rules/item.rs, crates/piney-battle/src/rules/skill.rs, crates/piney-battle/src/tables.rs, crates/piney-data/src/edits.rs, crates/piney-data/src/store.rs, crates/piney-effect/src/effect/heal.rs, crates/piney-effect/src/effect/tornado.rs, crates/piney-effect/src/spell/convergence.rs, crates/piney-effect/src/spell/fall.rs, crates/piney-effect/src/spell/mod.rs, crates/piney-effect/src/spell/summons.rs, crates/piney-effect/src/spell/upheaval.rs, crates/piney-fieldui/src/items.rs, crates/piney-fieldui/src/menus/chat_member.rs, crates/piney-fieldui/src/menus/equip.rs, crates/piney-fieldui/src/menus/skill.rs, crates/piney-fieldui/src/menus/target.rs, crates/piney-game/src/mode/area.rs, crates/piney-world/src/chara/foe.rs, docs/port/tables.md
started: 2026-12-27T09:22:59-07:00
took: 46m
---

# 822. Foes, skills and equipment a mod adds to the tables, each like one of the game's

A mod's tables could have rows past the last since [[807]], and an item added so worked. A
foe, a skill or a weapon did not: the game tells many of those apart by their number, and a
number it does not know falls through every such question. Asked for in issue #112.

## What goes by the number

- **Foes.** `ccRaceTable`'s counts give a row its class by where it stands in the list of
  303, so row 303 had none and never came. So do what a Data Drain leaves behind, the
  colours of rows 7 and 88 and of the G class, the goblins of Goblin Tag (131 to 135), the
  four rows whose class has something of its own to do, and the count of those felled: the
  save has 313 halfwords for it from 0x68b7 on, and row 313 would have been the next thing
  in it.
- **Skills.** 150 to 155 are the heals, each with its amount in the code; 156 to 174 set the
  conditions, 178 to 180 are the cures and Rip Maen, 181 to 192 the buffs, and the 193 to 288
  spells pick their pictures by their place in fours and fours of fours. The party's choice of
  what to use names 150 to 155 and 178 to 180 all through.
- **Equipment** goes by its row alone, and needed nothing but a bound of 304 lifted where
  Equipment looks for the lowest skill.

## `like` answers it

An added row has always said which one it is made like, for its bytes. That one's number is
now kept (`edits::made_like`, written as the list is read), and code that asks "which one is
it" asks it of `Tables::skill_like` and `Tables::enemy_like`. Code that wants a power, a
cost, a range, a name or a text takes the row itself. A disc's own rows are like themselves,
and with no mod nothing is looked up.

A spell in the air has both: `Spell::id`, by which its system and its pictures are chosen, and
`Spell::sid`, by which its blow is dealt. Its element for the eye is no longer the row's
`type` but its place among the 96 (`Spell::look`): a mod may give a stone the element of fire,
and no system has pictures for all six. The two are the same for all 96 on all eight discs,
checked against the exports.

A heal's amount is in the code, so a mod's had none of its own. `atk` is 0 in every heal of
all eight discs, and is taken for the amount where it is more (`Tables::heals`), in what is
healed and in what the party reckons with.

## A spell and no gesture

46 to 63 of the spells in the rows' `mag0` and `mag1`, by the disc, belong to a row whose
model has no clip for one, and `initSkillList` leaves them out: those foes never cast. The
Goblin of Japan's Vol. 1 is such a row, America's is not, so the same mod gave a caster on
the one and none on the other. A foe of an added row casts with its blow then, as one does
that a script gave spells to ([[820]]). The game's rows, changed by a mod or not, keep to
themselves what they have no gesture for.

## Checks

A table is read once in a run, so each of these is a run of its own:

- `a_mods_rows_are_like_the_games` (piney-game), on both discs of Infection: a goblin of
  row 303 has its name, its class and its drain, and casts the mod's spell for its cost;
  Kite's 304 is as Gan Don to look at and hits harder, 305 heals 250 where Repth heals 150,
  a drink does the same, and blades in his hands bring all three. And on Infection Elk, who
  has only the mod's two, heals Mia when ordered to and raises her.
- `added_rows_are_there_and_an_item_goes_into_the_bag` (piney-mods), on all eight.

**Still unknown:** nothing
