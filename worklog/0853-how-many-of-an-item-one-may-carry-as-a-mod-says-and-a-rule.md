---
number: 853
title: How many of an item one may carry, as a mod says, and a rule told of its settings
date: 2026-12-28
area: ui, script, content
files: crates/piney-rules/src/carry.rs, crates/piney-fieldui/src/room.rs, crates/piney-battle/src/rules/restock.rs, crates/piney-rules/src/book.rs, crates/piney-mods/src/limits.rs, docs/port/carrying.md, mods/light-bags/bags.lua
---

# 853. How many of an item one may carry, as a mod says, and a rule told of its settings

The other half of issue #114: a mod says how many of an item, of each item of a kind, or of a
kind together one may carry, for one of the party or for all. `mods/light-bags` has it as it
was asked for, 20 Health Drinks, 10 Healing Potions, 5 Recovery Drinks, each to be set on the
Mods page.

## A limit is a fact, not a hook

The game compares with 99 in many places: a chest, a drop, a Data Drain's leavings, the shop's
number, Elf's Haven, a trade, a gift, what the others buy for themselves in a town. A hook at
each, asking whether there is room, would be asked every frame by a shop's list, and each mod
would count the bag for itself. So a limit is said once and stands: `carry_limit` adds to a
list the port keeps ([[crates/piney-rules/src/carry.rs#Limit]]), and all of these places ask
one question, how many more ([[crates/piney-rules/src/carry.rs#room]]). The tightest of all
the mods' holds, and the game's 99 with them. With no limit the answer is what it was.

Where the game refuses it does so in its own line, with the limit's number where its 99
stands ([[crates/piney-fieldui/src/room.rs#refusal]]). One it does not have: a member who is
given something never had too many of it, since the game sells the hundredth in a town. The
port says "There is no room for more of this."

Nothing is taken away, and three things are never refused: a key item, what the story gives
([[crates/piney-fieldui/src/menus/getitem.rs]]: a chest of an event would stay in the way of it) and a
book, which is read at once and not carried.

## A rule is told of its settings

A limit is no answer to something that happens. It has to be said as the rule comes on, as a
game is loaded, and when the player changes the number on the Mods page in the middle of a
game. `arrived` was the nearest, and comes only with the next town or field. So there is a new
hook, `settings_changed`, told to a rule alone and only when what it would read in
`this.settings` is not what it was last told, `first` the first time
([[crates/piney-rules/src/book.rs#tell_settings]]). It is not told on the desktop's own book
nor in the title's demo, only where a game is played.

## What it holds for

`a_shop_and_a_trade_stop_at_the_limit` buys and trades by the buttons on Infection, Quarantine
and Japan's Vols. 1 and 3, and has the limit raised in the middle of it.
`a_kit_is_bought_as_far_as_the_limit` has Mia buy hers back.
`a_box_holds_more_than_one_may_carry`, `no_more_is_withdrawn_than_one_may_carry` and
`no_more_is_given_than_they_may_carry` run the game's windows without a world, `bags_are_light`
the example, and `a_rule_is_told_of_its_settings` and `the_tightest_limit_counts` the list
itself.

**Still unknown:** whether players would rather have what is over a limit sent to Elf's Haven
than left behind, as the game leaves the hundredth.
